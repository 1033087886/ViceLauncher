//! Embedded controller diagram artwork: base line art, moving stick knob layers and
//! per-input press-fill shapes used by the live Controllers tab.
//!
//! The line art and press-fill shapes are derived (recolored into alpha masks and split
//! into layers) from the Apache-2.0 licensed controller silhouette SVGs in
//! makecindy/cindy (`docs/design-rules/gamepads`, `docs/design-rules/*.silhouette.svg`).
//! The Steam Controllers are drawn for ViceLauncher. See `docs/THIRD_PARTY_NOTICES.md`.

use vl_core::controller::{ControllerKind, InputId};

pub(crate) struct DiagramArt {
    pub base: &'static str,
    pub knob_left: Option<&'static str>,
    pub knob_right: Option<&'static str>,
    pub view_width: f32,
    pub view_height: f32,
    /// Maximum knob offset in logical pixels.
    pub stick_travel: f32,
    pub presses: &'static [(InputId, &'static str)],
}

const PS5_PRESSES: &[(InputId, &str)] = &[
    (InputId::South, "controllers/dualsense/press_south.svg"),
    (InputId::East, "controllers/dualsense/press_east.svg"),
    (InputId::North, "controllers/dualsense/press_north.svg"),
    (InputId::West, "controllers/dualsense/press_west.svg"),
    (InputId::DpadUp, "controllers/dualsense/press_dpad_up.svg"),
    (
        InputId::DpadDown,
        "controllers/dualsense/press_dpad_down.svg",
    ),
    (
        InputId::DpadLeft,
        "controllers/dualsense/press_dpad_left.svg",
    ),
    (
        InputId::DpadRight,
        "controllers/dualsense/press_dpad_right.svg",
    ),
    (InputId::L1, "controllers/dualsense/press_l1.svg"),
    (InputId::R1, "controllers/dualsense/press_r1.svg"),
    (InputId::L2, "controllers/dualsense/press_l2.svg"),
    (InputId::R2, "controllers/dualsense/press_r2.svg"),
    (InputId::L3, "controllers/dualsense/press_l3.svg"),
    (InputId::R3, "controllers/dualsense/press_r3.svg"),
    (InputId::Back, "controllers/dualsense/press_back.svg"),
    (InputId::Start, "controllers/dualsense/press_start.svg"),
    (InputId::Guide, "controllers/dualsense/press_guide.svg"),
    (InputId::Mute, "controllers/dualsense/press_mute.svg"),
    (
        InputId::Touchpad,
        "controllers/dualsense/press_touchpad.svg",
    ),
];

const XBOX_PRESSES: &[(InputId, &str)] = &[
    (InputId::South, "controllers/xbox/press_south.svg"),
    (InputId::East, "controllers/xbox/press_east.svg"),
    (InputId::North, "controllers/xbox/press_north.svg"),
    (InputId::West, "controllers/xbox/press_west.svg"),
    (InputId::DpadUp, "controllers/xbox/press_dpad_up.svg"),
    (InputId::DpadDown, "controllers/xbox/press_dpad_down.svg"),
    (InputId::DpadLeft, "controllers/xbox/press_dpad_left.svg"),
    (InputId::DpadRight, "controllers/xbox/press_dpad_right.svg"),
    (InputId::L1, "controllers/xbox/press_l1.svg"),
    (InputId::R1, "controllers/xbox/press_r1.svg"),
    (InputId::L2, "controllers/xbox/press_l2.svg"),
    (InputId::R2, "controllers/xbox/press_r2.svg"),
    (InputId::L3, "controllers/xbox/press_l3.svg"),
    (InputId::R3, "controllers/xbox/press_r3.svg"),
    (InputId::Back, "controllers/xbox/press_back.svg"),
    (InputId::Start, "controllers/xbox/press_start.svg"),
    (InputId::Guide, "controllers/xbox/press_guide.svg"),
    (InputId::Capture, "controllers/xbox/press_capture.svg"),
];

// Buttons go by the name printed on them, so the pictures of these four sit crosswise.
const SWITCH_PRESSES: &[(InputId, &str)] = &[
    (InputId::South, "controllers/switchpro/press_east.svg"),
    (InputId::East, "controllers/switchpro/press_south.svg"),
    (InputId::North, "controllers/switchpro/press_west.svg"),
    (InputId::West, "controllers/switchpro/press_north.svg"),
    (InputId::DpadUp, "controllers/switchpro/press_dpad_up.svg"),
    (
        InputId::DpadDown,
        "controllers/switchpro/press_dpad_down.svg",
    ),
    (
        InputId::DpadLeft,
        "controllers/switchpro/press_dpad_left.svg",
    ),
    (
        InputId::DpadRight,
        "controllers/switchpro/press_dpad_right.svg",
    ),
    (InputId::L1, "controllers/switchpro/press_l1.svg"),
    (InputId::R1, "controllers/switchpro/press_r1.svg"),
    (InputId::L2, "controllers/switchpro/press_l2.svg"),
    (InputId::R2, "controllers/switchpro/press_r2.svg"),
    (InputId::L3, "controllers/switchpro/press_l3.svg"),
    (InputId::R3, "controllers/switchpro/press_r3.svg"),
    (InputId::Back, "controllers/switchpro/press_back.svg"),
    (InputId::Start, "controllers/switchpro/press_start.svg"),
    (InputId::Guide, "controllers/switchpro/press_guide.svg"),
    (InputId::Capture, "controllers/switchpro/press_capture.svg"),
    (InputId::C, "controllers/switchpro/press_c.svg"),
    (InputId::GL, "controllers/switchpro/press_gl.svg"),
    (InputId::GR, "controllers/switchpro/press_gr.svg"),
];

const JOYCON_LEFT_PRESSES: &[(InputId, &str)] = &[
    (InputId::DpadUp, "controllers/joycon_left/press_dpad_up.svg"),
    (
        InputId::DpadDown,
        "controllers/joycon_left/press_dpad_down.svg",
    ),
    (
        InputId::DpadLeft,
        "controllers/joycon_left/press_dpad_left.svg",
    ),
    (
        InputId::DpadRight,
        "controllers/joycon_left/press_dpad_right.svg",
    ),
    (InputId::L1, "controllers/joycon_left/press_l1.svg"),
    (InputId::L2, "controllers/joycon_left/press_l2.svg"),
    (InputId::L3, "controllers/joycon_left/press_l3.svg"),
    (InputId::Back, "controllers/joycon_left/press_back.svg"),
    (
        InputId::Capture,
        "controllers/joycon_left/press_capture.svg",
    ),
    (InputId::SlLeft, "controllers/joycon_left/press_sl_left.svg"),
    (InputId::SrLeft, "controllers/joycon_left/press_sr_left.svg"),
];

const JOYCON_RIGHT_PRESSES: &[(InputId, &str)] = &[
    (InputId::South, "controllers/joycon_right/press_east.svg"),
    (InputId::East, "controllers/joycon_right/press_south.svg"),
    (InputId::North, "controllers/joycon_right/press_west.svg"),
    (InputId::West, "controllers/joycon_right/press_north.svg"),
    (InputId::R1, "controllers/joycon_right/press_r1.svg"),
    (InputId::R2, "controllers/joycon_right/press_r2.svg"),
    (InputId::R3, "controllers/joycon_right/press_r3.svg"),
    (InputId::Start, "controllers/joycon_right/press_start.svg"),
    (InputId::Guide, "controllers/joycon_right/press_guide.svg"),
    (InputId::C, "controllers/joycon_right/press_c.svg"),
    (
        InputId::SrRight,
        "controllers/joycon_right/press_sr_right.svg",
    ),
    (
        InputId::SlRight,
        "controllers/joycon_right/press_sl_right.svg",
    ),
];

const STEAM_PRESSES: &[(InputId, &str)] = &[
    (InputId::Back, "controllers/steam/press_back.svg"),
    (InputId::C, "controllers/steam/press_c.svg"),
    (InputId::DpadDown, "controllers/steam/press_dpad_down.svg"),
    (InputId::DpadLeft, "controllers/steam/press_dpad_left.svg"),
    (InputId::DpadRight, "controllers/steam/press_dpad_right.svg"),
    (InputId::DpadUp, "controllers/steam/press_dpad_up.svg"),
    (InputId::East, "controllers/steam/press_east.svg"),
    (InputId::Guide, "controllers/steam/press_guide.svg"),
    (InputId::L1, "controllers/steam/press_l1.svg"),
    (InputId::L2, "controllers/steam/press_l2.svg"),
    (InputId::L3, "controllers/steam/press_l3.svg"),
    (InputId::GL, "controllers/steam/press_l4.svg"),
    (InputId::L5, "controllers/steam/press_l5.svg"),
    (InputId::LeftPad, "controllers/steam/press_left_pad.svg"),
    (InputId::North, "controllers/steam/press_north.svg"),
    (InputId::R1, "controllers/steam/press_r1.svg"),
    (InputId::R2, "controllers/steam/press_r2.svg"),
    (InputId::R3, "controllers/steam/press_r3.svg"),
    (InputId::GR, "controllers/steam/press_r4.svg"),
    (InputId::R5, "controllers/steam/press_r5.svg"),
    (InputId::RightPad, "controllers/steam/press_right_pad.svg"),
    (InputId::South, "controllers/steam/press_south.svg"),
    (InputId::Start, "controllers/steam/press_start.svg"),
    (InputId::West, "controllers/steam/press_west.svg"),
];

const STEAM_2015_PRESSES: &[(InputId, &str)] = &[
    (InputId::Back, "controllers/steam2015/press_back.svg"),
    (
        InputId::DpadDown,
        "controllers/steam2015/press_dpad_down.svg",
    ),
    (
        InputId::DpadLeft,
        "controllers/steam2015/press_dpad_left.svg",
    ),
    (
        InputId::DpadRight,
        "controllers/steam2015/press_dpad_right.svg",
    ),
    (InputId::DpadUp, "controllers/steam2015/press_dpad_up.svg"),
    (InputId::East, "controllers/steam2015/press_east.svg"),
    (InputId::GL, "controllers/steam2015/press_gl.svg"),
    (InputId::GR, "controllers/steam2015/press_gr.svg"),
    (InputId::Guide, "controllers/steam2015/press_guide.svg"),
    (InputId::L1, "controllers/steam2015/press_l1.svg"),
    (InputId::L2, "controllers/steam2015/press_l2.svg"),
    (InputId::L3, "controllers/steam2015/press_l3.svg"),
    (InputId::North, "controllers/steam2015/press_north.svg"),
    (InputId::R1, "controllers/steam2015/press_r1.svg"),
    (InputId::R2, "controllers/steam2015/press_r2.svg"),
    (InputId::R3, "controllers/steam2015/press_r3.svg"),
    (InputId::South, "controllers/steam2015/press_south.svg"),
    (InputId::Start, "controllers/steam2015/press_start.svg"),
    (InputId::West, "controllers/steam2015/press_west.svg"),
];

const PS4_PRESSES: &[(InputId, &str)] = &[
    (InputId::South, "controllers/dualshock4/press_south.svg"),
    (InputId::East, "controllers/dualshock4/press_east.svg"),
    (InputId::North, "controllers/dualshock4/press_north.svg"),
    (InputId::West, "controllers/dualshock4/press_west.svg"),
    (InputId::DpadUp, "controllers/dualshock4/press_dpad_up.svg"),
    (
        InputId::DpadDown,
        "controllers/dualshock4/press_dpad_down.svg",
    ),
    (
        InputId::DpadLeft,
        "controllers/dualshock4/press_dpad_left.svg",
    ),
    (
        InputId::DpadRight,
        "controllers/dualshock4/press_dpad_right.svg",
    ),
    (InputId::L1, "controllers/dualshock4/press_l1.svg"),
    (InputId::R1, "controllers/dualshock4/press_r1.svg"),
    (InputId::L2, "controllers/dualshock4/press_l2.svg"),
    (InputId::R2, "controllers/dualshock4/press_r2.svg"),
    (InputId::L3, "controllers/dualshock4/press_l3.svg"),
    (InputId::R3, "controllers/dualshock4/press_r3.svg"),
    (InputId::Back, "controllers/dualshock4/press_back.svg"),
    (InputId::Start, "controllers/dualshock4/press_start.svg"),
    (InputId::Guide, "controllers/dualshock4/press_guide.svg"),
    (
        InputId::Touchpad,
        "controllers/dualshock4/press_touchpad.svg",
    ),
];

const PS4: DiagramArt = DiagramArt {
    base: "controllers/dualshock4/base.svg",
    knob_left: Some("controllers/dualshock4/knob_left.svg"),
    knob_right: Some("controllers/dualshock4/knob_right.svg"),
    view_width: 1050.0,
    view_height: 660.0,
    stick_travel: 10.0,
    presses: PS4_PRESSES,
};

const PS5: DiagramArt = DiagramArt {
    base: "controllers/dualsense/base.svg",
    knob_left: Some("controllers/dualsense/knob_left.svg"),
    knob_right: Some("controllers/dualsense/knob_right.svg"),
    view_width: 1050.0,
    view_height: 660.0,
    stick_travel: 10.0,
    presses: PS5_PRESSES,
};

const XBOX: DiagramArt = DiagramArt {
    base: "controllers/xbox/base.svg",
    knob_left: Some("controllers/xbox/knob_left.svg"),
    knob_right: Some("controllers/xbox/knob_right.svg"),
    view_width: 1050.0,
    view_height: 660.0,
    stick_travel: 10.0,
    presses: XBOX_PRESSES,
};

const SWITCH_PRO: DiagramArt = DiagramArt {
    base: "controllers/switchpro/base.svg",
    knob_left: Some("controllers/switchpro/knob_left.svg"),
    knob_right: Some("controllers/switchpro/knob_right.svg"),
    view_width: 1050.0,
    view_height: 660.0,
    stick_travel: 10.0,
    presses: SWITCH_PRESSES,
};

const JOYCON_LEFT: DiagramArt = DiagramArt {
    base: "controllers/joycon_left/base.svg",
    knob_left: Some("controllers/joycon_left/knob_left.svg"),
    knob_right: None,
    view_width: 370.0,
    view_height: 660.0,
    stick_travel: 8.0,
    presses: JOYCON_LEFT_PRESSES,
};

const JOYCON_RIGHT: DiagramArt = DiagramArt {
    base: "controllers/joycon_right/base.svg",
    knob_left: None,
    knob_right: Some("controllers/joycon_right/knob_right.svg"),
    view_width: 370.0,
    view_height: 660.0,
    stick_travel: 8.0,
    presses: JOYCON_RIGHT_PRESSES,
};

const STEAM: DiagramArt = DiagramArt {
    base: "controllers/steam/base.svg",
    knob_left: Some("controllers/steam/knob_left.svg"),
    knob_right: Some("controllers/steam/knob_right.svg"),
    view_width: 1050.0,
    view_height: 660.0,
    stick_travel: 10.0,
    presses: STEAM_PRESSES,
};

const STEAM_2015: DiagramArt = DiagramArt {
    base: "controllers/steam2015/base.svg",
    knob_left: Some("controllers/steam2015/knob_left.svg"),
    knob_right: None,
    view_width: 1050.0,
    view_height: 660.0,
    stick_travel: 10.0,
    presses: STEAM_2015_PRESSES,
};

/// The pictures of a controller, from left to right.
pub(crate) fn diagrams(kind: ControllerKind) -> &'static [DiagramArt] {
    match kind {
        ControllerKind::Ps5 => &[PS5],
        ControllerKind::Ps4 => &[PS4],
        ControllerKind::Xbox | ControllerKind::Generic => &[XBOX],
        ControllerKind::Switch2Pro => &[SWITCH_PRO],
        ControllerKind::Switch2JoyConLeft => &[JOYCON_LEFT],
        ControllerKind::Switch2JoyConRight => &[JOYCON_RIGHT],
        ControllerKind::Switch2JoyConPair => &[JOYCON_LEFT, JOYCON_RIGHT],
        ControllerKind::Steam => &[STEAM],
        ControllerKind::Steam2015 => &[STEAM_2015],
    }
}

/// Every embedded diagram file, for tests.
#[cfg(test)]
pub(crate) const ALL_ART: &[&str] = &[
    "controllers/dualsense/base.svg",
    "controllers/dualshock4/base.svg",
    "controllers/dualshock4/knob_left.svg",
    "controllers/dualshock4/knob_right.svg",
    "controllers/dualshock4/press_south.svg",
    "controllers/dualshock4/press_east.svg",
    "controllers/dualshock4/press_north.svg",
    "controllers/dualshock4/press_west.svg",
    "controllers/dualshock4/press_dpad_up.svg",
    "controllers/dualshock4/press_dpad_down.svg",
    "controllers/dualshock4/press_dpad_left.svg",
    "controllers/dualshock4/press_dpad_right.svg",
    "controllers/dualshock4/press_l1.svg",
    "controllers/dualshock4/press_r1.svg",
    "controllers/dualshock4/press_l2.svg",
    "controllers/dualshock4/press_r2.svg",
    "controllers/dualshock4/press_l3.svg",
    "controllers/dualshock4/press_r3.svg",
    "controllers/dualshock4/press_back.svg",
    "controllers/dualshock4/press_start.svg",
    "controllers/dualshock4/press_guide.svg",
    "controllers/dualshock4/press_touchpad.svg",
    "controllers/dualsense/knob_left.svg",
    "controllers/dualsense/knob_right.svg",
    "controllers/dualsense/press_back.svg",
    "controllers/dualsense/press_dpad_down.svg",
    "controllers/dualsense/press_dpad_left.svg",
    "controllers/dualsense/press_dpad_right.svg",
    "controllers/dualsense/press_dpad_up.svg",
    "controllers/dualsense/press_east.svg",
    "controllers/dualsense/press_guide.svg",
    "controllers/dualsense/press_l1.svg",
    "controllers/dualsense/press_l2.svg",
    "controllers/dualsense/press_l3.svg",
    "controllers/dualsense/press_mute.svg",
    "controllers/dualsense/press_north.svg",
    "controllers/dualsense/press_r1.svg",
    "controllers/dualsense/press_r2.svg",
    "controllers/dualsense/press_r3.svg",
    "controllers/dualsense/press_south.svg",
    "controllers/dualsense/press_start.svg",
    "controllers/dualsense/press_touchpad.svg",
    "controllers/dualsense/press_west.svg",
    "controllers/joycon_left/base.svg",
    "controllers/joycon_left/knob_left.svg",
    "controllers/joycon_left/press_back.svg",
    "controllers/joycon_left/press_capture.svg",
    "controllers/joycon_left/press_dpad_down.svg",
    "controllers/joycon_left/press_dpad_left.svg",
    "controllers/joycon_left/press_dpad_right.svg",
    "controllers/joycon_left/press_dpad_up.svg",
    "controllers/joycon_left/press_l1.svg",
    "controllers/joycon_left/press_l2.svg",
    "controllers/joycon_left/press_l3.svg",
    "controllers/joycon_left/press_sl_left.svg",
    "controllers/joycon_left/press_sr_left.svg",
    "controllers/joycon_right/base.svg",
    "controllers/joycon_right/knob_right.svg",
    "controllers/joycon_right/press_c.svg",
    "controllers/joycon_right/press_east.svg",
    "controllers/joycon_right/press_guide.svg",
    "controllers/joycon_right/press_north.svg",
    "controllers/joycon_right/press_r1.svg",
    "controllers/joycon_right/press_r2.svg",
    "controllers/joycon_right/press_r3.svg",
    "controllers/joycon_right/press_sl_right.svg",
    "controllers/joycon_right/press_south.svg",
    "controllers/joycon_right/press_sr_right.svg",
    "controllers/joycon_right/press_start.svg",
    "controllers/joycon_right/press_west.svg",
    "controllers/steam/base.svg",
    "controllers/steam/knob_left.svg",
    "controllers/steam/knob_right.svg",
    "controllers/steam/press_back.svg",
    "controllers/steam/press_c.svg",
    "controllers/steam/press_dpad_down.svg",
    "controllers/steam/press_dpad_left.svg",
    "controllers/steam/press_dpad_right.svg",
    "controllers/steam/press_dpad_up.svg",
    "controllers/steam/press_east.svg",
    "controllers/steam/press_guide.svg",
    "controllers/steam/press_l1.svg",
    "controllers/steam/press_l2.svg",
    "controllers/steam/press_l3.svg",
    "controllers/steam/press_l4.svg",
    "controllers/steam/press_l5.svg",
    "controllers/steam/press_left_pad.svg",
    "controllers/steam/press_north.svg",
    "controllers/steam/press_r1.svg",
    "controllers/steam/press_r2.svg",
    "controllers/steam/press_r3.svg",
    "controllers/steam/press_r4.svg",
    "controllers/steam/press_r5.svg",
    "controllers/steam/press_right_pad.svg",
    "controllers/steam/press_south.svg",
    "controllers/steam/press_start.svg",
    "controllers/steam/press_west.svg",
    "controllers/steam2015/base.svg",
    "controllers/steam2015/knob_left.svg",
    "controllers/steam2015/press_back.svg",
    "controllers/steam2015/press_dpad_down.svg",
    "controllers/steam2015/press_dpad_left.svg",
    "controllers/steam2015/press_dpad_right.svg",
    "controllers/steam2015/press_dpad_up.svg",
    "controllers/steam2015/press_east.svg",
    "controllers/steam2015/press_gl.svg",
    "controllers/steam2015/press_gr.svg",
    "controllers/steam2015/press_guide.svg",
    "controllers/steam2015/press_l1.svg",
    "controllers/steam2015/press_l2.svg",
    "controllers/steam2015/press_l3.svg",
    "controllers/steam2015/press_north.svg",
    "controllers/steam2015/press_r1.svg",
    "controllers/steam2015/press_r2.svg",
    "controllers/steam2015/press_r3.svg",
    "controllers/steam2015/press_south.svg",
    "controllers/steam2015/press_start.svg",
    "controllers/steam2015/press_west.svg",
    "controllers/switchpro/base.svg",
    "controllers/switchpro/knob_left.svg",
    "controllers/switchpro/knob_right.svg",
    "controllers/switchpro/press_back.svg",
    "controllers/switchpro/press_c.svg",
    "controllers/switchpro/press_capture.svg",
    "controllers/switchpro/press_dpad_down.svg",
    "controllers/switchpro/press_dpad_left.svg",
    "controllers/switchpro/press_dpad_right.svg",
    "controllers/switchpro/press_dpad_up.svg",
    "controllers/switchpro/press_east.svg",
    "controllers/switchpro/press_gl.svg",
    "controllers/switchpro/press_gr.svg",
    "controllers/switchpro/press_guide.svg",
    "controllers/switchpro/press_l1.svg",
    "controllers/switchpro/press_l2.svg",
    "controllers/switchpro/press_l3.svg",
    "controllers/switchpro/press_north.svg",
    "controllers/switchpro/press_r1.svg",
    "controllers/switchpro/press_r2.svg",
    "controllers/switchpro/press_r3.svg",
    "controllers/switchpro/press_south.svg",
    "controllers/switchpro/press_start.svg",
    "controllers/switchpro/press_west.svg",
    "controllers/xbox/base.svg",
    "controllers/xbox/knob_left.svg",
    "controllers/xbox/knob_right.svg",
    "controllers/xbox/press_back.svg",
    "controllers/xbox/press_capture.svg",
    "controllers/xbox/press_dpad_down.svg",
    "controllers/xbox/press_dpad_left.svg",
    "controllers/xbox/press_dpad_right.svg",
    "controllers/xbox/press_dpad_up.svg",
    "controllers/xbox/press_east.svg",
    "controllers/xbox/press_guide.svg",
    "controllers/xbox/press_l1.svg",
    "controllers/xbox/press_l2.svg",
    "controllers/xbox/press_l3.svg",
    "controllers/xbox/press_north.svg",
    "controllers/xbox/press_r1.svg",
    "controllers/xbox/press_r2.svg",
    "controllers/xbox/press_r3.svg",
    "controllers/xbox/press_south.svg",
    "controllers/xbox/press_start.svg",
    "controllers/xbox/press_west.svg",
];

pub fn art_bytes(path: &str) -> Option<&'static [u8]> {
    match path {
        "controllers/dualshock4/base.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/base.svg"
        )),
        "controllers/dualshock4/knob_left.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/knob_left.svg"
        )),
        "controllers/dualshock4/knob_right.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/knob_right.svg"
        )),
        "controllers/dualshock4/press_south.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_south.svg"
        )),
        "controllers/dualshock4/press_east.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_east.svg"
        )),
        "controllers/dualshock4/press_north.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_north.svg"
        )),
        "controllers/dualshock4/press_west.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_west.svg"
        )),
        "controllers/dualshock4/press_dpad_up.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_dpad_up.svg"
        )),
        "controllers/dualshock4/press_dpad_down.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_dpad_down.svg"
        )),
        "controllers/dualshock4/press_dpad_left.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_dpad_left.svg"
        )),
        "controllers/dualshock4/press_dpad_right.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_dpad_right.svg"
        )),
        "controllers/dualshock4/press_l1.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_l1.svg"
        )),
        "controllers/dualshock4/press_r1.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_r1.svg"
        )),
        "controllers/dualshock4/press_l2.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_l2.svg"
        )),
        "controllers/dualshock4/press_r2.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_r2.svg"
        )),
        "controllers/dualshock4/press_l3.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_l3.svg"
        )),
        "controllers/dualshock4/press_r3.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_r3.svg"
        )),
        "controllers/dualshock4/press_back.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_back.svg"
        )),
        "controllers/dualshock4/press_start.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_start.svg"
        )),
        "controllers/dualshock4/press_guide.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_guide.svg"
        )),
        "controllers/dualshock4/press_touchpad.svg" => Some(include_bytes!(
            "../../assets/controllers/dualshock4/press_touchpad.svg"
        )),
        "controllers/dualsense/base.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/base.svg"
        )),
        "controllers/dualsense/knob_left.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/knob_left.svg"
        )),
        "controllers/dualsense/knob_right.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/knob_right.svg"
        )),
        "controllers/dualsense/press_back.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_back.svg"
        )),
        "controllers/dualsense/press_dpad_down.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_dpad_down.svg"
        )),
        "controllers/dualsense/press_dpad_left.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_dpad_left.svg"
        )),
        "controllers/dualsense/press_dpad_right.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_dpad_right.svg"
        )),
        "controllers/dualsense/press_dpad_up.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_dpad_up.svg"
        )),
        "controllers/dualsense/press_east.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_east.svg"
        )),
        "controllers/dualsense/press_guide.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_guide.svg"
        )),
        "controllers/dualsense/press_l1.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_l1.svg"
        )),
        "controllers/dualsense/press_l2.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_l2.svg"
        )),
        "controllers/dualsense/press_l3.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_l3.svg"
        )),
        "controllers/dualsense/press_mute.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_mute.svg"
        )),
        "controllers/dualsense/press_north.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_north.svg"
        )),
        "controllers/dualsense/press_r1.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_r1.svg"
        )),
        "controllers/dualsense/press_r2.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_r2.svg"
        )),
        "controllers/dualsense/press_r3.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_r3.svg"
        )),
        "controllers/dualsense/press_south.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_south.svg"
        )),
        "controllers/dualsense/press_start.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_start.svg"
        )),
        "controllers/dualsense/press_touchpad.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_touchpad.svg"
        )),
        "controllers/dualsense/press_west.svg" => Some(include_bytes!(
            "../../assets/controllers/dualsense/press_west.svg"
        )),
        "controllers/joycon_left/base.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/base.svg"
        )),
        "controllers/joycon_left/knob_left.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/knob_left.svg"
        )),
        "controllers/joycon_left/press_back.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_back.svg"
        )),
        "controllers/joycon_left/press_capture.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_capture.svg"
        )),
        "controllers/joycon_left/press_dpad_down.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_dpad_down.svg"
        )),
        "controllers/joycon_left/press_dpad_left.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_dpad_left.svg"
        )),
        "controllers/joycon_left/press_dpad_right.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_dpad_right.svg"
        )),
        "controllers/joycon_left/press_dpad_up.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_dpad_up.svg"
        )),
        "controllers/joycon_left/press_l1.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_l1.svg"
        )),
        "controllers/joycon_left/press_l2.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_l2.svg"
        )),
        "controllers/joycon_left/press_l3.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_l3.svg"
        )),
        "controllers/joycon_left/press_sl_left.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_sl_left.svg"
        )),
        "controllers/joycon_left/press_sr_left.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_left/press_sr_left.svg"
        )),
        "controllers/joycon_right/base.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/base.svg"
        )),
        "controllers/joycon_right/knob_right.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/knob_right.svg"
        )),
        "controllers/joycon_right/press_c.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_c.svg"
        )),
        "controllers/joycon_right/press_east.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_east.svg"
        )),
        "controllers/joycon_right/press_guide.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_guide.svg"
        )),
        "controllers/joycon_right/press_north.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_north.svg"
        )),
        "controllers/joycon_right/press_r1.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_r1.svg"
        )),
        "controllers/joycon_right/press_r2.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_r2.svg"
        )),
        "controllers/joycon_right/press_r3.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_r3.svg"
        )),
        "controllers/joycon_right/press_sl_right.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_sl_right.svg"
        )),
        "controllers/joycon_right/press_south.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_south.svg"
        )),
        "controllers/joycon_right/press_sr_right.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_sr_right.svg"
        )),
        "controllers/joycon_right/press_start.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_start.svg"
        )),
        "controllers/joycon_right/press_west.svg" => Some(include_bytes!(
            "../../assets/controllers/joycon_right/press_west.svg"
        )),
        "controllers/switchpro/base.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/base.svg"
        )),
        "controllers/switchpro/knob_left.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/knob_left.svg"
        )),
        "controllers/switchpro/knob_right.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/knob_right.svg"
        )),
        "controllers/switchpro/press_back.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_back.svg"
        )),
        "controllers/switchpro/press_c.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_c.svg"
        )),
        "controllers/switchpro/press_capture.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_capture.svg"
        )),
        "controllers/switchpro/press_dpad_down.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_dpad_down.svg"
        )),
        "controllers/switchpro/press_dpad_left.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_dpad_left.svg"
        )),
        "controllers/switchpro/press_dpad_right.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_dpad_right.svg"
        )),
        "controllers/switchpro/press_dpad_up.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_dpad_up.svg"
        )),
        "controllers/switchpro/press_east.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_east.svg"
        )),
        "controllers/switchpro/press_gl.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_gl.svg"
        )),
        "controllers/switchpro/press_gr.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_gr.svg"
        )),
        "controllers/switchpro/press_guide.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_guide.svg"
        )),
        "controllers/switchpro/press_l1.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_l1.svg"
        )),
        "controllers/switchpro/press_l2.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_l2.svg"
        )),
        "controllers/switchpro/press_l3.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_l3.svg"
        )),
        "controllers/switchpro/press_north.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_north.svg"
        )),
        "controllers/switchpro/press_r1.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_r1.svg"
        )),
        "controllers/switchpro/press_r2.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_r2.svg"
        )),
        "controllers/switchpro/press_r3.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_r3.svg"
        )),
        "controllers/switchpro/press_south.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_south.svg"
        )),
        "controllers/switchpro/press_start.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_start.svg"
        )),
        "controllers/switchpro/press_west.svg" => Some(include_bytes!(
            "../../assets/controllers/switchpro/press_west.svg"
        )),
        "controllers/xbox/base.svg" => {
            Some(include_bytes!("../../assets/controllers/xbox/base.svg"))
        }
        "controllers/xbox/knob_left.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/knob_left.svg"
        )),
        "controllers/xbox/knob_right.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/knob_right.svg"
        )),
        "controllers/xbox/press_back.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_back.svg"
        )),
        "controllers/xbox/press_capture.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_capture.svg"
        )),
        "controllers/xbox/press_dpad_down.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_dpad_down.svg"
        )),
        "controllers/xbox/press_dpad_left.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_dpad_left.svg"
        )),
        "controllers/xbox/press_dpad_right.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_dpad_right.svg"
        )),
        "controllers/xbox/press_dpad_up.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_dpad_up.svg"
        )),
        "controllers/xbox/press_east.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_east.svg"
        )),
        "controllers/xbox/press_guide.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_guide.svg"
        )),
        "controllers/xbox/press_l1.svg" => {
            Some(include_bytes!("../../assets/controllers/xbox/press_l1.svg"))
        }
        "controllers/xbox/press_l2.svg" => {
            Some(include_bytes!("../../assets/controllers/xbox/press_l2.svg"))
        }
        "controllers/xbox/press_l3.svg" => {
            Some(include_bytes!("../../assets/controllers/xbox/press_l3.svg"))
        }
        "controllers/xbox/press_north.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_north.svg"
        )),
        "controllers/xbox/press_r1.svg" => {
            Some(include_bytes!("../../assets/controllers/xbox/press_r1.svg"))
        }
        "controllers/xbox/press_r2.svg" => {
            Some(include_bytes!("../../assets/controllers/xbox/press_r2.svg"))
        }
        "controllers/xbox/press_r3.svg" => {
            Some(include_bytes!("../../assets/controllers/xbox/press_r3.svg"))
        }
        "controllers/xbox/press_south.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_south.svg"
        )),
        "controllers/xbox/press_start.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_start.svg"
        )),
        "controllers/xbox/press_west.svg" => Some(include_bytes!(
            "../../assets/controllers/xbox/press_west.svg"
        )),
        "controllers/steam/base.svg" => {
            Some(include_bytes!("../../assets/controllers/steam/base.svg"))
        }
        "controllers/steam/knob_left.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/knob_left.svg"
        )),
        "controllers/steam/knob_right.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/knob_right.svg"
        )),
        "controllers/steam/press_back.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_back.svg"
        )),
        "controllers/steam/press_c.svg" => {
            Some(include_bytes!("../../assets/controllers/steam/press_c.svg"))
        }
        "controllers/steam/press_dpad_down.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_dpad_down.svg"
        )),
        "controllers/steam/press_dpad_left.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_dpad_left.svg"
        )),
        "controllers/steam/press_dpad_right.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_dpad_right.svg"
        )),
        "controllers/steam/press_dpad_up.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_dpad_up.svg"
        )),
        "controllers/steam/press_east.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_east.svg"
        )),
        "controllers/steam/press_guide.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_guide.svg"
        )),
        "controllers/steam/press_l1.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_l1.svg"
        )),
        "controllers/steam/press_l2.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_l2.svg"
        )),
        "controllers/steam/press_l3.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_l3.svg"
        )),
        "controllers/steam/press_l4.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_l4.svg"
        )),
        "controllers/steam/press_l5.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_l5.svg"
        )),
        "controllers/steam/press_left_pad.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_left_pad.svg"
        )),
        "controllers/steam/press_north.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_north.svg"
        )),
        "controllers/steam/press_r1.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_r1.svg"
        )),
        "controllers/steam/press_r2.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_r2.svg"
        )),
        "controllers/steam/press_r3.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_r3.svg"
        )),
        "controllers/steam/press_r4.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_r4.svg"
        )),
        "controllers/steam/press_r5.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_r5.svg"
        )),
        "controllers/steam/press_right_pad.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_right_pad.svg"
        )),
        "controllers/steam/press_south.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_south.svg"
        )),
        "controllers/steam/press_start.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_start.svg"
        )),
        "controllers/steam/press_west.svg" => Some(include_bytes!(
            "../../assets/controllers/steam/press_west.svg"
        )),
        "controllers/steam2015/base.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/base.svg"
        )),
        "controllers/steam2015/knob_left.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/knob_left.svg"
        )),
        "controllers/steam2015/press_back.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_back.svg"
        )),
        "controllers/steam2015/press_dpad_down.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_dpad_down.svg"
        )),
        "controllers/steam2015/press_dpad_left.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_dpad_left.svg"
        )),
        "controllers/steam2015/press_dpad_right.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_dpad_right.svg"
        )),
        "controllers/steam2015/press_dpad_up.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_dpad_up.svg"
        )),
        "controllers/steam2015/press_east.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_east.svg"
        )),
        "controllers/steam2015/press_gl.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_gl.svg"
        )),
        "controllers/steam2015/press_gr.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_gr.svg"
        )),
        "controllers/steam2015/press_guide.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_guide.svg"
        )),
        "controllers/steam2015/press_l1.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_l1.svg"
        )),
        "controllers/steam2015/press_l2.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_l2.svg"
        )),
        "controllers/steam2015/press_l3.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_l3.svg"
        )),
        "controllers/steam2015/press_north.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_north.svg"
        )),
        "controllers/steam2015/press_r1.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_r1.svg"
        )),
        "controllers/steam2015/press_r2.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_r2.svg"
        )),
        "controllers/steam2015/press_r3.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_r3.svg"
        )),
        "controllers/steam2015/press_south.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_south.svg"
        )),
        "controllers/steam2015/press_start.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_start.svg"
        )),
        "controllers/steam2015/press_west.svg" => Some(include_bytes!(
            "../../assets/controllers/steam2015/press_west.svg"
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AssetSource;

    #[test]
    fn every_controller_art_is_embedded() {
        let assets = crate::ui::assets::AppAssets::new(std::env::temp_dir());
        for path in ALL_ART {
            let bytes = assets.load(path).unwrap().expect("embedded controller art");
            assert!(
                bytes.windows(4).any(|w| w == b"<svg"),
                "{path} is not an SVG"
            );
        }
        assert!(art_bytes("controllers/missing.svg").is_none());
    }

    #[test]
    fn every_diagram_layer_and_press_exists() {
        for kind in [
            ControllerKind::Ps5,
            ControllerKind::Ps4,
            ControllerKind::Xbox,
            ControllerKind::Switch2Pro,
            ControllerKind::Switch2JoyConLeft,
            ControllerKind::Switch2JoyConRight,
            ControllerKind::Steam,
            ControllerKind::Steam2015,
        ] {
            let art = &diagrams(kind)[0];
            for path in [Some(art.base), art.knob_left, art.knob_right]
                .into_iter()
                .flatten()
                .chain(art.presses.iter().map(|(_, path)| *path))
            {
                assert!(ALL_ART.contains(&path), "{path} is not embedded");
            }
            // A Steam Controller has no part without a picture.
            if kind.is_steam() {
                for input in InputId::ALL.iter().filter(|input| input.present_on(kind)) {
                    assert!(
                        art.presses.iter().any(|(drawn, _)| drawn == input),
                        "{input:?}"
                    );
                }
            }
        }
    }
}
