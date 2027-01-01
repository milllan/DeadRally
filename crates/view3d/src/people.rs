//! The people beside the road, for who has no models of them: in the colours the original has them in from
//! above, and swaying with their arms out as they do there. Its own pictures of them show hair and
//! shoulders, which from behind a car are a blot.

use std::f32::consts::{FRAC_PI_2, TAU};

use deadrally_core::world::{Picture, Rgba};

use crate::maths::Vec3;
use crate::model::{FLOATS, Model, Part};

/// Round a limb there are so many corners.
const SIDES: usize = 8;

/// What is which in the picture of a person's colours. The halves of a jacket lie side by side, for they
/// run into each other down its middle.
const RIGHT: usize = 0;
const LEFT: usize = 1;
const LEGS: usize = 2;
const SHOES: usize = 3;
const SKIN: usize = 4;
const HAIR: usize = 5;
const SLEEVES: usize = 6;
const BLOOD: usize = 7;
const COLOURS: usize = 8;

/// By the numbers the original has them under ([`deadrally_core::world::Person::kind`]): an orange jacket;
/// one half green and half tan, under blond hair; and a long black coat with grey sleeves, under ginger
/// hair.
const PEOPLE: [[[u8; 3]; COLOURS]; 3] = [
    [
        [226, 70, 4],
        [226, 70, 4],
        [74, 12, 6],
        [17, 17, 18],
        [206, 146, 112],
        [132, 106, 90],
        [240, 110, 10],
        [78, 2, 2],
    ],
    [
        [10, 122, 14],
        [160, 130, 110],
        [48, 44, 52],
        [58, 34, 22],
        [206, 146, 112],
        [255, 204, 84],
        [0; 3],
        [78, 2, 2],
    ],
    [
        [38, 38, 42],
        [38, 38, 42],
        [17, 17, 18],
        [17, 17, 18],
        [134, 88, 62],
        [232, 92, 6],
        [142, 142, 146],
        [78, 2, 2],
    ],
];
/// The one whose sleeves have the colours of their half, and the one with the long coat.
const HALVES: usize = 1;
const COAT: usize = 2;

/// A ring of corners round a limb or a body: its middle, and how far it is from that ahead and aside.
type Ring = (Vec3, [f32; 2]);

/// The person of that `kind`.
pub fn person(kind: usize) -> Model {
    let steps = (0..8).map(|at| body(kind, &format!("step_{at}"), at as f32 / 8.0, 0.0));
    let falls = [("fall_0", 0.35), ("fall_1", 0.75), ("fallen", 1.0)];
    let falls = falls.map(|(name, far)| body(kind, name, 0.0, far * FRAC_PI_2));
    let row = |pixels: Vec<Rgba>| Picture {
        width: COLOURS,
        height: 1,
        pixels,
    };
    Model {
        parts: steps.chain(falls).chain([pool()]).collect(),
        colour: row(PEOPLE[kind].map(|[r, g, b]| [r, g, b, 0]).to_vec()),
        // Cloth; blood is wet.
        finish: row((0..COLOURS)
            .map(|at| [0, if at == BLOOD { 90 } else { 225 }, 0, 255])
            .collect()),
        glow: row(vec![[0; 4]; COLOURS]),
        worn: None,
        is_plain: true,
    }
}

fn empty(name: &str) -> Part {
    Part {
        name: name.to_owned(),
        corners: Vec::new(),
        order: Vec::new(),
        at: Vec3::default(),
        wheel: None,
    }
}

/// Somebody `round` (0 to 1) their swaying from one foot to the other, and so far on their way from
/// upright to their back, in radians.
fn body(kind: usize, name: &str, round: f32, fallen: f32) -> Part {
    let mut part = empty(name);
    let sway = (round * TAU).sin();
    let sleeves = if kind == HALVES {
        [RIGHT, LEFT]
    } else {
        [SLEEVES; 2]
    };
    // What is over the hips leans to the foot that stands.
    let over = |ahead: f32, up: f32, aside: f32| {
        Vec3::new(
            ahead + 0.06 * (up - 0.9),
            up,
            aside + 0.11 * sway * (up - 0.9),
        )
    };
    for (side, sleeve) in [(1.0, sleeves[0]), (-1.0, sleeves[1])] {
        // The foot of one side goes up as the other stands.
        let lift = (side * sway).max(0.0);
        let way = |turn: f32| Vec3::new(turn.sin(), -turn.cos(), 0.0);
        let hip = Vec3::new(0.0, 0.92, side * 0.10);
        let knee = hip + way(0.62 * lift + 0.05) * 0.42 + Vec3::new(0.0, 0.0, side * 0.04);
        let ankle = knee + way(-0.43 * lift - 0.05) * 0.42;
        limb(
            &mut part,
            &[(hip, 0.095), (knee, 0.07), (ankle, 0.055)],
            LEGS,
        );
        let heel = ankle + Vec3::new(-0.07, -0.03, 0.0);
        limb(
            &mut part,
            &[
                (heel, 0.05),
                (heel + Vec3::new(0.15, 0.0, 0.0), 0.055),
                (heel + Vec3::new(0.26, -0.01, 0.0), 0.03),
            ],
            SHOES,
        );
        let out = 1.15 + 0.2 * side * sway;
        let shoulder = over(0.0, 1.40, side * 0.19);
        let elbow = shoulder + Vec3::new(0.10, -out.cos() * 0.3, side * out.sin() * 0.3);
        let hand = elbow + Vec3::new(0.10, 0.05 + 0.05 * side * sway, side * 0.23);
        limb(
            &mut part,
            &[(shoulder, 0.085), (elbow, 0.068), (hand, 0.055)],
            sleeve,
        );
        let fingers = hand + (hand - elbow).unit() * 0.10;
        limb(&mut part, &[(hand, 0.045), (fingers, 0.035)], SKIN);
    }
    let ring = |up: f32, ahead: f32, aside: f32| (over(0.0, up, 0.0), [ahead, aside]);
    if kind == COAT {
        tube(
            &mut part,
            [Vec3::UP, Vec3::new(1.0, 0.0, 0.0)],
            &[
                ring(0.50, 0.21, 0.25),
                ring(0.75, 0.17, 0.215),
                ring(0.95, 0.135, 0.185),
            ],
            |_| RIGHT as f32,
        );
    }
    let halves = |aside: f32| (LEFT as f32 + RIGHT as f32) / 2.0 - aside * 0.5;
    tube(
        &mut part,
        [Vec3::UP, Vec3::new(1.0, 0.0, 0.0)],
        &[
            ring(0.86, 0.12, 0.17),
            ring(1.02, 0.12, 0.165),
            ring(1.24, 0.135, 0.20),
            ring(1.40, 0.12, 0.205),
            ring(1.48, 0.07, 0.10),
        ],
        // Turned half one colour and half the other at once, and not by and by.
        |aside| halves((aside * 20.0).clamp(-1.0, 1.0)),
    );
    limb(
        &mut part,
        &[(over(0.0, 1.44, 0.0), 0.055), (over(0.01, 1.56, 0.0), 0.05)],
        SKIN,
    );
    ball(&mut part, over(0.02, 1.66, 0.0), [0.115, 0.14, 0.10], SKIN);
    ball(
        &mut part,
        over(-0.025, 1.70, 0.0),
        [0.125, 0.125, 0.115],
        HAIR,
    );
    lie_back(&mut part, fallen);
    part
}

/// Turns all of it back round its heels by so much, and lays it on the ground.
fn lie_back(part: &mut Part, by: f32) {
    let (sin, cos) = by.sin_cos();
    for corner in part.corners.as_chunks_mut::<FLOATS>().0 {
        for (at, lift) in [(0, 0.14 * sin), (3, 0.0)] {
            let (x, y) = (corner[at], corner[at + 1]);
            corner[at] = x * cos - y * sin;
            corner[at + 1] = (x * sin + y * cos + lift).max(if at == 0 { 0.01 } else { -1.0 });
        }
    }
}

/// What is left on the ground: uneven, a metre across.
fn pool() -> Part {
    let mut part = empty("pool");
    let colour = (BLOOD as f32 + 0.5) / COLOURS as f32;
    part.corners
        .extend([0.0, 0.01, 0.0, 0.0, 1.0, 0.0, colour, 0.5]);
    const ROUND: u32 = 18;
    for step in 0..ROUND {
        let turn = step as f32 / ROUND as f32 * TAU;
        let far = 0.46 + 0.10 * (turn * 3.0).sin() + 0.07 * (turn * 5.0 + 1.0).sin();
        let at = [far * turn.cos(), 0.01, -far * turn.sin()];
        part.corners.extend(at);
        part.corners.extend([0.0, 1.0, 0.0, colour, 0.5]);
        part.order.extend([0, 1 + step, 1 + (step + 1) % ROUND]);
    }
    part
}

/// A limb through these places, so thick there.
fn limb(part: &mut Part, through: &[(Vec3, f32)], colour: usize) {
    let way = (through[through.len() - 1].0 - through[0].0).unit();
    let about = if way.0[0].abs() < 0.8 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::UP
    };
    let rings: Vec<Ring> = through
        .iter()
        .map(|&(at, thick)| (at, [thick; 2]))
        .collect();
    tube(part, [way, about], &rings, |_| colour as f32);
}

/// An egg, so large ahead, up and aside.
fn ball(part: &mut Part, middle: Vec3, [ahead, up, aside]: [f32; 3], colour: usize) {
    const ROWS: usize = 6;
    let ring = |row: usize| {
        let (sin, cos) = ((row as f32 / ROWS as f32 * 2.0 - 1.0) * FRAC_PI_2 * 0.94).sin_cos();
        (middle + Vec3::UP * (up * sin), [ahead * cos, aside * cos])
    };
    let rings: Vec<Ring> = (0..=ROWS).map(ring).collect();
    let about = [Vec3::UP, Vec3::new(1.0, 0.0, 0.0)];
    tube(part, about, &rings, |_| colour as f32);
}

/// Rings one after the other the way `along`, closed at both ends; the first number of a ring is how wide
/// it is towards `about`, and `colour` is the number of a corner's colour by how far it is the other way, -1
/// to 1, at its right.
fn tube(part: &mut Part, [along, about]: [Vec3; 2], rings: &[Ring], colour: impl Fn(f32) -> f32) {
    let first = (part.corners.len() / FLOATS) as u32;
    let a = (about + along * -about.dot(along)).unit();
    let b = along.cross(a);
    let mut put = |at: Vec3, way: Vec3, number: f32| {
        part.corners.extend(at.0);
        part.corners.extend(way.unit().0);
        part.corners.extend([(number + 0.5) / COLOURS as f32, 0.5]);
    };
    for (at, &(middle, [wide, deep])) in rings.iter().enumerate() {
        // Its sides lean in where the next ring is smaller.
        let (last, next) = (
            rings[at.saturating_sub(1)],
            rings[(at + 1).min(rings.len() - 1)],
        );
        let lean = (last.1[0] - next.1[0]) / (next.0 - last.0).length().max(1e-3);
        for side in 0..SIDES {
            let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
            let out = a * (cos / wide) + b * (sin / deep);
            let way = out.unit() + along * lean;
            let place = middle + a * (cos * wide) + b * (sin * deep);
            put(place, way, colour(-sin));
        }
    }
    let ends = [
        (rings[0].0, along * -1.0),
        (rings[rings.len() - 1].0, along),
    ];
    for (at, way) in ends {
        put(at, way, colour(0.0));
    }
    let (round, count) = (SIDES as u32, rings.len() as u32);
    let corner = |ring: u32, side: u32| first + ring * round + side % round;
    let (foot, top) = (first + count * round, first + count * round + 1);
    for side in 0..round {
        for ring in 0..count - 1 {
            let [p, q] = [corner(ring, side), corner(ring, side + 1)];
            let [s, r] = [corner(ring + 1, side), corner(ring + 1, side + 1)];
            part.order.extend([p, q, r, p, r, s]);
        }
        part.order
            .extend([foot, corner(0, side + 1), corner(0, side)]);
        let last = count - 1;
        part.order
            .extend([top, corner(last, side), corner(last, side + 1)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(part: &Part) -> Vec<Vec3> {
        let corners = part.corners.as_chunks::<FLOATS>().0.iter();
        corners.map(|at| Vec3::new(at[0], at[1], at[2])).collect()
    }

    /// Going from one pose to the next mixes two corners of the same number: with others in between the
    /// body would be torn.
    #[test]
    fn all_poses_have_the_same_corners() {
        for kind in 0..3 {
            let parts = person(kind).parts;
            assert_eq!(parts.len(), 12);
            let first = &parts[0];
            for pose in &parts[1..11] {
                assert_eq!(pose.order, first.order, "{}", pose.name);
                assert_eq!(pose.corners.len(), first.corners.len());
            }
            for (pose, next) in parts[..7].iter().zip(&parts[1..]) {
                let moved = places(pose).into_iter().zip(places(next));
                let most = moved.map(|(a, b)| (a - b).length()).fold(0.0, f32::max);
                assert!(most < 0.25, "{} moves by {most}", pose.name);
            }
        }
    }

    /// As tall as a person, on the ground, upright and as they lie.
    #[test]
    fn they_stand_and_lie_on_the_ground() {
        for part in &person(2).parts[..11] {
            let of = |k: usize, of: fn(f32, f32) -> f32, from: f32| {
                places(part).iter().map(|at| at.0[k]).fold(from, of)
            };
            let (low, high) = (of(1, f32::min, 9.0), of(1, f32::max, -9.0));
            assert!((-0.03..0.1).contains(&low), "{}: {low}", part.name);
            match part.name.as_str() {
                "fallen" => assert!(high < 0.6 && of(0, f32::min, 9.0) < -1.6),
                "fall_0" | "fall_1" => assert!(high < 1.8),
                _ => assert!((1.7..1.9).contains(&high), "{}: {high}", part.name),
            }
        }
    }

    /// Seen from outside a triangle's corners run against the clock, or one would look into the body.
    #[test]
    fn all_sides_look_outwards() {
        for part in person(1).parts {
            let at = places(&part);
            for three in part.order.as_chunks::<3>().0 {
                let [a, b, c] = three.map(|k| at[k as usize]);
                let way = (b - a).cross(c - a);
                let own = three.map(|k| {
                    let from = k as usize * FLOATS + 3;
                    Vec3::new(
                        part.corners[from],
                        part.corners[from + 1],
                        part.corners[from + 2],
                    )
                });
                let looks = own[0] + own[1] + own[2];
                assert!(way.dot(looks) > -1e-5, "{}", part.name);
            }
        }
    }
}
