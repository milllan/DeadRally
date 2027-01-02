//! The original's rocks and domes end where its picture from above does, and have no side there: no eye
//! straight over the track saw past their tops. One that leans back does, and saw that they are hollow.

use std::collections::BTreeMap;

use deadrally_core::world::Face;

use super::objects::is_green;
use crate::place::Place;

/// The original's picture is so many pixels wide and high, and its eye is over the track by all of a height of
/// 1. What is so high and nearer to the track's side than that part of half the picture is never in it.
const HALF: [f32; 2] = [160.0, 100.0];
/// What is lower than this has no side worth it, some 1.5 m.
const LOW: f32 = 0.05;
/// Corners nearer than this, in pixels and in heights, are one.
const NEAR: [f32; 3] = [0.25, 0.25, 0.005];

/// What is less wide, in pixels, is no rock and no dome: a lamp.
const WIDE: f32 = 50.0;
/// How far past the track's side they end, in the original's pixels.
const PAST: f32 = 1.0;

/// What is missing round a track of so many of the original's pixels: from each edge near the track's side that
/// only one face has, on to that side, as from above it is rock as far as one sees, and down to the ground.
/// Not in a town, whose houses stand there whole.
pub fn sides(faces: &[Face], size: [f32; 2], on: Place) -> Vec<Face> {
    if on == Place::City {
        return Vec::new();
    }
    let place =
        |at: [f32; 3]| -> [i32; 3] { std::array::from_fn(|k| (at[k] / NEAR[k]).round() as i32) };
    let edge = |face: &Face, k: usize| {
        let (a, b) = (place(face.corners[k]), place(face.corners[(k + 1) % 3]));
        (face.object, a.min(b), a.max(b))
    };
    // Where a corner that is never seen from above goes to, and None for one that is.
    let out = |at: [f32; 3]| {
        let mut to = at;
        for k in 0..2 {
            let unseen = at[2] * HALF[k];
            if at[k] < unseen {
                to[k] = at[k].min(-PAST);
            } else if size[k] - at[k] < unseen {
                to[k] = at[k].max(size[k] + PAST);
            }
        }
        (at[2] > LOW && to != at).then_some(to)
    };
    let count = faces.iter().map(|face| face.object + 1).max().unwrap_or(0);
    let mut reach = vec![([f32::MAX; 2], [f32::MIN; 2]); count];
    for face in faces {
        let (low, high) = &mut reach[face.object];
        for (at, k) in face.corners.iter().flat_map(|at| [(at, 0), (at, 1)]) {
            (low[k], high[k]) = (low[k].min(at[k]), high[k].max(at[k]));
        }
    }
    let is_wide = |face: &Face| {
        let (low, high) = reach[face.object];
        (0..2).any(|k| high[k] - low[k] > WIDE)
    };
    // A palm's leaves end in the air. Nothing grows in the works, whose greys are greenish.
    let is_leaf = |face: &Face| on != Place::Works && is_green(face);
    let high = faces.iter().filter(|face| {
        face.corners.iter().any(|&at| out(at).is_some()) && is_wide(face) && !is_leaf(face)
    });
    // Of all faces: one that gets no sides is a neighbour too.
    let mut count = BTreeMap::new();
    for face in faces {
        (0..3).for_each(|k| *count.entry(edge(face, k)).or_insert(0) += 1);
    }
    let mut edges = Vec::new();
    for face in high {
        for k in 0..3 {
            let [a, b, c] = [0, 1, 2].map(|n| face.corners[(k + n) % 3]);
            // An edge may slope down to the ground, and ends there.
            let is_foot = |at: [f32; 3]| at[2] <= LOW;
            let (past_a, past_b) = match (out(a), out(b)) {
                (Some(past_a), Some(past_b)) => (past_a, past_b),
                (Some(past), None) if is_foot(b) => (past, b),
                (None, Some(past)) if is_foot(a) => (a, past),
                _ => continue,
            };
            // Whether the face ends there on its way out, and does not begin.
            let along = [b[0] - a[0], b[1] - a[1]];
            let beside = |at: [f32; 3]| along[0] * (at[1] - a[1]) - along[1] * (at[0] - a[0]);
            let ends = beside(c) * (beside(past_a) + beside(past_b)) < 0.0;
            if ends && count[&edge(face, k)] == 1 {
                edges.push((face, [a, b], [past_a, past_b]));
            }
        }
    }
    let down = |[x, y, _]: [f32; 3]| [x, y, 0.0];
    let mut sides = Vec::new();
    for &(face, [a, b], [past_a, past_b]) in &edges {
        // They look the way the face does, and then away from it.
        let mut all = vec![
            [b, a, past_a],
            [b, past_a, past_b],
            [past_b, past_a, down(past_a)],
            [past_b, down(past_a), down(past_b)],
        ];
        // Where no other goes on beside it, it has a side there too, or it would be a roof in the air.
        for (at, past, is_first) in [(a, past_a, true), (b, past_b, false)] {
            let same = |(other, ends, _): &&(&Face, [[f32; 3]; 2], _)| {
                other.object == face.object && ends.iter().any(|&end| place(end) == place(at))
            };
            if past != at && edges.iter().filter(same).count() == 1 {
                let (from, to) = if is_first { (past, at) } else { (at, past) };
                all.extend([[from, to, down(to)], [from, down(to), down(from)]]);
            }
        }
        sides.extend(all.into_iter().map(|corners| Face { corners, ..*face }));
    }
    sides
}

#[cfg(test)]
mod tests {
    use super::super::space::{DOWN, cross, length, sub as plain_sub};
    use super::*;
    use crate::maths::Vec3;

    /// A slab as high as a house whose far side is open, which begins so far from the track's side.
    fn slab(from: f32) -> Vec<Face> {
        let face = |corners| Face {
            corners,
            colours: [[60, 30, 20]; 3],
            object: 3,
        };
        let at = |x: f32, y: f32, up: f32| [from + x, 400.0 + y * 1.5, up];
        let (a, b, c, d) = (
            at(0.0, 0.0, 0.3),
            at(0.0, 40.0, 0.3),
            at(30.0, 40.0, 0.3),
            at(30.0, 0.0, 0.3),
        );
        let feet = (at(30.0, 0.0, 0.0), at(30.0, 40.0, 0.0));
        vec![
            face([a, b, c]),
            face([a, c, d]),
            face([d, c, feet.1]),
            face([d, feet.1, feet.0]),
        ]
    }

    /// From Tilted one saw under a rock at the track's side into the black. Where it can be seen from above
    /// it is as the original has it: a rock there has all its sides, and a bridge has none.
    #[test]
    fn a_rock_at_the_track_s_side_goes_on_and_is_closed() {
        let size = [960.0, 800.0];
        // Of its top's open edges the one towards the side alone.
        let sides = sides(&slab(5.0), size, Place::Rock);
        assert_eq!(sides.len(), 8);
        for side in &sides {
            assert_eq!((side.object, side.colours), (3, [[60, 30, 20]; 3]));
        }
        let reaches = |to: [f32; 3]| sides.iter().any(|side| side.corners.contains(&to));
        for y in [400.0, 460.0] {
            assert!(reaches([-PAST, y, 0.3]) && reaches([-PAST, y, 0.0]));
        }
        // One whose edge towards the side slopes down to the ground had a black corner there.
        let mut slope = slab(5.0);
        for corner in slope.iter_mut().flat_map(|face| &mut face.corners) {
            if corner[1] > 400.0 {
                corner[2] = 0.0;
            }
        }
        // Each looks up or away from the body: where only what looks at the eye is drawn, one that did not was a
        // hole. The body's middle is at 430 down, and the sides go to the left of it.
        for side in &sides {
            let [a, b, c] = side.corners.map(|at| Vec3::in_scene(at).0);
            let looks = cross(plain_sub(b, a), plain_sub(c, a));
            let middle = (a[2] + b[2] + c[2]) / 3.0 - 430.0 * DOWN;
            let is_end = looks[2].abs() > 0.5 * length(looks);
            if is_end {
                assert!(looks[2] * middle > 0.0, "{side:?}");
            } else {
                assert!(looks[1] > 0.0 || looks[0] < 0.0, "{side:?}");
            }
        }
        let wedge = super::sides(&slope, size, Place::Rock);
        let covers = |face: &Face| {
            [[5.0, 460.0, 0.0], [5.0, 400.0, 0.3], [-PAST, 400.0, 0.3]]
                .iter()
                .all(|corner| face.corners.contains(corner))
        };
        assert!(wedge.iter().any(covers));
        assert!(super::sides(&slab(400.0), size, Place::Rock).is_empty());
        assert!(super::sides(&slab(5.0), size, Place::City).is_empty());
        let mut leaf = slab(5.0);
        leaf.iter_mut()
            .for_each(|face| face.colours = [[20, 60, 20]; 3]);
        assert!(super::sides(&leaf, size, Place::Rock).is_empty());
    }

    /// On circuit 8 one of two greys in a dome is a green by the palette's numbers, and what it shares with the
    /// other was taken for an open edge: a wall stood inside the dome, over ground that cars drive on.
    #[test]
    fn what_has_a_face_on_both_sides_is_no_edge() {
        let size = [960.0, 800.0];
        let mut two = slab(5.0);
        // The diagonal of its top is between them.
        two[0].colours = [[32, 44, 32]; 3];
        let diagonal = [two[0].corners[0], two[0].corners[2]];
        for on in [Place::Works, Place::Rock] {
            let sides = sides(&two, size, on);
            let on_it = |side: &&Face| diagonal.iter().all(|at| side.corners.contains(at));
            assert_eq!(sides.iter().filter(on_it).count(), 0, "{on:?}");
            // And its side towards the track's is open in the works, whatever its colour.
            assert_eq!(sides.len(), if on == Place::Works { 8 } else { 0 });
        }
    }
}
