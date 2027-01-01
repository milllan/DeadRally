//! Simple bodies made of a few sides, for who has no model of a thing.

use deadrally_core::world::Picture;

use crate::maths::Vec3;
use crate::model::{FLOATS, Model, Part, Wheel};

/// The body of a mine, a flat drum with a lamp on it, for who has no model of it.
pub fn mine() -> Model {
    let ring = |radius: f32, y: f32, step: usize| {
        let turn = (step % 8) as f32 / 8.0 * std::f32::consts::TAU;
        Vec3::new(radius * turn.cos(), y, -radius * turn.sin())
    };
    let drum = |name: &str, rings: &[(f32, f32)], colour: f32| {
        let mut part = Part {
            name: name.to_owned(),
            corners: Vec::new(),
            order: Vec::new(),
            at: Vec3::default(),
            wheel: None,
        };
        for two in rings.windows(2) {
            let ([low, high], ring) = ([two[0], two[1]], &ring);
            for step in 0..8 {
                let foot = |step| ring(low.0, low.1, step);
                let top = |step| ring(high.0, high.1, step);
                let corners = [foot(step), foot(step + 1), top(step + 1), top(step)];
                side(&mut part, &corners, colour);
            }
        }
        let (radius, y) = rings[rings.len() - 1];
        let lid: Vec<Vec3> = (0..8).map(|step| ring(radius, y, step)).collect();
        side(&mut part, &lid, colour);
        part
    };
    Model {
        parts: vec![
            drum("body", &[(0.55, 0.0), (0.5, 0.14), (0.26, 0.26)], 0.25),
            drum("lamp", &[(0.15, 0.24), (0.11, 0.38)], 0.75),
        ],
        colour: Picture {
            width: 2,
            height: 1,
            pixels: vec![[74, 68, 60, 0], [190, 40, 14, 0]],
        },
        finish: Picture {
            width: 2,
            height: 1,
            pixels: vec![[0, 110, 90, 255], [0, 60, 0, 255]],
        },
        glow: Picture {
            width: 2,
            height: 1,
            pixels: vec![[0; 4], [0, 0, 255, 255]],
        },
        worn: None,
        is_plain: true,
    }
}

/// A car of a few boxes, for who has no model of it.
pub fn car() -> Model {
    // Its picture is of so many colours: the paint, the glass, the rubber, the tail lamps, the head
    // lamps and the bumpers.
    const COLOURS: f32 = 6.0;
    const PAINT: f32 = 0.5 / COLOURS;
    const GLASS: f32 = 1.5 / COLOURS;
    const RUBBER: f32 = 2.5 / COLOURS;
    const TAIL: f32 = 3.5 / COLOURS;
    const HEAD: f32 = 4.5 / COLOURS;
    const BUMPER: f32 = 5.5 / COLOURS;
    let mut body = Part {
        name: "body".to_owned(),
        corners: Vec::new(),
        order: Vec::new(),
        at: Vec3::default(),
        wheel: None,
    };
    // From, to, how much shorter and narrower its top is, and its colour.
    let boxes = [
        ([-2.1, 0.3, -0.85], [2.1, 0.8, 0.85], [0.12, 0.08], PAINT),
        ([-1.35, 0.8, -0.72], [0.75, 1.25, 0.72], [0.5, 0.14], GLASS),
        ([-0.86, 1.25, -0.6], [0.26, 1.29, 0.6], [0.0, 0.0], PAINT),
        // What holds the roof up between its side panes.
        ([-0.4, 0.8, -0.73], [-0.28, 1.25, 0.73], [0.0, 0.14], PAINT),
        ([-1.9, 0.2, -0.78], [1.9, 0.3, 0.78], [0.0, 0.0], RUBBER),
        ([-2.18, 0.3, -0.84], [-2.05, 0.48, 0.84], [0.0, 0.0], BUMPER),
        ([2.05, 0.3, -0.84], [2.18, 0.48, 0.84], [0.0, 0.0], BUMPER),
        ([-2.13, 0.55, -0.75], [-2.0, 0.68, -0.35], [0.0, 0.0], TAIL),
        ([-2.13, 0.55, 0.35], [-2.0, 0.68, 0.75], [0.0, 0.0], TAIL),
        ([2.0, 0.54, -0.74], [2.13, 0.7, -0.4], [0.0, 0.0], HEAD),
        ([2.0, 0.54, 0.4], [2.13, 0.7, 0.74], [0.0, 0.0], HEAD),
    ];
    for (from, to, narrow, colour) in boxes {
        block(&mut body, from, to, narrow, colour);
    }
    let mut parts = vec![body];
    for (x, front) in [(1.3, true), (-1.25, false)] {
        for z in [-0.8, 0.8] {
            parts.push(wheel(Vec3::new(x, 0.34, z), front, RUBBER));
        }
    }
    Model {
        parts,
        colour: Picture {
            width: 6,
            height: 1,
            pixels: vec![
                [0, 0, 0, 255],
                [22, 26, 34, 0],
                [18, 18, 18, 0],
                [150, 10, 8, 0],
                [200, 196, 180, 0],
                [52, 52, 56, 0],
            ],
        },
        finish: Picture {
            width: 6,
            height: 1,
            // Its flat sides would shine all at once were they as smooth as real ones.
            pixels: vec![
                [0, 210, 0, 255],
                [0, 90, 0, 255],
                [0, 220, 0, 255],
                [0, 90, 0, 255],
                [0, 90, 0, 255],
                [0, 130, 200, 255],
            ],
        },
        glow: Picture {
            width: 6,
            height: 1,
            pixels: vec![
                [0; 4],
                [0; 4],
                [0; 4],
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0; 4],
            ],
        },
        worn: None,
        is_plain: true,
    }
}

/// Three spikes for the front of a car, which is where they begin, for who has no model of them.
pub fn spikes() -> Model {
    const HIGH: f32 = 0.56;
    const LONG: f32 = 0.8;
    const WIDE: f32 = 0.13;
    let mut part = Part {
        name: "spikes".to_owned(),
        corners: Vec::new(),
        order: Vec::new(),
        at: Vec3::default(),
        wheel: None,
    };
    for z in [-0.55, 0.0, 0.55] {
        // Round it as seen from before the car, against the clock.
        let foot = [[0.0, -WIDE], [WIDE, 0.0], [0.0, WIDE], [-WIDE, 0.0]];
        let foot = foot.map(|[up, aside]| Vec3::new(-0.1, HIGH + up, z + aside));
        let tip = Vec3::new(LONG, HIGH, z);
        for at in 0..4 {
            side(&mut part, &[foot[at], foot[(at + 1) % 4], tip], 0.5);
        }
    }
    let plain = |pixel| Picture {
        width: 1,
        height: 1,
        pixels: vec![pixel],
    };
    Model {
        parts: vec![part],
        colour: plain([176, 176, 184, 0]),
        finish: plain([0, 110, 120, 255]),
        glow: plain([0; 4]),
        worn: None,
        is_plain: true,
    }
}

/// A flat side with these corners, in a row round it, added to `part`.
fn side(part: &mut Part, corners: &[Vec3], colour: f32) {
    let way = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .unit();
    let first = (part.corners.len() / FLOATS) as u32;
    for corner in corners {
        part.corners.extend(corner.0);
        part.corners.extend(way.0);
        part.corners.extend([colour, 0.5]);
    }
    for at in 2..corners.len() as u32 {
        part.order.extend([first, first + at - 1, first + at]);
    }
}

fn block(part: &mut Part, from: [f32; 3], to: [f32; 3], narrow: [f32; 2], colour: f32) {
    let foot = |x: f32, z: f32| Vec3::new(x, from[1], z);
    let top = |x: f32, z: f32| {
        let by = |at: f32, low: f32, by: f32| at + if at == low { by } else { -by };
        Vec3::new(by(x, from[0], narrow[0]), to[1], by(z, from[2], narrow[1]))
    };
    // Round it as seen from above, against the clock.
    let round = [
        [from[0], to[2]],
        [to[0], to[2]],
        [to[0], from[2]],
        [from[0], from[2]],
    ];
    side(part, &round.map(|[x, z]| top(x, z)), colour);
    for at in 0..4 {
        let [a, b] = [round[at], round[(at + 1) % 4]];
        let corners = [
            foot(a[0], a[1]),
            foot(b[0], b[1]),
            top(b[0], b[1]),
            top(a[0], a[1]),
        ];
        side(part, &corners, colour);
    }
}

fn wheel(at: Vec3, front: bool, colour: f32) -> Part {
    const CORNERS: usize = 14;
    const HALF: f32 = 0.12;
    let radius = at.0[1];
    let mut part = Part {
        name: "wheel".to_owned(),
        corners: Vec::new(),
        order: Vec::new(),
        at,
        wheel: Some(Wheel { front, radius }),
    };
    let rim = |step: usize, z: f32| {
        let turn = step as f32 / CORNERS as f32 * std::f32::consts::TAU;
        Vec3::new(radius * turn.cos(), radius * turn.sin(), z)
    };
    let near: Vec<Vec3> = (0..CORNERS).map(|step| rim(step, HALF)).collect();
    let far: Vec<Vec3> = (0..CORNERS).rev().map(|step| rim(step, -HALF)).collect();
    side(&mut part, &near, colour);
    side(&mut part, &far, colour);
    for step in 0..CORNERS {
        let corners = [
            rim(step, HALF),
            rim(step, -HALF),
            rim(step + 1, -HALF),
            rim(step + 1, HALF),
        ];
        side(&mut part, &corners, colour);
    }
    part
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spikes_sides_look_outwards() {
        let part = &spikes().parts[0];
        for three in part.corners.as_chunks::<{ 3 * FLOATS }>().0 {
            let sum = |k: usize| three[k] + three[FLOATS + k] + three[2 * FLOATS + k];
            // Off the spike's own middle line, a third of it at the tip.
            let out = [1, 2].map(|k| sum(k) / 3.0 - three[2 * FLOATS + k]);
            assert!(out[0] * three[4] + out[1] * three[5] > 0.0);
        }
    }

    /// A side whose front looks inwards would be lit as if the sun stood under the road.
    #[test]
    fn the_simple_car_s_sides_look_outwards() {
        for part in car().parts {
            let place = |at: u32| {
                let corner = &part.corners[at as usize * FLOATS..][..FLOATS];
                let of = |from: usize| Vec3::new(corner[from], corner[from + 1], corner[from + 2]);
                (of(0), of(3))
            };
            let middle = if part.wheel.is_some() {
                Vec3::default()
            } else {
                // Of the body's boxes the lamps are not round it.
                continue;
            };
            for triangle in part.order.chunks(3) {
                let (at, way) = place(triangle[0]);
                assert!(way.dot(at - middle) > 0.0);
            }
        }
        let body = &car().parts[0];
        let ways: Vec<[f32; 3]> = body
            .corners
            .chunks(FLOATS)
            .take(20)
            .map(|c| [c[3], c[4], c[5]])
            .collect();
        assert!(ways[0][1] > 0.99, "the first box's top looks up");
        assert!(ways[4][2] > 0.9 && ways[8][0] > 0.9 && ways[12][2] < -0.9 && ways[16][0] < -0.9);
    }
}
