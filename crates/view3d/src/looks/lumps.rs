//! The scene in lumps that hang together, each drawn by itself: the nearest first, so that what they
//! hide need not be worked out, and those that may be in the way of seeing the player's car by a shader
//! that can let one see through them.

use std::ops::Range;

use super::facades::{Corner, HANGS, Kind, Walls};
use crate::camera::Seen;
use crate::maths::Vec3;

/// So near, in metres, a crown's outline is ragged (`scene.wgsl`).
const RAGGED: f32 = 90.0;
/// And so near leaves that hang begin to give way (there too).
const GIVES: f32 = 4.0;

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
    /// There is a crown in it.
    leaves: bool,
    /// It has leaves that hang, and no inside.
    hangs: bool,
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
            let any = |is: &dyn Fn(&Corner) -> bool| {
                let mut leaves = corners.iter().filter(|corner| corner.kind == Kind::Leaves);
                leaves.any(is)
            };
            let crown = any(&|corner| corner.size[0] == 1.0);
            Lump {
                corners: start as u32..end as u32,
                low: of(f32::min),
                high: of(f32::max),
                leaves: crown,
                hangs: !crown && any(&|corner| corner.cells == HANGS),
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

    /// Whether any of it can be within so many metres of the way from `eye` to the end of `line`.
    fn is_near(&self, eye: Vec3, line: Vec3, by: f32) -> bool {
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for k in 0..3 {
            let [low, high] = [self.low.0[k] - by, self.high.0[k] + by].map(|side| side - eye.0[k]);
            // A way that goes along with these sides is between them all the time or never.
            let goes = if line.0[k].abs() < 1e-6 {
                1e-6
            } else {
                line.0[k]
            };
            let (a, b) = (low / goes, high / goes);
            (from, to) = (from.max(a.min(b)), to.min(a.max(b)));
        }
        from <= to
    }

    pub fn way(&self, seen: &Seen) -> Way {
        let is_in = |k: usize| self.low.0[k] < seen.eye.0[k] && seen.eye.0[k] < self.high.0[k];
        if self.own && !self.hangs && (0..3).all(is_in) {
            return Way::Within;
        }
        // As far as the shaders have it in the way (`out_of_the_way`).
        let hides =
            |to: Vec3, way: f32| way > 0.0 && self.is_near(seen.eye, to - seen.eye, way * 1.1);
        let own = [seen.car, seen.before].map(|to| (to, seen.see_through));
        let mut all = own.iter().chain(&seen.others);
        let gives = self.hangs && self.is_near(seen.eye, Vec3::default(), GIVES);
        let ragged = self.leaves && self.away(seen.eye) < RAGGED;
        if gives || ragged || all.any(|&(to, way)| hides(to, way)) {
            Way::Holes
        } else {
            Way::Whole
        }
    }
}
