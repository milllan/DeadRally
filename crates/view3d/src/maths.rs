//! Places and turns in the view's world: metres, x to the right on the track's picture, z down it, y
//! up from the ground.

use std::ops::{Add, Mul, Neg, Sub};

/// The original's pixels to a metre, by the cars' length, and how much higher than wide one is.
pub const PIXELS: f64 = 6.75;
pub const TALL: f64 = 1.2;
/// A tick of the race, in seconds.
pub const TICK: f64 = 0.014;
/// The original's eye is so many of its pixels over the ground: what a scene's height is a part of.
const EYE: f32 = 200.0 / PIXELS as f32;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3(pub [f32; 3]);

impl Vec3 {
    pub const UP: Vec3 = Vec3([0.0, 1.0, 0.0]);

    pub fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3([x, y, z])
    }

    /// A place on the track's picture, on the ground.
    pub fn on_track([x, y]: [f64; 2]) -> Vec3 {
        Vec3([(x / PIXELS) as f32, 0.0, (y * TALL / PIXELS) as f32])
    }

    /// The place on the track's picture under it.
    pub fn to_track(self) -> [f32; 2] {
        let [x, _, z] = self.0;
        [x * PIXELS as f32, z * (PIXELS / TALL) as f32]
    }

    /// The same as [`Vec3::on_track`], `height` parts of the original's eye's height up.
    pub fn in_scene([x, y, height]: [f32; 3]) -> Vec3 {
        let ground = Vec3::on_track([x, y].map(f64::from));
        ground + Vec3::UP * (height * EYE)
    }

    /// The way a car turned `angle` of the race's degrees goes. In the race's own pixels it is another
    /// one, as those are not square.
    pub fn ahead(angle: f64) -> Vec3 {
        let (sin, cos) = angle.to_radians().sin_cos();
        Vec3([-sin as f32, 0.0, -cos as f32])
    }

    pub fn dot(self, other: Vec3) -> f32 {
        let [a, b] = [self.0, other.0];
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    pub fn cross(self, other: Vec3) -> Vec3 {
        let [a, b] = [self.0, other.0];
        Vec3([
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ])
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Of length 1; nothing stays nothing.
    pub fn unit(self) -> Vec3 {
        let length = self.length();
        if length > 0.0 {
            self * (1.0 / length)
        } else {
            self
        }
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, other: Vec3) -> Vec3 {
        Vec3(std::array::from_fn(|k| self.0[k] + other.0[k]))
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, other: Vec3) -> Vec3 {
        Vec3(std::array::from_fn(|k| self.0[k] - other.0[k]))
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        self * -1.0
    }
}

impl Mul<f32> for Vec3 {
    type Output = Vec3;
    fn mul(self, by: f32) -> Vec3 {
        Vec3(self.0.map(|part| part * by))
    }
}

/// Column by column, as the shaders have it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [[f32; 4]; 4]);

impl Mat4 {
    /// What has its own x, y and z along these, and its origin at `at`.
    pub fn placed([x, y, z]: [Vec3; 3], at: Vec3) -> Mat4 {
        let column = |v: Vec3, w: f32| [v.0[0], v.0[1], v.0[2], w];
        Mat4([
            column(x, 0.0),
            column(y, 0.0),
            column(z, 0.0),
            column(at, 1.0),
        ])
    }

    /// A model that looks along x on the ground at `at`, looking `ahead`.
    pub fn model(ahead: Vec3, at: Vec3) -> Mat4 {
        Mat4::placed([ahead, Vec3::UP, ahead.cross(Vec3::UP)], at)
    }

    /// The world as seen from `eye`, looking towards `to`, with `up` up in the picture: also straight down.
    pub fn look(eye: Vec3, to: Vec3, up: Vec3) -> Mat4 {
        let ahead = (to - eye).unit();
        let right = ahead.cross(up).unit();
        let up = right.cross(ahead);
        let row = |k: usize| [right.0[k], up.0[k], -ahead.0[k], 0.0];
        let at = [-right.dot(eye), -up.dot(eye), ahead.dot(eye), 1.0];
        Mat4([row(0), row(1), row(2), at])
    }

    /// Onto a picture as many times as wide as it is far as `across` and `down` say, from `near` to
    /// `far`; the depth is 0 near and 1 far.
    pub fn project([across, down]: [f32; 2], near: f32, far: f32) -> Mat4 {
        let depth = far / (near - far);
        Mat4([
            [across, 0.0, 0.0, 0.0],
            [0.0, down, 0.0, 0.0],
            [0.0, 0.0, depth, -1.0],
            [0.0, 0.0, near * depth, 0.0],
        ])
    }

    /// Where it takes a place, with the fourth part.
    #[cfg(test)]
    pub fn apply(&self, at: Vec3) -> [f32; 4] {
        let at = [at.0[0], at.0[1], at.0[2], 1.0];
        std::array::from_fn(|row| (0..4).map(|k| self.0[k][row] * at[k]).sum())
    }
}

impl Mul for Mat4 {
    type Output = Mat4;
    /// First `other`, then this.
    fn mul(self, other: Mat4) -> Mat4 {
        Mat4(std::array::from_fn(|column| {
            std::array::from_fn(|row| (0..4).map(|k| self.0[k][row] * other.0[column][k]).sum())
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car goes the way it looks: the race moves it by so much of its pixels a tick for its angle
    /// (`Car::advance`), which are not square, so one turned by the picture's angle looks up to 5
    /// degrees past its way on a diagonal.
    #[test]
    fn a_car_looks_the_way_it_goes() {
        for angle in [0.0, 30.0, 45.0, 90.0, 135.0, 200.0, 300.0] {
            let turn = f64::to_radians(angle + 180.0);
            let step = [5.0 * turn.sin(), 5.0 * turn.cos() * 0.833_333];
            let from = [300.0, 200.0];
            let way = Vec3::on_track([from[0] + step[0], from[1] + step[1]]) - Vec3::on_track(from);
            assert!(way.unit().dot(Vec3::ahead(angle)) > 0.999_99, "{angle}");
        }
        // Up the track's picture, its right side to the right.
        let car = Mat4::model(Vec3::ahead(0.0), Vec3::default());
        assert_eq!(car.apply(Vec3::new(1.0, 0.0, 0.0))[2], -1.0);
        assert_eq!(car.apply(Vec3::new(0.0, 0.0, 1.0))[0], 1.0);
    }

    #[test]
    fn what_is_looked_at_is_in_the_middle() {
        let (eye, to) = (Vec3::new(3.0, 15.0, 20.0), Vec3::new(8.0, 0.0, 2.0));
        let seen = Mat4::project([1.6, 2.5], 0.5, 600.0) * Mat4::look(eye, to, Vec3::UP);
        let [x, y, depth, far] = seen.apply(to);
        assert!((x / far).abs() < 1e-5 && (y / far).abs() < 1e-5);
        assert!((far - (to - eye).length()).abs() < 1e-3);
        assert!((0.0..1.0).contains(&(depth / far)));
        let right = seen.apply(to + (to - eye).cross(Vec3::UP).unit());
        assert!(right[0] > 0.0);
    }
}
