//! What a player sees of their own car from its seat: its bonnet, a strip along the picture's foot
//! that shows where the nose points, also while the view looks into a bend. It is the front of the
//! car's own model; and where the eye is for it, by how high that is.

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
    let triangles = || {
        let parts = car.parts.iter().filter(|part| part.wheel.is_none());
        parts.flat_map(|part| {
            part.order
                .chunks(3)
                .map(|triangle| corners_of(part, triangle))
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
