//! Controller model, remapping profiles and the pure mapping rules.
//!
//! The model is canonical by physical position: `South` is the bottom face button (Xbox A,
//! PlayStation Cross, Nintendo B), `East` the right one, and so on. Labels adapt per controller.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerKind {
    Ps5,
    Ps4,
    Xbox,
    Switch2Pro,
    Switch2JoyConLeft,
    Switch2JoyConRight,
    /// A left and a right one used together.
    Switch2JoyConPair,
    /// The one from 2026, with two sticks and two square trackpads.
    Steam,
    /// The one from 2015, whose right trackpad stands in for a right stick.
    Steam2015,
    Generic,
}

impl ControllerKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Ps5 => "DualSense (PS5)",
            Self::Ps4 => "DualShock 4 (PS4)",
            Self::Xbox => "Xbox controller",
            Self::Switch2Pro => "Switch 2 Pro Controller",
            Self::Switch2JoyConLeft => "Joy-Con 2 (Left)",
            Self::Switch2JoyConRight => "Joy-Con 2 (Right)",
            Self::Switch2JoyConPair => "Joy-Con 2 pair",
            Self::Steam => "Steam Controller",
            Self::Steam2015 => "Steam Controller (2015)",
            Self::Generic => "Controller",
        }
    }

    pub fn is_switch(self) -> bool {
        matches!(
            self,
            Self::Switch2Pro
                | Self::Switch2JoyConLeft
                | Self::Switch2JoyConRight
                | Self::Switch2JoyConPair
        )
    }

    pub fn is_steam(self) -> bool {
        matches!(self, Self::Steam | Self::Steam2015)
    }

    /// The Joy-Con a single one is missing.
    pub fn other_half(self) -> Option<Self> {
        match self {
            Self::Switch2JoyConLeft => Some(Self::Switch2JoyConRight),
            Self::Switch2JoyConRight => Some(Self::Switch2JoyConLeft),
            _ => None,
        }
    }
}

/// Every physical input a supported controller can send.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputId {
    South,
    East,
    North,
    West,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    L1,
    R1,
    L2,
    R2,
    L3,
    R3,
    Back,
    Start,
    Guide,
    Capture,
    Mute,
    Touchpad,
    GL,
    GR,
    C,
    SlLeft,
    SrLeft,
    SlRight,
    SrRight,
    /// The lower two buttons on the back of a Steam Controller; the upper two are GL and GR.
    L5,
    R5,
    /// Pressing down a trackpad.
    LeftPad,
    RightPad,
}

/// The buttons a virtual Xbox 360 pad can present. Targets outside this list are invalid.
pub const PAD_TARGETS: [InputId; 17] = [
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
    InputId::L2,
    InputId::R2,
    InputId::L3,
    InputId::R3,
    InputId::Back,
    InputId::Start,
    InputId::Guide,
];

impl InputId {
    pub const ALL: [InputId; 31] = [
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
        InputId::L2,
        InputId::R2,
        InputId::L3,
        InputId::R3,
        InputId::Back,
        InputId::Start,
        InputId::Guide,
        InputId::Capture,
        InputId::Mute,
        InputId::Touchpad,
        InputId::GL,
        InputId::GR,
        InputId::C,
        InputId::SlLeft,
        InputId::SrLeft,
        InputId::SlRight,
        InputId::SrRight,
        InputId::L5,
        InputId::R5,
        InputId::LeftPad,
        InputId::RightPad,
    ];

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|input| *input == self)
            .unwrap_or(0)
    }

    pub fn bit(self) -> u32 {
        1u32 << self.index()
    }

    pub fn is_pad_target(self) -> bool {
        PAD_TARGETS.contains(&self)
    }

    /// True for inputs only some controller families have; the diagram hides them elsewhere.
    pub fn present_on(self, kind: ControllerKind) -> bool {
        match self {
            // Linux does not pass these two on.
            Self::Mute => kind == ControllerKind::Ps5 && !cfg!(target_os = "linux"),
            Self::Touchpad => {
                matches!(kind, ControllerKind::Ps5 | ControllerKind::Ps4)
                    && !cfg!(target_os = "linux")
            }
            // Windows and Linux never report the Xbox Share button.
            Self::Capture => kind.is_switch() && kind != ControllerKind::Switch2JoyConRight,
            Self::GL | Self::GR => kind == ControllerKind::Switch2Pro || kind.is_steam(),
            Self::L5 | Self::R5 | Self::LeftPad | Self::RightPad => kind == ControllerKind::Steam,
            Self::C => matches!(
                kind,
                ControllerKind::Steam
                    | ControllerKind::Switch2Pro
                    | ControllerKind::Switch2JoyConRight
                    | ControllerKind::Switch2JoyConPair
            ),
            // A single Joy-Con only has its own half of the buttons.
            Self::South
            | Self::East
            | Self::North
            | Self::West
            | Self::R1
            | Self::R2
            | Self::R3
            | Self::Start
            | Self::Guide => kind != ControllerKind::Switch2JoyConLeft,
            Self::DpadUp
            | Self::DpadDown
            | Self::DpadLeft
            | Self::DpadRight
            | Self::L1
            | Self::L2
            | Self::L3
            | Self::Back => kind != ControllerKind::Switch2JoyConRight,
            Self::SlLeft | Self::SrLeft => matches!(
                kind,
                ControllerKind::Switch2JoyConLeft | ControllerKind::Switch2JoyConPair
            ),
            Self::SlRight | Self::SrRight => matches!(
                kind,
                ControllerKind::Switch2JoyConRight | ControllerKind::Switch2JoyConPair
            ),
        }
    }

    /// Label on the controller the user is holding (Cross/A/B, Create/View/Minus, ...).
    pub fn label(self, kind: ControllerKind) -> &'static str {
        use InputId::*;
        match (kind, self) {
            (ControllerKind::Ps4, Back) => "Share",
            (ControllerKind::Ps4, _) => self.label(ControllerKind::Ps5),
            (ControllerKind::Ps5, South) => "Cross",
            (ControllerKind::Ps5, East) => "Circle",
            (ControllerKind::Ps5, North) => "Triangle",
            (ControllerKind::Ps5, West) => "Square",
            (ControllerKind::Ps5, Back) => "Create",
            (ControllerKind::Ps5, Start) => "Options",
            (ControllerKind::Ps5, Guide) => "PS",
            (ControllerKind::Ps5, Capture) => "Share",
            (ControllerKind::Xbox | ControllerKind::Generic, South) => "A",
            (ControllerKind::Xbox | ControllerKind::Generic, East) => "B",
            (ControllerKind::Xbox | ControllerKind::Generic, North) => "Y",
            (ControllerKind::Xbox | ControllerKind::Generic, West) => "X",
            (ControllerKind::Xbox | ControllerKind::Generic, L1) => "LB",
            (ControllerKind::Xbox | ControllerKind::Generic, R1) => "RB",
            (ControllerKind::Xbox | ControllerKind::Generic, L2) => "LT",
            (ControllerKind::Xbox | ControllerKind::Generic, R2) => "RT",
            (ControllerKind::Xbox, Back) => "View",
            (ControllerKind::Xbox, Start) => "Menu",
            (ControllerKind::Xbox, Guide) => "Xbox",
            (ControllerKind::Xbox, Capture) => "Share",
            (k, South) if k.is_steam() => "A",
            (k, East) if k.is_steam() => "B",
            (k, North) if k.is_steam() => "Y",
            (k, West) if k.is_steam() => "X",
            (k, Guide) if k.is_steam() => "Steam",
            (ControllerKind::Steam, Back) => "View",
            (ControllerKind::Steam, Start) => "Menu",
            (ControllerKind::Steam, C) => "Quick Access",
            (ControllerKind::Steam, GL) => "L4",
            (ControllerKind::Steam, GR) => "R4",
            (ControllerKind::Steam2015, L1) => "LB",
            (ControllerKind::Steam2015, R1) => "RB",
            (ControllerKind::Steam2015, L2) => "LT",
            (ControllerKind::Steam2015, R2) => "RT",
            (ControllerKind::Steam2015, L3) => "Stick click",
            (ControllerKind::Steam2015, R3) => "Right trackpad click",
            (ControllerKind::Steam2015, DpadUp) => "Left trackpad Up",
            (ControllerKind::Steam2015, DpadDown) => "Left trackpad Down",
            (ControllerKind::Steam2015, DpadLeft) => "Left trackpad Left",
            (ControllerKind::Steam2015, DpadRight) => "Left trackpad Right",
            (ControllerKind::Steam2015, GL) => "Left grip",
            (ControllerKind::Steam2015, GR) => "Right grip",
            (k, South) if k.is_switch() => "A",
            (k, East) if k.is_switch() => "B",
            (k, North) if k.is_switch() => "Y",
            (k, West) if k.is_switch() => "X",
            (k, Back) if k.is_switch() => "Minus",
            (k, Start) if k.is_switch() => "Plus",
            (k, Guide) if k.is_switch() => "Home",
            (_, DpadUp) => "D-pad Up",
            (_, DpadDown) => "D-pad Down",
            (_, DpadLeft) => "D-pad Left",
            (_, DpadRight) => "D-pad Right",
            (k, L1) if k.is_switch() => "L",
            (k, R1) if k.is_switch() => "R",
            (k, L2) if k.is_switch() => "ZL",
            (k, R2) if k.is_switch() => "ZR",
            (_, L1) => "L1",
            (_, R1) => "R1",
            (_, L2) => "L2",
            (_, R2) => "R2",
            (_, L3) => "L3",
            (_, R3) => "R3",
            (_, Back) => "Back",
            (_, Start) => "Start",
            (_, Guide) => "Guide",
            (_, Capture) => "Capture",
            (_, Mute) => "Mute",
            (_, Touchpad) => "Touchpad",
            (_, GL) => "GL paddle",
            (_, GR) => "GR paddle",
            (_, C) => "C button",
            (_, SlLeft) => "SL (left rail)",
            (_, SrLeft) => "SR (left rail)",
            (_, SlRight) => "SL (right rail)",
            (_, SrRight) => "SR (right rail)",
            (_, L5) => "L5",
            (_, R5) => "R5",
            (_, LeftPad) => "Left trackpad click",
            (_, RightPad) => "Right trackpad click",
            _ => "Button",
        }
    }

    /// Group heading used by the mapping screen.
    pub fn group(self) -> &'static str {
        use InputId::*;
        match self {
            South | East | North | West => "Face buttons",
            DpadUp | DpadDown | DpadLeft | DpadRight => "D-pad",
            L1 | R1 | L2 | R2 => "Bumpers and triggers",
            L3 | R3 => "Stick clicks",
            Back | Start | Guide | Capture | Mute | Touchpad => "System buttons",
            GL | GR | C | SlLeft | SrLeft | SlRight | SrRight | L5 | R5 | LeftPad | RightPad => {
                "Extra buttons"
            }
        }
    }
}

/// Label for a target on the virtual Xbox 360 pad.
pub fn output_label(input: InputId) -> &'static str {
    use InputId::*;
    match input {
        South => "A",
        East => "B",
        North => "Y",
        West => "X",
        DpadUp => "D-pad Up",
        DpadDown => "D-pad Down",
        DpadLeft => "D-pad Left",
        DpadRight => "D-pad Right",
        L1 => "LB",
        R1 => "RB",
        L2 => "LT",
        R2 => "RT",
        L3 => "LS click",
        R3 => "RS click",
        Back => "View",
        Start => "Menu",
        Guide => "Guide",
        other => other.label(ControllerKind::Xbox),
    }
}

/// Keyboard keys that mappings can emit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Space,
    Enter,
    Escape,
    Tab,
    Backspace,
    Shift,
    Ctrl,
    Alt,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
}

impl Key {
    pub const ALL: [Key; 66] = [
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::H,
        Key::I,
        Key::J,
        Key::K,
        Key::L,
        Key::M,
        Key::N,
        Key::O,
        Key::P,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::U,
        Key::V,
        Key::W,
        Key::X,
        Key::Y,
        Key::Z,
        Key::Digit0,
        Key::Digit1,
        Key::Digit2,
        Key::Digit3,
        Key::Digit4,
        Key::Digit5,
        Key::Digit6,
        Key::Digit7,
        Key::Digit8,
        Key::Digit9,
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
        Key::F9,
        Key::F10,
        Key::F11,
        Key::F12,
        Key::Space,
        Key::Enter,
        Key::Escape,
        Key::Tab,
        Key::Backspace,
        Key::Shift,
        Key::Ctrl,
        Key::Alt,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Insert,
        Key::Delete,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Key::A => "A",
            Key::B => "B",
            Key::C => "C",
            Key::D => "D",
            Key::E => "E",
            Key::F => "F",
            Key::G => "G",
            Key::H => "H",
            Key::I => "I",
            Key::J => "J",
            Key::K => "K",
            Key::L => "L",
            Key::M => "M",
            Key::N => "N",
            Key::O => "O",
            Key::P => "P",
            Key::Q => "Q",
            Key::R => "R",
            Key::S => "S",
            Key::T => "T",
            Key::U => "U",
            Key::V => "V",
            Key::W => "W",
            Key::X => "X",
            Key::Y => "Y",
            Key::Z => "Z",
            Key::Digit0 => "0",
            Key::Digit1 => "1",
            Key::Digit2 => "2",
            Key::Digit3 => "3",
            Key::Digit4 => "4",
            Key::Digit5 => "5",
            Key::Digit6 => "6",
            Key::Digit7 => "7",
            Key::Digit8 => "8",
            Key::Digit9 => "9",
            Key::F1 => "F1",
            Key::F2 => "F2",
            Key::F3 => "F3",
            Key::F4 => "F4",
            Key::F5 => "F5",
            Key::F6 => "F6",
            Key::F7 => "F7",
            Key::F8 => "F8",
            Key::F9 => "F9",
            Key::F10 => "F10",
            Key::F11 => "F11",
            Key::F12 => "F12",
            Key::Space => "Space",
            Key::Enter => "Enter",
            Key::Escape => "Esc",
            Key::Tab => "Tab",
            Key::Backspace => "Backspace",
            Key::Shift => "Shift",
            Key::Ctrl => "Ctrl",
            Key::Alt => "Alt",
            Key::Up => "Up",
            Key::Down => "Down",
            Key::Left => "Left",
            Key::Right => "Right",
            Key::Home => "Home",
            Key::End => "End",
            Key::PageUp => "Page Up",
            Key::PageDown => "Page Down",
            Key::Insert => "Insert",
            Key::Delete => "Delete",
        }
    }
}

/// What pressing a physical input does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Target {
    Pad { button: InputId },
    Key { key: Key },
    Disabled,
}

impl Target {
    pub fn describe(self) -> String {
        match self {
            Self::Pad { button } => format!("Button · {}", output_label(button)),
            Self::Key { key } => format!("Key · {}", key.label()),
            Self::Disabled => "Not mapped".to_owned(),
        }
    }

    pub fn short(self) -> String {
        match self {
            Self::Pad { button } => output_label(button).to_owned(),
            Self::Key { key } => format!("Key {}", key.label()),
            Self::Disabled => "Not mapped".to_owned(),
        }
    }
}

/// The identity target for a physical input.
pub fn identity_target(input: InputId) -> Target {
    if input.is_pad_target() {
        Target::Pad { button: input }
    } else {
        Target::Disabled
    }
}

/// Where the mouse pointer motion comes from while mouse control is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseSource {
    LeftStick,
    Gyro,
    /// The stick for the long way and tilt for the last bit, both at once.
    Both,
}

impl MouseSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::LeftStick => "Left joystick",
            Self::Gyro => "Gyro",
            Self::Both => "Left joystick and gyro",
        }
    }

    pub fn uses_stick(self) -> bool {
        self != Self::Gyro
    }

    pub fn uses_tilt(self) -> bool {
        self != Self::LeftStick
    }
}

fn default_mouse_sensitivity() -> f32 {
    1.0
}

/// The slowest and fastest the mouse can be set to.
pub const MOUSE_SPEED: (f32, f32) = (0.2, 5.0);

/// `button` lets `source` steer the mouse, while held or until pressed again; the triggers become right/left click.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MouseControl {
    pub source: MouseSource,
    #[serde(default)]
    pub button: Option<InputId>,
    #[serde(default = "default_mouse_sensitivity")]
    pub sensitivity: f32,
    /// Tilting up moves the pointer down. The stick has its own switch with the other sticks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip_tilt: bool,
    /// One press starts it and the next one stops it, instead of holding the button.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub toggle: bool,
}

impl MouseControl {
    pub fn new(source: MouseSource) -> Self {
        Self {
            source,
            button: None,
            sensitivity: 1.0,
            flip_tilt: false,
            toggle: false,
        }
    }

    pub fn sensitivity(&self) -> f32 {
        if self.sensitivity.is_finite() {
            self.sensitivity.clamp(MOUSE_SPEED.0, MOUSE_SPEED.1)
        } else {
            1.0
        }
    }

    /// One press up or down: small steps while slow, larger ones from 300% on.
    pub fn step_sensitivity(&mut self, way: f32) {
        let now = self.sensitivity();
        let step = if now > 3.05 || (now > 2.95 && way > 0.0) {
            0.5
        } else {
            0.1
        };
        self.sensitivity =
            (((now + way * step) * 10.0).round() / 10.0).clamp(MOUSE_SPEED.0, MOUSE_SPEED.1);
    }
}

/// What leaning the controller does in games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TiltUse {
    /// Left and right on the left stick, like a wheel.
    Steer,
    /// The right stick, in every direction.
    Look,
}

/// The least and most degrees that can count as a full push of the stick.
pub const TILT_RANGE: (f32, f32) = (15.0, 60.0);
/// Degrees around level that do nothing.
const TILT_REST: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TiltControl {
    pub moves: TiltUse,
    /// Degrees that push the stick all the way.
    pub range: f32,
    /// Leaning only counts while this is held. It keeps its usual job. Without one, always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<InputId>,
    /// One press starts it and the next one stops it, instead of holding the button.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub toggle: bool,
}

impl TiltControl {
    pub fn new(moves: TiltUse) -> Self {
        Self {
            moves,
            range: 30.0,
            button: None,
            toggle: false,
        }
    }

    pub fn range(&self) -> f32 {
        if self.range.is_finite() {
            self.range.clamp(TILT_RANGE.0, TILT_RANGE.1)
        } else {
            30.0
        }
    }

    /// Where the lean counts from when the button starts it, right and forward in degrees. Looking
    /// around starts from how the controller is held then, or the view would jump.
    pub fn start(&self, tilt: &Tilt) -> (f32, f32) {
        match self.moves {
            TiltUse::Look if self.button.is_some() => (tilt.right, tilt.forward),
            _ => (0.0, 0.0),
        }
    }

    /// Adds the lean, counted from `start`, to what the player does with the stick itself.
    pub fn apply(&self, state: &mut PadState, tilt: &Tilt, start: (f32, f32)) {
        if tilt.leveling {
            return;
        }
        let full = self.range() - TILT_REST;
        let push = |degrees: f32| (deadzone(degrees, TILT_REST) / full).clamp(-1.0, 1.0);
        let add = |stick: &mut f32, push: f32| *stick = (*stick + push).clamp(-1.0, 1.0);
        match self.moves {
            TiltUse::Steer => add(&mut state.left_x, push(tilt.right - start.0)),
            TiltUse::Look => {
                add(&mut state.right_x, push(tilt.right - start.0));
                add(&mut state.right_y, -push(tilt.forward - start.1));
            }
        }
    }
}

/// What the virtual mouse should do during one engine tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MouseMotion {
    /// Relative pointer movement in pixels for this tick.
    pub dx: f32,
    pub dy: f32,
    /// Left/right button states (left = left trigger, right = right trigger).
    pub left: bool,
    pub right: bool,
}

/// How the sticks and triggers feel. The default changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StickTuning {
    /// Part of the travel around the middle that is ignored, 0 to 0.5.
    pub left_dead: f32,
    pub right_dead: f32,
    /// First part of a trigger pull that is ignored, 0 to 0.5.
    pub trigger_dead: f32,
    /// 1 is even. Above 1 is finer near the middle, below 1 is quicker.
    pub curve: f32,
    pub flip_left_y: bool,
    pub flip_right_y: bool,
    /// The left stick does the right one's job and the other way round.
    pub swap: bool,
}

impl Default for StickTuning {
    fn default() -> Self {
        Self {
            left_dead: 0.0,
            right_dead: 0.0,
            trigger_dead: 0.0,
            curve: 1.0,
            flip_left_y: false,
            flip_right_y: false,
            swap: false,
        }
    }
}

impl StickTuning {
    pub fn is_off(&self) -> bool {
        *self == Self::default()
    }

    /// A hand-edited file cannot push a value out of range.
    pub fn clean(self) -> Self {
        let within = |value: f32, low: f32, high: f32, other: f32| {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                other
            }
        };
        Self {
            left_dead: within(self.left_dead, 0.0, 0.5, 0.0),
            right_dead: within(self.right_dead, 0.0, 0.5, 0.0),
            trigger_dead: within(self.trigger_dead, 0.0, 0.5, 0.0),
            curve: within(self.curve, 0.5, 2.0, 1.0),
            ..self
        }
    }

    /// Both sticks as the game gets them: left, then right.
    pub fn apply(&self, left: (f32, f32), right: (f32, f32)) -> ((f32, f32), (f32, f32)) {
        let flip = |(x, y): (f32, f32), on: bool| if on { (x, -y) } else { (x, y) };
        let left = flip(self.shape(left, self.left_dead), self.flip_left_y);
        let right = flip(self.shape(right, self.right_dead), self.flip_right_y);
        if self.swap {
            (right, left)
        } else {
            (left, right)
        }
    }

    /// Travel starts at zero at the edge of the dead zone, so there is no jump.
    fn shape(&self, (x, y): (f32, f32), dead: f32) -> (f32, f32) {
        let (x, y) = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));
        if dead <= 0.0 && self.curve == 1.0 {
            return (x, y);
        }
        let reach = x.hypot(y);
        if reach <= dead || reach <= 0.0 {
            return (0.0, 0.0);
        }
        let travel = ((reach - dead) / (1.0 - dead)).min(1.0).powf(self.curve);
        let scale = travel / reach;
        ((x * scale).clamp(-1.0, 1.0), (y * scale).clamp(-1.0, 1.0))
    }

    pub fn trigger(&self, value: f32) -> f32 {
        ((value - self.trigger_dead) / (1.0 - self.trigger_dead)).clamp(0.0, 1.0)
    }
}

/// A named remap layout. Empty mappings mean the identity layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControllerProfile {
    pub name: String,
    #[serde(default)]
    pub mappings: BTreeMap<InputId, Target>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mouse: Option<MouseControl>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt: Option<TiltControl>,
    #[serde(default, skip_serializing_if = "StickTuning::is_off")]
    pub sticks: StickTuning,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

impl Default for ControllerProfile {
    fn default() -> Self {
        Self::default_profile()
    }
}

impl ControllerProfile {
    pub fn default_profile() -> Self {
        Self {
            name: "Default".to_owned(),
            mappings: BTreeMap::new(),
            mouse: None,
            tilt: None,
            sticks: StickTuning::default(),
            updated_at: None,
        }
    }

    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            mappings: BTreeMap::new(),
            mouse: None,
            tilt: None,
            sticks: StickTuning::default(),
            updated_at: None,
        }
    }

    pub fn is_default_name(&self) -> bool {
        self.name.eq_ignore_ascii_case("Default")
    }

    /// Drops invalid pad targets and entries equal to the identity so files stay small.
    pub fn normalized(mut self) -> Self {
        self.name = self.name.trim().to_owned();
        self.mappings.retain(|input, target| {
            let valid = !matches!(target, Target::Pad { button } if !button.is_pad_target());
            valid && *target != identity_target(*input)
        });
        self.sticks = self.sticks.clean();
        if let Some(mouse) = self.mouse.as_mut() {
            mouse.sensitivity = mouse.sensitivity();
            if matches!(mouse.button, Some(InputId::L2 | InputId::R2)) {
                mouse.button = None;
            }
        }
        if let Some(tilt) = self.tilt.as_mut() {
            tilt.range = tilt.range();
        }
        self
    }

    pub fn target(&self, input: InputId) -> Target {
        self.mappings
            .get(&input)
            .copied()
            .filter(|target| !matches!(target, Target::Pad { button } if !button.is_pad_target()))
            .unwrap_or_else(|| identity_target(input))
    }

    pub fn set_target(&mut self, input: InputId, target: Target) {
        if target == identity_target(input) {
            self.mappings.remove(&input);
        } else {
            self.mappings.insert(input, target);
        }
    }

    /// Exchanges what two inputs do.
    pub fn swap_targets(&mut self, one: InputId, other: InputId) {
        let (first, second) = (self.target(one), self.target(other));
        self.set_target(one, second);
        self.set_target(other, first);
    }

    pub fn is_identity(&self) -> bool {
        self.mappings.iter().all(|(input, target)| {
            *target == identity_target(*input)
                || matches!(target, Target::Pad { button } if !button.is_pad_target())
        }) && self.mouse.is_none_or(|mouse| mouse.button.is_none())
            && self.tilt.is_none()
            && self.sticks.is_off()
    }

    pub fn remap_count(&self) -> usize {
        let remaps = self
            .mappings
            .iter()
            .filter(|(input, target)| {
                **target != identity_target(**input)
                    && !matches!(target, Target::Pad { button } if !button.is_pad_target())
            })
            .count();
        if self.mouse.is_some_and(|mouse| mouse.button.is_some()) {
            remaps + 1
        } else {
            remaps
        }
    }

    pub fn same_mappings(&self, other: &Self) -> bool {
        InputId::ALL
            .iter()
            .all(|input| self.target(*input) == other.target(*input))
            && self.mouse == other.mouse
            && self.tilt == other.tilt
            && self.sticks == other.sticks
    }
}

/// One physical controller's current input.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PadState {
    /// Bitmask over [`InputId::ALL`], including L2/R2 once the trigger passes the press point.
    pub buttons: u32,
    /// Sticks in -1..=1 with x to the right and y up.
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    /// Trigger travel 0..=1.
    pub l2: f32,
    pub r2: f32,
    #[serde(default)]
    pub battery: Option<u8>,
    /// Angular velocity from the controller's gyroscope (raw sensor units).
    #[serde(default)]
    pub gyro_x: f32,
    #[serde(default)]
    pub gyro_y: f32,
    #[serde(default)]
    pub gyro_z: f32,
    /// What the accelerometer feels, in g and on the sensor's own axes. All zero without one.
    #[serde(default)]
    pub accel: [f32; 3],
}

/// How a controller is held, compared with lying level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tilt {
    /// The turn as w, x, y, z: x to the right, y out of the buttons, z towards the player.
    pub turn: [f32; 4],
    /// Degrees it leans to the right, and forward (away from the player).
    pub right: f32,
    pub forward: f32,
    /// It is waiting to lie still, to be set level.
    pub leveling: bool,
}

impl Default for Tilt {
    fn default() -> Self {
        Self {
            turn: [1.0, 0.0, 0.0, 0.0],
            right: 0.0,
            forward: 0.0,
            leveling: false,
        }
    }
}

impl PadState {
    pub fn is_down(&self, input: InputId) -> bool {
        self.buttons & input.bit() != 0
    }

    pub fn set_down(&mut self, input: InputId, down: bool) {
        if down {
            self.buttons |= input.bit();
        } else {
            self.buttons &= !input.bit();
        }
    }

    pub fn press(mut self, input: InputId) -> Self {
        self.set_down(input, true);
        self
    }

    pub fn set_trigger(&mut self, input: InputId, value: f32) {
        let value = value.clamp(0.0, 1.0);
        match input {
            InputId::L2 => {
                self.l2 = value;
                self.set_down(InputId::L2, value >= 0.5);
            }
            InputId::R2 => {
                self.r2 = value;
                self.set_down(InputId::R2, value >= 0.5);
            }
            _ => {}
        }
    }

    /// Nintendo prints A and B, and X and Y, the other way round than Xbox. After this the button
    /// that says A does what A does everywhere: `South` is the A button, not the bottom one.
    pub fn by_nintendo_names(&mut self) {
        let before = self.clone();
        for (one, other) in [
            (InputId::South, InputId::East),
            (InputId::North, InputId::West),
        ] {
            self.set_down(one, before.is_down(other));
            self.set_down(other, before.is_down(one));
        }
    }

    pub fn any_down(&self) -> bool {
        self.buttons != 0
            || self.left_x.abs() > 0.08
            || self.left_y.abs() > 0.08
            || self.right_x.abs() > 0.08
            || self.right_y.abs() > 0.08
            || self.l2 > 0.05
            || self.r2 > 0.05
    }
}

/// What the virtual pad and keyboard should receive after applying a profile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OutputState {
    /// Bitmask over [`PAD_TARGETS`].
    pub buttons: u32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    pub l2: f32,
    pub r2: f32,
    /// Sorted keyboard keys that should be held.
    pub keys: Vec<Key>,
}

impl OutputState {
    pub fn is_down(&self, button: InputId) -> bool {
        button.is_pad_target() && self.buttons & button.bit() != 0
    }

    pub fn set_button(&mut self, button: InputId) {
        if button.is_pad_target() {
            self.buttons |= button.bit();
        }
    }

    pub fn trigger_bytes(&self) -> (u8, u8) {
        // Full travel only for a trigger that is held without a position of its own.
        let byte = |button, travel: f32| {
            if travel <= 0.0 && self.is_down(button) {
                255
            } else {
                (travel.clamp(0.0, 1.0) * 255.0).round() as u8
            }
        };
        (byte(InputId::L2, self.l2), byte(InputId::R2, self.r2))
    }
}

/// Maps a physical pad through a profile to virtual pad + keyboard state.
pub fn apply_profile(state: &PadState, profile: &ControllerProfile) -> OutputState {
    let mouse_button = profile
        .mouse
        .filter(|mouse| mouse.button.is_some_and(|button| state.is_down(button)))
        .and_then(|mouse| mouse.button);
    let mouse_active = mouse_button.is_some();
    let sticks = profile.sticks.clean();
    let steering = mouse_active && profile.mouse.is_some_and(|mouse| mouse.source.uses_stick());
    let (left, right) = sticks.apply(
        if steering {
            (0.0, 0.0)
        } else {
            (state.left_x, state.left_y)
        },
        (state.right_x, state.right_y),
    );
    let mut out = OutputState {
        left_x: left.0,
        left_y: left.1,
        right_x: right.0,
        right_y: right.1,
        ..OutputState::default()
    };
    let mut keys = Vec::new();
    for input in InputId::ALL {
        // While the mouse-control button is held, that button drives the mouse, the sticks
        // (left stick mode) steer the pointer, and both triggers are mouse clicks.
        if mouse_active
            && (Some(input) == mouse_button || matches!(input, InputId::L2 | InputId::R2))
        {
            continue;
        }
        if matches!(input, InputId::L2 | InputId::R2)
            && profile.target(input) == (Target::Pad { button: input })
        {
            let analog = if input == InputId::L2 {
                state.l2
            } else {
                state.r2
            };
            let value = if state.is_down(input) && analog <= 0.0 {
                1.0
            } else {
                sticks.trigger(analog)
            };
            if input == InputId::L2 {
                out.l2 = value.clamp(0.0, 1.0);
            } else {
                out.r2 = value.clamp(0.0, 1.0);
            }
            if state.is_down(input) {
                out.set_button(input);
            }
            continue;
        }
        if !state.is_down(input) {
            continue;
        }
        match profile.target(input) {
            Target::Pad { button } => {
                out.set_button(button);
                if button == InputId::L2 {
                    out.l2 = out.l2.max(1.0);
                } else if button == InputId::R2 {
                    out.r2 = out.r2.max(1.0);
                }
            }
            Target::Key { key } => keys.push(key),
            Target::Disabled => {}
        }
    }
    out.keys = Key::ALL
        .iter()
        .copied()
        .filter(|key| keys.contains(key))
        .collect();
    if mouse_active {
        out.buttons &= !(InputId::L2.bit() | InputId::R2.bit());
        out.l2 = 0.0;
        out.r2 = 0.0;
    }
    out
}

fn deadzone(value: f32, edge: f32) -> f32 {
    if value.abs() < edge {
        0.0
    } else {
        value.signum() * (value.abs() - edge)
    }
}

const STICK_REST: f32 = 0.12;
/// Pixels a second with the stick pushed all the way.
const POINTER_SPEED: f32 = 1500.0;
/// Gyroscope steps that count as holding still (about 1.5 degrees a second).
const GYRO_REST: f32 = 25.0;
/// About 25 pixels for each degree the controller turns.
const GYRO_GAIN: f32 = 1.5;

/// Pointer movement/clicks for one tick while mouse control is held, or `None` when inactive.
pub fn mouse_motion(
    state: &PadState,
    kind: ControllerKind,
    profile: &ControllerProfile,
    dt_secs: f32,
) -> Option<MouseMotion> {
    let control = profile.mouse?;
    let button = control.button?;
    if !state.is_down(button) {
        return None;
    }
    let sensitivity = control.sensitivity();
    let mut motion = MouseMotion {
        left: state.is_down(InputId::L2),
        right: state.is_down(InputId::R2),
        ..MouseMotion::default()
    };
    if control.source.uses_stick() {
        // One dead zone for the whole stick, or slanted movement would snap to an axis.
        let push = state.left_x.hypot(state.left_y);
        if push > STICK_REST {
            // A small push is slow enough to hit a button, a full one crosses the screen.
            let share = ((push - STICK_REST) / (1.0 - STICK_REST)).min(1.0);
            let step = share.powf(1.8) * POINTER_SPEED * sensitivity * dt_secs / push;
            motion.dx = state.left_x * step;
            // Flipped for games means flipped for the pointer as well.
            let up = if profile.sticks.flip_left_y {
                1.0
            } else {
                -1.0
            };
            motion.dy = state.left_y * step * up;
        }
    }
    if control.source.uses_tilt() {
        // Switch 2 controllers report yaw on Z and pitch on X (Joy-Cons differ vertically).
        // PlayStation controllers report it on Y.
        let yaw = if matches!(kind, ControllerKind::Ps5 | ControllerKind::Ps4) {
            state.gyro_y
        } else {
            state.gyro_z
        };
        let horizontal = deadzone(-yaw, GYRO_REST);
        let raw_vertical = match kind {
            ControllerKind::Switch2JoyConLeft => -state.gyro_y,
            ControllerKind::Switch2JoyConRight | ControllerKind::Switch2JoyConPair => state.gyro_y,
            _ => state.gyro_x,
        };
        let vertical = deadzone(raw_vertical, GYRO_REST);
        let gain = GYRO_GAIN * sensitivity;
        motion.dx += horizontal * gain * dt_secs;
        let up = if control.flip_tilt { 1.0 } else { -1.0 };
        motion.dy += vertical * gain * dt_secs * up;
    }
    Some(motion)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_input_round_trips_through_bits() {
        for input in InputId::ALL {
            let mut state = PadState::default();
            assert!(!state.is_down(input));
            state.set_down(input, true);
            assert!(state.is_down(input));
            state.set_down(input, false);
            assert!(!state.is_down(input));
        }
        assert!(PAD_TARGETS.iter().all(|input| input.is_pad_target()));
        assert!(!InputId::Mute.is_pad_target());
    }

    #[test]
    fn default_profile_is_identity() {
        let profile = ControllerProfile::default_profile();
        assert!(profile.is_identity());
        assert_eq!(profile.remap_count(), 0);
        let state = PadState::default()
            .press(InputId::South)
            .press(InputId::DpadUp)
            .press(InputId::Mute);
        let out = apply_profile(&state, &profile);
        assert!(out.is_down(InputId::South));
        assert!(out.is_down(InputId::DpadUp));
        assert!(!out.is_down(InputId::Mute));
    }

    #[test]
    fn stick_tuning_shapes_flips_and_swaps() {
        let mut profile = ControllerProfile::new("Sticks");
        profile.sticks.left_dead = 0.2;
        profile.sticks.trigger_dead = 0.2;
        assert!(!profile.is_identity());
        assert!(!profile.same_mappings(&ControllerProfile::new("Other")));
        let push = |x: f32| PadState {
            left_x: x,
            right_y: 0.5,
            l2: x,
            ..PadState::default()
        };
        // Drift inside the dead zone is gone, full travel stays full, and there is no jump.
        assert_eq!(apply_profile(&push(0.15), &profile).left_x, 0.0);
        assert_eq!(apply_profile(&push(0.15), &profile).l2, 0.0);
        assert!((apply_profile(&push(1.0), &profile).left_x - 1.0).abs() < 1e-5);
        assert!(apply_profile(&push(0.21), &profile).left_x < 0.02);
        // A finer curve moves less for the same push.
        profile.sticks = StickTuning {
            curve: 1.6,
            ..StickTuning::default()
        };
        assert!(apply_profile(&push(0.5), &profile).left_x < 0.4);
        profile.sticks = StickTuning {
            swap: true,
            flip_right_y: true,
            ..StickTuning::default()
        };
        let out = apply_profile(&push(0.5), &profile);
        assert_eq!((out.right_x, out.left_y), (0.5, -0.5));
        // Older files have no stick settings; broken ones are pulled back into range.
        let old: ControllerProfile = serde_json::from_str(r#"{"name":"Old"}"#).unwrap();
        assert!(old.is_identity());
        let wild: ControllerProfile =
            serde_json::from_str(r#"{"name":"Wild","sticks":{"left_dead":9.0,"curve":0.0}}"#)
                .unwrap();
        let wild = wild.normalized();
        assert_eq!((wild.sticks.left_dead, wild.sticks.curve), (0.5, 0.5));
    }

    #[test]
    fn swapping_a_to_b_replaces_the_output() {
        let mut profile = ControllerProfile::new("GTA 6 swap");
        profile.set_target(
            InputId::South,
            Target::Pad {
                button: InputId::East,
            },
        );
        profile.set_target(
            InputId::East,
            Target::Pad {
                button: InputId::South,
            },
        );
        assert_eq!(profile.remap_count(), 2);
        let south = apply_profile(&PadState::default().press(InputId::South), &profile);
        assert!(south.is_down(InputId::East));
        assert!(!south.is_down(InputId::South));
        let east = apply_profile(&PadState::default().press(InputId::East), &profile);
        assert!(east.is_down(InputId::South));
        assert!(!east.is_down(InputId::East));
    }

    #[test]
    fn multiple_sources_can_feed_one_button() {
        let mut profile = ControllerProfile::new("merged");
        profile.set_target(
            InputId::L1,
            Target::Pad {
                button: InputId::South,
            },
        );
        let state = PadState::default().press(InputId::South).press(InputId::L1);
        let out = apply_profile(&state, &profile);
        assert!(out.is_down(InputId::South));
        assert!(!out.is_down(InputId::L1));
    }

    #[test]
    fn buttons_map_to_keyboard_keys_without_duplicates() {
        let mut profile = ControllerProfile::new("keys");
        profile.set_target(InputId::South, Target::Key { key: Key::E });
        profile.set_target(InputId::L1, Target::Key { key: Key::E });
        profile.set_target(InputId::North, Target::Key { key: Key::Space });
        profile.set_target(InputId::East, Target::Disabled);
        let state = PadState::default()
            .press(InputId::South)
            .press(InputId::L1)
            .press(InputId::North)
            .press(InputId::East);
        let out = apply_profile(&state, &profile);
        assert_eq!(out.keys, vec![Key::E, Key::Space]);
        assert!(!out.is_down(InputId::South));
        assert!(!out.is_down(InputId::North));
    }

    #[test]
    fn triggers_pass_through_until_remapped() {
        let profile = ControllerProfile::default_profile();
        let mut state = PadState::default();
        state.set_trigger(InputId::L2, 0.25);
        let out = apply_profile(&state, &profile);
        assert_eq!(out.l2, 0.25);
        assert!(!out.is_down(InputId::L2));
        assert_eq!(out.trigger_bytes().0, 64);

        state.set_trigger(InputId::L2, 0.8);
        let out = apply_profile(&state, &profile);
        assert!(out.is_down(InputId::L2));
        assert_eq!(
            out.trigger_bytes().0,
            204,
            "travel past halfway stays analog"
        );

        let mut remapped = ControllerProfile::new("trigger key");
        remapped.set_target(InputId::L2, Target::Key { key: Key::R });
        let out = apply_profile(&state, &remapped);
        assert!(!out.is_down(InputId::L2));
        assert_eq!(out.l2, 0.0);
        assert_eq!(out.keys, vec![Key::R]);
    }

    #[test]
    fn mapping_a_button_to_a_trigger_sets_full_travel() {
        let mut profile = ControllerProfile::new("trigger target");
        profile.set_target(
            InputId::South,
            Target::Pad {
                button: InputId::R2,
            },
        );
        let out = apply_profile(&PadState::default().press(InputId::South), &profile);
        assert!(out.is_down(InputId::R2));
        assert_eq!(out.trigger_bytes().1, 255);
    }

    #[test]
    fn sticks_pass_through_unchanged() {
        let state = PadState {
            left_x: 0.5,
            left_y: -0.25,
            right_x: -1.0,
            right_y: 0.75,
            ..PadState::default()
        };
        let out = apply_profile(&state, &ControllerProfile::default_profile());
        assert_eq!((out.left_x, out.left_y), (0.5, -0.25));
        assert_eq!((out.right_x, out.right_y), (-1.0, 0.75));
    }

    #[test]
    fn profiles_serialize_and_normalize() {
        let mut profile = ControllerProfile::new("  GTA 6 swap  ");
        profile.set_target(
            InputId::South,
            Target::Pad {
                button: InputId::East,
            },
        );
        profile.set_target(
            InputId::East,
            Target::Pad {
                button: InputId::South,
            },
        );
        profile.set_target(
            InputId::Start,
            Target::Pad {
                button: InputId::Start,
            },
        );
        profile.set_target(InputId::Mute, Target::Disabled);
        profile.set_target(
            InputId::GL,
            Target::Pad {
                button: InputId::Mute,
            },
        );
        let normalized = profile.normalized();
        assert_eq!(normalized.name, "GTA 6 swap");
        assert_eq!(normalized.mappings.len(), 2);
        assert_eq!(
            normalized.target(InputId::South),
            Target::Pad {
                button: InputId::East
            }
        );
        assert_eq!(
            normalized.target(InputId::Mute),
            Target::Disabled,
            "extras stay unmapped by default"
        );
        let raw = serde_json::to_string_pretty(&normalized).unwrap();
        assert!(raw.contains("\"type\": \"pad\""), "{raw}");
        assert!(raw.contains("\"type\": \"key\"") || !raw.contains("Key"));
        let back: ControllerProfile = serde_json::from_str(&raw).unwrap();
        assert_eq!(back, normalized);
        assert!(back.same_mappings(&normalized));
    }

    #[test]
    fn key_profile_round_trip_and_labels() {
        let mut profile = ControllerProfile::new("keys");
        profile.set_target(InputId::South, Target::Key { key: Key::E });
        profile.set_target(InputId::L3, Target::Key { key: Key::F11 });
        let raw = serde_json::to_string(&profile).unwrap();
        let back: ControllerProfile = serde_json::from_str(&raw).unwrap();
        assert_eq!(back.target(InputId::South), Target::Key { key: Key::E });
        assert_eq!(back.target(InputId::L3), Target::Key { key: Key::F11 });
        assert!(back.target(InputId::South).describe().contains('E'));
        assert_eq!(Target::Disabled.describe(), "Not mapped");
        assert_eq!(Key::ALL.len(), 66);
        for key in Key::ALL {
            assert!(!key.label().is_empty());
        }
    }

    #[test]
    fn labels_follow_the_controller_family() {
        assert_eq!(InputId::South.label(ControllerKind::Ps5), "Cross");
        assert_eq!(InputId::South.label(ControllerKind::Ps4), "Cross");
        assert_eq!(InputId::Back.label(ControllerKind::Ps4), "Share");
        assert_eq!(InputId::South.label(ControllerKind::Xbox), "A");
        assert_eq!(InputId::South.label(ControllerKind::Switch2Pro), "A");
        assert_eq!(InputId::East.label(ControllerKind::Switch2Pro), "B");
        assert_eq!(InputId::L2.label(ControllerKind::Switch2Pro), "ZL");
        assert_eq!(InputId::South.label(ControllerKind::Generic), "A");
        assert_eq!(InputId::L1.label(ControllerKind::Xbox), "LB");
        assert_eq!(output_label(InputId::South), "A");
        assert_eq!(output_label(InputId::L1), "LB");
        assert!(InputId::GL.present_on(ControllerKind::Switch2Pro));
        assert!(!InputId::GL.present_on(ControllerKind::Ps5));
        assert_eq!(InputId::GL.label(ControllerKind::Steam), "L4");
        assert_eq!(InputId::GL.label(ControllerKind::Steam2015), "Left grip");
        assert!(InputId::L5.present_on(ControllerKind::Steam));
        assert!(!InputId::L5.present_on(ControllerKind::Steam2015));
        assert_eq!(InputId::RightPad.bit().count_ones(), 1);
        assert!(!InputId::Mute.present_on(ControllerKind::Xbox));
        assert_eq!(
            InputId::Touchpad.present_on(ControllerKind::Ps4),
            !cfg!(target_os = "linux")
        );
        assert!(!InputId::Capture.present_on(ControllerKind::Xbox));
        assert!(!InputId::South.present_on(ControllerKind::Switch2JoyConLeft));
        assert!(InputId::C.present_on(ControllerKind::Switch2JoyConRight));
        for input in InputId::ALL {
            let either = input.present_on(ControllerKind::Switch2JoyConLeft)
                || input.present_on(ControllerKind::Switch2JoyConRight);
            assert_eq!(input.present_on(ControllerKind::Switch2JoyConPair), either);
        }
    }

    #[test]
    fn mouse_control_uses_the_mapped_hold_button_and_triggers() {
        let mut profile = ControllerProfile::new("mouse");
        profile.mouse = Some(MouseControl {
            source: MouseSource::LeftStick,
            button: Some(InputId::GR),
            sensitivity: 1.0,
            flip_tilt: false,
            toggle: false,
        });
        assert!(!profile.is_identity());
        assert_eq!(profile.remap_count(), 1);
        let mut state = PadState::default().press(InputId::GL).press(InputId::GR);
        state.set_trigger(InputId::L2, 1.0);
        state.set_trigger(InputId::R2, 1.0);
        state.left_x = 1.0;
        let active = apply_profile(&state, &profile);
        assert!(!active.is_down(InputId::L2) && !active.is_down(InputId::R2));
        assert_eq!((active.left_x, active.left_y), (0.0, 0.0));
        let motion = mouse_motion(&state, ControllerKind::Switch2Pro, &profile, 0.01).unwrap();
        assert!(motion.dx > 0.0);
        assert!(motion.left && motion.right);
        // Half a push is far slower than half the speed, and slanted is no faster than straight.
        state.left_x = 0.5;
        let half = mouse_motion(&state, ControllerKind::Switch2Pro, &profile, 0.01).unwrap();
        assert!(half.dx > 0.0 && half.dx < motion.dx * 0.35);
        (state.left_x, state.left_y) = (0.8, 0.8);
        let slanted = mouse_motion(&state, ControllerKind::Switch2Pro, &profile, 0.01).unwrap();
        assert!(slanted.dx.hypot(slanted.dy) <= motion.dx + 0.01);

        let mut passive = PadState::default().press(InputId::GL);
        passive.set_trigger(InputId::L2, 1.0);
        passive.set_trigger(InputId::R2, 1.0);
        let released = apply_profile(&passive, &profile);
        assert!(released.is_down(InputId::L2) && released.is_down(InputId::R2));
        assert!(
            mouse_motion(
                &PadState::default(),
                ControllerKind::Switch2Pro,
                &profile,
                0.01
            )
            .is_none()
        );
        assert!(
            mouse_motion(
                &state,
                ControllerKind::Switch2Pro,
                &ControllerProfile::default_profile(),
                0.01
            )
            .is_none()
        );
    }

    #[test]
    fn stick_and_tilt_can_move_the_mouse_together() {
        let mut state = PadState::default().press(InputId::GL);
        state.left_x = 0.6;
        state.gyro_z = -200.0;
        state.gyro_x = 100.0;
        let motion = |source| {
            let mut profile = ControllerProfile::new("mouse");
            profile.mouse = Some(MouseControl {
                source,
                button: Some(InputId::GL),
                sensitivity: 1.0,
                flip_tilt: false,
                toggle: false,
            });
            let kept = apply_profile(&state, &profile).left_x;
            let motion = mouse_motion(&state, ControllerKind::Switch2Pro, &profile, 0.01).unwrap();
            (motion.dx, motion.dy, kept)
        };
        let stick = motion(MouseSource::LeftStick);
        let tilt = motion(MouseSource::Gyro);
        let both = motion(MouseSource::Both);
        assert!((both.0 - stick.0 - tilt.0).abs() < 0.001);
        assert!((both.1 - stick.1 - tilt.1).abs() < 0.001);
        // The stick moves the mouse, so the game must not get it as well.
        assert_eq!(both.2, 0.0);
        assert!(tilt.2 > 0.0);
        let saved = serde_json::to_string(&MouseSource::Both).unwrap();
        assert_eq!(
            serde_json::from_str::<MouseSource>(&saved).unwrap(),
            MouseSource::Both
        );
    }

    #[test]
    fn flipping_up_and_down_reaches_the_mouse() {
        let mut state = PadState::default().press(InputId::GL);
        state.left_y = 0.6;
        let mut profile = ControllerProfile::new("mouse");
        profile.mouse = Some(MouseControl {
            button: Some(InputId::GL),
            ..MouseControl::new(MouseSource::Both)
        });
        let dy = |state: &PadState, profile: &ControllerProfile| {
            mouse_motion(state, ControllerKind::Switch2Pro, profile, 0.01)
                .unwrap()
                .dy
        };
        let plain = dy(&state, &profile);
        assert!(plain < 0.0);
        profile.sticks.flip_left_y = true;
        assert_eq!(dy(&state, &profile), -plain);

        // Tilt has a switch of its own.
        let tilt = PadState {
            gyro_x: 200.0,
            ..PadState::default().press(InputId::GL)
        };
        let plain = dy(&tilt, &profile);
        assert!(plain < 0.0);
        profile.mouse.as_mut().unwrap().flip_tilt = true;
        assert_eq!(dy(&tilt, &profile), -plain);
    }

    #[test]
    fn leaning_pushes_the_chosen_stick() {
        let lean = |moves, right, forward, held: f32| {
            let mut state = PadState {
                left_x: held,
                ..PadState::default()
            };
            let tilt = Tilt {
                right,
                forward,
                ..Tilt::default()
            };
            TiltControl::new(moves).apply(&mut state, &tilt, (0.0, 0.0));
            (state.left_x, state.right_x, state.right_y)
        };
        assert_eq!(lean(TiltUse::Steer, 2.0, 40.0, 0.0), (0.0, 0.0, 0.0));
        assert_eq!(lean(TiltUse::Steer, 45.0, 0.0, 0.0).0, 1.0);
        assert_eq!(lean(TiltUse::Steer, -45.0, 0.0, 1.0).0, 0.0);
        // Leaning it forward looks down.
        assert_eq!(lean(TiltUse::Look, 0.0, 30.0, 0.0), (0.0, 0.0, -1.0));

        let mut profile = ControllerProfile::new("Wheel");
        profile.tilt = Some(TiltControl {
            range: f32::INFINITY,
            ..TiltControl::new(TiltUse::Steer)
        });
        let profile = profile.normalized();
        assert_eq!(profile.tilt.unwrap().range, 30.0);
        assert!(!profile.is_identity());
        let text = serde_json::to_string(&profile).unwrap();
        let read: ControllerProfile = serde_json::from_str(&text).unwrap();
        assert!(read.same_mappings(&profile));
        assert!(!read.same_mappings(&ControllerProfile::new("Wheel")));
    }

    #[test]
    fn mouse_speed_steps_up_to_five_times_and_back() {
        let mut mouse = MouseControl::new(MouseSource::Both);
        for _ in 0..60 {
            mouse.step_sensitivity(1.0);
        }
        assert_eq!(mouse.sensitivity, 5.0);
        while mouse.sensitivity > 3.0 {
            mouse.step_sensitivity(-1.0);
        }
        assert_eq!(mouse.sensitivity, 3.0);
        mouse.step_sensitivity(-1.0);
        assert_eq!(mouse.sensitivity, 2.9);
    }

    #[test]
    fn mouse_control_gyro_and_normalization() {
        let mut profile = ControllerProfile::new("gyro");
        profile.mouse = Some(MouseControl {
            source: MouseSource::Gyro,
            button: Some(InputId::GL),
            sensitivity: 99.0,
            flip_tilt: false,
            toggle: false,
        });
        let state = PadState {
            gyro_z: -200.0,
            gyro_x: 100.0,
            ..PadState::default().press(InputId::GL)
        };
        let motion = mouse_motion(&state, ControllerKind::Switch2Pro, &profile, 0.01).unwrap();
        assert!(motion.dx > 0.0);
        assert!(motion.dy < 0.0);
        assert!(!motion.left && !motion.right);

        profile.mouse.as_mut().unwrap().button = Some(InputId::R2);
        let normalized = profile.normalized();
        assert_eq!(normalized.mouse.unwrap().button, None);
        assert_eq!(normalized.mouse.unwrap().sensitivity, 5.0);
        assert!(normalized.is_identity());

        // Older profiles without a mouse field still load.
        let legacy: ControllerProfile = serde_json::from_str(r#"{"name":"old"}"#).unwrap();
        assert!(legacy.mouse.is_none());
    }
}
