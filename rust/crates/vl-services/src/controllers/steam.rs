//! Steam Controllers, the one from 2015 and the one from 2026, read straight from their HID
//! reports. No system shows them to games as a controller by itself, so they always go through
//! the virtual one.
//!
//! Report layouts and constants follow SDL's `SDL_hidapi_steam.c` and
//! `SDL_hidapi_steam_triton.c` (zlib licence, Valve Corporation and Sam Lantinga).

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::engine::PolledPad;
use super::reports::{accelerometer, deadzone};
use vl_core::controller::{ControllerKind, InputId, PadState};

const VALVE: u16 = 0x28DE;

/// What a product number stands for: the controller, and whether it is only the receiver for one.
fn product(pid: u16) -> Option<(ControllerKind, bool)> {
    match pid {
        0x1302 | 0x1303 => Some((ControllerKind::Steam, false)),
        0x1304 | 0x1305 => Some((ControllerKind::Steam, true)),
        0x1102 | 0x1105 | 0x1106 => Some((ControllerKind::Steam2015, false)),
        0x1142 => Some((ControllerKind::Steam2015, true)),
        _ => None,
    }
}

/// The controller a system device belongs to, for the ones the kernel already knows.
#[cfg(target_os = "linux")]
pub(super) fn kind_of(vendor: u16, pid: u16) -> Option<ControllerKind> {
    (vendor == VALVE)
        .then(|| product(pid))
        .flatten()
        .map(|(kind, _)| kind)
}

/// Whether the part of a USB device with this number is a controller, not its mouse or keyboard.
fn is_pad_interface(pid: u16, interface: Option<i32>) -> bool {
    let (Some((kind, receiver)), Some(interface)) = (product(pid), interface) else {
        return true;
    };
    match (kind, receiver) {
        (ControllerKind::Steam, true) => (2..=5).contains(&interface),
        (ControllerKind::Steam, false) => true,
        (_, true) => (1..=4).contains(&interface),
        (_, false) => interface == 2,
    }
}

// ---------------------------------------------------------------------------------- reports

fn word(report: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([report[at], report[at + 1]])
}

/// Two axes from -1 to 1, y up, with a rest zone in the middle.
fn axes((x, y): (f32, f32)) -> (f32, f32) {
    (deadzone(x / 32767.0, 0.08), deadzone(y / 32767.0, 0.08))
}

fn pair(report: &[u8], at: usize) -> (f32, f32) {
    (word(report, at) as f32, word(report, at + 2) as f32)
}

/// `y` is -1 where the gyroscope counts one axis the other way round than the accelerometer.
fn set_motion(state: &mut PadState, accel: &[u8], gyro: &[u8], y: f32) {
    state.accel = accelerometer(accel, 16384.0);
    state.gyro_x = word(gyro, 0) as f32;
    state.gyro_y = word(gyro, 2) as f32 * y;
    state.gyro_z = word(gyro, 4) as f32;
}

const BUTTONS_2026: [(u32, InputId); 24] = [
    (0x0000_0001, InputId::South),
    (0x0000_0002, InputId::East),
    (0x0000_0004, InputId::West),
    (0x0000_0008, InputId::North),
    (0x0000_0010, InputId::C),
    (0x0000_0020, InputId::R3),
    (0x0000_0040, InputId::Start),
    (0x0000_0080, InputId::GR),
    (0x0000_0100, InputId::R5),
    (0x0000_0200, InputId::R1),
    (0x0000_0400, InputId::DpadDown),
    (0x0000_0800, InputId::DpadRight),
    (0x0000_1000, InputId::DpadLeft),
    (0x0000_2000, InputId::DpadUp),
    (0x0000_4000, InputId::Back),
    (0x0000_8000, InputId::L3),
    (0x0001_0000, InputId::Guide),
    (0x0002_0000, InputId::GL),
    (0x0004_0000, InputId::L5),
    (0x0008_0000, InputId::L1),
    (0x0040_0000, InputId::RightPad),
    (0x0400_0000, InputId::LeftPad),
    // The end of the way of a trigger; its travel comes apart from these.
    (0x0080_0000, InputId::R2),
    (0x0800_0000, InputId::L2),
];
const RIGHT_PAD_TOUCHED: u32 = 0x0020_0000;

const BUTTONS_2015: [(u32, InputId); 18] = [
    (0x00_0001, InputId::R2),
    (0x00_0002, InputId::L2),
    (0x00_0004, InputId::R1),
    (0x00_0008, InputId::L1),
    (0x00_0010, InputId::North),
    (0x00_0020, InputId::East),
    (0x00_0040, InputId::West),
    (0x00_0080, InputId::South),
    (0x00_0100, InputId::DpadUp),
    (0x00_0200, InputId::DpadRight),
    (0x00_0400, InputId::DpadLeft),
    (0x00_0800, InputId::DpadDown),
    (0x00_1000, InputId::Back),
    (0x00_2000, InputId::Guide),
    (0x00_4000, InputId::Start),
    (0x00_8000, InputId::GL),
    (0x01_0000, InputId::GR),
    (0x04_0000, InputId::R3),
];
const LEFT_PAD_CLICKED: u32 = 0x02_0000;
const LEFT_PAD_TOUCHED: u32 = 0x08_0000;
const STICK_CLICKED: u32 = 0x40_0000;
/// Stick and left trackpad are both in use and take turns in the same two numbers.
const LEFT_PAD_AND_STICK: u32 = 0x80_0000;
const TRIGGER_2015_MOST: f32 = 26000.0;

fn press_all(state: &mut PadState, bits: u32, table: &[(u32, InputId)]) {
    for (mask, input) in table {
        state.set_down(*input, bits & mask != 0);
    }
}

/// Travel of a trigger without letting go of one that reports the end of its way.
fn pull(state: &mut PadState, input: InputId, travel: f32) {
    let clicked = state.is_down(input);
    state.set_trigger(input, if clicked { 1.0 } else { travel });
}

/// Turns what one controller sends into its state.
struct Reader {
    kind: ControllerKind,
    /// The 2015 one cuts its reports in pieces over Bluetooth.
    pieces: Option<Vec<u8>>,
    /// Only a controller that has sent something is there; a receiver may have none.
    here: bool,
    state: PadState,
}

impl Reader {
    fn new(kind: ControllerKind, bluetooth: bool) -> Self {
        Self {
            kind,
            pieces: (bluetooth && kind == ControllerKind::Steam2015).then(Vec::new),
            here: false,
            state: PadState::default(),
        }
    }

    fn feed(&mut self, report: &[u8]) {
        if self.kind == ControllerKind::Steam {
            self.feed_2026(report);
            return;
        }
        let Some(pieces) = self.pieces.as_mut() else {
            self.feed_2015(report);
            return;
        };
        // Report number, piece number with flags, then 18 bytes.
        let (Some(&[3, head]), Some(part)) = (report.first_chunk(), report.get(2..20)) else {
            return;
        };
        if head & 0x80 == 0 {
            return;
        }
        let number = usize::from(head & 0x07);
        if number == 0 {
            pieces.clear();
        }
        if pieces.len() != number * 18 {
            pieces.clear();
            return;
        }
        pieces.extend_from_slice(part);
        if head & 0x40 != 0 {
            let whole = std::mem::take(pieces);
            self.feed_2015(&whole);
        }
    }

    fn wireless(&mut self, event: u8) {
        self.here = event != 1;
        self.state = PadState::default();
    }

    fn feed_2026(&mut self, report: &[u8]) {
        let pads = match report.first() {
            Some(0x42 | 0x45) => 18,
            // Two bytes of time before the trackpads, and two less after them.
            Some(0x47) => 20,
            Some(0x43) if report.len() >= 3 => {
                self.state.battery = Some(report[2].min(100));
                return;
            }
            Some(0x46 | 0x79) if report.len() >= 2 => {
                if matches!(report[1], 1 | 2) {
                    self.wireless(report[1]);
                }
                return;
            }
            _ => return,
        };
        if report.len() < 46 {
            return;
        }
        self.here = true;
        let state = &mut self.state;
        let bits = u32::from_le_bytes([report[2], report[3], report[4], report[5]]);
        press_all(state, bits, &BUTTONS_2026);
        pull(state, InputId::L2, word(report, 6) as f32 / 32767.0);
        pull(state, InputId::R2, word(report, 8) as f32 / 32767.0);
        (state.left_x, state.left_y) = axes(pair(report, 10));
        (state.right_x, state.right_y) = axes(pair(report, 14));
        // The right trackpad looks around as well, while nobody uses the stick.
        if bits & RIGHT_PAD_TOUCHED != 0 && state.right_x == 0.0 && state.right_y == 0.0 {
            (state.right_x, state.right_y) = axes(pair(report, pads + 6));
        }
        set_motion(state, &report[34..], &report[40..], 1.0);
    }

    fn feed_2015(&mut self, report: &[u8]) {
        if report.len() >= 18 && report[0] & 0x0F == 4 {
            self.feed_2015_short(report);
            return;
        }
        let Some(&[1, 0, sort, _]) = report.first_chunk() else {
            return;
        };
        match sort {
            3 if report.len() >= 5 => self.wireless(report[4]),
            4 if report.len() >= 15 => self.state.battery = Some(report[14].min(100)),
            1 | 7 if report.len() >= 40 => {
                self.here = true;
                let state = &mut self.state;
                let bits = u32::from_le_bytes([report[8], report[9], report[10], 0]);
                press_2015(state, bits);
                pull(state, InputId::L2, trigger_2015(report[11]));
                pull(state, InputId::R2, trigger_2015(report[12]));
                let left = pair(report, 16);
                if bits & LEFT_PAD_TOUCHED == 0 {
                    (state.left_x, state.left_y) = axes(left);
                    // Without a finger on the trackpad its click is that of the stick.
                    if bits & (LEFT_PAD_AND_STICK | LEFT_PAD_CLICKED) == LEFT_PAD_CLICKED {
                        state.set_down(InputId::L3, true);
                    }
                } else if bits & LEFT_PAD_AND_STICK == 0 {
                    (state.left_x, state.left_y) = (0.0, 0.0);
                }
                (state.right_x, state.right_y) = axes(straight(pair(report, 20)));
                match (sort, report[24]) {
                    (1, _) => set_motion(state, &report[28..], &report[34..], -1.0),
                    (_, 2) => state.accel = accelerometer(&report[25..], 16384.0),
                    (_, 3) => {
                        let accel = state.accel;
                        set_motion(state, &report[25..], &report[25..], -1.0);
                        state.accel = accel;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Over Bluetooth only what changed is sent, one block after the other.
    fn feed_2015_short(&mut self, report: &[u8]) {
        self.here = true;
        let state = &mut self.state;
        let holds = u16::from_le_bytes([report[0] & 0xF0, report[1]]);
        let mut rest = &report[2..];
        let mut take = |mask: u16, size: usize| -> Option<&[u8]> {
            if holds & mask == 0 {
                return None;
            }
            let (block, after) = rest.split_at_checked(size)?;
            rest = after;
            Some(block)
        };
        if let Some(block) = take(0x10, 3) {
            press_2015(state, u32::from_le_bytes([block[0], block[1], block[2], 0]));
        }
        if let Some(block) = take(0x20, 2) {
            pull(state, InputId::L2, trigger_2015(block[0]));
            pull(state, InputId::R2, trigger_2015(block[1]));
        }
        take(0x40, 3);
        if let Some(block) = take(0x80, 4) {
            (state.left_x, state.left_y) = axes(pair(block, 0));
        }
        take(0x100, 4);
        if let Some(block) = take(0x200, 4) {
            (state.right_x, state.right_y) = axes(straight(pair(block, 0)));
        }
        if let Some(block) = take(0x400, 6) {
            state.accel = accelerometer(block, 16384.0);
        }
        if let Some(block) = take(0x800, 6) {
            let accel = state.accel;
            set_motion(state, block, block, -1.0);
            state.accel = accel;
        }
    }
}

fn press_2015(state: &mut PadState, bits: u32) {
    press_all(state, bits, &BUTTONS_2015);
    state.set_down(InputId::L3, bits & STICK_CLICKED != 0);
}

fn trigger_2015(raw: u8) -> f32 {
    f32::from(u16::from(raw) << 7 | u16::from(raw)) / TRIGGER_2015_MOST
}

/// The right trackpad of the 2015 one sits turned by 15 degrees.
fn straight((x, y): (f32, f32)) -> (f32, f32) {
    let (sin, cos) = 15.0_f32.to_radians().sin_cos();
    (cos * x - sin * y, sin * x + cos * y)
}

// --------------------------------------------------------------------------------- commands

const CLEAR_MAPPINGS: u8 = 0x81;
const DEFAULT_MAPPINGS: u8 = 0x85;
const SET_SETTINGS: u8 = 0x87;
const DEFAULT_SETTINGS: u8 = 0x8E;
const PULSE: u8 = 0x8F;
const ASK_WIRELESS: u8 = 0xB4;

/// Raw accelerometer and gyroscope.
const MOTION_ON: (u8, u16) = (48, 0x18);

fn settings(list: &[(u8, u16)]) -> Vec<u8> {
    let mut command = vec![SET_SETTINGS, list.len() as u8 * 3];
    for (number, value) in list {
        command.push(*number);
        command.extend(value.to_le_bytes());
    }
    command
}

/// What makes a controller stop acting as a mouse and keyboard and send its motion.
fn setup(kind: ControllerKind) -> Vec<Vec<u8>> {
    if kind == ControllerKind::Steam {
        return vec![settings(&[(9, 0), MOTION_ON])];
    }
    vec![
        vec![CLEAR_MAPPINGS],
        vec![DEFAULT_SETTINGS, 0],
        // Newer packets, both trackpads off as mouse and d-pad, no smoothing.
        settings(&[(49, 2), (7, 7), (8, 7), (24, 0), MOTION_ON]),
    ]
}

/// The 2015 one stays as it was set, so it is told to be a mouse and keyboard again. The 2026 one
/// goes back by itself once nobody repeats the setup.
fn goodbye(kind: ControllerKind) -> Vec<Vec<u8>> {
    if kind == ControllerKind::Steam {
        return Vec::new();
    }
    vec![
        vec![DEFAULT_MAPPINGS],
        vec![DEFAULT_SETTINGS, 0],
        settings(&[(8, 0)]),
    ]
}

/// The feature reports that carry a command.
fn packed(kind: ControllerKind, bluetooth: bool, command: &[u8]) -> Vec<Vec<u8>> {
    let filled = |head: &[u8], size: usize| {
        let mut report = [head, command].concat();
        report.resize(size, 0);
        report
    };
    match (kind, bluetooth) {
        (ControllerKind::Steam, _) => vec![filled(&[1], 64)],
        (_, false) => vec![filled(&[0], 65)],
        (_, true) => {
            let count = command.chunks(18).count();
            command
                .chunks(18)
                .enumerate()
                .map(|(number, part)| {
                    let last = if number + 1 == count { 0x40 } else { 0 };
                    let mut report = vec![3, 0x80 | last | number as u8];
                    report.extend_from_slice(part);
                    report.resize(20, 0);
                    report
                })
                .collect()
        }
    }
}

/// Both motors of the 2026 one at this speed. It stops by itself unless this is repeated.
fn rumble_2026(speed: u16) -> [u8; 10] {
    let [low, high] = speed.to_le_bytes();
    [0x80, 0, 0, 0, low, high, 0, low, high, 0]
}

/// The 2015 one has no motors; ticks of a trackpad for a fifth of a second feel much the same.
fn pulse_2015(side: u8) -> Vec<u8> {
    let mut command = vec![PULSE, 10, side];
    for part in [2000_u16, 3000, 40, 0] {
        command.extend(part.to_le_bytes());
    }
    command.push(0);
    command
}

// ---------------------------------------------------------------------------------- devices

/// One HID interface as the system lists it.
struct Found {
    path: String,
    pid: u16,
    bluetooth: bool,
    device: hid::Device,
}

#[cfg(target_os = "windows")]
mod hid {
    use super::{Found, VALVE, is_pad_interface, product};
    use hidapi::{BusType, HidApi, HidDevice};

    pub struct Device(HidDevice);

    impl Device {
        /// Zero when there is nothing new, `None` when it does not answer.
        pub fn read(&mut self, buffer: &mut [u8]) -> Option<usize> {
            self.0.read(buffer).ok()
        }

        pub fn feature(&mut self, report: &[u8]) -> bool {
            self.0.send_feature_report(report).is_ok()
        }

        pub fn write(&mut self, report: &[u8]) -> bool {
            self.0.write(report).is_ok()
        }
    }

    #[derive(Default)]
    pub struct Finder(Option<HidApi>);

    impl Finder {
        pub fn find(&mut self, skip: impl Fn(&str) -> bool) -> Vec<Found> {
            if self.0.is_none() {
                self.0 = HidApi::new().ok();
            }
            let Some(api) = self.0.as_mut() else {
                return Vec::new();
            };
            if api.reset_devices().is_err() || api.add_devices(VALVE, 0).is_err() {
                return Vec::new();
            }
            api.device_list()
                .filter(|info| product(info.product_id()).is_some())
                .filter(|info| {
                    let bluetooth = matches!(info.bus_type(), BusType::Bluetooth);
                    let interface =
                        Some(info.interface_number()).filter(|number| *number >= 0 && !bluetooth);
                    // Pages 1 and 12 are the mouse, the keyboard and the media keys.
                    is_pad_interface(info.product_id(), interface)
                        && !(info.usage_page() == 1 && matches!(info.usage(), 2 | 6))
                        && info.usage_page() != 12
                })
                .filter_map(|info| {
                    let path = info.path().to_string_lossy().into_owned();
                    if skip(&path) {
                        return None;
                    }
                    let device = api.open_path(info.path()).ok()?;
                    device.set_blocking_mode(false).ok()?;
                    Some(Found {
                        path,
                        pid: info.product_id(),
                        bluetooth: matches!(info.bus_type(), BusType::Bluetooth),
                        device: Device(device),
                    })
                })
                .collect()
        }
    }
}

#[cfg(target_os = "linux")]
mod hid {
    #![allow(unsafe_code)]

    use super::{Found, hidraw_info};
    use std::fs::File;
    use std::io::{ErrorKind, Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;

    pub struct Device(File);

    impl Device {
        /// Zero when there is nothing new, `None` when it does not answer.
        pub fn read(&mut self, buffer: &mut [u8]) -> Option<usize> {
            match self.0.read(buffer) {
                // The end of a device file is one that is gone.
                Ok(0) => None,
                Ok(read) => Some(read),
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
                {
                    Some(0)
                }
                Err(_) => None,
            }
        }

        pub fn feature(&mut self, report: &[u8]) -> bool {
            // HIDIOCSFEATURE from linux/hidraw.h: read and write, the size, 'H', 6.
            let request = 0xC000_0000_u32 | (report.len() as u32) << 16 | 0x4806;
            unsafe { libc::ioctl(self.0.as_raw_fd(), request as _, report.as_ptr()) >= 0 }
        }

        pub fn write(&mut self, report: &[u8]) -> bool {
            self.0.write(report).is_ok()
        }
    }

    /// Every part of a Steam Controller that is a controller: path, product, over Bluetooth.
    pub fn nodes() -> Vec<(String, u16, bool)> {
        let Ok(entries) = std::fs::read_dir("/sys/class/hidraw") else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let about = std::fs::read_to_string(entry.path().join("device/uevent")).ok()?;
                let (pid, bluetooth) = hidraw_info(&about)?;
                let path = format!("/dev/{}", entry.file_name().to_string_lossy());
                Some((path, pid, bluetooth))
            })
            .collect()
    }

    pub fn open(path: &str) -> std::io::Result<File> {
        File::options()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)
    }

    #[derive(Default)]
    pub struct Finder {}

    impl Finder {
        pub fn find(&mut self, skip: impl Fn(&str) -> bool) -> Vec<Found> {
            nodes()
                .into_iter()
                .filter(|(path, ..)| !skip(path))
                .filter_map(|(path, pid, bluetooth)| {
                    let device = Device(open(&path).ok()?);
                    Some(Found {
                        path,
                        pid,
                        bluetooth,
                        device,
                    })
                })
                .collect()
        }
    }
}

/// Product and connection from what the kernel tells about a hidraw node, for the ones to read.
#[cfg(any(test, target_os = "linux"))]
fn hidraw_info(about: &str) -> Option<(u16, bool)> {
    let line = |name: &str| about.lines().find_map(|line| line.strip_prefix(name));
    let mut id = line("HID_ID=")?
        .split(':')
        .map(|part| u32::from_str_radix(part, 16).ok());
    let (bus, vendor, pid) = (id.next()??, id.next()??, id.next()??);
    let pid = u16::try_from(pid).ok()?;
    if vendor != u32::from(VALVE) || product(pid).is_none() {
        return None;
    }
    let bluetooth = bus == 5;
    let interface = line("HID_PHYS=")
        .and_then(|place| place.rsplit_once("/input"))
        .and_then(|(_, number)| number.trim().parse().ok())
        .filter(|_| !bluetooth);
    is_pad_interface(pid, interface).then_some((pid, bluetooth))
}

/// True when a Steam Controller is here that this user may not open yet.
#[cfg(target_os = "linux")]
pub(super) fn locked() -> bool {
    hid::nodes().iter().any(|(path, ..)| {
        hid::open(path).is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
    })
}

// ----------------------------------------------------------------------------------- source

/// The 2026 one goes back to being a mouse a few seconds after it was last told not to.
const SETUP_AGAIN: Duration = Duration::from_secs(3);
const SCAN_EVERY: Duration = Duration::from_secs(2);
const RUMBLE_EVERY: Duration = Duration::from_millis(40);
const RUMBLE_SPEED: u16 = 0x8000;

struct Link {
    id: String,
    bluetooth: bool,
    receiver: bool,
    device: hid::Device,
    reader: Reader,
    /// When to send the setup next. The 2015 one needs it once.
    setup_at: Option<Instant>,
    rumble_at: Option<Instant>,
    failures: u32,
}

impl Link {
    fn new(found: Found, now: Instant) -> Option<Self> {
        let (kind, receiver) = product(found.pid)?;
        let mut link = Self {
            id: id_of(&found.path),
            bluetooth: found.bluetooth,
            receiver,
            device: found.device,
            reader: Reader::new(kind, found.bluetooth),
            setup_at: Some(now),
            rumble_at: None,
            failures: 0,
        };
        if kind == ControllerKind::Steam2015 && receiver {
            // It answers whether its controller is on.
            link.send(&[ASK_WIRELESS]);
        }
        Some(link)
    }

    fn send(&mut self, command: &[u8]) -> bool {
        packed(self.reader.kind, self.bluetooth, command)
            .iter()
            .all(|report| self.device.feature(report))
    }

    /// Reads what came in and keeps the controller set up. False once it is gone.
    fn tick(&mut self, now: Instant) -> bool {
        let was_here = self.reader.here;
        let mut buffer = [0_u8; 128];
        for _ in 0..32 {
            match self.device.read(&mut buffer) {
                Some(0) => break,
                Some(read) => {
                    self.failures = 0;
                    self.reader.feed(&buffer[..read]);
                }
                None => {
                    // Never keep a button held on a controller that stopped answering.
                    self.reader.state = PadState::default();
                    self.failures += 1;
                    break;
                }
            }
        }
        if self.reader.here && !was_here {
            self.setup_at = Some(now);
        }
        // A receiver without its controller has nobody to pass the setup on to.
        let answers = self.reader.here || !self.receiver;
        if answers && self.setup_at.is_some_and(|at| now >= at) {
            let kind = self.reader.kind;
            let done = setup(kind).iter().all(|command| self.send(command));
            self.setup_at = (!done || kind == ControllerKind::Steam).then_some(now + SETUP_AGAIN);
        }
        if self.rumble_at.is_some_and(|at| now >= at) {
            self.device.write(&rumble_2026(RUMBLE_SPEED));
            self.rumble_at = Some(now + RUMBLE_EVERY);
        }
        self.failures < 50
    }

    fn buzz(&mut self, on: bool, now: Instant) {
        if self.reader.kind == ControllerKind::Steam {
            self.rumble_at = on.then_some(now);
            if !on {
                self.device.write(&rumble_2026(0));
            }
        } else if on {
            self.send(&pulse_2015(0));
            self.send(&pulse_2015(1));
        }
    }

    fn close(&mut self) {
        if self.reader.here {
            for command in goodbye(self.reader.kind) {
                self.send(&command);
            }
        }
    }

    fn pad(&self) -> Option<PolledPad> {
        self.reader.here.then(|| PolledPad {
            id: self.id.clone(),
            kind: self.reader.kind,
            name: self.reader.kind.display_name().to_owned(),
            connection: match (self.receiver, self.bluetooth) {
                (true, _) => "Wireless receiver",
                (_, true) => "Bluetooth",
                _ => "USB",
            }
            .to_owned(),
            state: self.reader.state.clone(),
            requires_virtual: true,
        })
    }
}

fn id_of(path: &str) -> String {
    format!("steam:{path}")
}

enum Order {
    Buzz(String, bool),
    Disconnect(String),
    Reconnect,
}

/// Follows every Steam Controller on a thread of its own, since a receiver can take a while to
/// answer.
pub(super) struct SteamSource {
    pads: Arc<Mutex<Vec<PolledPad>>>,
    orders: Sender<Order>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl SteamSource {
    pub fn start() -> Self {
        let pads = Arc::new(Mutex::new(Vec::new()));
        let (orders, inbox) = channel();
        let shared = pads.clone();
        // Tests must not touch a controller somebody is holding.
        let thread = (!cfg!(test))
            .then(|| {
                std::thread::Builder::new()
                    .name("vl-steam-controller".to_owned())
                    .spawn(move || follow(&shared, &inbox))
                    .ok()
            })
            .flatten();
        Self {
            pads,
            orders,
            thread,
        }
    }

    pub fn poll(&self) -> Vec<PolledPad> {
        self.pads
            .lock()
            .map(|pads| pads.clone())
            .unwrap_or_default()
    }

    pub fn buzz(&self, id: &str, on: bool) {
        self.tell(id, |id| Order::Buzz(id, on));
    }

    pub fn disconnect(&self, id: &str) {
        self.tell(id, Order::Disconnect);
    }

    pub fn reconnect(&self) {
        let _ = self.orders.send(Order::Reconnect);
    }

    fn tell(&self, id: &str, order: impl Fn(String) -> Order) {
        if id.starts_with("steam:") {
            let _ = self.orders.send(order(id.to_owned()));
        }
    }
}

impl Drop for SteamSource {
    fn drop(&mut self) {
        // Hanging up ends the thread, which first lets the controllers be a mouse again.
        self.orders = channel().0;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn follow(shared: &Mutex<Vec<PolledPad>>, inbox: &Receiver<Order>) {
    let mut finder = hid::Finder::default();
    let mut links: Vec<Link> = Vec::new();
    let mut ignored: HashSet<String> = HashSet::new();
    let mut scan_at = Instant::now();
    loop {
        let wait = if links.is_empty() { 250 } else { 4 };
        let mut order = inbox.recv_timeout(Duration::from_millis(wait));
        let now = Instant::now();
        loop {
            match order {
                Ok(Order::Buzz(id, on)) => {
                    if let Some(link) = links.iter_mut().find(|link| link.id == id) {
                        link.buzz(on, now);
                    }
                }
                Ok(Order::Disconnect(id)) => {
                    for link in links.iter_mut().filter(|link| link.id == id) {
                        link.close();
                    }
                    links.retain(|link| link.id != id);
                    ignored.insert(id);
                }
                Ok(Order::Reconnect) => {
                    ignored.clear();
                    scan_at = now;
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    links.iter_mut().for_each(Link::close);
                    return;
                }
            }
            order = inbox.recv_timeout(Duration::ZERO);
        }
        if now >= scan_at {
            scan_at = now + SCAN_EVERY;
            let known = |path: &str| {
                let id = id_of(path);
                ignored.contains(&id) || links.iter().any(|link| link.id == id)
            };
            let found = finder.find(known);
            links.extend(found.into_iter().filter_map(|found| Link::new(found, now)));
        }
        links.retain_mut(|link| link.tick(now));
        let here = links.iter().filter_map(Link::pad).collect();
        if let Ok(mut pads) = shared.lock() {
            *pads = here;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(report: &mut [u8], at: usize, value: i16) {
        report[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn report_2026(id: u8, bits: u32) -> Vec<u8> {
        let mut report = vec![0; 46];
        report[0] = id;
        report[2..6].copy_from_slice(&bits.to_le_bytes());
        report
    }

    fn report_2015(sort: u8, bits: u32) -> Vec<u8> {
        let mut report = vec![0; 64];
        report[..4].copy_from_slice(&[1, 0, sort, 60]);
        report[8..11].copy_from_slice(&bits.to_le_bytes()[..3]);
        report
    }

    #[test]
    fn the_2026_controller_is_read_in_full() {
        let mut reader = Reader::new(ControllerKind::Steam, false);
        assert!(!reader.here);
        let mut report = report_2026(0x42, 0x1 | 0x4000 | 0x2_0000 | 0x100 | 0x400_0000);
        put(&mut report, 6, 16384);
        put(&mut report, 10, 32767);
        put(&mut report, 12, -32768);
        put(&mut report, 38, 16384);
        put(&mut report, 44, -164);
        reader.feed(&report);
        assert!(reader.here);
        let state = &reader.state;
        for input in [
            InputId::South,
            InputId::Back,
            InputId::GL,
            InputId::R5,
            InputId::LeftPad,
        ] {
            assert!(state.is_down(input), "{input:?}");
        }
        assert!((state.l2 - 0.5).abs() < 0.01 && state.r2 == 0.0);
        assert_eq!((state.left_x, state.left_y), (1.0, -1.0));
        assert_eq!((state.accel[2], state.gyro_z), (1.0, -164.0));
        // Every button has a place of its own.
        for (bit, input) in BUTTONS_2026 {
            reader.feed(&report_2026(0x45, bit));
            assert_eq!(reader.state.buttons, input.bit());
        }
        reader.feed(&[0x43, 1, 77]);
        assert_eq!(reader.state.battery, Some(77));
        reader.feed(&[0x79, 1]);
        assert!(!reader.here);
        // A short or foreign report is no controller.
        reader.feed(&[0x42; 10]);
        reader.feed(&[0x40; 46]);
        assert!(!reader.here);
    }

    #[test]
    fn a_finger_on_the_right_trackpad_looks_around() {
        for (id, at) in [(0x42, 24), (0x47, 26)] {
            let mut reader = Reader::new(ControllerKind::Steam, false);
            let mut report = report_2026(id, RIGHT_PAD_TOUCHED);
            put(&mut report, at, -32767);
            reader.feed(&report);
            assert_eq!((reader.state.right_x, reader.state.right_y), (-1.0, 0.0));
            // The stick goes first.
            put(&mut report, 16, 32767);
            reader.feed(&report);
            assert_eq!((reader.state.right_x, reader.state.right_y), (0.0, 1.0));
        }
    }

    #[test]
    fn the_2015_controller_shares_two_numbers_between_stick_and_trackpad() {
        let mut reader = Reader::new(ControllerKind::Steam2015, false);
        let mut report = report_2015(1, 0x80 | 0x8000);
        report[11] = 0xFF;
        put(&mut report, 16, 32767);
        put(&mut report, 20, 32767);
        put(&mut report, 36, 100);
        reader.feed(&report);
        let state = &reader.state;
        assert!(reader.here && state.is_down(InputId::South) && state.is_down(InputId::GL));
        assert_eq!((state.l2, state.left_x), (1.0, 1.0));
        assert!(state.right_x > 0.9 && state.right_y > 0.15);
        assert_eq!(state.gyro_y, -100.0);
        // Both in use: this one is about the trackpad, so the stick stays where it was.
        let mut both = report_2015(1, LEFT_PAD_TOUCHED | LEFT_PAD_AND_STICK);
        put(&mut both, 16, -20000);
        reader.feed(&both);
        assert_eq!(reader.state.left_x, 1.0);
        reader.feed(&report_2015(1, LEFT_PAD_TOUCHED | 0x100));
        assert_eq!(reader.state.left_x, 0.0);
        assert!(reader.state.is_down(InputId::DpadUp));
        reader.feed(&report_2015(1, LEFT_PAD_CLICKED));
        assert!(reader.state.is_down(InputId::L3));
        reader.feed(&[1, 0, 3, 1, 1]);
        assert!(!reader.here && reader.state == PadState::default());
        reader.feed(&[1, 0, 3, 1, 2]);
        assert!(reader.here);
    }

    #[test]
    fn bluetooth_pieces_are_put_together() {
        let mut reader = Reader::new(ControllerKind::Steam2015, true);
        // Buttons, triggers and the stick, in two pieces.
        let mut whole = vec![0; 36];
        whole[..2].copy_from_slice(&[4 | 0x10 | 0x20 | 0x80, 0x08]);
        whole[2] = 0x20;
        whole[6] = 0xFF;
        put(&mut whole, 7, -32767);
        put(&mut whole, 15, 50);
        let piece = |number: usize, flags: u8| {
            let mut report = vec![3, flags | number as u8];
            report.extend_from_slice(&whole[number * 18..][..18]);
            report
        };
        // Without its beginning a report is dropped.
        reader.feed(&piece(1, 0xC0));
        assert!(!reader.here);
        reader.feed(&piece(0, 0x80));
        reader.feed(&piece(1, 0xC0));
        let state = &reader.state;
        assert!(state.is_down(InputId::East));
        assert_eq!((state.l2, state.r2, state.left_x), (0.0, 1.0, -1.0));
        assert_eq!(state.gyro_z, 50.0);
        // What is not sent stays as it was.
        whole = vec![0; 18];
        whole[0] = 4 | 0x10;
        let mut report = vec![3, 0xC0];
        report.extend_from_slice(&whole);
        reader.feed(&report);
        assert!(!reader.state.is_down(InputId::East));
        assert_eq!(reader.state.left_x, -1.0);
    }

    #[test]
    fn commands_fit_the_reports_of_each_model() {
        let [setup_2026] = &setup(ControllerKind::Steam)[..] else {
            panic!("one command is enough");
        };
        let reports = packed(ControllerKind::Steam, true, setup_2026);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].len(), 64);
        assert_eq!(reports[0][..9], [1, 0x87, 6, 9, 0, 0, 48, 0x18, 0]);
        let long = setup(ControllerKind::Steam2015).pop().unwrap();
        assert_eq!(packed(ControllerKind::Steam2015, false, &long)[0].len(), 65);
        let pieces = packed(ControllerKind::Steam2015, true, &long);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0][..4], [3, 0xC0, 0x87, 15]);
        let pieces = packed(ControllerKind::Steam2015, true, &[7; 20]);
        assert_eq!((pieces[0][1], pieces[1][1]), (0x80, 0xC1));
        assert!(pieces.iter().all(|piece| piece.len() == 20));
        assert_eq!(pulse_2015(1).len(), 12);
    }

    #[test]
    fn only_the_controller_part_of_a_device_is_read() {
        let about =
            |id: &str, input: &str| format!("DRIVER=hid\nHID_ID={id}\nHID_PHYS=usb-1/{input}\n");
        let usb = "0003:000028DE:00001304";
        assert_eq!(hidraw_info(&about(usb, "input3")), Some((0x1304, false)));
        assert_eq!(hidraw_info(&about(usb, "input0")), None);
        let old = "0003:000028DE:00001102";
        assert_eq!(hidraw_info(&about(old, "input2")), Some((0x1102, false)));
        assert_eq!(hidraw_info(&about(old, "input1")), None);
        let bluetooth = "HID_ID=0005:000028DE:00001303\nHID_PHYS=aa:bb\n";
        assert_eq!(hidraw_info(bluetooth), Some((0x1303, true)));
        assert_eq!(
            hidraw_info(&about("0003:0000045E:0000028E", "input0")),
            None
        );
        // The controls of a Steam Deck are not one of these.
        assert_eq!(
            hidraw_info(&about("0003:000028DE:00001205", "input2")),
            None
        );
    }
}
