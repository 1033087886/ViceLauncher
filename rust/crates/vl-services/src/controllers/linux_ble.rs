//! Raw L2CAP ATT transport for Switch 2 controllers on Linux.
//!
//! BlueZ's GATT connection/service discovery stalls on these controllers and standard SMP
//! pairing makes them drop the link. This connects with `BT_SECURITY_LOW` (no SMP), discovers
//! the small set of GATT handles we need, and runs the same Switch 2 command protocol as the
//! Windows backend directly over the raw ATT socket.

#![allow(unsafe_code)]

use super::ble::SharedBle;
use super::engine::PolledPad;
use super::reports::{
    self, CALIBRATION_JOYSTICK_1, CALIBRATION_JOYSTICK_2, CALIBRATION_USER_JOYSTICK_1,
    CALIBRATION_USER_JOYSTICK_2, COMMAND_FEATURE, COMMAND_MEMORY, COMMAND_PAIR,
    COMMAND_RESPONSE_UUID, COMMAND_WRITE_UUID, FEATURE_MOTION, FEATURE_MOUSE, INPUT_REPORT_UUID,
    SUBCOMMAND_FEATURE_ENABLE, SUBCOMMAND_FEATURE_INIT, SUBCOMMAND_MEMORY_READ, StickCalibration,
    Switch2Calibration,
};
use std::io;
use std::os::fd::RawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vl_core::controller::{ControllerKind, PadState};

const AF_BLUETOOTH: libc::c_int = 31;
const BTPROTO_L2CAP: libc::c_int = 0;
const SOL_BLUETOOTH: libc::c_int = 274;
const BT_SECURITY: libc::c_int = 4;
const BT_SECURITY_LOW: u8 = 1;
const ATT_CID: u16 = 4;
const LE_PUBLIC: u8 = 1;
const LE_RANDOM: u8 = 2;

const ATT_ERROR_RSP: u8 = 0x01;
const ATT_EXCHANGE_MTU_REQ: u8 = 0x02;
const ATT_EXCHANGE_MTU_RSP: u8 = 0x03;
const ATT_FIND_INFO_REQ: u8 = 0x04;
const ATT_FIND_INFO_RSP: u8 = 0x05;
const ATT_READ_BY_TYPE_REQ: u8 = 0x08;
const ATT_READ_BY_TYPE_RSP: u8 = 0x09;
const ATT_READ_BY_GROUP_REQ: u8 = 0x10;
const ATT_READ_BY_GROUP_RSP: u8 = 0x11;
const ATT_WRITE_REQ: u8 = 0x12;
const ATT_WRITE_RSP: u8 = 0x13;
const ATT_HANDLE_VALUE_NTF: u8 = 0x1b;
const ATT_HANDLE_VALUE_IND: u8 = 0x1d;
const ATT_WRITE_CMD: u8 = 0x52;

const UUID_PRIMARY_SERVICE: u16 = 0x2800;
const UUID_CHARACTERISTIC: u16 = 0x2803;
const UUID_CCCD: u16 = 0x2902;

#[repr(C)]
struct SockaddrL2 {
    family: u16,
    psm: u16,
    bdaddr: [u8; 6],
    cid: u16,
    bdaddr_type: u8,
    _pad: u8,
}

fn le16(value: u16) -> [u8; 2] {
    value.to_le_bytes()
}

fn bdaddr_le(display: [u8; 6]) -> [u8; 6] {
    let [a, b, c, d, e, f] = display;
    [f, e, d, c, b, a]
}

struct L2capSocket {
    fd: RawFd,
}

impl Drop for L2capSocket {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.fd);
        }
    }
}

fn sockaddr_l2(bdaddr: [u8; 6], cid: u16, kind: u8) -> SockaddrL2 {
    SockaddrL2 {
        family: AF_BLUETOOTH as u16,
        psm: 0,
        bdaddr: bdaddr_le(bdaddr),
        cid,
        bdaddr_type: kind,
        _pad: 0,
    }
}

impl L2capSocket {
    fn connect(local: [u8; 6], remote: [u8; 6], timeout: Duration) -> Result<Self, String> {
        let mut errors = Vec::new();
        for (kind, label) in [(LE_PUBLIC, "public"), (LE_RANDOM, "random")] {
            match Self::connect_with_type(local, remote, kind, timeout) {
                Ok(socket) => return Ok(socket),
                Err(error) => errors.push(format!("{label}: {error}")),
            }
        }
        Err(errors.join("; "))
    }

    fn connect_with_type(
        local: [u8; 6],
        remote: [u8; 6],
        kind: u8,
        timeout: Duration,
    ) -> Result<Self, String> {
        let fd = unsafe {
            libc::socket(
                AF_BLUETOOTH,
                libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC,
                BTPROTO_L2CAP,
            )
        };
        if fd < 0 {
            return Err(format!(
                "L2CAP socket failed ({})",
                io::Error::last_os_error()
            ));
        }
        let socket = Self { fd };
        let security = [BT_SECURITY_LOW, 0u8];
        if unsafe {
            libc::setsockopt(
                fd,
                SOL_BLUETOOTH,
                BT_SECURITY,
                security.as_ptr().cast(),
                security.len() as libc::socklen_t,
            )
        } != 0
        {
            return Err(format!(
                "BT_SECURITY_LOW failed ({})",
                io::Error::last_os_error()
            ));
        }
        let bind_addr = sockaddr_l2(local, ATT_CID, LE_PUBLIC);
        if unsafe {
            libc::bind(
                fd,
                (&bind_addr as *const SockaddrL2).cast(),
                std::mem::size_of::<SockaddrL2>() as libc::socklen_t,
            )
        } != 0
        {
            return Err(format!(
                "L2CAP bind failed ({})",
                io::Error::last_os_error()
            ));
        }
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 {
            return Err(format!("fcntl failed ({})", io::Error::last_os_error()));
        }
        unsafe {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
        let remote_addr = sockaddr_l2(remote, ATT_CID, kind);
        let status = unsafe {
            libc::connect(
                fd,
                (&remote_addr as *const SockaddrL2).cast(),
                std::mem::size_of::<SockaddrL2>() as libc::socklen_t,
            )
        };
        if status != 0 {
            let error = io::Error::last_os_error();
            let code = error.raw_os_error().unwrap_or(0);
            if code != libc::EINPROGRESS && code != libc::EALREADY {
                return Err(format!("connect failed ({error})"));
            }
        }
        let mut pollfd = libc::pollfd {
            fd,
            events: libc::POLLOUT,
            revents: 0,
        };
        let timeout_ms = timeout.as_millis().clamp(1, i32::MAX as u128) as libc::c_int;
        let ready = unsafe { libc::poll(&mut pollfd, 1, timeout_ms) };
        if ready <= 0 {
            return Err("connection timed out".to_owned());
        }
        let mut socket_error: libc::c_int = 0;
        let mut length = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
        if unsafe {
            libc::getsockopt(
                fd,
                libc::SOL_SOCKET,
                libc::SO_ERROR,
                (&mut socket_error as *mut libc::c_int).cast(),
                &mut length,
            )
        } != 0
        {
            return Err(format!(
                "getsockopt failed ({})",
                io::Error::last_os_error()
            ));
        }
        if socket_error != 0 {
            return Err(format!(
                "connect failed ({})",
                io::Error::from_raw_os_error(socket_error)
            ));
        }
        unsafe {
            libc::fcntl(fd, libc::F_SETFL, flags);
        }
        Ok(socket)
    }

    fn send(&self, data: &[u8]) -> Result<(), String> {
        let sent = unsafe { libc::send(self.fd, data.as_ptr().cast(), data.len(), 0) };
        if sent < 0 {
            return Err(format!("ATT send failed ({})", io::Error::last_os_error()));
        }
        Ok(())
    }

    fn recv_timeout(&self, timeout: Duration) -> Result<Option<Vec<u8>>, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(None);
            }
            let wait_ms = remaining.as_millis().clamp(1, 250) as libc::c_int;
            let mut pollfd = libc::pollfd {
                fd: self.fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let ready = unsafe { libc::poll(&mut pollfd, 1, wait_ms) };
            if ready < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(format!("ATT poll failed ({error})"));
            }
            if ready == 0 {
                continue;
            }
            if pollfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                return Err("Bluetooth connection lost".to_owned());
            }
            let mut buffer = [0u8; 512];
            let count = unsafe { libc::recv(self.fd, buffer.as_mut_ptr().cast(), buffer.len(), 0) };
            if count < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted
                    || error.kind() == io::ErrorKind::WouldBlock
                {
                    continue;
                }
                return Err(format!("Bluetooth connection lost ({error})"));
            }
            if count == 0 {
                return Err("Bluetooth connection closed".to_owned());
            }
            return Ok(Some(buffer[..count as usize].to_vec()));
        }
    }
}

#[derive(Debug)]
struct AttError {
    code: Option<u8>,
    message: String,
}

impl AttError {
    fn other(message: impl Into<String>) -> Self {
        Self {
            code: None,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for AttError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<String> for AttError {
    fn from(message: String) -> Self {
        Self::other(message)
    }
}

#[derive(Debug, Clone)]
struct GattChar {
    decl_handle: u16,
    value_handle: u16,
    uuid: Vec<u8>,
    service_end: u16,
    cccd: Option<u16>,
}

fn uuid_u128(raw: &[u8]) -> Option<u128> {
    let bytes: [u8; 16] = raw.try_into().ok()?;
    Some(u128::from_le_bytes(bytes))
}

fn find_handle(chars: &[GattChar], uuid: u128) -> Option<u16> {
    chars
        .iter()
        .find(|characteristic| uuid_u128(&characteristic.uuid) == Some(uuid))
        .map(|characteristic| characteristic.value_handle)
}

fn find_cccd(chars: &[GattChar], uuid: u128) -> Option<u16> {
    chars
        .iter()
        .find(|characteristic| uuid_u128(&characteristic.uuid) == Some(uuid))
        .and_then(|characteristic| characteristic.cccd)
}

struct AttClient {
    socket: L2capSocket,
}

impl AttClient {
    fn request(&self, pdu: &[u8], timeout: Duration) -> Result<Vec<u8>, AttError> {
        self.socket.send(pdu)?;
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(AttError::other("ATT request timed out"));
            }
            let Some(packet) = self.socket.recv_timeout(remaining)? else {
                return Err(AttError::other("ATT request timed out"));
            };
            if packet.is_empty() {
                continue;
            }
            match packet[0] {
                ATT_HANDLE_VALUE_NTF | ATT_HANDLE_VALUE_IND => continue,
                ATT_ERROR_RSP if packet.len() >= 5 => {
                    let code = packet[4];
                    let handle = u16::from_le_bytes([packet[2], packet[3]]);
                    return Err(AttError {
                        code: Some(code),
                        message: format!(
                            "ATT error {code:#04x} for request {:#04x} at handle {handle:#06x}",
                            packet[1]
                        ),
                    });
                }
                _ => return Ok(packet),
            }
        }
    }

    fn exchange_mtu(&self) -> Result<(), AttError> {
        let response = self.request(&[ATT_EXCHANGE_MTU_REQ, 0xf7, 0x00], Duration::from_secs(2))?;
        if response.first() != Some(&ATT_EXCHANGE_MTU_RSP) {
            return Err(AttError::other("unexpected ATT exchange MTU response"));
        }
        Ok(())
    }

    fn write_request(&self, handle: u16, value: &[u8]) -> Result<(), AttError> {
        let mut pdu = Vec::with_capacity(3 + value.len());
        pdu.push(ATT_WRITE_REQ);
        pdu.extend_from_slice(&le16(handle));
        pdu.extend_from_slice(value);
        let response = self.request(&pdu, Duration::from_secs(3))?;
        if response.first() != Some(&ATT_WRITE_RSP) {
            return Err(AttError::other("unexpected ATT write response"));
        }
        Ok(())
    }

    fn write_command(&self, handle: u16, value: &[u8]) -> Result<(), String> {
        let mut pdu = Vec::with_capacity(3 + value.len());
        pdu.push(ATT_WRITE_CMD);
        pdu.extend_from_slice(&le16(handle));
        pdu.extend_from_slice(value);
        self.socket.send(&pdu)
    }

    fn subscribe(&self, cccd: u16) -> Result<(), String> {
        self.write_request(cccd, &0x0001u16.to_le_bytes())
            .map_err(|error| error.to_string())
    }

    fn discover(&self) -> Result<Vec<GattChar>, AttError> {
        let mut services = Vec::new();
        let mut start = 0x0001u16;
        while start != 0 {
            let mut pdu = Vec::with_capacity(7);
            pdu.push(ATT_READ_BY_GROUP_REQ);
            pdu.extend_from_slice(&le16(start));
            pdu.extend_from_slice(&le16(0xffff));
            pdu.extend_from_slice(&le16(UUID_PRIMARY_SERVICE));
            let response = match self.request(&pdu, Duration::from_secs(3)) {
                Ok(response) => response,
                Err(error) if error.code == Some(0x0a) => break,
                Err(error) => return Err(error),
            };
            if response.len() < 2 || response[0] != ATT_READ_BY_GROUP_RSP {
                break;
            }
            let entry_len = response[1] as usize;
            if entry_len < 6 || response.len() < 2 + entry_len {
                break;
            }
            let mut last_end = 0u16;
            for entry in response[2..].chunks_exact(entry_len) {
                if entry.len() < 6 {
                    continue;
                }
                let start_handle = u16::from_le_bytes([entry[0], entry[1]]);
                let end_handle = u16::from_le_bytes([entry[2], entry[3]]);
                if start_handle != 0 && end_handle >= start_handle {
                    services.push((start_handle, end_handle));
                    last_end = end_handle;
                }
            }
            if last_end == 0 || last_end == 0xffff {
                break;
            }
            start = last_end + 1;
        }

        let mut chars = Vec::new();
        for (service_start, service_end) in services {
            let mut current = service_start;
            while current <= service_end {
                let mut pdu = Vec::with_capacity(7);
                pdu.push(ATT_READ_BY_TYPE_REQ);
                pdu.extend_from_slice(&le16(current));
                pdu.extend_from_slice(&le16(service_end));
                pdu.extend_from_slice(&le16(UUID_CHARACTERISTIC));
                let response = match self.request(&pdu, Duration::from_secs(3)) {
                    Ok(response) => response,
                    Err(error) if error.code == Some(0x0a) => break,
                    Err(error) => return Err(error),
                };
                if response.len() < 2 || response[0] != ATT_READ_BY_TYPE_RSP {
                    break;
                }
                let entry_len = response[1] as usize;
                if entry_len < 7 || response.len() < 2 + entry_len {
                    break;
                }
                let mut last_decl = 0u16;
                for entry in response[2..].chunks_exact(entry_len) {
                    if entry.len() < 7 {
                        continue;
                    }
                    let decl_handle = u16::from_le_bytes([entry[0], entry[1]]);
                    let value_handle = u16::from_le_bytes([entry[3], entry[4]]);
                    chars.push(GattChar {
                        decl_handle,
                        value_handle,
                        uuid: entry[5..].to_vec(),
                        service_end,
                        cccd: None,
                    });
                    last_decl = decl_handle;
                }
                if last_decl == 0 || last_decl >= service_end {
                    break;
                }
                current = last_decl + 1;
            }
        }
        chars.sort_by_key(|characteristic| characteristic.decl_handle);
        for index in 0..chars.len() {
            let scan_start = chars[index].value_handle.saturating_add(1);
            let scan_end = if index + 1 < chars.len() {
                chars[index + 1]
                    .decl_handle
                    .saturating_sub(1)
                    .min(chars[index].service_end)
            } else {
                chars[index].service_end
            };
            if scan_start > scan_end {
                continue;
            }
            let mut handle = scan_start;
            while handle <= scan_end {
                let mut pdu = Vec::with_capacity(5);
                pdu.push(ATT_FIND_INFO_REQ);
                pdu.extend_from_slice(&le16(handle));
                pdu.extend_from_slice(&le16(scan_end));
                let response = match self.request(&pdu, Duration::from_secs(3)) {
                    Ok(response) => response,
                    Err(error) if error.code == Some(0x0a) => break,
                    Err(error) => return Err(error),
                };
                if response.len() < 2 || response[0] != ATT_FIND_INFO_RSP {
                    break;
                }
                let format = response[1];
                let entry_len = match format {
                    1 => 4,
                    2 => 18,
                    _ => break,
                };
                let mut last = 0u16;
                for entry in response[2..].chunks_exact(entry_len) {
                    if entry.len() < 4 {
                        continue;
                    }
                    let found_handle = u16::from_le_bytes([entry[0], entry[1]]);
                    if format == 1
                        && u16::from_le_bytes([entry[2], entry[3]]) == UUID_CCCD
                        && chars[index].cccd.is_none()
                    {
                        chars[index].cccd = Some(found_handle);
                    }
                    last = found_handle;
                }
                if last == 0 || last >= scan_end {
                    break;
                }
                handle = last + 1;
            }
        }
        Ok(chars)
    }
}

struct Switch2Session {
    att: AttClient,
    kind: ControllerKind,
    cmd_write: u16,
    cmd_resp: u16,
    input_report: u16,
}

impl Switch2Session {
    fn command(
        &self,
        command_id: u8,
        subcommand_id: u8,
        data: &[u8],
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let frame = reports::switch2_command(command_id, subcommand_id, data);
        self.att.write_command(self.cmd_write, &frame)?;
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(format!(
                    "command {command_id:#04x}/{subcommand_id:#04x} timed out"
                ));
            }
            let Some(packet) = self.att.socket.recv_timeout(remaining)? else {
                return Err(format!(
                    "command {command_id:#04x}/{subcommand_id:#04x} timed out"
                ));
            };
            if packet.len() < 3
                || (packet[0] != ATT_HANDLE_VALUE_NTF && packet[0] != ATT_HANDLE_VALUE_IND)
            {
                continue;
            }
            let handle = u16::from_le_bytes([packet[1], packet[2]]);
            let value = &packet[3..];
            if handle != self.cmd_resp {
                continue;
            }
            if value.len() >= 8 && value[0] == command_id && value[1] == 0x01 {
                return Ok(value[8..].to_vec());
            }
        }
    }

    fn read_memory(&self, length: u8, address: u32) -> Result<Vec<u8>, String> {
        let payload = reports::switch2_memory_read_data(length, address);
        let data = self.command(
            COMMAND_MEMORY,
            SUBCOMMAND_MEMORY_READ,
            &payload,
            Duration::from_secs(2),
        )?;
        if data.len() < 8 + length as usize
            || data[0] != length
            || u32::from_le_bytes([data[4], data[5], data[6], data[7]]) != address
        {
            return Err("unexpected memory read response".to_owned());
        }
        Ok(data[8..8 + length as usize].to_vec())
    }

    fn read_stick(
        &self,
        user_address: u32,
        factory_address: u32,
    ) -> Result<StickCalibration, String> {
        let mut data = self.read_memory(0x0b, user_address)?;
        if data.len() >= 3 && data[0] == 0xff && data[1] == 0xff && data[2] == 0xff {
            data = self.read_memory(0x0b, factory_address)?;
        }
        StickCalibration::from_bytes(&data).ok_or_else(|| "invalid stick calibration".to_owned())
    }

    fn read_calibration(&self) -> Switch2Calibration {
        let first = self
            .read_stick(CALIBRATION_USER_JOYSTICK_1, CALIBRATION_JOYSTICK_1)
            .ok();
        let second = self
            .read_stick(CALIBRATION_USER_JOYSTICK_2, CALIBRATION_JOYSTICK_2)
            .ok();
        match self.kind {
            ControllerKind::Switch2JoyConLeft => Switch2Calibration {
                left: first,
                right: None,
            },
            ControllerKind::Switch2JoyConRight => Switch2Calibration {
                left: None,
                right: first,
            },
            _ => Switch2Calibration {
                left: first,
                right: second,
            },
        }
    }
}

/// Runs a full raw-L2CAP Switch 2 session in a blocking worker thread.
/// `remote` and `host_mac` use the same adapter MAC reported by BlueZ (`BDAddr`).
pub(super) fn run_session(
    remote: [u8; 6],
    host_mac: u64,
    kind: ControllerKind,
    needs_pair: bool,
    address: String,
    shared: Arc<Mutex<SharedBle>>,
    stop: Arc<AtomicBool>,
) -> Result<(), String> {
    let host_bytes = host_mac.to_be_bytes();
    let local: [u8; 6] = [
        host_bytes[2],
        host_bytes[3],
        host_bytes[4],
        host_bytes[5],
        host_bytes[6],
        host_bytes[7],
    ];
    let socket = L2capSocket::connect(local, remote, Duration::from_secs(6))?;
    let att = AttClient { socket };
    let _ = att.exchange_mtu();
    let chars = att.discover().map_err(|error| error.to_string())?;
    let cmd_write = find_handle(&chars, COMMAND_WRITE_UUID)
        .ok_or_else(|| "command channel missing".to_owned())?;
    let cmd_resp = find_handle(&chars, COMMAND_RESPONSE_UUID)
        .ok_or_else(|| "response channel missing".to_owned())?;
    let input_report =
        find_handle(&chars, INPUT_REPORT_UUID).ok_or_else(|| "input channel missing".to_owned())?;
    let cmd_resp_cccd = find_cccd(&chars, COMMAND_RESPONSE_UUID)
        .ok_or_else(|| "response notifications missing".to_owned())?;
    let input_cccd = find_cccd(&chars, INPUT_REPORT_UUID)
        .ok_or_else(|| "input notifications missing".to_owned())?;

    att.subscribe(cmd_resp_cccd)?;
    let session = Switch2Session {
        att,
        kind,
        cmd_write,
        cmd_resp,
        input_report,
    };
    let calibration = session.read_calibration();
    if needs_pair {
        for (subcommand, data) in reports::switch2_pair_commands(host_mac) {
            session
                .command(COMMAND_PAIR, subcommand, &data, Duration::from_secs(2))
                .map_err(|error| format!("pairing failed ({error})"))?;
        }
    }
    session
        .command(
            COMMAND_FEATURE,
            SUBCOMMAND_FEATURE_INIT,
            &[FEATURE_MOTION | FEATURE_MOUSE, 0, 0, 0],
            Duration::from_secs(2),
        )
        .map_err(|error| format!("feature setup failed ({error})"))?;
    session
        .command(
            COMMAND_FEATURE,
            SUBCOMMAND_FEATURE_ENABLE,
            &[FEATURE_MOTION | FEATURE_MOUSE, 0, 0, 0],
            Duration::from_secs(2),
        )
        .map_err(|error| format!("feature enable failed ({error})"))?;
    session.att.subscribe(input_cccd)?;

    let pad_id = format!("switch2:{address}");
    if let Ok(mut guard) = shared.lock() {
        guard.connected(kind);
        guard.pads.retain(|pad| pad.id != pad_id);
        guard.pads.push(PolledPad {
            id: pad_id.clone(),
            kind,
            name: kind.display_name().to_owned(),
            connection: "Bluetooth LE".to_owned(),
            state: PadState::default(),
            requires_virtual: true,
        });
    }

    let mut last_state: Option<PadState> = None;
    while !stop.load(Ordering::SeqCst) {
        let still_active = shared
            .lock()
            .map(|guard| {
                !guard.ignored.contains(&pad_id) && guard.pads.iter().any(|pad| pad.id == pad_id)
            })
            .unwrap_or(false);
        if !still_active {
            break;
        }
        // One each round, so the controller can keep up. The answer is skipped below.
        let command = shared
            .lock()
            .ok()
            .and_then(|mut guard| guard.outgoing(&pad_id));
        if let Some(command) = command {
            session.att.write_command(session.cmd_write, &command)?;
        }
        let Some(packet) = session
            .att
            .socket
            .recv_timeout(Duration::from_millis(250))?
        else {
            continue;
        };
        if packet.len() < 3
            || (packet[0] != ATT_HANDLE_VALUE_NTF && packet[0] != ATT_HANDLE_VALUE_IND)
        {
            continue;
        }
        let input_uuid = u16::from_le_bytes([packet[1], packet[2]]);
        if input_uuid != session.input_report {
            continue;
        }
        let Some(state) = reports::parse_switch2_report(&packet[3..], kind, &calibration) else {
            continue;
        };
        if last_state.as_ref() == Some(&state) {
            continue;
        }
        last_state = Some(state.clone());
        if let Ok(mut guard) = shared.lock() {
            if let Some(pad) = guard.pads.iter_mut().find(|pad| pad.id == pad_id) {
                pad.state = state;
            } else {
                break;
            }
        }
    }
    Ok(())
}
