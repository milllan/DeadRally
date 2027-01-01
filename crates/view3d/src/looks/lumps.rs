//! The scene in lumps that hang together, each drawn by itself: the nearest first, so that what they
//! hide need not be worked out, and those that may be in the way of seeing the player's car by a shader
//! that can let one see through them.

use std::ops::Range;

use super::facades::{Kind, Walls};
use crate::camera::Seen;
use crate::maths::Vec3;

/// How a lump is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// It has no holes, which costs less.
    Whole,
    /// With holes where it is in the way, and in leaves.
    Holes,
    /// The same without what is seen from behind: the camera is in it.
    Within,
}

#[derive(Clone, Debug)]
pub struct Lump {
    pub corners: Range<u32>,
    low: Vec3,
    high: Vec3,
    leaves: bool,
    /// It is the track's own and not of what stands round that.
    own: bool,
}

impl Lump {
    /// Those of `walls`, of which the first `own` corners are the track's.
    pub fn all(walls: &Walls, own: usize) -> Vec<Lump> {
        let starts = std::iter::once(0).chain(walls.ends.iter().copied());
        let lumps = starts.zip(&walls.ends).filter(|(start, end)| start < end);
        let lump = |(start, &end): (usize, &usize)| {
            let corners = &walls.corners[start..end];
            let of = |of: fn(f32, f32) -> f32| {
                let all = corners.iter().map(|corner| corner.place);
                let all = all.reduce(|a, b| std::array::from_fn(|k| of(a[k], b[k])));
                Vec3(all.unwrap_or_default())
            };
            Lump {
                corners: start as u32..end as u32,
                low: of(f32::min),
                high: of(f32::max),
                leaves: corners.iter().any(|corner| corner.kind == Kind::Leaves),
                own: end <= own,
            }
        };
        lumps.map(lump).collect()
    }

    fn middle(&self) -> Vec3 {
        (self.low + self.high) * 0.5
    }

    /// How far its corners are from its middle at most.
    fn far(&self) -> f32 {
        (self.high - self.low).length() / 2.0
    }

    /// How far it is from there at least.
    pub fn away(&self, from: Vec3) -> f32 {
        (self.middle() - from).length() - self.far()
    }

    /// Whether any of it can be before the camera, which looks `ahead`.
    pub fn shows(&self, seen: &Seen, ahead: Vec3) -> bool {
        (self.middle() - seen.eye).dot(ahead) > -self.far()
    }

    pub fn way(&self, seen: &Seen) -> Way {
        let is_in = |k: usize| self.low.0[k] < seen.eye.0[k] && seen.eye.0[k] < self.high.0[k];
        if self.own && (0..3).all(is_in) {
            return Way::Within;
        }
        // As far as the shaders have it in the way (`out_of_the_way`).
        let hides = |to: Vec3, way: f32| {
            let line = to - seen.eye;
            let along = (self.middle() - seen.eye).dot(line) / line.dot(line).max(1e-3);
            let nearest = seen.eye + line * along.clamp(0.0, 1.0);
            way > 0.0 && self.away(nearest) < way * 1.1
        };
        let own = [seen.car, seen.before].map(|to| (to, seen.see_through));
        let mut all = own.iter().chain(&seen.others);
        if self.leaves || all.any(|&(to, way)| hides(to, way)) {
            Way::Holes
        } else {
            Way::Whole
        }
    }
}
