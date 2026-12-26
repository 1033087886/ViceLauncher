//! A left and a right Joy-Con work as one controller.

use super::engine::PolledPad;
use vl_core::controller::{ControllerKind, PadState};

const PAIR: &str = "joycons:";

/// The real controllers behind an id: both Joy-Cons of a pair, or just the one.
pub(super) fn halves(id: &str) -> Vec<&str> {
    match id.strip_prefix(PAIR).and_then(|both| both.split_once('+')) {
        Some((left, right)) => vec![left, right],
        None => vec![id],
    }
}

/// Joins every left Joy-Con with a right one, in the place of whichever came first. Returns the
/// left ones, whose own motion a pair does not carry.
pub(super) fn join(pads: &mut Vec<PolledPad>) -> Vec<PolledPad> {
    let mut lefts = Vec::new();
    loop {
        let find = |kind| pads.iter().position(|pad| pad.kind == kind);
        let (Some(left), Some(right)) = (
            find(ControllerKind::Switch2JoyConLeft),
            find(ControllerKind::Switch2JoyConRight),
        ) else {
            return lefts;
        };
        let pair = both(&pads[left], &pads[right]);
        lefts.push(pads[left].clone());
        pads[left.min(right)] = pair;
        pads.remove(left.max(right));
    }
}

fn both(left: &PolledPad, right: &PolledPad) -> PolledPad {
    let kind = ControllerKind::Switch2JoyConPair;
    PolledPad {
        id: format!("{PAIR}{}+{}", left.id, right.id),
        kind,
        name: kind.display_name().to_owned(),
        connection: right.connection.clone(),
        // The motion is that of the right one, as on the console: two hands never turn alike.
        state: PadState {
            buttons: left.state.buttons | right.state.buttons,
            left_x: left.state.left_x,
            left_y: left.state.left_y,
            l2: left.state.l2,
            ..right.state.clone()
        },
        requires_virtual: left.requires_virtual || right.requires_virtual,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vl_core::controller::InputId;

    fn half(id: &str, kind: ControllerKind, state: PadState) -> PolledPad {
        PolledPad {
            id: id.to_owned(),
            kind,
            name: kind.display_name().to_owned(),
            connection: "Bluetooth LE".to_owned(),
            state,
            requires_virtual: true,
        }
    }

    #[test]
    fn two_joycons_become_one_controller() {
        let right = half(
            "switch2:R",
            ControllerKind::Switch2JoyConRight,
            PadState {
                right_x: 0.5,
                gyro_z: 7.0,
                ..PadState::default().press(InputId::South)
            },
        );
        let left = half(
            "switch2:L",
            ControllerKind::Switch2JoyConLeft,
            PadState {
                left_y: -1.0,
                l2: 1.0,
                gyro_z: 99.0,
                ..PadState::default().press(InputId::DpadUp)
            },
        );
        let pro = half("switch2:P", ControllerKind::Switch2Pro, PadState::default());
        let mut pads = vec![right.clone(), pro, left];
        let lefts = join(&mut pads);
        assert_eq!((lefts.len(), lefts[0].state.gyro_z), (1, 99.0));
        assert_eq!(pads.len(), 2);
        let pair = &pads[0];
        assert_eq!(pair.kind, ControllerKind::Switch2JoyConPair);
        assert_eq!(halves(&pair.id), ["switch2:L", "switch2:R"]);
        assert!(pair.requires_virtual);
        let state = &pair.state;
        assert!(state.is_down(InputId::South) && state.is_down(InputId::DpadUp));
        assert_eq!((state.left_y, state.right_x, state.l2), (-1.0, 0.5, 1.0));
        assert_eq!(state.gyro_z, 7.0);

        // One alone stays what it is.
        let mut alone = vec![right.clone()];
        join(&mut alone);
        assert_eq!(alone, [right]);
        assert_eq!(halves("switch2:R"), ["switch2:R"]);
    }
}
