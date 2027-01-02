//! The measures the looks are worked out in and places as plain numbers: metres, x to the right on the
//! track's picture, y up, z down the picture.

use deadrally_core::world::Face;

use crate::maths::Vec3;

pub use crate::colours::{encoded, encoded_part, linear, linear_part};
pub use crate::plain::{V3, add, dot, length, smooth, sub, times};

/// A pixel of the original is so many metres wide and high.
pub const ACROSS: f32 = 1.0 / 6.75;
pub const DOWN: f32 = 1.2 / 6.75;

pub type Rgb = [f32; 3];

/// A triangle's corners in the world.
pub fn places(face: &Face) -> [V3; 3] {
    face.corners.map(|corner| Vec3::in_scene(corner).0)
}

/// The track's ground as it is at the start: rows of red, green, blue and alpha, sRGB.
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [u8],
}

/// How bright a linear colour is.
pub fn light(c: Rgb) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn unit(a: V3) -> V3 {
    times(a, 1.0 / length(a).max(1e-9))
}

/// A number that looks like chance and is the same every time.
pub fn mixed(a: u32, b: u32) -> u32 {
    let mut n = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_add(0x7F4A_7C15).wrapping_mul(0x85EB_CA6B);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 12;
    n = n.wrapping_mul(0x297A_2D39);
    n ^ n >> 15
}

/// The same from 0 to 1.
pub fn part(a: u32, b: u32) -> f32 {
    (mixed(a, b) >> 8) as f32 / 16_777_216.0
}
