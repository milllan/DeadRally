//! What a player sees of their own car from its seat: its bonnet, a strip along the picture's foot
//! that shows where the nose points, also while the view looks into a bend. It is the front of the
//! car's own model; and where the eye is for it, by how high that is.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use crate::maths::Vec3;
use crate::model::{FLOATS, Model, Part};

/// The bonnet begins so far before the car's middle, at the foot of the windscreen.
const FROM: f32 = 0.95;
/// Its sides begin further back, beside the eye, or the view into a bend would show where they are cut:
/// from so far off the middle on, and there so much for each metre.
const SIDE: f32 = 0.45;
const BACK: f32 = 1.2;
/// The eye is so far before the middle, and no lower nor higher than this.
const AHEAD: f32 = 0.45;
const UP: [f32; 2] = [1.25, 1.6];
/// The bonnet is kept so far down from level, in radians, and so far below the eye: more would cover
/// road that is to be seen.
const DOWN: f32 = 24.0 / 180.0 * PI;
const BELOW: f32 = 0.34;
/// A piece of the model by itself that is no longer than this and begins no further before the middle than
/// the bonnet does is left out: a mirror would hang in the air without the door it is on.
const PIECE: f32 = 0.5;
/// The height of the bonnet is that beside its middle, where an engine or a scoop may stick out.
const BESIDE: [f32; 2] = [0.3, 0.75];

/// The `car` with its bonnet as one part more, the last; and where the player's eye is: so far before
/// its middle, and so high.
pub fn with_bonnet(car: &Model) -> (Model, [f32; 2]) {
    let mut bonnet = Part {
        name: "bonnet".to_owned(),
        corners: Vec::new(),
        order: Vec::new(),
        at: Vec3::default(),
        wheel: None,
    };
    let stays = car.parts.iter().map(|part| match part.wheel {
        Some(_) => vec![false; part.order.len() / 3],
        None => without_mirrors(part),
    });
    let stays: Vec<Vec<bool>> = stays.collect();
    let triangles = || {
        let parts = car.parts.iter().zip(&stays);
        parts.flat_map(|(part, stays)| {
            let triangles = part.order.chunks(3).zip(stays);
            let triangles = triangles.filter(|(_, stays)| **stays);
            triangles.map(|(triangle, _)| corners_of(part, triangle))
        })
    };
    let front = |at: &Corner| at[0] - FROM;
    for triangle in triangles() {
        add(&cut(&triangle, front), &mut bonnet);
    }
    let corners = || bonnet.corners.chunks(FLOATS);
    let slope = |x: f32| (x - AHEAD) * DOWN.tan();
    let beside = corners().filter(|at| (BESIDE[0]..BESIDE[1]).contains(&at[2].abs()));
    let high = beside.map(|at| at[1] + slope(at[0])).fold(0.0, f32::max);
    let up = high.clamp(UP[0], UP[1]);
    for at in bonnet.corners.chunks_mut(FLOATS) {
        at[1] = at[1].min(up - slope(at[0]).max(BELOW));
    }
    // Of the sides what is higher is the cabin's.
    let beside = |at: &Corner| at[0] - FROM + BACK * (at[2].abs() - SIDE).max(0.0);
    for triangle in triangles() {
        let side = cut(&cut(&triangle, |at| -front(at)), beside);
        add(&cut(&side, |at| up - BELOW - at[1]), &mut bonnet);
    }
    let mut car = car.clone();
    car.parts.push(bonnet);
    (car, [AHEAD, up])
}

type Corner = [f32; FLOATS];

/// For each triangle of `part` whether it is no small piece by itself beside the eye.
fn without_mirrors(part: &Part) -> Vec<bool> {
    // Corners in one place are one: each has the number of another of its piece, the first its own.
    let mut places = BTreeMap::new();
    let corners = part.corners.chunks(FLOATS).enumerate();
    let mut of: Vec<usize> = corners
        .map(|(at, corner)| {
            let place = [0, 1, 2].map(|k| (corner[k] * 1000.0).round() as i32);
            *places.entry(place).or_insert(at)
        })
        .collect();
    fn first(of: &mut [usize], mut at: usize) -> usize {
        while of[at] != at {
            of[at] = of[of[at]];
            at = of[at];
        }
        at
    }
    for triangle in part.order.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|k| first(&mut of, triangle[k] as usize));
        let least = a.min(b).min(c);
        for at in [a, b, c] {
            of[at] = least;
        }
    }
    let mut bounds: BTreeMap<usize, [[f32; 3]; 2]> = BTreeMap::new();
    for (at, corner) in part.corners.chunks(FLOATS).enumerate() {
        let around = [[f32::MAX; 3], [f32::MIN; 3]];
        let [low, high] = bounds.entry(first(&mut of, at)).or_insert(around);
        for k in 0..3 {
            low[k] = low[k].min(corner[k] + part.at.0[k]);
            high[k] = high[k].max(corner[k] + part.at.0[k]);
        }
    }
    let triangles = part.order.chunks(3);
    triangles
        .map(|triangle| {
            let [low, high] = bounds[&first(&mut of, triangle[0] as usize)];
            let long = (Vec3(high) - Vec3(low)).length();
            long > PIECE || low[0] > FROM
        })
        .collect()
}

/// The corners of a triangle of `part` where that is on its car.
fn corners_of(part: &Part, triangle: &[u32]) -> Vec<Corner> {
    let corner = |&at: &u32| {
        let mut corner = [0.0; FLOATS];
        corner.copy_from_slice(&part.corners[at as usize * FLOATS..][..FLOATS]);
        for (place, off) in corner.iter_mut().zip(part.at.0) {
            *place += off;
        }
        corner
    };
    triangle.iter().map(corner).collect()
}

/// What is left of a shape with these corners where `inside` is not below 0.
fn cut(corners: &[Corner], inside: impl Fn(&Corner) -> f32) -> Vec<Corner> {
    let mut left = Vec::with_capacity(corners.len() + 1);
    for (at, a) in corners.iter().enumerate() {
        let b = &corners[(at + 1) % corners.len()];
        let (in_a, in_b) = (inside(a), inside(b));
        if in_a >= 0.0 {
            left.push(*a);
        }
        if (in_a >= 0.0) != (in_b >= 0.0) {
            let part = in_a / (in_a - in_b);
            left.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * part));
        }
    }
    left
}

fn add(corners: &[Corner], to: &mut Part) {
    let first = (to.corners.len() / FLOATS) as u32;
    to.corners.extend(corners.iter().flatten());
    for at in 2..corners.len() as u32 {
        to.order.extend([first, first + at - 1, first + at]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Wheel;

    /// Whatever sticks out of a bonnet, the road over it is to be seen; and there is one to be seen.
    #[test]
    fn a_bonnet_shows_and_stays_out_of_the_road() {
        let mut high = crate::simple::car();
        let wide = |corner: &[f32]| corner[2].abs() < 0.5 && corner[0] > 0.0;
        for corner in high.parts[0].corners.chunks_mut(FLOATS) {
            corner[1] += if wide(corner) { 0.6 } else { 0.0 };
        }
        for car in [crate::simple::car(), high] {
            let (model, seat) = with_bonnet(&car);
            let down = |at: &[f32]| ((seat[1] - at[1]) / (at[0] - seat[0])).atan();
            let bonnet = model.parts.last().unwrap();
            let corners = || bonnet.corners.chunks(FLOATS);
            // Before the eye and below what is to be seen, all of it.
            assert!(corners().all(|at| at[0] > seat[0] - 0.4 && at[1] < seat[1] - BELOW + 1e-3));
            assert!(corners().all(|at| at[0] <= seat[0] || down(at) > DOWN - 1e-3));
            let before = corners().filter(|at| at[0] > FROM);
            let least = before.map(down).fold(f32::MAX, f32::min);
            assert!(least < DOWN + 0.1, "{least}");
        }
    }

    /// A mirror hangs in the air without its door: in a spin half a black bowl was in the picture.
    #[test]
    fn a_mirror_is_not_a_part_of_it() {
        let car = crate::simple::car();
        let (plain, _) = with_bonnet(&car);
        let mut with = car.clone();
        let body = &mut with.parts[0];
        let first = (body.corners.len() / FLOATS) as u32;
        for at in [[0.7, 1.0, 0.95], [0.8, 1.0, 0.95], [0.75, 1.1, 1.05]] {
            body.corners.extend(at);
            body.corners.extend([0.0, 1.0, 0.0, 0.5, 0.5]);
        }
        body.order.extend([first, first + 1, first + 2]);
        let (mirrored, _) = with_bonnet(&with);
        let bonnet = |model: &Model| model.parts.last().unwrap().corners.clone();
        assert!(!bonnet(&plain).is_empty());
        assert_eq!(bonnet(&mirrored), bonnet(&plain));
    }

    /// A model may have a wheel as its first part: its bonnet does not roll with that.
    #[test]
    fn a_bonnet_is_no_wheel() {
        let mut car = crate::simple::car();
        let mut wheel = car.parts[0].clone();
        wheel.at = Vec3::new(1.2, 0.3, 0.7);
        wheel.wheel = Some(Wheel {
            front: true,
            radius: 0.3,
        });
        car.parts.insert(0, wheel);
        let (model, _) = with_bonnet(&car);
        let bonnet = model.parts.last().unwrap();
        assert!(bonnet.wheel.is_none() && bonnet.at == Vec3::default());
        assert!(!bonnet.order.is_empty());
    }
}
