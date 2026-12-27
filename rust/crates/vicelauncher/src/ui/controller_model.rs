//! A solid controller that turns with the real one, drawn with plain paths.

use gpui::prelude::*;
use gpui::{Canvas, PathBuilder, canvas, point, px, rgb};

use super::controller_mesh::{
    DUALSENSE, DUALSHOCK4, JOYCON_LEFT, JOYCON_RIGHT, Mesh, STEAM, STEAM_2015, SWITCHPRO,
};
use super::palette::Palette;
use vl_core::controller::{ControllerKind, PadState};

type Vec3 = [f32; 3];

/// Size of the drawing. The mesh is a little over a thousand units wide.
pub const MODEL: (f32, f32) = (560.0, 430.0);
const EYE: f32 = 2600.0;
/// The player looks down at the controller in their hands.
const LOOK_DOWN: f32 = 55.0;

struct Shape {
    points: Vec<(f32, f32)>,
    /// None fills the shape.
    stroke: Option<f32>,
    color: u32,
}

fn mix(a: u32, b: u32, share: f32) -> u32 {
    let share = share.clamp(0.0, 1.0);
    [16, 8, 0].iter().fold(0, |out, shift| {
        let part = |color: u32| ((color >> shift) & 0xFF) as f32;
        out | (((part(a) + (part(b) - part(a)) * share).round() as u32) << shift)
    })
}

fn turn(q: [f32; 4], v: Vec3) -> Vec3 {
    let [w, x, y, z] = q;
    let cross = |a: Vec3, b: Vec3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let t = cross([x, y, z], v).map(|part| part * 2.0);
    let u = cross([x, y, z], t);
    [0, 1, 2].map(|axis| v[axis] + w * t[axis] + u[axis])
}

/// Everything to draw, back to front.
fn shapes(mesh: &Mesh, held: [f32; 4], state: &PadState, p: &Palette) -> Vec<Shape> {
    let (sin, cos) = LOOK_DOWN.to_radians().sin_cos();
    let scale = MODEL.0 / 1440.0;
    let view = |x: f32, height: f32, y: f32| {
        let [x, up, near] = turn(held, [x, height, y]);
        [x, up * cos - near * sin, up * sin + near * cos]
    };
    let flat = |[x, y, z]: Vec3| {
        let size = scale * EYE / (EYE - z);
        (MODEL.0 / 2.0 + x * size, MODEL.1 / 2.0 - y * size)
    };
    let corners = |flat: &'static [i16]| -> Vec<(f32, f32)> {
        flat.as_chunks::<2>()
            .0
            .iter()
            .map(|at| (f32::from(at[0]), f32::from(at[1])))
            .collect()
    };
    let (dark, light) = if p.dark {
        (mix(p.panel2, p.tab, 0.12), mix(p.panel2, p.tab, 0.6))
    } else {
        (mix(p.line, p.tab, 0.55), mix(p.panel, p.line, 0.35))
    };
    let shade = |amount: f32| mix(dark, light, amount);

    let (outer, inner) = (corners(mesh.outline), corners(mesh.inner));
    let ring = |points: &[(f32, f32)], height: f32| -> Vec<Vec3> {
        points.iter().map(|(x, y)| view(*x, height, *y)).collect()
    };
    let half = mesh.half;
    let rings = [
        ring(&inner, -half),
        ring(&outer, -half * 0.35),
        ring(&outer, half * 0.35),
        ring(&inner, half),
    ];
    // Positive when the corners run the way they do for somebody looking at the outside.
    let facing = |points: &[(f32, f32)]| -> f32 {
        points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
            .sum()
    };
    let fill = |points, color| Shape {
        points,
        stroke: None,
        color,
    };
    let lit = |a: Vec3, b: Vec3, c: Vec3| {
        let (u, v) = (
            [0, 1, 2].map(|i| b[i] - a[i]),
            [0, 1, 2].map(|i| c[i] - a[i]),
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let size = n
            .iter()
            .map(|part| part * part)
            .sum::<f32>()
            .sqrt()
            .max(1e-3);
        // Only sides that face the player are drawn.
        let size = if n[2] < 0.0 { -size } else { size };
        // Light from above, a little to the left and from the player's side.
        ((n[0] * -0.3 + n[1] * 0.75 + n[2] * 0.59) / size).max(0.0)
    };

    let mut sides: Vec<(f32, Shape)> = Vec::new();
    let count = outer.len();
    for band in rings.windows(2) {
        for at in 0..count {
            let next = (at + 1) % count;
            let quad = [band[0][at], band[0][next], band[1][next], band[1][at]];
            let points: Vec<(f32, f32)> = quad.iter().map(|corner| flat(*corner)).collect();
            if facing(&points) <= 0.0 {
                continue;
            }
            let near = quad.iter().map(|corner| corner[2]).sum::<f32>();
            let color = shade(lit(quad[0], quad[1], quad[2]));
            sides.push((near, fill(points, color)));
        }
    }
    sides.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    for (_, side) in sides {
        // The same color round the edge hides the seam to the next piece.
        let mut edge = side.points.clone();
        edge.push(edge[0]);
        out.push(Shape {
            points: edge,
            stroke: Some(1.0),
            color: side.color,
        });
        out.push(side);
    }

    let third = count / 3;
    let face = |ring: &[Vec3]| -> Vec<(f32, f32)> { ring.iter().map(|at| flat(*at)).collect() };
    let (bottom, top) = (face(&rings[0]), face(&rings[3]));
    if facing(&bottom) < 0.0 {
        let light = lit(rings[0][0], rings[0][third], rings[0][2 * third]);
        out.push(fill(bottom, shade(light)));
    }
    if facing(&top) <= 0.0 {
        return out;
    }
    let light = lit(rings[3][0], rings[3][third], rings[3][2 * third]);
    out.push(fill(top, shade(light)));
    let ink = mix(shade(light), if p.dark { p.text } else { p.tab }, 0.6);
    for line in mesh.lines {
        out.push(Shape {
            points: corners(line)
                .iter()
                .map(|(x, y)| flat(view(*x, half, *y)))
                .collect(),
            stroke: Some(1.0),
            color: ink,
        });
    }
    let pushed = [(state.left_x, state.left_y), (state.right_x, state.right_y)];
    for (stick, (push_x, push_y)) in mesh.sticks.iter().zip(pushed) {
        let Some([x, y, size]) = stick.map(|stick| stick.map(f32::from)) else {
            continue;
        };
        let disc = |height: f32, size: f32| -> Vec<(f32, f32)> {
            let lean = height * 0.4;
            (0..28)
                .map(|step| (step as f32 / 28.0 * std::f32::consts::TAU).sin_cos())
                .map(|(sin, cos)| {
                    flat(view(
                        x + push_x * lean + sin * size,
                        half + height,
                        y - push_y * lean + cos * size,
                    ))
                })
                .collect()
        };
        for step in 0..5 {
            out.push(fill(disc(step as f32 * 7.0, size * 0.55), shade(0.1)));
        }
        for step in 0..5 {
            out.push(fill(
                disc(32.0 + step as f32 * 4.0, size * 0.9),
                shade(0.25),
            ));
        }
        let cap = disc(50.0, size * 0.9);
        let rim = [cap.clone(), vec![cap[0]]].concat();
        out.push(fill(cap, shade(light * 0.8)));
        out.push(Shape {
            points: rim,
            stroke: Some(1.2),
            color: ink,
        });
    }
    out
}

/// Two Joy-Cons next to each other. They never touch, however they are turned.
fn pair_shapes(left: [f32; 4], right: [f32; 4], state: &PadState, p: &Palette) -> Vec<Shape> {
    let mut out = Vec::new();
    for (mesh, held, middle) in [(&JOYCON_LEFT, left, 0.25), (&JOYCON_RIGHT, right, 0.75)] {
        out.extend(shapes(mesh, held, state, p).into_iter().map(|mut shape| {
            for (x, _) in &mut shape.points {
                *x += MODEL.0 * (middle - 0.5);
            }
            shape
        }));
    }
    out
}

/// The controller as it is held now. Only the kinds with motion sensors have a shape.
/// `left` is the left one of a Joy-Con pair, `held` then the right one.
pub fn controller_model(
    kind: ControllerKind,
    held: [f32; 4],
    left: Option<[f32; 4]>,
    state: &PadState,
    p: &Palette,
) -> Canvas<()> {
    let mesh = match kind {
        ControllerKind::Ps4 => &DUALSHOCK4,
        ControllerKind::Switch2Pro => &SWITCHPRO,
        ControllerKind::Switch2JoyConLeft => &JOYCON_LEFT,
        ControllerKind::Steam => &STEAM,
        ControllerKind::Steam2015 => &STEAM_2015,
        ControllerKind::Switch2JoyConRight | ControllerKind::Switch2JoyConPair => &JOYCON_RIGHT,
        _ => &DUALSENSE,
    };
    let shapes = match left {
        Some(left) => pair_shapes(left, held, state, p),
        None => shapes(mesh, held, state, p),
    };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for shape in &shapes {
                let mut path = match shape.stroke {
                    Some(width) => PathBuilder::stroke(px(width)),
                    None => PathBuilder::fill(),
                };
                let mut points = shape
                    .points
                    .iter()
                    .map(|(x, y)| bounds.origin + point(px(*x), px(*y)));
                let Some(first) = points.next() else {
                    continue;
                };
                path.move_to(first);
                for at in points {
                    path.line_to(at);
                }
                if shape.stroke.is_none() {
                    path.close();
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(shape.color));
                }
            }
        },
    )
    .flex_none()
    .w(px(MODEL.0))
    .h(px(MODEL.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::palette::palette;

    fn around(axis: usize, degrees: f32) -> [f32; 4] {
        let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
        let mut q = [cos, 0.0, 0.0, 0.0];
        q[axis + 1] = sin;
        q
    }

    #[test]
    fn every_way_of_holding_it_stays_in_the_picture() {
        for mesh in [
            &DUALSENSE,
            &DUALSHOCK4,
            &SWITCHPRO,
            &JOYCON_LEFT,
            &JOYCON_RIGHT,
            &STEAM,
            &STEAM_2015,
        ] {
            assert_eq!(mesh.outline.len(), mesh.inner.len());
            for axis in 0..3 {
                for step in 0..24 {
                    let held = around(axis, step as f32 * 15.0);
                    let shapes = shapes(mesh, held, &PadState::default(), palette("dark", true));
                    assert!(!shapes.is_empty());
                    for (x, y) in shapes.iter().flat_map(|shape| &shape.points) {
                        assert!((0.0..=MODEL.0).contains(x) && (0.0..=MODEL.1).contains(y));
                    }
                }
            }
        }
    }

    #[test]
    fn two_joycons_never_touch() {
        for axis in 0..3 {
            for step in 0..24 {
                let held = around(axis, step as f32 * 15.0);
                let (state, p) = (PadState::default(), palette("dark", true));
                let shapes = pair_shapes(held, held, &state, p);
                let (left, right) =
                    shapes.split_at(super::shapes(&JOYCON_LEFT, held, &state, p).len());
                let across = |half: &[Shape]| -> Vec<f32> {
                    half.iter()
                        .flat_map(|shape| shape.points.iter().map(|at| at.0))
                        .collect()
                };
                let most = across(left).into_iter().fold(f32::MIN, f32::max);
                let least = across(right).into_iter().fold(f32::MAX, f32::min);
                assert!(most <= least, "{most} {least}, axis {axis}, step {step}");
                for (x, _) in shapes.iter().flat_map(|shape| &shape.points) {
                    assert!((0.0..=MODEL.0).contains(x));
                }
            }
        }
    }

    #[test]
    fn the_buttons_show_from_above_only() {
        let lines = |held| {
            let shapes = shapes(
                &DUALSENSE,
                held,
                &PadState::default(),
                palette("dark", true),
            );
            shapes
                .iter()
                .filter(|shape| shape.stroke == Some(1.2))
                .count()
        };
        assert_eq!(lines(around(0, 0.0)), 2);
        assert_eq!(lines(around(2, 180.0)), 0);
        // Leaning it right lowers its right side.
        let edge = |held| {
            shapes(
                &DUALSENSE,
                held,
                &PadState::default(),
                palette("dark", true),
            )
            .iter()
            .flat_map(|shape| shape.points.clone())
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
            .1
        };
        assert!(edge(around(2, -30.0)) > edge(around(2, 0.0)) + 20.0);
    }
}
