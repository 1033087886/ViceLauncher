//! Pure report parsers for DualSense (PS5), DualShock 4 (PS4) and Switch 2 controllers.
//!
//! The Switch 2 Bluetooth protocol constants and byte offsets are ported from
//! `CareyScott/switch2controllerpc` (MIT), which in turn credits Nadeflore and TommyWabg.

use vl_core::controller::{ControllerKind, InputId, PadState};

pub const SONY_VENDOR: u16 = 0x054C;
pub const DUALSENSE_PIDS: [u16; 2] = [0x0CE6, 0x0DF2];
/// Both versions of the controller, then Sony's wireless adapter for it.
pub const DUALSHOCK4_PIDS: [u16; 3] = [0x05C4, 0x09CC, DUALSHOCK4_ADAPTER];
pub const DUALSHOCK4_ADAPTER: u16 = 0x0BA0;

pub(super) fn deadzone(value: f32, edge: f32) -> f32 {
    let value = value.clamp(-1.0, 1.0);
    if value.abs() < edge {
        0.0
    } else {
        value.signum() * ((value.abs() - edge) / (1.0 - edge)).min(1.0)
    }
}

fn hid_stick(raw_x: u8, raw_y: u8) -> (f32, f32) {
    let x = (raw_x as f32 - 127.5) / 127.5;
    let y = (127.5 - raw_y as f32) / 127.5;
    (deadzone(x, 0.08), deadzone(y, 0.08))
}

fn dpad_from_hat(hat: u8, state: &mut PadState) {
    let up = matches!(hat, 0..=1 | 7);
    let right = matches!(hat, 1..=3);
    let down = matches!(hat, 3..=5);
    let left = matches!(hat, 5..=7);
    state.set_down(InputId::DpadUp, up);
    state.set_down(InputId::DpadRight, right);
    state.set_down(InputId::DpadDown, down);
    state.set_down(InputId::DpadLeft, left);
}

/// Parses a DualSense HID input report (USB id 0x01 or Bluetooth id 0x31).
pub fn parse_dualsense_report(report: &[u8]) -> Option<PadState> {
    let base = match report.first()? {
        // Until its feature report is read, a Bluetooth pad sends this short form.
        0x01 if matches!(report.len(), 10 | 78) => return Some(parse_simple(report)),
        0x01 => 1usize,
        0x31 => 2usize,
        _ => return None,
    };
    // Need through buttons2 at base + 9.
    if report.len() < base + 10 {
        return None;
    }
    let mut state = PadState::default();
    let (lx, ly) = hid_stick(report[base], report[base + 1]);
    let (rx, ry) = hid_stick(report[base + 2], report[base + 3]);
    state.left_x = lx;
    state.left_y = ly;
    state.right_x = rx;
    state.right_y = ry;
    state.set_trigger(InputId::L2, report[base + 4] as f32 / 255.0);
    state.set_trigger(InputId::R2, report[base + 5] as f32 / 255.0);

    press_dualsense(
        &mut state,
        report[base + 7],
        report[base + 8],
        report[base + 9],
    );
    // Gyroscope (x, y, z) starts 15 bytes after the stick block (USB 16, Bluetooth 17).
    let gyro = base + 15;
    if report.len() >= gyro + 6 {
        state.gyro_x = i16::from_le_bytes([report[gyro], report[gyro + 1]]) as f32;
        state.gyro_y = i16::from_le_bytes([report[gyro + 2], report[gyro + 3]]) as f32;
        state.gyro_z = i16::from_le_bytes([report[gyro + 4], report[gyro + 5]]) as f32;
    }
    if report.len() >= gyro + 12 {
        state.accel = accelerometer(&report[gyro + 6..], 8192.0);
    }
    Some(state)
}

/// Parses a DualShock 4 report: 0x01 by cable, its short form or 0x11 by Bluetooth.
pub fn parse_dualshock4_report(report: &[u8]) -> Option<PadState> {
    // Where the block that starts with the left stick lies.
    let at = match report.first()? {
        0x01 => 1,
        0x11 => 3,
        _ => return None,
    };
    if report.len() < at + 9 {
        return None;
    }
    let mut state = parse_simple(&report[at - 1..]);
    // Windows fills the short Bluetooth form up with nothing, to another length than 64.
    if (report[0] == 0x11 || report.len() == 64) && report.len() >= at + 24 {
        let step = |from: usize| i16::from_le_bytes([report[from], report[from + 1]]) as f32;
        state.gyro_x = step(at + 12);
        state.gyro_y = step(at + 14);
        state.gyro_z = step(at + 16);
        state.accel = accelerometer(&report[at + 18..], 8192.0);
    }
    Some(state)
}

/// Whether Sony's wireless adapter says that no controller is connected to it.
#[cfg(target_os = "windows")]
pub fn dualshock4_adapter_is_empty(report: &[u8]) -> bool {
    report.first() == Some(&0x01) && report.get(31).is_some_and(|status| status & 0x04 != 0)
}

/// Three readings in g.
pub(super) fn accelerometer(raw: &[u8], steps: f32) -> [f32; 3] {
    [0, 2, 4].map(|at| i16::from_le_bytes([raw[at], raw[at + 1]]) as f32 / steps)
}

/// Sticks, buttons, then triggers: no gyroscope and no mute button.
fn parse_simple(report: &[u8]) -> PadState {
    let mut state = PadState::default();
    (state.left_x, state.left_y) = hid_stick(report[1], report[2]);
    (state.right_x, state.right_y) = hid_stick(report[3], report[4]);
    press_dualsense(&mut state, report[5], report[6], report[7] & 0x03);
    state.set_trigger(InputId::L2, report[8] as f32 / 255.0);
    state.set_trigger(InputId::R2, report[9] as f32 / 255.0);
    state
}

fn press_dualsense(state: &mut PadState, b0: u8, b1: u8, b2: u8) {
    dpad_from_hat(b0 & 0x0F, state);
    state.set_down(InputId::West, b0 & 0x10 != 0); // Square
    state.set_down(InputId::South, b0 & 0x20 != 0); // Cross
    state.set_down(InputId::East, b0 & 0x40 != 0); // Circle
    state.set_down(InputId::North, b0 & 0x80 != 0); // Triangle
    state.set_down(InputId::L1, b1 & 0x01 != 0);
    state.set_down(InputId::R1, b1 & 0x02 != 0);
    state.set_down(InputId::Back, b1 & 0x10 != 0); // Create
    state.set_down(InputId::Start, b1 & 0x20 != 0); // Options
    state.set_down(InputId::L3, b1 & 0x40 != 0);
    state.set_down(InputId::R3, b1 & 0x80 != 0);
    state.set_down(InputId::Guide, b2 & 0x01 != 0);
    state.set_down(InputId::Touchpad, b2 & 0x02 != 0);
    state.set_down(InputId::Mute, b2 & 0x04 != 0);
}

// ---------------------------------------------------------------- Switch 2 BLE

pub const NINTENDO_BLUETOOTH_MANUFACTURER_ID: u16 = 0x0553;
pub const NINTENDO_VENDOR_ID: u16 = 0x057E;
pub const JOYCON2_RIGHT_PID: u16 = 0x2066;
pub const JOYCON2_LEFT_PID: u16 = 0x2067;
pub const PRO_CONTROLLER2_PID: u16 = 0x2069;

pub const INPUT_REPORT_UUID: u128 = 0xab7d_e9be_89fe_49ad_828f_118f_09df_7fd2;
pub const VIBRATION_WRITE_JOYCON_R_UUID: u128 = 0xfa19_b0fb_cd1f_46a7_84a1_bbb0_9e00_c149;
pub const VIBRATION_WRITE_JOYCON_L_UUID: u128 = 0x2893_26cb_a471_485d_a8f4_240c_14f1_8241;
pub const VIBRATION_WRITE_PRO_UUID: u128 = 0xcc48_3f51_9258_427d_a939_630c_31f7_2b05;
pub const COMMAND_WRITE_UUID: u128 = 0x649d_4ac9_8eb7_4e6c_af44_1ea5_4fe5_f005;
pub const COMMAND_RESPONSE_UUID: u128 = 0xc765_a961_d9d8_4d36_a20a_5315_b111_836a;

pub const COMMAND_LEDS: u8 = 0x09;
pub const SUBCOMMAND_LEDS_SET_PLAYER: u8 = 0x07;
pub const COMMAND_VIBRATION: u8 = 0x0A;
pub const SUBCOMMAND_VIBRATION_PLAY_PRESET: u8 = 0x02;
pub const COMMAND_MEMORY: u8 = 0x02;
pub const SUBCOMMAND_MEMORY_READ: u8 = 0x04;
pub const COMMAND_PAIR: u8 = 0x15;
pub const SUBCOMMAND_PAIR_SET_MAC: u8 = 0x01;
pub const SUBCOMMAND_PAIR_LTK1: u8 = 0x04;
pub const SUBCOMMAND_PAIR_LTK2: u8 = 0x02;
pub const SUBCOMMAND_PAIR_FINISH: u8 = 0x03;
pub const COMMAND_FEATURE: u8 = 0x0C;
pub const SUBCOMMAND_FEATURE_INIT: u8 = 0x02;
pub const SUBCOMMAND_FEATURE_ENABLE: u8 = 0x04;
pub const FEATURE_MOTION: u8 = 0x04;
pub const FEATURE_MOUSE: u8 = 0x10;

pub const ADDRESS_CONTROLLER_INFO: u32 = 0x0001_3000;
pub const CALIBRATION_JOYSTICK_1: u32 = 0x0130A8;
pub const CALIBRATION_JOYSTICK_2: u32 = 0x0130E8;
pub const CALIBRATION_USER_JOYSTICK_1: u32 = 0x1FC042;
pub const CALIBRATION_USER_JOYSTICK_2: u32 = 0x1FC062;

pub const PAIR_LTK1: [u8; 17] = [
    0x00, 0xea, 0xbd, 0x47, 0x13, 0x89, 0x35, 0x42, 0xc6, 0x79, 0xee, 0x07, 0xf2, 0x53, 0x2c, 0x6c,
    0x31,
];
pub const PAIR_LTK2: [u8; 17] = [
    0x00, 0x40, 0xb0, 0x8a, 0x5f, 0xcd, 0x1f, 0x9b, 0x41, 0x12, 0x5c, 0xac, 0xc6, 0x3f, 0x38, 0xa0,
    0x73,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NintendoAdvertisement {
    pub vendor_id: u16,
    pub product_id: u16,
    pub reconnect_mac: u64,
}

/// Decodes the Nintendo manufacturer data (company id 0x0553 stripped by the BLE stack).
pub fn parse_nintendo_advertisement(data: &[u8]) -> Option<NintendoAdvertisement> {
    if data.len() < 16 {
        return None;
    }
    let vendor_id = u16::from_le_bytes([data[3], data[4]]);
    let product_id = u16::from_le_bytes([data[5], data[6]]);
    let mut mac = [0u8; 8];
    mac[..6].copy_from_slice(&data[10..16]);
    let reconnect_mac = u64::from_le_bytes(mac);
    Some(NintendoAdvertisement {
        vendor_id,
        product_id,
        reconnect_mac,
    })
}

pub fn switch2_kind(product_id: u16) -> Option<ControllerKind> {
    match product_id {
        JOYCON2_RIGHT_PID => Some(ControllerKind::Switch2JoyConRight),
        JOYCON2_LEFT_PID => Some(ControllerKind::Switch2JoyConLeft),
        PRO_CONTROLLER2_PID => Some(ControllerKind::Switch2Pro),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickCalibration {
    pub center: (u16, u16),
    pub max: (u16, u16),
    pub min: (u16, u16),
}

impl Default for StickCalibration {
    fn default() -> Self {
        Self {
            center: (2048, 2048),
            max: (1500, 1500),
            min: (1500, 1500),
        }
    }
}

fn unpack_xy3(data: &[u8]) -> Option<(u16, u16)> {
    if data.len() < 3 {
        return None;
    }
    let value = data[0] as u32 | (data[1] as u32) << 8 | (data[2] as u32) << 16;
    let x = (value & 0xFFF) as u16;
    let y = ((value >> 12) & 0xFFF) as u16;
    Some((x, y))
}

impl StickCalibration {
    /// 9 bytes: center (3), max offset (3), min offset (3).
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 9 {
            return None;
        }
        let center = unpack_xy3(&data[0..3])?;
        let max = unpack_xy3(&data[3..6])?;
        let min = unpack_xy3(&data[6..9])?;
        if center == (0, 0) && max == (0, 0) {
            return Some(Self::default());
        }
        let max = (max.0.max(1), max.1.max(1));
        let min = (min.0.max(1), min.1.max(1));
        Some(Self { center, max, min })
    }

    /// Calibrated stick in -1..=1; 50 raw units centered deadzone as in switch2controllerpc.
    pub fn apply(&self, raw: (u16, u16), deadzone: i32) -> (f32, f32) {
        fn axis(raw: i32, center: i32, max: i32, min: i32, deadzone: i32) -> f32 {
            let signed = raw - center;
            if signed > deadzone {
                (signed as f32 / max.max(1) as f32).min(1.0)
            } else if signed < -deadzone {
                -((-signed) as f32 / min.max(1) as f32).min(1.0)
            } else {
                0.0
            }
        }
        (
            axis(
                raw.0 as i32,
                self.center.0 as i32,
                self.max.0 as i32,
                self.min.0 as i32,
                deadzone,
            ),
            axis(
                raw.1 as i32,
                self.center.1 as i32,
                self.max.1 as i32,
                self.min.1 as i32,
                deadzone,
            ),
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Switch2Calibration {
    pub left: Option<StickCalibration>,
    pub right: Option<StickCalibration>,
}

impl Default for Switch2Calibration {
    fn default() -> Self {
        Self {
            left: Some(StickCalibration::default()),
            right: Some(StickCalibration::default()),
        }
    }
}

/// Parses one Switch 2 BLE input report. `data` is the notification payload.
pub fn parse_switch2_report(
    data: &[u8],
    kind: ControllerKind,
    calibration: &Switch2Calibration,
) -> Option<PadState> {
    if data.len() < 16 {
        return None;
    }
    let buttons = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let raw_left = unpack_xy3(&data[10..13])?;
    let raw_right = unpack_xy3(&data[13..16])?;
    let mut state = PadState::default();
    let left_cal = calibration.left.unwrap_or_default();
    let right_cal = calibration.right.unwrap_or_default();
    match kind {
        ControllerKind::Switch2JoyConLeft => {
            let (x, y) = left_cal.apply(raw_left, 50);
            state.left_x = x;
            state.left_y = y;
        }
        ControllerKind::Switch2JoyConRight => {
            let (x, y) = right_cal.apply(raw_right, 50);
            state.right_x = x;
            state.right_y = y;
        }
        _ => {
            let (lx, ly) = left_cal.apply(raw_left, 50);
            let (rx, ry) = right_cal.apply(raw_right, 50);
            state.left_x = lx;
            state.left_y = ly;
            state.right_x = rx;
            state.right_y = ry;
        }
    }

    press_switch_buttons(&mut state, buttons);
    if data.len() >= 60 {
        state.accel = accelerometer(&data[48..], 4096.0);
        state.gyro_x = i16::from_le_bytes([data[54], data[55]]) as f32;
        state.gyro_y = i16::from_le_bytes([data[56], data[57]]) as f32;
        state.gyro_z = i16::from_le_bytes([data[58], data[59]]) as f32;
    }
    Some(state)
}

/// The buttons of Nintendo's controllers, which kept their places from the first Switch on.
fn press_switch_buttons(state: &mut PadState, buttons: u32) {
    let mut press = |mask: u32, input: InputId| {
        if buttons & mask != 0 {
            state.set_down(input, true);
        }
    };
    // Switch face buttons are label-first: B is bottom (South), A right (East), X top, Y left.
    press(0x0000_0001, InputId::West); // Y
    press(0x0000_0002, InputId::North); // X
    press(0x0000_0004, InputId::South); // B
    press(0x0000_0008, InputId::East); // A
    press(0x0000_0010, InputId::SrRight);
    press(0x0000_0020, InputId::SlRight);
    press(0x0000_0040, InputId::R1);
    press(0x0000_0100, InputId::Back); // Minus
    press(0x0000_0200, InputId::Start); // Plus
    press(0x0000_0400, InputId::R3);
    press(0x0000_0800, InputId::L3);
    press(0x0000_1000, InputId::Guide); // Home
    press(0x0000_2000, InputId::Capture);
    press(0x0000_4000, InputId::C);
    press(0x0001_0000, InputId::DpadDown);
    press(0x0002_0000, InputId::DpadUp);
    press(0x0004_0000, InputId::DpadRight);
    press(0x0008_0000, InputId::DpadLeft);
    press(0x0010_0000, InputId::SrLeft);
    press(0x0020_0000, InputId::SlLeft);
    press(0x0040_0000, InputId::L1);
    press(0x0100_0000, InputId::GR);
    press(0x0200_0000, InputId::GL);
    if buttons & 0x0000_0080 != 0 {
        state.set_trigger(InputId::R2, 1.0);
    }
    if buttons & 0x0080_0000 != 0 {
        state.set_trigger(InputId::L2, 1.0);
    }
}

/// Parses a full report of the first Switch's controllers, which many 8BitDo ones speak as well.
/// `centers` are the sticks at rest: left x and y, right x and y.
#[cfg(any(target_os = "windows", test))]
pub fn parse_switch_report(
    kind: ControllerKind,
    report: &[u8],
    centers: &mut Option<[f32; 4]>,
) -> Option<PadState> {
    if report.first() != Some(&0x30) || report.len() < 12 {
        return None;
    }
    let mut state = PadState::default();
    press_switch_buttons(
        &mut state,
        u32::from_le_bytes([report[3], report[4], report[5], 0]),
    );
    let sticks = [6, 9].map(|at| {
        let [a, b, c] = [report[at], report[at + 1], report[at + 2]].map(u16::from);
        [a | (b & 0x0F) << 8, b >> 4 | c << 4].map(f32::from)
    });
    let raw = [sticks[0][0], sticks[0][1], sticks[1][0], sticks[1][1]];
    // shortcut: a usual range and the first position as the middle, read the calibration the
    // controller stores if a stick does not reach its edge.
    let centers = centers.get_or_insert_with(|| {
        raw.map(|value| {
            if (value - 2048.0).abs() < 400.0 {
                value
            } else {
                2048.0
            }
        })
    });
    let mut moved = [0f32; 4];
    for (at, value) in moved.iter_mut().enumerate() {
        let way = (raw[at] - centers[at]) / 1300.0;
        *value = if way.abs() < 0.1 {
            0.0
        } else {
            way.clamp(-1.0, 1.0)
        };
    }
    if kind != ControllerKind::Switch2JoyConRight {
        (state.left_x, state.left_y) = (moved[0], moved[1]);
    }
    if kind != ControllerKind::Switch2JoyConLeft {
        (state.right_x, state.right_y) = (moved[2], moved[3]);
    }
    if report.len() >= 25 && report[13..25].iter().any(|byte| *byte != 0) {
        // Its sensors point forward, left and up; everything here goes by right, up and back.
        let right_one = kind == ControllerKind::Switch2JoyConRight;
        let turn = |[x, y, z]: [f32; 3]| {
            if right_one { [y, -z, -x] } else { [-y, z, -x] }
        };
        state.accel = turn(accelerometer(&report[13..], 4096.0));
        [state.gyro_x, state.gyro_y, state.gyro_z] = turn(accelerometer(
            &report[19..],
            1.0 / (0.07 * super::tilt::GYRO_STEPS),
        ));
    }
    Some(state)
}

/// A command for the first Switch's controllers. They count the commands from 0 to 15.
#[cfg(any(target_os = "windows", test))]
pub fn switch_command(count: u8, command: u8, value: u8) -> [u8; 49] {
    let mut out = [0; 49];
    out[..12].copy_from_slice(&[
        0x01,
        count & 0x0F,
        // The motors at rest.
        0x00,
        0x01,
        0x40,
        0x40,
        0x00,
        0x01,
        0x40,
        0x40,
        command,
        value,
    ]);
    out
}

/// Command frame for the Switch 2 GATT command characteristic.
pub fn switch2_command(command_id: u8, subcommand_id: u8, data: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(8 + data.len());
    frame.push(command_id);
    frame.extend_from_slice(&[0x91, 0x01]);
    frame.push(subcommand_id);
    frame.push(0x00);
    frame.push(data.len() as u8);
    frame.push(0x00);
    frame.push(0x00);
    frame.extend_from_slice(data);
    frame
}

/// Payload for reading controller memory (`length` up to 0x4F).
pub fn switch2_memory_read_data(length: u8, address: u32) -> Vec<u8> {
    let mut data = vec![length, 0x7e, 0x00, 0x00];
    data.extend_from_slice(&address.to_le_bytes());
    data
}

/// Sets a steady light for a player number, which also ends the searching blink.
pub fn switch2_light(player: usize) -> Vec<u8> {
    const LIGHTS: [u8; 8] = [0x1, 0x3, 0x7, 0xF, 0x9, 0x5, 0xD, 0x6];
    let mut data = [0; 8];
    data[0] = LIGHTS[player % LIGHTS.len()];
    switch2_command(COMMAND_LEDS, SUBCOMMAND_LEDS_SET_PLAYER, &data)
}

/// Plays the short click-click of a console that connects a controller.
pub fn switch2_click() -> Vec<u8> {
    switch2_command(
        COMMAND_VIBRATION,
        SUBCOMMAND_VIBRATION_PLAY_PRESET,
        &[0x03, 0, 0, 0],
    )
}

/// Turns both motors of a DualSense on or off, with its middle player light on.
#[cfg(target_os = "windows")]
pub fn dualsense_buzz(bluetooth: bool, strength: u8) -> Vec<u8> {
    let mut common = [0u8; 47];
    common[0] = 0x01 | 0x02; // The motors are ours.
    common[1] = 0x10; // So are the player lights.
    common[2] = strength;
    common[3] = strength;
    common[43] = 0x04 | 0x20; // The middle one, without fading in.
    if !bluetooth {
        return [&[0x02], common.as_slice()].concat();
    }
    let mut report = [&[0x31, 0x00, 0x10], common.as_slice()].concat();
    with_checksum(&mut report);
    report
}

/// Turns both motors of a DualShock 4 on or off and leaves its light bar alone.
#[cfg(target_os = "windows")]
pub fn dualshock4_buzz(bluetooth: bool, strength: u8) -> Vec<u8> {
    // Only the motors, then the weak one and the strong one.
    let motors = [0x01, 0, 0, strength, strength];
    if !bluetooth {
        let mut report = [&[0x05], motors.as_slice()].concat();
        report.resize(32, 0);
        return report;
    }
    // 0xC0: a normal report with a checksum. 4: how often it sends its own, in ms.
    let mut report = [&[0x11, 0xC0 | 4, 0], motors.as_slice()].concat();
    with_checksum(&mut report);
    report
}

/// Fills a Bluetooth report up to 74 bytes and adds the checksum Sony's controllers ask for.
#[cfg(target_os = "windows")]
fn with_checksum(report: &mut Vec<u8>) {
    report.resize(74, 0);
    let mut sum = crc32fast::Hasher::new();
    sum.update(&[0xA2]);
    sum.update(report);
    report.extend_from_slice(&sum.finalize().to_le_bytes());
}

/// Pairing command data: set host MAC, both LTKs, then finish.
pub fn switch2_pair_commands(host_mac: u64) -> Vec<(u8, Vec<u8>)> {
    let mac = host_mac.to_le_bytes();
    let mut set_mac = vec![0x00, 0x02];
    set_mac.extend_from_slice(&mac[..6]);
    set_mac.extend_from_slice(&mac[..6]);
    vec![
        (SUBCOMMAND_PAIR_SET_MAC, set_mac),
        (SUBCOMMAND_PAIR_LTK1, PAIR_LTK1.to_vec()),
        (SUBCOMMAND_PAIR_LTK2, PAIR_LTK2.to_vec()),
        (SUBCOMMAND_PAIR_FINISH, vec![0x00]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_switch_and_8bitdo_controllers_are_read() {
        let mut report = [0u8; 49];
        report[0] = 0x30;
        // Both sticks near the middle, then the left one up and to the left.
        report[6..12].copy_from_slice(&[0x10, 0x08, 0x80, 0x00, 0x08, 0x80]);
        let mut centers = None;
        let kind = ControllerKind::Switch2Pro;
        let state = parse_switch_report(kind, &report, &mut centers).unwrap();
        assert_eq!(state, PadState::default());
        report[3..6].copy_from_slice(&[0x04 | 0x80, 0x02, 0x08]);
        report[6..9].copy_from_slice(&[0x00, 0xF1, 0xDF]);
        report[17..19].copy_from_slice(&4096i16.to_le_bytes());
        let state = parse_switch_report(kind, &report, &mut centers).unwrap();
        assert_eq!((state.left_x, state.left_y), (-1.0, 1.0));
        assert_eq!((state.right_x, state.right_y), (0.0, 0.0));
        assert_eq!((state.r2, state.accel), (1.0, [0.0, 1.0, 0.0]));
        for input in [InputId::South, InputId::Start, InputId::DpadLeft] {
            assert!(state.is_down(input), "{input:?}");
        }
        assert!(parse_switch_report(kind, &[0x3F; 12], &mut centers).is_none());
        assert_eq!(switch_command(17, 0x03, 0x30)[..2], [1, 1]);
    }

    fn dualsense_usb(lx: u8, ly: u8, b0: u8, b1: u8, b2: u8, l2: u8, r2: u8) -> [u8; 12] {
        let mut report = [0u8; 12];
        report[0] = 0x01;
        report[1] = lx;
        report[2] = ly;
        report[3] = 127;
        report[4] = 127;
        report[5] = l2;
        report[6] = r2;
        report[8] = b0;
        report[9] = b1;
        report[10] = b2;
        report
    }

    #[test]
    fn dualsense_usb_report_decodes_buttons_sticks_triggers() {
        // Cross (0x20), dpad up (hat 0), L1, Options, PS, Mute.
        let report = dualsense_usb(255, 0, 0x20, 0x01 | 0x20, 0x01 | 0x04, 200, 0);
        let state = parse_dualsense_report(&report).unwrap();
        assert!(state.is_down(InputId::South));
        assert!(state.is_down(InputId::DpadUp));
        assert!(state.is_down(InputId::L1));
        assert!(state.is_down(InputId::Start));
        assert!(state.is_down(InputId::Guide));
        assert!(state.is_down(InputId::Mute));
        assert!(!state.is_down(InputId::East));
        assert!(state.left_x > 0.9, "right is positive: {}", state.left_x);
        assert!(state.left_y > 0.9, "raw 0 is up: {}", state.left_y);
        assert!((state.l2 - 200.0 / 255.0).abs() < 0.01);
        assert!(state.is_down(InputId::L2));
        assert!(!state.is_down(InputId::R2));
    }

    #[test]
    fn dualsense_bluetooth_report_uses_shifted_offsets() {
        let usb = dualsense_usb(40, 220, 0x80, 0x02, 0x02, 0, 128);
        let mut bt = vec![0u8; 13];
        bt[0] = 0x31;
        bt[1] = 0x05; // sequence byte
        bt[2..12].copy_from_slice(&usb[1..11]);
        let state = parse_dualsense_report(&bt).unwrap();
        assert!(state.is_down(InputId::North));
        assert!(state.is_down(InputId::R1));
        assert!(state.is_down(InputId::Touchpad));
        assert!(state.left_y < -0.5, "raw 220 is down: {}", state.left_y);
        assert!(state.r2 > 0.4);
    }

    #[test]
    fn dualsense_short_bluetooth_report_has_its_own_layout() {
        let short = [0x01, 255, 127, 127, 127, 0x28, 0x01, 0x01, 51, 255];
        let mut padded = [0u8; 78];
        padded[..10].copy_from_slice(&short);
        for report in [&short[..], &padded[..]] {
            let state = parse_dualsense_report(report).unwrap();
            assert!(state.is_down(InputId::South) && state.is_down(InputId::L1));
            assert!(state.is_down(InputId::Guide) && state.is_down(InputId::R2));
            assert!(!state.is_down(InputId::DpadUp), "hat 8 is centred");
            assert!(state.left_x > 0.9 && (state.l2 - 0.2).abs() < 0.01);
        }
    }

    #[test]
    fn dualshock4_reports_decode_by_cable_and_bluetooth() {
        let mut usb = [0u8; 64];
        // Right and up, Cross and the d-pad centred, L1 and Share, PS and the touchpad.
        usb[..10].copy_from_slice(&[0x01, 255, 0, 127, 127, 0x28, 0x11, 0x03, 51, 255]);
        usb[15..17].copy_from_slice(&328i16.to_le_bytes());
        usb[21..23].copy_from_slice(&8192i16.to_le_bytes());
        let mut radio = [0u8; 78];
        radio[0] = 0x11;
        radio[3..66].copy_from_slice(&usb[1..64]);
        for report in [&usb[..], &radio[..]] {
            let state = parse_dualshock4_report(report).unwrap();
            for input in [
                InputId::South,
                InputId::L1,
                InputId::Back,
                InputId::Guide,
                InputId::Touchpad,
                InputId::R2,
            ] {
                assert!(state.is_down(input), "{input:?}");
            }
            assert!(!state.is_down(InputId::DpadUp) && !state.is_down(InputId::Mute));
            assert!(state.left_x > 0.9 && state.left_y > 0.9);
            assert!((state.l2 - 0.2).abs() < 0.01);
            assert_eq!((state.gyro_y, state.accel), (328.0, [0.0, 1.0, 0.0]));
        }
        // The short Bluetooth form has no motion, whatever follows it.
        for length in [10, 78, 128] {
            let mut short = vec![0x7F; length];
            short[..10].copy_from_slice(&usb[..10]);
            let state = parse_dualshock4_report(&short).unwrap();
            assert!(state.is_down(InputId::South) && state.gyro_x == 0.0);
        }
        assert!(parse_dualshock4_report(&[0x01, 2, 3]).is_none());
        assert!(parse_dualshock4_report(&[0x31; 78]).is_none());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dualshock4_buzz_fits_both_connections() {
        let usb = dualshock4_buzz(false, 128);
        assert_eq!((usb.len(), &usb[..6]), (32, &[5, 1, 0, 0, 128, 128][..]));
        let radio = dualshock4_buzz(true, 128);
        assert_eq!(radio.len(), 78);
        assert_eq!(radio[..8], [0x11, 0xC4, 0, 1, 0, 0, 128, 128]);
        let mut sum = crc32fast::Hasher::new();
        sum.update(&[0xA2]);
        sum.update(&radio);
        assert_eq!(sum.finalize(), 0x2144_DF1C);

        let mut report = [0u8; 64];
        report[0] = 0x01;
        assert!(!dualshock4_adapter_is_empty(&report));
        report[31] = 0x04;
        assert!(dualshock4_adapter_is_empty(&report));
    }

    #[test]
    fn a_connected_switch2_controller_gets_a_steady_light_and_a_click() {
        assert_eq!(
            switch2_light(0),
            [9, 0x91, 1, 7, 0, 8, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(switch2_light(1)[8], 0x3);
        assert_eq!(switch2_click(), [0x0A, 0x91, 1, 2, 0, 4, 0, 0, 3, 0, 0, 0]);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dualsense_buzz_fits_both_connections() {
        let usb = dualsense_buzz(false, 128);
        assert_eq!((usb.len(), usb[0], usb[3], usb[4]), (48, 0x02, 128, 128));
        let radio = dualsense_buzz(true, 128);
        assert_eq!(
            (radio.len(), radio[0], radio[5], radio[6]),
            (78, 0x31, 128, 128)
        );
        // Data followed by its own checksum always leaves the same remainder.
        let mut sum = crc32fast::Hasher::new();
        sum.update(&[0xA2]);
        sum.update(&radio);
        assert_eq!(sum.finalize(), 0x2144_DF1C);
    }

    #[test]
    fn a_controller_lying_flat_feels_one_g() {
        let mut report = [0u8; 64];
        report[0] = 0x01;
        report[24..26].copy_from_slice(&8192i16.to_le_bytes());
        assert_eq!(
            parse_dualsense_report(&report).unwrap().accel,
            [0.0, 1.0, 0.0]
        );
        let mut data = switch2_report(0, packed(2048, 2048), packed(2048, 2048));
        data[52..54].copy_from_slice(&4096i16.to_le_bytes());
        let state = parse_switch2_report(&data, ControllerKind::Switch2Pro, &Default::default());
        assert_eq!(state.unwrap().accel, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn dualsense_ignores_unknown_or_short_reports() {
        assert!(parse_dualsense_report(&[]).is_none());
        assert!(parse_dualsense_report(&[0x01, 2, 3]).is_none());
        assert!(parse_dualsense_report(&[0x99; 64]).is_none());
    }

    #[test]
    fn nintendo_advertisement_decodes_ids_and_reconnect_mac() {
        let mut data = vec![0u8; 16];
        data[3..5].copy_from_slice(&NINTENDO_VENDOR_ID.to_le_bytes());
        data[5..7].copy_from_slice(&PRO_CONTROLLER2_PID.to_le_bytes());
        data[10..16].copy_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);
        let adv = parse_nintendo_advertisement(&data).unwrap();
        assert_eq!(adv.vendor_id, NINTENDO_VENDOR_ID);
        assert_eq!(adv.product_id, PRO_CONTROLLER2_PID);
        assert_eq!(adv.reconnect_mac, 0x6655_4433_2211);
        assert!(parse_nintendo_advertisement(&data[..10]).is_none());
    }

    fn switch2_report(buttons: u32, left_raw: u32, right_raw: u32) -> [u8; 60] {
        let mut data = [0u8; 60];
        data[4..8].copy_from_slice(&buttons.to_le_bytes());
        data[10..13].copy_from_slice(&left_raw.to_le_bytes()[..3]);
        data[13..16].copy_from_slice(&right_raw.to_le_bytes()[..3]);
        data
    }

    fn packed(x: u16, y: u16) -> u32 {
        x as u32 | (y as u32) << 12
    }

    #[test]
    fn switch2_report_decodes_every_button_group() {
        let buttons = 0x0000_0008 // A -> East
            | 0x0000_0004 // B -> South
            | 0x0000_0002 // X -> North
            | 0x0000_0001 // Y -> West
            | 0x0000_0040 // R
            | 0x0000_0080 // ZR
            | 0x0000_0100 // Minus
            | 0x0000_0200 // Plus
            | 0x0000_1000 // Home
            | 0x0000_2000 // Capture
            | 0x0000_4000 // C
            | 0x0001_0000 // Down
            | 0x0004_0000 // Right
            | 0x0080_0000 // ZL
            | 0x0100_0000 // GR
            | 0x0200_0000; // GL
        let data = switch2_report(buttons, packed(2048, 2048), packed(2048, 2048));
        let state =
            parse_switch2_report(&data, ControllerKind::Switch2Pro, &Default::default()).unwrap();
        for input in [
            InputId::East,
            InputId::South,
            InputId::North,
            InputId::West,
            InputId::R1,
            InputId::Back,
            InputId::Start,
            InputId::Guide,
            InputId::Capture,
            InputId::C,
            InputId::DpadDown,
            InputId::DpadRight,
            InputId::GR,
            InputId::GL,
        ] {
            assert!(state.is_down(input), "{input:?} should be down");
        }
        assert!(state.is_down(InputId::R2));
        assert!(state.is_down(InputId::L2));
        assert_eq!(state.l2, 1.0);
        assert_eq!(state.r2, 1.0);
        assert!(!state.is_down(InputId::L1));
        assert_eq!((state.left_x, state.left_y), (0.0, 0.0));
    }

    #[test]
    fn switch2_sticks_use_calibration_and_deadzone() {
        let cal = StickCalibration {
            center: (2000, 2000),
            max: (1000, 1000),
            min: (1000, 1000),
        };
        assert_eq!(cal.apply((2000, 2000), 50), (0.0, 0.0));
        assert_eq!(cal.apply((2030, 1970), 50), (0.0, 0.0), "inside deadzone");
        let (x, y) = cal.apply((2500, 1500), 50);
        assert!((x - 0.5).abs() < 0.001);
        assert!((y + 0.5).abs() < 0.001);
        let (x, y) = cal.apply((100, 3900), 50);
        assert_eq!((x, y), (-1.0, 1.0));
        let parsed = StickCalibration::from_bytes(&[0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
        assert_eq!(parsed, StickCalibration::default());
        let mut packed_cal = Vec::new();
        for (x, y) in [(2048u16, 2048u16), (1500, 1500), (1500, 1500)] {
            packed_cal.extend_from_slice(&packed(x, y).to_le_bytes()[..3]);
        }
        let parsed = StickCalibration::from_bytes(&packed_cal).unwrap();
        assert_eq!(parsed.center, (2048, 2048));
        assert_eq!(parsed.max, (1500, 1500));
    }

    #[test]
    fn switch2_joycon_calibration_targets_its_stick() {
        let cal = Switch2Calibration {
            left: None,
            right: Some(StickCalibration {
                center: (1000, 1000),
                max: (1000, 1000),
                min: (1000, 1000),
            }),
        };
        let data = switch2_report(0, 0, packed(1500, 500));
        let state = parse_switch2_report(&data, ControllerKind::Switch2JoyConRight, &cal).unwrap();
        assert_eq!((state.left_x, state.left_y), (0.0, 0.0));
        assert!((state.right_x - 0.5).abs() < 0.001);
        assert!((state.right_y + 0.5).abs() < 0.001);
    }

    #[test]
    fn switch2_command_frames_match_the_protocol() {
        let frame = switch2_command(
            COMMAND_MEMORY,
            SUBCOMMAND_MEMORY_READ,
            &[0x0b, 0x7e, 0, 0, 0xa8, 0x30, 0x01, 0x00],
        );
        assert_eq!(
            &frame[..8],
            &[0x02, 0x91, 0x01, 0x04, 0x00, 0x08, 0x00, 0x00]
        );
        assert_eq!(frame.len(), 16);
        let read = switch2_memory_read_data(0x0b, CALIBRATION_JOYSTICK_1);
        assert_eq!(read, vec![0x0b, 0x7e, 0, 0, 0xa8, 0x30, 0x01, 0x00]);
        let pair = switch2_pair_commands(0x6655_4433_2211);
        assert_eq!(pair.len(), 4);
        assert_eq!(pair[0].0, SUBCOMMAND_PAIR_SET_MAC);
        let mac = &pair[0].1;
        assert_eq!(&mac[..2], &[0x00, 0x02]);
        assert_eq!(&mac[2..8], &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);
        assert_eq!(mac.len(), 14);
        assert_eq!(pair[3], (SUBCOMMAND_PAIR_FINISH, vec![0]));
    }

    #[test]
    fn switch2_kind_maps_product_ids() {
        assert_eq!(
            switch2_kind(PRO_CONTROLLER2_PID),
            Some(ControllerKind::Switch2Pro)
        );
        assert_eq!(
            switch2_kind(JOYCON2_LEFT_PID),
            Some(ControllerKind::Switch2JoyConLeft)
        );
        assert_eq!(
            switch2_kind(JOYCON2_RIGHT_PID),
            Some(ControllerKind::Switch2JoyConRight)
        );
        assert_eq!(switch2_kind(0x2073), None);
    }
}
