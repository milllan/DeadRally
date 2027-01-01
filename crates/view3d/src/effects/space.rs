//! Places as the effects have them, plain numbers that go to the chip as they are, in the world of
//! [`crate::maths`]. And numbers that look random.

use crate::maths;

pub type Vec3 = [f32; 3];

/// The original's pixels in a metre, and how many of a row's columns a row is high.
pub const PIXELS: f32 = maths::PIXELS as f32;
pub const TALL: f32 = maths::TALL as f32;
/// A tick in seconds.
pub const TICK: f32 = 0.014;

/// A place of the track's picture, `high` metres over the ground.
pub fn place([x, y]: [f32; 2], high: f32) -> Vec3 {
    [x / PIXELS, high, y * TALL / PIXELS]
}

/// The way a car faces that the race has turned `angle` degrees.
pub fn ahead(angle: f32) -> Vec3 {
    let (sin, cos) = angle.to_radians().sin_cos();
    [-sin, 0.0, -cos]
}

/// To the right of it.
pub fn right_of([x, _, z]: Vec3) -> Vec3 {
    [-z, 0.0, x]
}

/// What goes so many pixels a tick, in metres a second.
pub fn speed([x, y]: [f32; 2]) -> Vec3 {
    [x / PIXELS / TICK, 0.0, y * TALL / PIXELS / TICK]
}

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn times(a: Vec3, by: f32) -> Vec3 {
    [a[0] * by, a[1] * by, a[2] * by]
}

/// `far` from `at` that way.
pub fn on(at: Vec3, way: Vec3, far: f32) -> Vec3 {
    add(at, times(way, far))
}

pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}

pub fn unit(a: Vec3) -> Vec3 {
    times(a, 1.0 / length(a).max(1e-6))
}

pub fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

/// 0 up to `from`, 1 from `to` on, and smoothly between; the other way round if `to` is less.
pub fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// A number made of two others, for each pair another.
pub fn mixed(a: i32, b: i32) -> u32 {
    let mut mixed = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    mixed = (mixed ^ mixed >> 15).wrapping_mul(0x2C1B_3C6D);
    mixed = (mixed ^ mixed >> 12).wrapping_mul(0x297A_2D39);
    mixed ^ mixed >> 15
}

/// The `which`th number of 0 to 1 that belongs to `seed`.
pub fn part(seed: u32, which: i32) -> f32 {
    (mixed(seed as i32, which) & 0xFFFF) as f32 / 65_535.0
}

/// The same of -1 to 1.
pub fn either(seed: u32, which: i32) -> f32 {
    part(seed, which) * 2.0 - 1.0
}
