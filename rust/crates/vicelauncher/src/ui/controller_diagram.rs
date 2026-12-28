//! Live controller diagrams for the Controllers tab.
//!
//! Layered vector line art (GPUI SVG alpha masks tinted per theme) draws the controller
//! shell; accent-filled press shapes render behind the line art for pressed inputs, and
//! separate knob layers glide inside the stick wells for live stick movement.

use crate::ui::language::ParentElement;
use gpui::prelude::*;
use gpui::{AnyElement, SharedString, Svg, div, px, rgb, svg};

use super::controller_art;
use super::palette::Palette;
use vl_core::controller::{ControllerKind, InputId, PadState};

const W: f32 = 540.0;
const H: f32 = 320.0;

fn layer(
    path: &'static str,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    color: u32,
    opacity: f32,
) -> Svg {
    svg()
        .path(SharedString::from(path))
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .h(px(height))
        .text_color(rgb(color))
        .opacity(opacity)
}

/// Highlight strength for an input: digital buttons light fully, triggers follow travel.
fn press_alpha(input: InputId, state: &PadState) -> Option<f32> {
    match input {
        InputId::L2 | InputId::R2 => {
            let (value, pressed) = if input == InputId::L2 {
                (state.l2, state.is_down(InputId::L2))
            } else {
                (state.r2, state.is_down(InputId::R2))
            };
            let level = if pressed { value.max(0.5) } else { value }.clamp(0.0, 1.0);
            (level > 0.02).then(|| (0.25 + 0.65 * level).min(0.9))
        }
        _ => state.is_down(input).then_some(0.9),
    }
}

/// Draws the live diagram for a controller kind at its usual size (540 x 320).
pub fn controller_diagram(kind: ControllerKind, state: &PadState, p: &Palette) -> AnyElement {
    controller_diagram_sized(kind, state, W, p)
}

/// The same diagram at another width.
pub fn controller_diagram_sized(
    kind: ControllerKind,
    state: &PadState,
    box_width: f32,
    p: &Palette,
) -> AnyElement {
    let box_height = box_width * H / W;
    let arts = controller_art::diagrams(kind);
    let full: f32 = arts.iter().map(|art| art.view_width).sum();
    let line = if p.dark { p.tab } else { p.text };
    let accent = p.accent;

    let mut layers: Vec<AnyElement> = Vec::new();
    let mut start = 0.0;
    for art in arts {
        let scale = (box_width / full).min(box_height / art.view_height);
        let width = art.view_width * scale;
        let height = art.view_height * scale;
        let left = (box_width - full * scale) * 0.5 + start * scale;
        let top = (box_height - height) * 0.5;
        start += art.view_width;
        for &(input, path) in art.presses {
            if let Some(alpha) = press_alpha(input, state) {
                layers
                    .push(layer(path, left, top, width, height, accent, alpha).into_any_element());
            }
        }
        layers.push(layer(art.base, left, top, width, height, line, 1.0).into_any_element());
        let knobs = [
            (art.knob_left, state.left_x, state.left_y),
            (art.knob_right, state.right_x, state.right_y),
        ];
        for (path, x, y) in knobs {
            if let Some(path) = path {
                let dx = x.clamp(-1.0, 1.0) * art.stick_travel;
                let dy = -y.clamp(-1.0, 1.0) * art.stick_travel;
                layers.push(
                    layer(path, left + dx, top + dy, width, height, line, 1.0).into_any_element(),
                );
            }
        }
    }

    div()
        .relative()
        .flex_none()
        .w(px(box_width))
        .h(px(box_height))
        .children(layers)
        .into_any_element()
}

pub fn diagram_size() -> (f32, f32) {
    (W, H)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagram_constants_are_sane() {
        let (width, height) = diagram_size();
        assert_eq!((width, height), (W, H));
        assert!(width > 400.0);
        assert!(height > 250.0);
    }

    #[test]
    fn every_controller_family_has_live_press_art() {
        let ps5 = &controller_art::diagrams(ControllerKind::Ps5)[0];
        assert!(
            ps5.presses
                .iter()
                .any(|(input, _)| *input == InputId::Touchpad)
        );
        assert!(ps5.presses.iter().any(|(input, _)| *input == InputId::L2));
        assert!(ps5.knob_left.is_some() && ps5.knob_right.is_some());

        let xbox = &controller_art::diagrams(ControllerKind::Xbox)[0];
        assert!(
            xbox.presses
                .iter()
                .any(|(input, _)| *input == InputId::Capture)
        );
        assert!(xbox.knob_left.is_some() && xbox.knob_right.is_some());

        let switch = &controller_art::diagrams(ControllerKind::Switch2Pro)[0];
        for input in [InputId::GL, InputId::GR, InputId::C, InputId::Capture] {
            assert!(switch.presses.iter().any(|(i, _)| *i == input));
        }

        let left = &controller_art::diagrams(ControllerKind::Switch2JoyConLeft)[0];
        assert!(left.knob_left.is_some() && left.knob_right.is_none());
        assert!(
            left.presses
                .iter()
                .any(|(input, _)| *input == InputId::SlLeft)
        );
        assert!(
            left.presses
                .iter()
                .any(|(input, _)| *input == InputId::DpadUp)
        );

        let right = &controller_art::diagrams(ControllerKind::Switch2JoyConRight)[0];
        assert!(right.knob_right.is_some() && right.knob_left.is_none());
        assert!(right.presses.iter().any(|(input, _)| *input == InputId::C));
        assert!(
            right
                .presses
                .iter()
                .any(|(input, _)| *input == InputId::East)
        );
    }

    #[test]
    fn triggers_follow_analog_travel_and_digital_buttons_light_fully() {
        let mut state = PadState::default();
        assert_eq!(press_alpha(InputId::South, &state), None);
        assert_eq!(press_alpha(InputId::L2, &state), None);
        state.set_trigger(InputId::L2, 0.4);
        let half = press_alpha(InputId::L2, &state).unwrap();
        assert!(half > 0.25 && half < 0.7);
        state.set_trigger(InputId::L2, 1.0);
        let full = press_alpha(InputId::L2, &state).unwrap();
        assert!(full > half);
        let pressed = PadState::default().press(InputId::South);
        assert_eq!(press_alpha(InputId::South, &pressed), Some(0.9));
    }
}
