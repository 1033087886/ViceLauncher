//! Simulated PS5 controller used by the demo toggle, CLI flag, UI checks and self-tests.

use vl_core::controller::{ControllerKind, InputId, PadState};

pub const DEMO_ID: &str = "demo";
pub const DEMO_CYCLE_SECS: f32 = 8.0;

fn in_window(t: f32, start: f32, end: f32) -> bool {
    t >= start && t < end
}

fn wave(t: f32, period: f32, phase: f32) -> f32 {
    (t / period * std::f32::consts::TAU + phase).sin()
}

/// Deterministic input for the demo pad, varying over an 8 second loop.
pub fn demo_state(now: f32) -> PadState {
    let t = now.rem_euclid(DEMO_CYCLE_SECS);
    let mut state = PadState {
        battery: Some(84),
        ..PadState::default()
    };
    let press = |state: &mut PadState, input: InputId, start: f32, end: f32| {
        if in_window(t, start, end) {
            state.set_down(input, true);
        }
    };
    // Face buttons in sequence.
    press(&mut state, InputId::South, 0.0, 0.7);
    press(&mut state, InputId::East, 0.8, 1.4);
    press(&mut state, InputId::North, 1.5, 1.9);
    press(&mut state, InputId::West, 2.0, 2.4);
    // D-pad sweep.
    press(&mut state, InputId::DpadUp, 2.5, 2.75);
    press(&mut state, InputId::DpadRight, 2.75, 3.0);
    press(&mut state, InputId::DpadDown, 3.0, 3.25);
    press(&mut state, InputId::DpadLeft, 3.25, 3.5);
    // Bumpers and triggers.
    press(&mut state, InputId::L1, 3.65, 4.15);
    press(&mut state, InputId::R1, 3.9, 4.4);
    if in_window(t, 4.5, 5.4) {
        let rise = (t - 4.5) / 0.9;
        state.set_trigger(InputId::L2, rise.clamp(0.0, 1.0));
        state.set_trigger(InputId::R2, (1.0 - rise).clamp(0.0, 1.0));
    }
    // Stick clicks and system buttons.
    press(&mut state, InputId::L3, 5.5, 5.8);
    press(&mut state, InputId::R3, 5.85, 6.15);
    press(&mut state, InputId::Guide, 6.3, 6.6);
    press(&mut state, InputId::Start, 6.65, 6.95);
    press(&mut state, InputId::Back, 7.0, 7.25);
    press(&mut state, InputId::Mute, 7.3, 7.5);
    press(&mut state, InputId::Touchpad, 7.55, 7.8);
    // Sticks keep moving so the diagram and remapped keys always show life.
    state.left_x = 0.8 * wave(t, 3.2, 0.0);
    state.left_y = 0.8 * wave(t, 3.2, std::f32::consts::FRAC_PI_2);
    state.right_x = 0.65 * wave(t, 2.4, 0.6);
    state.right_y = 0.65 * wave(t, 2.4, 2.1);
    // Leans from side to side.
    let lean = 0.5 * wave(t, 4.0, 0.0);
    let speed = 0.5 * std::f32::consts::TAU / 4.0 * wave(t, 4.0, std::f32::consts::FRAC_PI_2);
    state.accel = [-lean.sin(), lean.cos(), 0.0];
    state.gyro_z = -speed.to_degrees() * super::tilt::GYRO_STEPS;
    state
}

pub fn demo_kind() -> ControllerKind {
    ControllerKind::Ps5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_pad_moves_through_every_input_and_loops() {
        let mut seen = std::collections::HashSet::new();
        for step in 0..800 {
            let state = demo_state(step as f32 * 0.01);
            for input in InputId::ALL {
                if state.is_down(input) {
                    seen.insert(input);
                }
            }
        }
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
            InputId::L2,
            InputId::R2,
            InputId::L3,
            InputId::R3,
            InputId::Back,
            InputId::Start,
            InputId::Guide,
            InputId::Mute,
            InputId::Touchpad,
        ] {
            assert!(seen.contains(&input), "demo never presses {input:?}");
        }
        assert_eq!(demo_state(0.0), demo_state(DEMO_CYCLE_SECS));
        let moving = demo_state(0.3);
        assert!(moving.left_x.abs() > 0.1 || moving.right_x.abs() > 0.1);
        assert!(moving.battery.is_some());
    }

    #[test]
    fn demo_triggers_travel_smoothly() {
        let low = demo_state(4.55);
        let high = demo_state(5.3);
        assert!(low.l2 > 0.0 && low.l2 < 0.2);
        assert!(high.l2 > 0.8);
        assert!(high.r2 < 0.2);
    }
}
