//! Controllers of other makers: what their HID report descriptor says is where, and which button
//! is which from the layouts people collected for SDL.
#![cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]

use vl_core::controller::{InputId, PadState};

const LAYOUTS: &str = include_str!("../../data/controller-layouts.txt");

/// The layout of a controller on this system, such as `a:b0,leftx:a0`.
pub fn layout_of(system: char, vendor: u16, product: u16, version: u16) -> Option<&'static str> {
    let start = format!("{system} {vendor:04x} {product:04x} ");
    let exact = format!("{version:04x} ");
    let mut found = None;
    for rest in LAYOUTS.lines().filter_map(|line| line.strip_prefix(&start)) {
        let layout = rest.get(5..)?;
        if rest.starts_with(&exact) {
            return Some(layout);
        }
        found = found.or(Some(layout));
    }
    found
}

fn input_named(name: &str) -> Option<InputId> {
    Some(match name {
        "a" => InputId::South,
        "b" => InputId::East,
        "x" => InputId::West,
        "y" => InputId::North,
        "back" => InputId::Back,
        "start" => InputId::Start,
        "guide" => InputId::Guide,
        "leftshoulder" => InputId::L1,
        "rightshoulder" => InputId::R1,
        "leftstick" => InputId::L3,
        "rightstick" => InputId::R3,
        "lefttrigger" => InputId::L2,
        "righttrigger" => InputId::R2,
        "dpup" => InputId::DpadUp,
        "dpdown" => InputId::DpadDown,
        "dpleft" => InputId::DpadLeft,
        "dpright" => InputId::DpadRight,
        _ => return None,
    })
}

/// The order most controllers number their buttons in when their maker is unknown.
const PLAIN_ORDER: &str = "x:b0,a:b1,b:b2,y:b3,leftshoulder:b4,rightshoulder:b5,lefttrigger:b6,\
righttrigger:b7,back:b8,start:b9,leftstick:b10,rightstick:b11,guide:b12";
/// The order of controllers made for Android, with room for a C and a Z button.
const ANDROID_ORDER: &str = "a:b0,b:b1,x:b3,y:b4,leftshoulder:b6,rightshoulder:b7,lefttrigger:b8,\
righttrigger:b9,back:b10,start:b11,guide:b12,leftstick:b13,rightstick:b14";

fn button_number(place: &str) -> Option<usize> {
    place.strip_prefix('b')?.parse().ok()
}

/// What each numbered button is, for systems that read the axes themselves.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn buttons(layout: Option<&str>) -> Vec<(usize, InputId)> {
    layout
        .unwrap_or(PLAIN_ORDER)
        .split(',')
        .filter_map(|part| part.split_once(':'))
        .filter_map(|(name, place)| Some((button_number(place)?, input_named(name)?)))
        .collect()
}

/// What a value in a report is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum What {
    X,
    Y,
    Z,
    Rx,
    Ry,
    Rz,
    Slider,
    Hat,
    Brake,
    Accelerator,
    Named(InputId),
    Button(u16),
}

fn what(page: u16, usage: u16) -> Option<What> {
    Some(match (page, usage) {
        (0x09, 1..) => What::Button(usage),
        (0x01, 0x30) => What::X,
        (0x01, 0x31) => What::Y,
        (0x01, 0x32) => What::Z,
        (0x01, 0x33) => What::Rx,
        (0x01, 0x34) => What::Ry,
        (0x01, 0x35) => What::Rz,
        (0x01, 0x36..=0x38) => What::Slider,
        (0x01, 0x39) => What::Hat,
        (0x01, 0x85) => What::Named(InputId::Guide),
        (0x01, 0x90) => What::Named(InputId::DpadUp),
        (0x01, 0x91) => What::Named(InputId::DpadDown),
        (0x01, 0x92) => What::Named(InputId::DpadRight),
        (0x01, 0x93) => What::Named(InputId::DpadLeft),
        (0x02, 0xC4) => What::Accelerator,
        (0x02, 0xC5) => What::Brake,
        _ => return None,
    })
}

#[derive(Debug, Clone)]
struct Field {
    report: u8,
    /// First bit and number of bits, after the report's number.
    at: usize,
    size: usize,
    min: i32,
    max: i32,
    what: What,
    value: Option<i32>,
}

impl Field {
    fn read(&self, data: &[u8]) -> Option<i32> {
        if self.at + self.size > data.len() * 8 {
            return None;
        }
        let bits = (0..self.size).fold(0u32, |bits, bit| {
            let at = self.at + bit;
            bits | u32::from(data[at / 8] >> (at % 8) & 1) << bit
        });
        let unused = 32 - self.size;
        Some(if self.min < 0 {
            (bits << unused) as i32 >> unused
        } else {
            bits as i32
        })
    }

    /// From -1 to 1.
    fn travel(&self) -> f32 {
        let Some(value) = self.value else { return 0.0 };
        let (min, max) = (self.min as f32, self.max as f32);
        ((value as f32 - min) / (max - min) * 2.0 - 1.0).clamp(-1.0, 1.0)
    }

    /// The four directions as bits: up, right, down, left. A resting one is out of its range.
    fn hat(&self) -> u8 {
        const EIGHT: [u8; 8] = [1, 3, 2, 6, 4, 12, 8, 9];
        let Some(way) = self
            .value
            .and_then(|value| usize::try_from(value - self.min).ok())
        else {
            return 0;
        };
        let way = if self.max - self.min == 3 {
            way * 2
        } else {
            way
        };
        EIGHT.get(way).copied().unwrap_or(0)
    }
}

/// Reads where everything is in the reports of a controller.
fn parse_descriptor(descriptor: &[u8]) -> Vec<Field> {
    #[derive(Clone, Copy, Default)]
    struct Global {
        page: u16,
        min: i32,
        max: i32,
        size: usize,
        count: usize,
        report: u8,
    }
    let mut fields = Vec::new();
    let mut global = Global::default();
    let mut saved = Vec::new();
    let mut usages: Vec<(u16, u16)> = Vec::new();
    let mut first_usage = None;
    let mut ends = [0usize; 256];
    let mut at = 0;
    while let Some(&head) = descriptor.get(at) {
        at += 1;
        if head == 0xFE {
            at += 2 + usize::from(descriptor.get(at).copied().unwrap_or(0));
            continue;
        }
        let length = [0, 1, 2, 4][usize::from(head & 3)];
        let Some(raw) = descriptor.get(at..at + length) else {
            break;
        };
        at += length;
        let number = raw
            .iter()
            .rev()
            .fold(0u32, |number, byte| number << 8 | u32::from(*byte));
        let signed = match length {
            1 => i32::from(number as u8 as i8),
            2 => i32::from(number as u16 as i16),
            _ => number as i32,
        };
        // A usage of four bytes brings its page along.
        let usage = if length == 4 {
            ((number >> 16) as u16, number as u16)
        } else {
            (global.page, number as u16)
        };
        match head & 0xFC {
            0x04 => global.page = number as u16,
            0x14 => global.min = signed,
            // "255" in one byte is meant as such, not as -1.
            0x24 => {
                global.max = if global.min >= 0 && signed < 0 {
                    number as i32
                } else {
                    signed
                }
            }
            0x74 => global.size = number as usize,
            0x84 => global.report = number as u8,
            0x94 => global.count = number as usize,
            0xA4 => saved.push(global),
            0xB4 => global = saved.pop().unwrap_or(global),
            0x08 => usages.push(usage),
            0x18 => first_usage = Some(usage),
            0x28 => {
                if let Some((page, first)) = first_usage.take() {
                    // More than any controller has.
                    let last = usage.1.min(first.saturating_add(255));
                    usages.extend((first..=last).map(|one| (page, one)));
                }
            }
            0x80 => {
                let end = &mut ends[usize::from(global.report)];
                let start = *end;
                let bits = global.size.saturating_mul(global.count);
                *end = end.saturating_add(bits);
                // Neither filling nor a list of what is pressed.
                let single = number & 0b11 == 0b10;
                if single && (1..=32).contains(&global.size) && bits <= 8 * 1024 {
                    for index in 0..global.count {
                        let Some(what) = usages
                            .get(index)
                            .or(usages.last())
                            .and_then(|(page, usage)| what(*page, *usage))
                        else {
                            continue;
                        };
                        if global.max <= global.min || fields.iter().any(|f: &Field| f.what == what)
                        {
                            continue;
                        }
                        fields.push(Field {
                            report: global.report,
                            at: start + index * global.size,
                            size: global.size,
                            min: global.min,
                            max: global.max,
                            what,
                            value: None,
                        });
                    }
                }
                usages.clear();
                first_usage = None;
            }
            // The other main items end a list of usages too.
            0x90 | 0xA0 | 0xB0 | 0xC0 => {
                usages.clear();
                first_usage = None;
            }
            _ => {}
        }
    }
    fields
}

#[derive(Debug, Clone, Copy)]
enum From {
    Button(usize),
    /// A field with -1 to 1, turned around or not.
    Axis(usize, f32),
    /// Only one direction of it.
    Half(usize, f32),
    /// A trigger, which rests at its lowest value.
    Travel(usize),
    Hat(usize, u8),
}

#[derive(Debug, Clone, Copy)]
enum To {
    Input(InputId),
    /// A stick axis: left x, left y, right x, right y, with y up.
    Stick(usize, f32),
}

/// A controller that explains its own reports.
#[derive(Debug)]
pub struct HidPad {
    fields: Vec<Field>,
    links: Vec<(From, To)>,
    numbered: bool,
}

impl HidPad {
    /// `None` when it does not look like a controller with buttons.
    pub fn new(descriptor: &[u8], layout: Option<&str>) -> Option<Self> {
        let mut fields = parse_descriptor(descriptor);
        fields.sort_by_key(|field| field.what);
        let buttons: Vec<usize> = (0..fields.len())
            .filter(|at| matches!(fields[*at].what, What::Button(_)))
            .collect();
        if buttons.len() < 2 {
            return None;
        }
        let numbered = fields.iter().any(|field| field.report != 0);
        let links = links(&fields, &buttons, layout);
        Some(Self {
            fields,
            links,
            numbered,
        })
    }

    /// Takes a report in. False when it holds nothing about the controls.
    pub fn read(&mut self, report: &[u8]) -> bool {
        let (id, data) = match report.split_first() {
            Some((id, data)) if self.numbered => (*id, data),
            _ => (0, report),
        };
        let mut any = false;
        for field in self.fields.iter_mut().filter(|field| field.report == id) {
            if let Some(value) = field.read(data) {
                field.value = Some(value);
                any = true;
            }
        }
        any
    }

    pub fn state(&self) -> PadState {
        let mut state = PadState::default();
        let mut sticks = [0f32; 4];
        for (from, to) in &self.links {
            let value = match *from {
                From::Button(at) => {
                    f32::from(self.fields[at].value.is_some_and(|value| value != 0))
                }
                From::Axis(at, side) => self.fields[at].travel() * side,
                From::Half(at, side) => (self.fields[at].travel() * side).max(0.0),
                From::Travel(at) if self.fields[at].value.is_none() => 0.0,
                From::Travel(at) => (self.fields[at].travel() + 1.0) / 2.0,
                From::Hat(at, way) => f32::from(self.fields[at].hat() & way != 0),
            };
            match *to {
                To::Input(input @ InputId::L2) => state.set_trigger(input, value.max(state.l2)),
                To::Input(input @ InputId::R2) => state.set_trigger(input, value.max(state.r2)),
                To::Input(input) if value > 0.5 => state.set_down(input, true),
                To::Input(_) => {}
                To::Stick(axis, side) => sticks[axis] += value * side,
            }
        }
        let rested = sticks.map(|value| {
            if value.abs() < 0.08 {
                0.0
            } else {
                value.clamp(-1.0, 1.0)
            }
        });
        [state.left_x, state.left_y, state.right_x, state.right_y] = rested;
        state
    }
}

/// Which value of the reports drives what.
fn links(fields: &[Field], buttons: &[usize], layout: Option<&str>) -> Vec<(From, To)> {
    let find = |what: What| fields.iter().position(|field| field.what == what);
    // The axes in the order Windows numbers them.
    let axes: Vec<usize> = (0..fields.len())
        .filter(|at| fields[*at].what <= What::Slider)
        .collect();
    let (brake, accelerator) = (find(What::Brake), find(What::Accelerator));
    let android = brake.is_some() || accelerator.is_some() || buttons.len() >= 15;
    let known = layout.is_some();
    let layout = layout.unwrap_or(if android { ANDROID_ORDER } else { PLAIN_ORDER });

    let mut out = Vec::new();
    for (name, place) in layout.split(',').filter_map(|part| part.split_once(':')) {
        let (side, name) = match name.strip_prefix('-') {
            Some(name) => (-1.0, name),
            None => (1.0, name.trim_start_matches('+')),
        };
        let stick = ["leftx", "lefty", "rightx", "righty"]
            .iter()
            .position(|axis| *axis == name);
        let to = match (stick, input_named(name)) {
            // SDL counts down as positive.
            (Some(axis), _) => To::Stick(axis, if axis % 2 == 1 { -side } else { side }),
            (None, Some(input)) => To::Input(input),
            _ => continue,
        };
        let half = match place.as_bytes().first() {
            Some(b'-') => Some(-1.0),
            Some(b'+') => Some(1.0),
            _ => None,
        };
        let place = place.trim_start_matches(['+', '-']);
        let from = if let Some(number) = button_number(place) {
            buttons.get(number).map(|at| From::Button(*at))
        } else if let Some(way) = place
            .strip_prefix("h0.")
            .and_then(|way| way.parse::<u8>().ok())
        {
            find(What::Hat).map(|at| From::Hat(at, way))
        } else if let Some(number) = place.strip_prefix('a') {
            // The sticks are found below.
            let (number, turned) = match number.strip_suffix('~') {
                Some(number) => (number, -1.0),
                None => (number, 1.0),
            };
            let axis = number
                .parse()
                .ok()
                .and_then(|at: usize| axes.get(at).copied());
            match (to, half) {
                (To::Stick(..), _) => None,
                (To::Input(InputId::DpadUp | InputId::DpadDown), Some(half)) => {
                    find(What::Y).map(|at| From::Half(at, half))
                }
                (To::Input(InputId::DpadLeft | InputId::DpadRight), Some(half)) => {
                    find(What::X).map(|at| From::Half(at, half))
                }
                (To::Input(InputId::L2 | InputId::R2), _) if android => None,
                (_, Some(half)) => axis.map(|at| From::Half(at, half * turned)),
                (To::Input(InputId::L2 | InputId::R2), None) => axis.map(From::Travel),
                (_, None) => axis.map(|at| From::Axis(at, turned)),
            }
        } else {
            None
        };
        out.extend(from.map(|from| (from, to)));
    }

    // The numbers of the axes in the layouts come from different ways to read a controller, so
    // the sticks go by what the controller itself calls them.
    let axis_of = |name: &str| {
        layout
            .split(',')
            .filter_map(|part| part.split_once(':'))
            .find(|(one, _)| *one == name)
            .and_then(|(_, place)| place.strip_prefix('a'))
    };
    let mut stick = |axis: usize, name: &str, what: What| {
        // Bound to buttons, or not there at all.
        let named = axis_of(name);
        if known && named.is_none() {
            return;
        }
        let turned = if named.is_some_and(|place| place.ends_with('~')) {
            -1.0
        } else {
            1.0
        };
        if let Some(at) = find(what) {
            out.push((
                From::Axis(at, turned),
                To::Stick(axis, if axis % 2 == 1 { -1.0 } else { 1.0 }),
            ));
        }
    };
    stick(0, "leftx", What::X);
    stick(1, "lefty", What::Y);
    let has = |what| find(what).is_some();
    let on_z = has(What::Z) && has(What::Rz);
    let on_r = has(What::Rx) && has(What::Ry);
    let named_rx = axis_of("rightx")
        .and_then(|number| number.trim_end_matches('~').parse::<usize>().ok())
        .and_then(|number| axes.get(number))
        .is_some_and(|at| fields[*at].what == What::Rx);
    let (x, y) = if on_r && (!on_z || named_rx && !android) {
        (What::Rx, What::Ry)
    } else {
        (What::Z, What::Rz)
    };
    stick(2, "rightx", x);
    stick(3, "righty", y);

    for (at, input) in [(brake, InputId::L2), (accelerator, InputId::R2)] {
        out.extend(at.map(|at| (From::Travel(at), To::Input(input))));
    }
    if let Some(at) = find(What::Hat) {
        for (way, input) in [
            (1, InputId::DpadUp),
            (2, InputId::DpadRight),
            (4, InputId::DpadDown),
            (8, InputId::DpadLeft),
        ] {
            out.push((From::Hat(at, way), To::Input(input)));
        }
    }
    for (at, field) in fields.iter().enumerate() {
        if let What::Named(input) = field.what {
            out.push((From::Button(at), To::Input(input)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two sticks and a hat in report 3, brake and accelerator, 16 buttons: a controller for Android.
    const ANDROID: &[u8] = &[
        0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, 0x85, 0x03, // report 3
        0x15, 0x00, 0x25, 0x07, 0x09, 0x39, 0x75, 0x04, 0x95, 0x01, 0x81, 0x42, // hat
        0x81, 0x03, // filling
        0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x04, 0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x35,
        0x81, 0x02, // sticks
        0x05, 0x02, 0x09, 0xC4, 0x09, 0xC5, 0x95, 0x02, 0x81, 0x02, // triggers
        0x05, 0x09, 0x19, 0x01, 0x29, 0x10, 0x25, 0x01, 0x75, 0x01, 0x95, 0x10, 0x81, 0x02, 0xC0,
    ];

    /// Like a DualShock 4 by cable: no report numbers, triggers on Rx and Ry, signed sticks.
    const PLAIN: &[u8] = &[
        0x05, 0x01, 0x09, 0x05, 0xA1, 0x01, 0x16, 0x00, 0x80, 0x26, 0xFF, 0x7F, 0x75, 0x10, 0x95,
        0x04, 0x09, 0x30, 0x09, 0x31, 0x09, 0x32, 0x09, 0x35, 0x81, 0x02, 0x15, 0x00, 0x26, 0xFF,
        0x00, 0x75, 0x08, 0x95, 0x02, 0x09, 0x33, 0x09, 0x34, 0x81, 0x02, 0x05, 0x09, 0x19, 0x01,
        0x29, 0x0E, 0x25, 0x01, 0x75, 0x01, 0x95, 0x0E, 0x81, 0x02, 0xC0,
    ];

    #[test]
    fn an_8bitdo_controller_is_read_by_its_own_description() {
        // An 8BitDo Pro 2, whose numbers for the right stick point past its axes.
        let layout = layout_of('W', 0x2DC8, 0x6003, 0).or(layout_of('W', 0x2DC8, 0x6103, 0));
        assert!(layout.is_some_and(|layout| layout.contains("leftx:a0")));
        let mut pad = HidPad::new(ANDROID, Some("a:b1,b:b0,rightx:a3,righty:a4,leftx:a0,lefty:a1,lefttrigger:b8,righttrigger:b9,start:b11")).unwrap();
        assert!(!pad.read(&[1, 0, 0]), "another report");
        assert!(pad.read(&[3, 0x0F, 128, 128, 128, 128, 0, 0, 0, 0]));
        assert_eq!(pad.state(), PadState::default());

        assert!(pad.read(&[3, 0x01, 255, 0, 0, 255, 255, 0, 0b10, 0b1000]));
        let state = pad.state();
        assert_eq!(
            [state.left_x, state.left_y, state.right_x, state.right_y],
            [1.0, 1.0, -1.0, -1.0]
        );
        assert_eq!((state.l2, state.r2), (0.0, 1.0));
        for input in [
            InputId::South,
            InputId::Start,
            InputId::DpadUp,
            InputId::DpadRight,
        ] {
            assert!(state.is_down(input), "{input:?}");
        }
        assert!(!state.is_down(InputId::East));
    }

    #[test]
    fn a_plain_controller_works_with_and_without_a_layout() {
        let mut report = [0u8; 12];
        report[0..2].copy_from_slice(&i16::MIN.to_le_bytes());
        report[8] = 255;
        report[10] = 0b10;
        for layout in [None, layout_of('W', 0x054C, 0x05C4, 0)] {
            let mut pad = HidPad::new(PLAIN, layout).unwrap();
            assert!(pad.read(&report));
            let state = pad.state();
            assert_eq!((state.left_x, state.right_x), (-1.0, 0.0));
            assert!(state.is_down(InputId::South));
            assert_eq!(state.l2, if layout.is_some() { 1.0 } else { 0.0 });
        }
    }

    #[test]
    fn broken_descriptions_do_no_harm() {
        for end in 0..ANDROID.len() {
            let _ = HidPad::new(&ANDROID[..end], None);
        }
        let huge = [
            0x05, 0x09, 0x19, 0x01, 0x2A, 0xFF, 0xFF, 0x25, 0x01, 0x77, 0xFF, 0xFF, 0xFF, 0xFF,
            0x97, 0xFF, 0xFF, 0xFF, 0xFF, 0x81, 0x02, 0x81, 0x02, 0xFE,
        ];
        assert!(HidPad::new(&huge, None).is_none());
        assert!(HidPad::new(&[], None).is_none());
    }

    #[test]
    fn every_layout_can_be_used() {
        let mut lines = 0;
        for line in LAYOUTS.lines().filter(|line| !line.starts_with('#')) {
            let layout = line.splitn(5, ' ').nth(4).unwrap();
            let pad = HidPad::new(ANDROID, Some(layout)).unwrap();
            assert!(!pad.links.is_empty(), "{line}");
            let _ = buttons(Some(layout));
            lines += 1;
        }
        assert!(lines > 1000);
        assert_eq!(buttons(None).len(), 13);
    }
}
