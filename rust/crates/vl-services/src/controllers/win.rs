//! Windows controller backends: XInput, DualSense and DualShock 4 HID, other HID controllers, Switch 2 BLE, ViGEmBus virtual pad and
//! SendInput keyboard output.
#![allow(unsafe_code)]

use super::ble::Switch2Source;
use super::engine::{PadSource, PairState, PolledPad, VirtualSink};
use super::generic::{self, HidPad};
use super::hidhide::HidHide;
use super::pairing::AutoPair;
use super::reports::{self, DUALSENSE_PIDS, DUALSHOCK4_ADAPTER, DUALSHOCK4_PIDS, SONY_VENDOR};
use super::steam::SteamSource;
use hidapi::{HidApi, HidDevice};
use std::collections::HashSet;
use std::ffi::{CStr, CString};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use vl_core::controller::{ControllerKind, InputId, Key, MouseMotion, OutputState, PadState};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, MapVirtualKeyW,
    SendInput,
};
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_STATE, XINPUT_VIBRATION, XInputGetState, XInputSetState,
};

/// XInput slots occupied by this process's virtual pads, shared by every controller service so
/// one service never mistakes another service's virtual pad for a physical controller.
fn excluded_slots() -> Arc<Mutex<HashSet<u32>>> {
    static SLOTS: OnceLock<Arc<Mutex<HashSet<u32>>>> = OnceLock::new();
    SLOTS
        .get_or_init(|| Arc::new(Mutex::new(HashSet::new())))
        .clone()
}

pub fn backends(local_root: &Path) -> (Box<dyn PadSource>, Box<dyn VirtualSink>) {
    let excluded = excluded_slots();
    let source = WinSource::new(excluded.clone());
    let sink = WinSink::new(excluded, local_root);
    (Box::new(source), Box::new(sink))
}

/// A PlayStation controller.
struct SonyPad {
    kind: ControllerKind,
    path: CString,
    device: HidDevice,
    bluetooth: bool,
    /// Sony's wireless adapter, which is there without a controller too.
    adapter: bool,
    /// Whether there is a controller at the other end.
    present: bool,
    state: PadState,
    errors: u32,
}

impl SonyPad {
    fn id(&self) -> String {
        sony_id(self.kind, &self.path)
    }
}

fn sony_id(kind: ControllerKind, path: &CStr) -> String {
    let family = if kind == ControllerKind::Ps4 {
        "dualshock4"
    } else {
        "dualsense"
    };
    format!("{family}:{}", path.to_string_lossy())
}

/// How the reports of a controller are read.
enum Reader {
    /// By what it says about them itself.
    Described(HidPad),
    /// The way of the first Switch, which has to be asked for.
    Switch {
        usb: bool,
        centers: Option<[f32; 4]>,
        commands: u8,
        last: Option<Instant>,
    },
}

/// A controller of another maker, or of the first Switch.
struct OtherPad {
    id: String,
    kind: ControllerKind,
    name: String,
    device: HidDevice,
    reader: Reader,
    /// Nothing until it sent something: some keyboards and adapters call themselves a controller.
    state: Option<PadState>,
    errors: u32,
}

impl OtherPad {
    fn open(api: &HidApi, info: &hidapi::DeviceInfo, id: String) -> Option<Self> {
        let (vendor, product) = (info.vendor_id(), info.product_id());
        let switch = switch_controller(vendor, product);
        let layout = generic::layout_of('W', vendor, product, 0);
        // Flight sticks and wheels are "joysticks" too, so only the known ones.
        if switch.is_none() && info.usage() == 0x04 && layout.is_none() {
            return None;
        }
        let device = info.open_device(api).ok()?;
        let reader = if switch.is_some() {
            Reader::Switch {
                usb: matches!(info.bus_type(), hidapi::BusType::Usb),
                centers: None,
                commands: 0,
                last: None,
            }
        } else {
            let mut descriptor = [0u8; hidapi::MAX_REPORT_DESCRIPTOR_SIZE];
            let length = device.get_report_descriptor(&mut descriptor).ok()?;
            Reader::Described(HidPad::new(descriptor.get(..length)?, layout)?)
        };
        let _ = device.set_blocking_mode(false);
        let (kind, name) = match switch {
            Some((kind, name)) => (kind, name.to_owned()),
            None => (
                ControllerKind::Generic,
                info.product_string()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .unwrap_or(ControllerKind::Generic.display_name())
                    .to_owned(),
            ),
        };
        Some(Self {
            id,
            kind,
            name,
            device,
            reader,
            state: None,
            errors: 0,
        })
    }

    /// False once it stopped answering.
    fn poll(&mut self, now: Instant) -> bool {
        if let Reader::Switch {
            usb,
            commands,
            last,
            ..
        } = &mut self.reader
            && last.is_none_or(|last| now.duration_since(last) > Duration::from_secs(3))
        {
            *last = Some(now);
            if *usb {
                // Wakes it, makes the cable fast and keeps it from going back to Bluetooth.
                for step in [0x02, 0x03, 0x02, 0x04] {
                    let _ = self.device.write(&[0x80, step]);
                    let _ = self.device.read_timeout(&mut [0; 64], 40);
                }
            }
            // Its motion sensors, full reports, the light of player 1.
            for (command, value) in [(0x40, 1), (0x03, 0x30), (0x30, 1)] {
                let _ = self
                    .device
                    .write(&reports::switch_command(*commands, command, value));
                *commands = commands.wrapping_add(1);
            }
        }
        let mut buffer = [0u8; 256];
        for _ in 0..16 {
            match self.device.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    self.errors = 0;
                    let report = &buffer[..read];
                    match &mut self.reader {
                        Reader::Described(pad) => {
                            if pad.read(report) {
                                self.state = Some(pad.state());
                            }
                        }
                        Reader::Switch { centers, last, .. } => {
                            if let Some(state) =
                                reports::parse_switch_report(self.kind, report, centers)
                            {
                                *last = Some(now);
                                self.state = Some(state);
                            }
                        }
                    }
                }
                Err(_) => {
                    // Never keep a button held on a pad that stopped answering.
                    self.state = self.state.as_ref().map(|_| PadState::default());
                    self.errors = self.errors.saturating_add(1);
                    break;
                }
            }
        }
        self.errors < 250
    }
}

/// The controllers of the first Switch. Many 8BitDo and other ones act as the Pro Controller.
fn switch_controller(vendor: u16, product: u16) -> Option<(ControllerKind, &'static str)> {
    match (vendor, product) {
        (0x057E, 0x2009) => Some((ControllerKind::Switch2Pro, "Switch Pro Controller")),
        (0x057E, 0x2006) => Some((ControllerKind::Switch2JoyConLeft, "Joy-Con (Left)")),
        (0x057E, 0x2007) => Some((ControllerKind::Switch2JoyConRight, "Joy-Con (Right)")),
        _ => None,
    }
}

/// Whether a HID device is a controller that nothing else here reads.
fn is_other_pad(vendor: u16, product: u16, page: u16, usage: u16, path: &str) -> bool {
    page == 0x01
        && matches!(usage, 0x04 | 0x05)
        // Windows marks the ones that XInput reads.
        && !path.to_ascii_uppercase().contains("IG_")
        && match vendor {
            // The second Switch's controllers and Steam's have their own ways.
            0x057E => switch_controller(vendor, product).is_some(),
            0x28DE => false,
            SONY_VENDOR => {
                !DUALSENSE_PIDS.contains(&product) && !DUALSHOCK4_PIDS.contains(&product)
            }
            // vJoy, which other programs feed.
            0x1234 => product != 0xBEAD,
            _ => true,
        }
}

struct WinSource {
    excluded: Arc<Mutex<HashSet<u32>>>,
    hid: Option<HidApi>,
    hid_error: Option<String>,
    sony: Vec<SonyPad>,
    others: Vec<OtherPad>,
    /// HID devices that turned out not to be a controller.
    passed: HashSet<String>,
    ignored: HashSet<String>,
    last_scan: Option<Instant>,
    ble: Switch2Source,
    /// None while Steam handles its own controllers.
    steam: Option<SteamSource>,
    steam_input: bool,
    radio: AutoPair,
    /// When each XInput slot was last found empty; asking an empty slot is slow.
    empty_slots: [Option<Instant>; 4],
}

impl WinSource {
    fn new(excluded: Arc<Mutex<HashSet<u32>>>) -> Self {
        let (hid, hid_error) = match HidApi::new() {
            Ok(api) => (Some(api), None),
            Err(error) => (None, Some(format!("HID detection unavailable: {error}"))),
        };
        let radio = AutoPair::start();
        Self {
            excluded,
            hid,
            hid_error,
            sony: Vec::new(),
            others: Vec::new(),
            passed: HashSet::new(),
            ignored: HashSet::new(),
            last_scan: None,
            ble: Switch2Source::start(radio.link.clone()),
            steam: None,
            steam_input: false,
            radio,
            empty_slots: [None; 4],
        }
    }

    fn scan_hid(&mut self, now: Instant) {
        if self
            .last_scan
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(2))
        {
            return;
        }
        self.last_scan = Some(now);
        let Some(api) = self.hid.as_mut() else {
            return;
        };
        if api.refresh_devices().is_err() {
            return;
        }
        let known: HashSet<Vec<u8>> = self
            .sony
            .iter()
            .map(|device| device.path.as_bytes().to_vec())
            .collect();
        let mut found = Vec::new();
        for info in api.device_list() {
            let path = info.path().to_string_lossy();
            if is_other_pad(
                info.vendor_id(),
                info.product_id(),
                info.usage_page(),
                info.usage(),
                &path,
            ) {
                let id = format!("hid:{path}");
                if self.ignored.contains(&id)
                    || self.passed.contains(&id)
                    || self.others.iter().any(|pad| pad.id == id)
                {
                    continue;
                }
                match OtherPad::open(api, info, id.clone()) {
                    Some(pad) => self.others.push(pad),
                    None => {
                        self.passed.insert(id);
                    }
                }
                continue;
            }
            if info.vendor_id() != SONY_VENDOR {
                continue;
            }
            let kind = match info.product_id() {
                id if DUALSENSE_PIDS.contains(&id) => ControllerKind::Ps5,
                id if DUALSHOCK4_PIDS.contains(&id) => ControllerKind::Ps4,
                _ => continue,
            };
            // The gamepad collection is usage page 1, usage 5; skip audio/touch collections.
            if info.usage_page() != 0 && (info.usage_page() != 0x01 || info.usage() != 0x05) {
                continue;
            }
            if known.contains(info.path().to_bytes()) {
                continue;
            }
            let device_id = sony_id(kind, info.path());
            if self.ignored.contains(&device_id) {
                continue;
            }
            let Ok(device) = api.open_path(info.path()) else {
                continue;
            };
            let _ = device.set_blocking_mode(false);
            // Reading the calibration report makes a Bluetooth pad send full reports.
            let mut calibration = [0u8; 64];
            calibration[0] = 0x05;
            let length = if kind == ControllerKind::Ps5 { 41 } else { 64 };
            let _ = device.get_feature_report(&mut calibration[..length]);
            let adapter = info.product_id() == DUALSHOCK4_ADAPTER;
            found.push(SonyPad {
                kind,
                adapter,
                present: !adapter,
                path: info.path().to_owned(),
                bluetooth: matches!(info.bus_type(), hidapi::BusType::Bluetooth),
                device,
                state: PadState::default(),
                errors: 0,
            });
        }
        self.sony.extend(found);
    }

    fn poll_sony(&mut self) {
        let mut kept = Vec::with_capacity(self.sony.len());
        for mut pad in self.sony.drain(..) {
            let mut buffer = [0u8; 128];
            let mut latest: Option<PadState> = None;
            for _ in 0..16 {
                match pad.device.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => {
                        pad.errors = 0;
                        let report = &buffer[..read];
                        if pad.adapter {
                            pad.present = !reports::dualshock4_adapter_is_empty(report);
                        }
                        let state = if !pad.present {
                            Some(PadState::default())
                        } else if pad.kind == ControllerKind::Ps4 {
                            reports::parse_dualshock4_report(report)
                        } else {
                            reports::parse_dualsense_report(report)
                        };
                        latest = state.or(latest);
                    }
                    Err(_) => {
                        // Never keep a button held on a pad that stopped answering.
                        pad.state = PadState::default();
                        pad.errors = pad.errors.saturating_add(1);
                        break;
                    }
                }
            }
            if let Some(state) = latest {
                pad.state = state;
            }
            // Non-blocking reads report "no data" as zero bytes, so errors mean a real failure.
            if pad.errors < 250 {
                kept.push(pad);
            }
        }
        self.sony = kept;
    }
}

impl PadSource for WinSource {
    fn poll(&mut self) -> Vec<PolledPad> {
        let now = Instant::now();
        if !self.steam_input {
            self.scan_hid(now);
            self.poll_sony();
            self.others.retain_mut(|pad| pad.poll(now));
            self.steam.get_or_insert_with(SteamSource::start);
        }
        let excluded = self
            .excluded
            .lock()
            .map(|slots| slots.clone())
            .unwrap_or_default();
        let mut pads = poll_xinput(&excluded, &mut self.empty_slots, now);
        for pad in self.sony.iter().filter(|pad| pad.present) {
            pads.push(PolledPad {
                id: pad.id(),
                kind: pad.kind,
                name: pad.kind.display_name().to_owned(),
                connection: "USB / Bluetooth".to_owned(),
                state: pad.state.clone(),
                requires_virtual: false,
            });
        }
        pads.extend(self.others.iter().filter_map(|pad| {
            Some(PolledPad {
                id: pad.id.clone(),
                kind: pad.kind,
                name: pad.name.clone(),
                connection: "USB / Bluetooth".to_owned(),
                state: pad.state.clone()?,
                requires_virtual: false,
            })
        }));
        pads.extend(self.ble.poll());
        pads.extend(self.steam.iter().flat_map(SteamSource::poll));
        pads.retain(|pad| !self.ignored.contains(&pad.id));
        pads
    }

    fn disconnect(&mut self, id: &str) {
        self.ignored.insert(id.to_owned());
        if id.starts_with("switch2:") {
            self.ble.disconnect(id);
        }
        if let Some(steam) = &self.steam {
            steam.disconnect(id);
        }
        self.sony.retain(|pad| pad.id() != id);
        self.others.retain(|pad| pad.id != id);
    }

    fn light(&mut self, id: &str, player: usize) {
        self.ble.light(id, player);
    }

    fn buzz(&mut self, id: &str, on: bool) {
        // Tests must not touch a controller somebody is holding.
        if cfg!(test) {
            return;
        }
        if on {
            self.ble.click(id);
        }
        if let Some(steam) = &self.steam {
            steam.buzz(id, on);
        }
        if let Some(slot) = id
            .strip_prefix("xinput:")
            .and_then(|slot| slot.parse().ok())
        {
            let speed = if on { 0x8000 } else { 0 };
            let motors = XINPUT_VIBRATION {
                wLeftMotorSpeed: speed,
                wRightMotorSpeed: speed,
            };
            unsafe { XInputSetState(slot, &motors) };
        } else if let Some(pad) = self.sony.iter().find(|pad| pad.id() == id) {
            let strength = if on { 0x80 } else { 0 };
            let report = if pad.kind == ControllerKind::Ps4 {
                reports::dualshock4_buzz(pad.bluetooth, strength)
            } else {
                reports::dualsense_buzz(pad.bluetooth, strength)
            };
            let _ = pad.device.write(&report);
        }
    }

    fn pair(&mut self) {
        self.ble.pair();
    }

    fn set_auto_pair(&mut self, on: bool) {
        self.radio.set_enabled(on);
    }

    fn pause_pairing(&mut self, on: bool) {
        self.radio.set_paused(on);
    }

    fn pairing(&self) -> PairState {
        self.radio.state(self.ble.pairing())
    }

    fn reconnect(&mut self) {
        self.ignored.clear();
        self.passed.clear();
        self.last_scan = None;
        self.ble.reconnect();
        if let Some(steam) = &self.steam {
            steam.reconnect();
        }
    }

    fn set_steam_input(&mut self, on: bool) {
        self.steam_input = on;
        if on {
            // Letting go of them first puts Steam Controllers back the way Steam expects them.
            self.steam = None;
            self.sony.clear();
            self.others.clear();
        }
        self.last_scan = None;
    }

    fn note(&self) -> String {
        let mut notes: Vec<String> = Vec::new();
        if let Some(error) = &self.hid_error {
            notes.push(error.clone());
        }
        notes.extend(self.ble.note());
        notes.extend(self.radio.note());
        notes.join(" · ")
    }
}

fn normalize_trigger_stick(value: i16) -> f32 {
    let value = value as f32 / 32767.0;
    let value = value.clamp(-1.0, 1.0);
    if value.abs() < 0.08 {
        0.0
    } else {
        value.signum() * ((value.abs() - 0.08) / 0.92).min(1.0)
    }
}

/// Stick values that say "this is our own pad". They are inside the dead zone, so no game moves.
const OWN_PAD_MARK: [i16; 4] = [1117, -1229, 1013, -907];

fn marked_slot(read: impl Fn(u32) -> Option<[i16; 4]>) -> Option<u32> {
    (0..4).find(|slot| read(*slot) == Some(OWN_PAD_MARK))
}

fn read_sticks(slot: u32) -> Option<[i16; 4]> {
    let mut raw: XINPUT_STATE = unsafe { std::mem::zeroed() };
    let pad = (unsafe { XInputGetState(slot, &mut raw) } == 0).then_some(raw.Gamepad)?;
    Some([pad.sThumbLX, pad.sThumbLY, pad.sThumbRX, pad.sThumbRY])
}

/// The XInput slot of a virtual pad that was just plugged in. The slot ViGEm reports can be
/// wrong while a Bluetooth pad joins, and then the real pad is skipped instead of ours.
fn find_own_slot(target: &mut vigem_client::Xbox360Wired<vigem_client::Client>) -> Option<u32> {
    let [thumb_lx, thumb_ly, thumb_rx, thumb_ry] = OWN_PAD_MARK;
    let mark = vigem_client::XGamepad {
        thumb_lx,
        thumb_ly,
        thumb_rx,
        thumb_ry,
        ..Default::default()
    };
    for _ in 0..50 {
        let _ = target.update(&mark);
        std::thread::sleep(Duration::from_millis(20));
        if let Some(slot) = marked_slot(read_sticks) {
            return Some(slot);
        }
    }
    None
}

fn poll_xinput(
    excluded: &HashSet<u32>,
    empty: &mut [Option<Instant>; 4],
    now: Instant,
) -> Vec<PolledPad> {
    let mut pads = Vec::new();
    for index in 0..4u32 {
        if excluded.contains(&index) {
            continue;
        }
        let slot = &mut empty[index as usize];
        if slot.is_some_and(|at| now.duration_since(at) < Duration::from_secs(1)) {
            continue;
        }
        let mut raw: XINPUT_STATE = unsafe { std::mem::zeroed() };
        let result = unsafe { XInputGetState(index, &mut raw) };
        if result != 0 {
            *slot = Some(now);
            continue;
        }
        *slot = None;
        let gamepad = raw.Gamepad;
        let mut state = PadState::default();
        let buttons = gamepad.wButtons;
        let mut press = |mask: u16, input: InputId| {
            if buttons & mask != 0 {
                state.set_down(input, true);
            }
        };
        press(0x0001, InputId::DpadUp);
        press(0x0002, InputId::DpadDown);
        press(0x0004, InputId::DpadLeft);
        press(0x0008, InputId::DpadRight);
        press(0x0010, InputId::Start);
        press(0x0020, InputId::Back);
        press(0x0040, InputId::L3);
        press(0x0080, InputId::R3);
        press(0x0100, InputId::L1);
        press(0x0200, InputId::R1);
        press(0x1000, InputId::South);
        press(0x2000, InputId::East);
        press(0x4000, InputId::West);
        press(0x8000, InputId::North);
        state.set_trigger(InputId::L2, gamepad.bLeftTrigger as f32 / 255.0);
        state.set_trigger(InputId::R2, gamepad.bRightTrigger as f32 / 255.0);
        state.left_x = normalize_trigger_stick(gamepad.sThumbLX);
        state.left_y = normalize_trigger_stick(gamepad.sThumbLY);
        state.right_x = normalize_trigger_stick(gamepad.sThumbRX);
        state.right_y = normalize_trigger_stick(gamepad.sThumbRY);
        pads.push(PolledPad {
            id: format!("xinput:{index}"),
            kind: ControllerKind::Xbox,
            name: "Xbox controller".to_owned(),
            connection: "XInput".to_owned(),
            state,
            requires_virtual: false,
        });
    }
    pads
}

// ---------------------------------------------------------------- keyboard injection

fn vk_and_extended(key: Key) -> (u16, bool) {
    use Key::*;
    let vk = match key {
        A => 0x41,
        B => 0x42,
        C => 0x43,
        D => 0x44,
        E => 0x45,
        F => 0x46,
        G => 0x47,
        H => 0x48,
        I => 0x49,
        J => 0x4A,
        K => 0x4B,
        L => 0x4C,
        M => 0x4D,
        N => 0x4E,
        O => 0x4F,
        P => 0x50,
        Q => 0x51,
        R => 0x52,
        S => 0x53,
        T => 0x54,
        U => 0x55,
        V => 0x56,
        W => 0x57,
        X => 0x58,
        Y => 0x59,
        Z => 0x5A,
        Digit0 => 0x30,
        Digit1 => 0x31,
        Digit2 => 0x32,
        Digit3 => 0x33,
        Digit4 => 0x34,
        Digit5 => 0x35,
        Digit6 => 0x36,
        Digit7 => 0x37,
        Digit8 => 0x38,
        Digit9 => 0x39,
        F1 => 0x70,
        F2 => 0x71,
        F3 => 0x72,
        F4 => 0x73,
        F5 => 0x74,
        F6 => 0x75,
        F7 => 0x76,
        F8 => 0x77,
        F9 => 0x78,
        F10 => 0x79,
        F11 => 0x7A,
        F12 => 0x7B,
        Space => 0x20,
        Enter => 0x0D,
        Escape => 0x1B,
        Tab => 0x09,
        Backspace => 0x08,
        Shift => 0xA0,
        Ctrl => 0xA2,
        Alt => 0xA4,
        Up => 0x26,
        Down => 0x28,
        Left => 0x25,
        Right => 0x27,
        Home => 0x24,
        End => 0x23,
        PageUp => 0x21,
        PageDown => 0x22,
        Insert => 0x2D,
        Delete => 0x2E,
    };
    let extended = matches!(
        key,
        Up | Down | Left | Right | Home | End | PageUp | PageDown | Insert | Delete
    );
    (vk, extended)
}

fn send_key(key: Key, down: bool) -> bool {
    let (vk, extended) = vk_and_extended(key);
    // MAPVK_VK_TO_VSC = 0.
    let scancode = unsafe { MapVirtualKeyW(vk as u32, 0) } as u16;
    let mut flags = KEYEVENTF_SCANCODE;
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scancode,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1 }
}

fn send_mouse_move(dx: i32, dy: i32) -> bool {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1 }
}

fn send_mouse_button(right: bool, down: bool) -> bool {
    let flags = match (right, down) {
        (false, true) => MOUSEEVENTF_LEFTDOWN,
        (false, false) => MOUSEEVENTF_LEFTUP,
        (true, true) => MOUSEEVENTF_RIGHTDOWN,
        (true, false) => MOUSEEVENTF_RIGHTUP,
    };
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1 }
}

// ---------------------------------------------------------------- virtual pad

struct VirtualPad {
    target: vigem_client::Xbox360Wired<vigem_client::Client>,
    slot: Option<u32>,
}

struct WinSink {
    excluded: Arc<Mutex<HashSet<u32>>>,
    pads: Vec<VirtualPad>,
    held_keys: Vec<Key>,
    note: String,
    keyboard_note: String,
    last_vigem_attempt: Option<Instant>,
    last_vigem_error: String,
    vigem_unavailable: bool,
    hidhide: HidHide,
    /// Controllers games can see by themselves, so there is something to hide.
    physical: usize,
    /// One of those just came in.
    joined: bool,
    mouse_accum_x: f32,
    mouse_accum_y: f32,
    mouse_left: bool,
    mouse_right: bool,
}

impl WinSink {
    fn new(excluded: Arc<Mutex<HashSet<u32>>>, local_root: &Path) -> Self {
        Self {
            excluded,
            pads: Vec::new(),
            held_keys: Vec::new(),
            note: String::new(),
            keyboard_note: String::new(),
            last_vigem_attempt: None,
            last_vigem_error: String::new(),
            vigem_unavailable: false,
            hidhide: HidHide::new(local_root),
            physical: 0,
            joined: false,
            mouse_accum_x: 0.0,
            mouse_accum_y: 0.0,
            mouse_left: false,
            mouse_right: false,
        }
    }

    fn clear_pads(&mut self) {
        let slots: Vec<u32> = self.pads.iter().filter_map(|pad| pad.slot).collect();
        // Unplug first, then free the slots, so another service never polls a dying virtual pad.
        self.pads.clear();
        if let Ok(mut excluded) = self.excluded.lock() {
            for slot in slots {
                excluded.remove(&slot);
            }
        }
    }

    fn ensure_pads(&mut self, count: usize) -> Result<(), String> {
        if self.pads.len() >= count {
            return Ok(());
        }
        if self.vigem_unavailable
            && self
                .last_vigem_attempt
                .is_some_and(|last| last.elapsed() < Duration::from_secs(3))
        {
            return Err(self.last_vigem_error.clone());
        }
        self.last_vigem_attempt = Some(Instant::now());
        while self.pads.len() < count {
            let client = match vigem_client::Client::connect() {
                Ok(client) => client,
                Err(error) => {
                    let message = format!(
                        "ViGEmBus is not installed or busy ({error}). Remapped buttons cannot reach games. Install ViGEmBus from the driver card."
                    );
                    self.last_vigem_error = message.clone();
                    self.vigem_unavailable = true;
                    return Err(message);
                }
            };
            let mut target =
                vigem_client::Xbox360Wired::new(client, vigem_client::TargetId::XBOX360_WIRED);
            if let Err(error) = target.plugin() {
                let message = format!(
                    "Could not plug in the virtual Xbox pad ({error}). Remapped buttons cannot reach games."
                );
                self.last_vigem_error = message.clone();
                self.vigem_unavailable = true;
                return Err(message);
            }
            if let Err(error) = target.wait_ready() {
                let message = format!(
                    "The virtual Xbox pad did not become ready ({error}). Remapped buttons cannot reach games."
                );
                self.last_vigem_error = message.clone();
                self.vigem_unavailable = true;
                return Err(message);
            }
            let Some(slot) = find_own_slot(&mut target) else {
                let message = "Windows has not given the virtual Xbox pad a slot yet. Remapped buttons cannot reach games.".to_owned();
                self.last_vigem_error = message.clone();
                self.vigem_unavailable = true;
                return Err(message);
            };
            if let Ok(mut slots) = self.excluded.lock() {
                slots.insert(slot);
            }
            super::ble::log(&format!("Virtual Xbox controller is in, slot {slot}"));
            self.pads.push(VirtualPad {
                target,
                slot: Some(slot),
            });
        }
        self.vigem_unavailable = false;
        Ok(())
    }

    fn update_keyboard(&mut self, keys: &[Key]) {
        let mut failed = false;
        let mut held: Vec<Key> = Vec::new();
        // Release keys that are no longer wanted; keep any whose key-up failed so it retries.
        for key in &self.held_keys {
            if keys.contains(key) {
                held.push(*key);
            } else if send_key(*key, false) {
                // released
            } else {
                failed = true;
                held.push(*key);
            }
        }
        // Press newly wanted keys; a failed key-down retries next tick.
        for key in keys {
            if held.contains(key) {
                continue;
            }
            if send_key(*key, true) {
                held.push(*key);
            } else {
                failed = true;
            }
        }
        self.held_keys = Key::ALL
            .iter()
            .copied()
            .filter(|key| held.contains(key))
            .collect();
        self.keyboard_note = if failed {
            "Windows blocked simulated keyboard input. Run ViceLauncher at the same privilege level as the game."
                .to_owned()
        } else {
            String::new()
        };
    }
}

fn to_xgamepad(out: &OutputState) -> vigem_client::XGamepad {
    let mut buttons = 0u16;
    let mut press = |input: InputId, mask: u16| {
        if out.is_down(input) {
            buttons |= mask;
        }
    };
    press(InputId::DpadUp, vigem_client::XButtons::UP);
    press(InputId::DpadDown, vigem_client::XButtons::DOWN);
    press(InputId::DpadLeft, vigem_client::XButtons::LEFT);
    press(InputId::DpadRight, vigem_client::XButtons::RIGHT);
    press(InputId::Start, vigem_client::XButtons::START);
    press(InputId::Back, vigem_client::XButtons::BACK);
    press(InputId::L3, vigem_client::XButtons::LTHUMB);
    press(InputId::R3, vigem_client::XButtons::RTHUMB);
    press(InputId::L1, vigem_client::XButtons::LB);
    press(InputId::R1, vigem_client::XButtons::RB);
    press(InputId::Guide, vigem_client::XButtons::GUIDE);
    press(InputId::South, vigem_client::XButtons::A);
    press(InputId::East, vigem_client::XButtons::B);
    press(InputId::West, vigem_client::XButtons::X);
    press(InputId::North, vigem_client::XButtons::Y);
    let (left_trigger, right_trigger) = out.trigger_bytes();
    let axis = |value: f32| -> i16 { (value.clamp(-1.0, 1.0) * 32767.0).round() as i16 };
    vigem_client::XGamepad {
        buttons: vigem_client::XButtons(buttons),
        left_trigger,
        right_trigger,
        thumb_lx: axis(out.left_x),
        thumb_ly: axis(out.left_y),
        thumb_rx: axis(out.right_x),
        thumb_ry: axis(out.right_y),
    }
}

impl VirtualSink for WinSink {
    fn expect_physical(&mut self, count: usize) {
        self.joined |= count > self.physical;
        self.physical = count;
    }

    fn apply(&mut self, outputs: &[OutputState], keys: &[Key]) {
        self.update_keyboard(keys);
        if outputs.is_empty() {
            if !self.pads.is_empty() {
                self.clear_pads();
            }
            self.hidhide.show_physical();
            self.note.clear();
            return;
        }
        // A pad joined: take the virtual ones away while HidHide lists the real ones again.
        // Without HidHide nothing can be hidden, and the port keeps the controller it has.
        let joined = std::mem::take(&mut self.joined);
        if joined && !self.pads.is_empty() && super::hidhide::installed() {
            self.clear_pads();
            std::thread::sleep(Duration::from_millis(250));
            if self.hidhide.is_active() {
                self.hidhide.relist();
            }
        }
        // On first activation hide physical pads while the virtual pad does not exist yet, so
        // HidHide's device list contains only real controllers. On failure, unhide again.
        if self.physical > 0 && self.pads.is_empty() && !self.hidhide.is_active() {
            let _ = self.hidhide.hide_physical();
        }
        if let Err(error) = self.ensure_pads(outputs.len()) {
            if !self.pads.is_empty() {
                self.clear_pads();
            }
            self.hidhide.show_physical();
            if self.note != error {
                super::ble::log(&error);
            }
            self.note = error;
            return;
        }
        while self.pads.len() > outputs.len() {
            if let Some(pad) = self.pads.pop() {
                let slot = pad.slot;
                drop(pad);
                if let Some(slot) = slot
                    && let Ok(mut slots) = self.excluded.lock()
                {
                    slots.remove(&slot);
                }
            }
        }
        let mut update_error = None;
        for (pad, output) in self.pads.iter_mut().zip(outputs.iter()) {
            let report = to_xgamepad(output);
            match pad.target.update(&report) {
                // Nobody has read the last report yet (ERROR_NO_MORE_ITEMS), as right after the
                // pad appears. The next report follows in a moment.
                Ok(()) | Err(vigem_client::Error::WinError(259)) => {}
                Err(error) => {
                    update_error = Some(format!("virtual Xbox pad update failed: {error}"));
                }
            }
        }
        let note = update_error.unwrap_or_default();
        if !note.is_empty() && self.note != note {
            super::ble::log(&note);
        }
        self.note = note;
    }

    fn active(&self) -> bool {
        !self.pads.is_empty()
    }

    fn apply_mouse(&mut self, motion: &MouseMotion) {
        self.mouse_accum_x += motion.dx;
        self.mouse_accum_y += motion.dy;
        let dx = self.mouse_accum_x.trunc() as i32;
        let dy = self.mouse_accum_y.trunc() as i32;
        if dx != 0 {
            self.mouse_accum_x -= dx as f32;
        }
        if dy != 0 {
            self.mouse_accum_y -= dy as f32;
        }
        if dx != 0 || dy != 0 {
            send_mouse_move(dx, dy);
        }
        if motion.left != self.mouse_left && send_mouse_button(false, motion.left) {
            self.mouse_left = motion.left;
        }
        if motion.right != self.mouse_right && send_mouse_button(true, motion.right) {
            self.mouse_right = motion.right;
        }
    }

    fn note(&self) -> String {
        [
            self.note.as_str(),
            self.keyboard_note.as_str(),
            self.hidhide.note().as_str(),
        ]
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

impl Drop for WinSink {
    fn drop(&mut self) {
        // Never leave a remapped key or mouse button held after the engine stops.
        for key in &self.held_keys {
            let _ = send_key(*key, false);
        }
        if self.mouse_left {
            let _ = send_mouse_button(false, false);
        }
        if self.mouse_right {
            let _ = send_mouse_button(true, false);
        }
        self.clear_pads();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xbox_report_maps_every_button_trigger_and_stick() {
        let mut out = OutputState::default();
        for input in [
            InputId::South,
            InputId::East,
            InputId::North,
            InputId::West,
            InputId::DpadUp,
            InputId::DpadDown,
            InputId::DpadLeft,
            InputId::DpadRight,
            InputId::L1,
            InputId::R1,
            InputId::L3,
            InputId::R3,
            InputId::Back,
            InputId::Start,
            InputId::Guide,
        ] {
            out.set_button(input);
        }
        out.l2 = 1.0;
        out.r2 = 0.5;
        out.left_x = 0.5;
        out.left_y = -0.5;
        out.right_x = -1.0;
        out.right_y = 1.0;
        let report = to_xgamepad(&out);
        let expected = vigem_client::XButtons::A
            | vigem_client::XButtons::B
            | vigem_client::XButtons::X
            | vigem_client::XButtons::Y
            | vigem_client::XButtons::UP
            | vigem_client::XButtons::DOWN
            | vigem_client::XButtons::LEFT
            | vigem_client::XButtons::RIGHT
            | vigem_client::XButtons::LB
            | vigem_client::XButtons::RB
            | vigem_client::XButtons::LTHUMB
            | vigem_client::XButtons::RTHUMB
            | vigem_client::XButtons::BACK
            | vigem_client::XButtons::START
            | vigem_client::XButtons::GUIDE;
        assert_eq!(report.buttons.raw, expected);
        assert_eq!(report.left_trigger, 255);
        assert_eq!(report.right_trigger, 128);
        assert_eq!(report.thumb_lx, 16384);
        assert_eq!(report.thumb_ly, -16384);
        assert_eq!(report.thumb_rx, -32767);
        assert_eq!(report.thumb_ry, 32767);
    }

    #[test]
    fn every_keyboard_key_has_a_windows_virtual_key() {
        for key in Key::ALL {
            let (vk, _) = vk_and_extended(key);
            assert!(vk != 0, "{key:?} has no virtual key");
        }
        assert_eq!(vk_and_extended(Key::A).0, 0x41);
        assert_eq!(vk_and_extended(Key::F12).0, 0x7B);
        assert!(vk_and_extended(Key::Up).1);
        assert!(!vk_and_extended(Key::Space).1);
    }

    #[test]
    fn own_pad_is_found_by_its_mark_and_a_real_pad_is_never_taken_for_it() {
        let real = [948, -1978, 544, -1238];
        let slots = [Some(real), Some(OWN_PAD_MARK), None, None];
        assert_eq!(marked_slot(|slot| slots[slot as usize]), Some(1));
        assert_eq!(marked_slot(|slot| (slot == 0).then_some(real)), None);
        assert!(
            OWN_PAD_MARK
                .iter()
                .all(|v| normalize_trigger_stick(*v) == 0.0)
        );
    }

    #[test]
    fn every_controller_is_read_in_one_way_only() {
        let other = |vendor, product, usage, path| is_other_pad(vendor, product, 1, usage, path);
        assert!(other(0x2DC8, 0x6003, 5, "hid#vid_2dc8&pid_6003"));
        assert!(other(0x057E, 0x2009, 5, "hid#vid_057e&pid_2009"));
        assert!(other(0x046D, 0xC216, 4, "hid#vid_046d&pid_c216"));
        assert!(!other(0x045E, 0x028E, 5, "hid#vid_045e&pid_028e&ig_00"));
        assert!(!other(0x057E, 0x2069, 5, "hid#vid_057e&pid_2069"));
        assert!(!other(0x054C, 0x09CC, 5, "hid#vid_054c&pid_09cc"));
        assert!(!other(0x28DE, 0x1142, 5, "hid#vid_28de&pid_1142"));
        assert!(!other(0x046D, 0xC52B, 6, "a keyboard"));
    }

    #[test]
    fn xinput_stick_normalization_has_deadzone() {
        assert_eq!(normalize_trigger_stick(0), 0.0);
        assert_eq!(normalize_trigger_stick(2000), 0.0);
        assert!(normalize_trigger_stick(32767) > 0.99);
        assert!(normalize_trigger_stick(-32768) < -0.99);
    }
}
