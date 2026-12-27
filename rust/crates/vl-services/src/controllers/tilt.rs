//! How a controller is held: the gyroscope for quick turns, gravity to keep them honest.
//!
//! Everything here uses one frame: x to the right, y out of the buttons, z towards the player.
//! That is how SDL reports every controller, and turning is counted counterclockwise.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use vl_core::controller::{ControllerKind, PadState, Tilt};

/// Gyroscope steps for one degree a second, about the same on every supported controller.
pub(super) const GYRO_STEPS: f32 = 16.4;
/// How long the controller has to lie still to set it level.
const LEVEL_SECS: f32 = 1.0;

type Quat = [f32; 4];
type Vec3 = [f32; 3];

/// What setting a controller level found out about it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Level {
    /// How it lies on a flat surface, as w, x, y, z.
    pub turn: Quat,
    /// What the gyroscope reports while nobody moves it.
    pub drift: Vec3,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            turn: STILL,
            drift: [0.0; 3],
        }
    }
}

pub type Levels = HashMap<String, Level>;

const STILL: Quat = [1.0, 0.0, 0.0, 0.0];

fn mul(a: Quat, b: Quat) -> Quat {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

fn back(q: Quat) -> Quat {
    [q[0], -q[1], -q[2], -q[3]]
}

fn unit(q: Quat) -> Quat {
    let size = q.iter().map(|part| part * part).sum::<f32>().sqrt();
    if size.is_finite() && size > 1e-6 {
        q.map(|part| part / size)
    } else {
        STILL
    }
}

fn turned(q: Quat, v: Vec3) -> Vec3 {
    let [_, x, y, z] = mul(mul(q, [0.0, v[0], v[1], v[2]]), back(q));
    [x, y, z]
}

/// The shortest turn that brings `up` (as the controller feels it) to straight up.
fn upright(up: Vec3) -> Quat {
    let size = length(up).max(1e-6);
    let [x, y, z] = up.map(|part| part / size);
    if y < -0.999 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    unit([1.0 + y, -z, 0.0, x])
}

fn length(v: Vec3) -> f32 {
    v.iter().map(|part| part * part).sum::<f32>().sqrt()
}

/// Sensor axes to the shared frame. Switch 2 and Steam Controllers count y away from the player and z up.
fn framed(kind: ControllerKind, [x, y, z]: Vec3) -> Vec3 {
    match kind {
        ControllerKind::Switch2Pro
        | ControllerKind::Switch2JoyConLeft
        | ControllerKind::Switch2JoyConRight
        | ControllerKind::Switch2JoyConPair
        | ControllerKind::Steam
        | ControllerKind::Steam2015 => [x, z, -y],
        _ => [x, y, z],
    }
}

#[derive(Default)]
struct Leveling {
    secs: f32,
    reads: f32,
    gyro: Vec3,
    accel: Vec3,
}

/// Follows one controller.
#[derive(Default)]
pub(super) struct Motion {
    pub level: Level,
    turn: Option<Quat>,
    leveling: Option<Leveling>,
    last: Vec3,
    calm: u32,
}

impl Motion {
    pub fn new(level: Level) -> Self {
        Self {
            level: Level {
                turn: unit(level.turn),
                ..level
            },
            ..Self::default()
        }
    }

    pub fn start_leveling(&mut self) {
        self.leveling = Some(Leveling::default());
    }

    /// The reading without the sensor's own drift, and how the controller is held.
    /// The last part is true once, when it has just been set level.
    pub fn update(
        &mut self,
        kind: ControllerKind,
        state: &PadState,
        dt: f32,
    ) -> (PadState, Option<Tilt>, bool) {
        let read = [state.gyro_x, state.gyro_y, state.gyro_z];
        self.learn_drift(read);
        let gone = length(state.accel) < 0.01;
        let done = !gone && self.lie_still(kind, read, state.accel, dt);
        let drift = self.level.drift;
        let calm = PadState {
            gyro_x: read[0] - drift[0],
            gyro_y: read[1] - drift[1],
            gyro_z: read[2] - drift[2],
            ..state.clone()
        };
        if gone {
            return (calm, None, false);
        }
        let up = framed(kind, state.accel);
        let mut spin = framed(kind, [calm.gyro_x, calm.gyro_y, calm.gyro_z])
            .map(|steps| (steps / GYRO_STEPS).to_radians());
        let mut turn = *self.turn.get_or_insert_with(|| upright(up));
        // Only a controller that is not being shaken feels gravity alone.
        let pull = length(up);
        if (0.85..1.15).contains(&pull) {
            let [ax, ay, az] = up.map(|part| part / pull);
            let [bx, by, bz] = turned(back(turn), [0.0, 1.0, 0.0]);
            let off = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
            for (spin, off) in spin.iter_mut().zip(off) {
                *spin += off * 2.0;
            }
        }
        let step = mul(turn, [0.0, spin[0], spin[1], spin[2]]);
        for (part, step) in turn.iter_mut().zip(step) {
            *part += step * 0.5 * dt;
        }
        turn = unit(turn);
        self.turn = Some(turn);

        let shown = mul(turn, back(self.level.turn));
        let [x, y, z] = turned(back(shown), [0.0, 1.0, 0.0]);
        let tilt = Tilt {
            turn: shown,
            right: (-x).atan2(y.hypot(z)).to_degrees(),
            forward: z.atan2(x.hypot(y)).to_degrees(),
            leveling: self.leveling.is_some(),
        };
        (calm, Some(tilt), done)
    }

    /// Every sensor is a little off, which would make the pointer drift. Learns by how much from
    /// a controller that lies still.
    fn learn_drift(&mut self, read: Vec3) {
        let still = read
            .iter()
            .zip(&self.last)
            .all(|(now, before)| now.abs() < 300.0 && (now - before).abs() < 20.0);
        self.last = read;
        self.calm = if still { self.calm + 1 } else { 0 };
        if self.calm > 60 {
            for (drift, now) in self.level.drift.iter_mut().zip(read) {
                *drift += (now - *drift) * 0.05;
            }
        }
    }

    /// Waits until the controller has been still for a moment, then takes that as level.
    fn lie_still(&mut self, kind: ControllerKind, gyro: Vec3, accel: Vec3, dt: f32) -> bool {
        let Some(wait) = self.leveling.as_mut() else {
            return false;
        };
        let count = wait.reads.max(1.0);
        let moved = |now: Vec3, sum: Vec3, room: f32| {
            now.iter()
                .zip(sum)
                .any(|(now, sum)| (now - sum / count).abs() > room)
        };
        let resting = gyro.iter().all(|now| now.abs() < 300.0);
        if !resting
            || wait.reads > 0.0 && (moved(gyro, wait.gyro, 60.0) || moved(accel, wait.accel, 0.05))
        {
            *wait = Leveling::default();
            return false;
        }
        wait.secs += dt;
        wait.reads += 1.0;
        for axis in 0..3 {
            wait.gyro[axis] += gyro[axis];
            wait.accel[axis] += accel[axis];
        }
        if wait.secs < LEVEL_SECS {
            return false;
        }
        let turn = upright(framed(kind, wait.accel));
        self.level = Level {
            turn,
            drift: wait.gyro.map(|sum| sum / wait.reads),
        };
        self.turn = Some(turn);
        self.leveling = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PS5: ControllerKind = ControllerKind::Ps5;

    fn hold(motion: &mut Motion, kind: ControllerKind, state: &PadState, ticks: usize) -> Tilt {
        let mut tilt = None;
        for _ in 0..ticks {
            tilt = motion.update(kind, state, 0.008).1;
        }
        tilt.expect("it has an accelerometer")
    }

    /// A controller leaning right (and forward) by some degrees, feeling only gravity.
    fn leaning(right: f32, forward: f32) -> PadState {
        let (r, f) = (right.to_radians(), forward.to_radians());
        PadState {
            accel: [-r.sin(), r.cos() * f.cos(), r.cos() * f.sin()],
            ..PadState::default()
        }
    }

    #[test]
    fn gravity_shows_which_way_it_leans() {
        let tilt = hold(&mut Motion::default(), PS5, &leaning(30.0, 0.0), 10);
        assert!((tilt.right - 30.0).abs() < 0.5 && tilt.forward.abs() < 0.5);
        let tilt = hold(&mut Motion::default(), PS5, &leaning(0.0, 20.0), 10);
        assert!((tilt.forward - 20.0).abs() < 0.5 && tilt.right.abs() < 0.5);
        // A Switch 2 controller has its axes elsewhere: up is z.
        let flat = PadState {
            accel: [0.0, 0.0, 1.0],
            ..PadState::default()
        };
        let tilt = hold(
            &mut Motion::default(),
            ControllerKind::Switch2Pro,
            &flat,
            10,
        );
        assert!(tilt.right.abs() < 0.5 && tilt.forward.abs() < 0.5);
    }

    #[test]
    fn the_gyroscope_and_gravity_agree_on_the_way_it_turns() {
        // Turning right at 90 degrees a second for a third of a second.
        let mut motion = Motion::default();
        hold(&mut motion, PS5, &leaning(0.0, 0.0), 5);
        let mut tilt = Tilt::default();
        for tick in 1..=42 {
            let state = PadState {
                gyro_z: -90.0 * GYRO_STEPS,
                ..leaning(90.0 * 0.008 * tick as f32, 0.0)
            };
            tilt = motion.update(PS5, &state, 0.008).1.unwrap();
        }
        assert!((tilt.right - 30.2).abs() < 0.5, "{tilt:?}");
        // Shaken so hard that gravity is lost, the gyroscope alone still knows.
        let mut motion = Motion::default();
        hold(&mut motion, PS5, &leaning(0.0, 0.0), 5);
        let state = PadState {
            gyro_x: -90.0 * GYRO_STEPS,
            accel: [0.0, 3.0, 0.0],
            ..PadState::default()
        };
        let tilt = hold(&mut motion, PS5, &state, 42);
        assert!((tilt.forward - 30.2).abs() < 0.5, "{tilt:?}");
    }

    #[test]
    fn a_flat_surface_becomes_level_only_once_it_lies_still() {
        let mut motion = Motion::default();
        // It rests on its grips, leaning back, with a sensor that is a little off.
        let resting = PadState {
            gyro_y: 60.0,
            ..leaning(0.0, -15.0)
        };
        assert!(hold(&mut motion, PS5, &resting, 5).forward < -14.0);
        motion.start_leveling();
        let shaken = PadState {
            gyro_x: 2000.0,
            ..resting.clone()
        };
        for _ in 0..200 {
            assert!(!motion.update(PS5, &shaken, 0.008).2);
        }
        let done = (0..140)
            .filter(|_| motion.update(PS5, &resting, 0.008).2)
            .count();
        assert_eq!(done, 1);
        let (calm, tilt, _) = motion.update(PS5, &resting, 0.008);
        let tilt = tilt.unwrap();
        assert!(calm.gyro_y.abs() < 5.0 && !tilt.leveling);
        assert!(tilt.forward.abs() < 0.5 && tilt.right.abs() < 0.5);
        // The next start remembers it.
        let mut again = Motion::new(motion.level);
        assert!(hold(&mut again, PS5, &resting, 5).forward.abs() < 0.5);
    }

    #[test]
    fn a_resting_gyroscope_stops_pulling_the_pointer() {
        let mut motion = Motion::default();
        let mut read = |gyro_y: f32| {
            let state = PadState {
                gyro_y,
                ..PadState::default()
            };
            motion.update(PS5, &state, 0.008).0.gyro_y
        };
        for _ in 0..300 {
            read(60.0);
        }
        assert!(read(60.0).abs() < 5.0);
        assert!((read(1660.0) - 1600.0).abs() < 5.0);
    }
}
