//! The slick look's light on what is painted so far: from fire and blasts, a car's lamps, and the
//! ring a blast sends out. It shows what is there, so nothing of the road is hidden by it.

use deadrally_gamedata::image::Palette;

use super::super::picture::Picture;
use super::stamp::{Place, Stamp, inside};
use crate::layer::{Glow, TALL};

/// As many pixels as are lit at once, at most.
const AT_ONCE: usize = 16;

/// The entries of the four drivers' colours, which no track has.
const PAINT: std::ops::RangeInclusive<u8> = 15..=54;

/// How much of a light each entry of the palette gives back, of 255: a light on the ground shows
/// what is there, and what shines there already shines most.
pub(super) fn gives_back(palette: &Palette) -> [u8; 256] {
    std::array::from_fn(|entry| {
        let [r, g, b] = palette.0[entry].map(|channel| f32::from(channel) / 63.0);
        let much = 0.38 + 1.1 * (0.35 * r + 0.5 * g + 0.15 * b);
        // A car keeps its colour, by which the player finds their own.
        let much = if PAINT.contains(&(entry as u8)) {
            much * 0.3
        } else {
            much
        };
        (much.clamp(0.0, 1.0) * 255.0) as u8
    })
}

/// What the entries in `ground` give back of as many of `lights`, in 256ths each.
#[inline]
fn given(lights: &[u16; AT_ONCE], ground: &[u8], gives_back: &[u8; 256]) -> [u8; AT_ONCE] {
    let mut gives = [0; AT_ONCE];
    for (gives, &entry) in gives.iter_mut().zip(ground) {
        *gives = gives_back[usize::from(entry)];
    }
    let mut given = [0; AT_ONCE];
    for ((given, &light), gives) in given.iter_mut().zip(lights).zip(gives) {
        *given = (u32::from(light).wrapping_mul(gives.into()) >> 16) as u8;
    }
    given
}

/// `light` more on `lit`, as far as there is more.
#[inline]
fn brighten(lit: &mut [u8], lights: &[u8; AT_ONCE]) {
    for (lit, &light) in lit.iter_mut().zip(lights) {
        *lit = lit.saturating_add(light);
    }
}

impl Picture {
    /// `glow`, `bright` (at most 255) in the middle and gone at `far` from there; each pixel gives
    /// back as much of it as `gives_back` says.
    pub(super) fn shine(
        &mut self,
        at: (f32, f32),
        far: f32,
        (glow, bright): (Glow, f32),
        gives_back: &[u8; 256],
    ) {
        /// Less than so much of 255 cannot be seen.
        const LEAST: f32 = 3.0;
        if bright <= LEAST {
            return;
        }
        let whole = 1.0 / (far * far);
        let seen = far * far * (1.0 - (LEAST / bright).sqrt());
        let far = seen.sqrt();
        for y in inside((at.1 - far / TALL, at.1 + far / TALL), 0, self.height()) {
            let dy = (y as f32 + 0.5 - at.1) * TALL;
            let side = (seen - dy * dy).max(0.0).sqrt();
            let columns = inside((at.0 - side, at.0 + side), self.left, self.width);
            let ground = &self.pixels[y * self.width..][..self.width];
            self.layer.glow(glow, y, columns, |x, lit| {
                let mut lights = [0; AT_ONCE];
                let first = x as f32 + 0.5 - at.0;
                for (by, light) in (0u8..).zip(&mut lights) {
                    let dx = first + f32::from(by);
                    let left = 1.0 - (dx * dx + dy * dy) * whole;
                    *light = (left * left * bright * 256.0) as i32 as u16;
                }
                brighten(lit, &given(&lights, &ground[x..], gives_back));
            });
        }
    }

    /// The same in the shape of `stamp` at `place`, `bright` (at most 255) where that is hottest.
    pub(super) fn beam(
        &mut self,
        stamp: &Stamp,
        place: Place,
        (glow, bright): (Glow, u16),
        gives_back: &[u8; 256],
    ) {
        /// It has no edges: between places so far from each other its light changes evenly.
        const APART: usize = 8;
        for row in stamp.rows(place, (self.left, self.width, self.height())) {
            let ground = &self.pixels[row.y * self.width..][..self.width];
            self.layer.glow(glow, row.y, row.columns.clone(), |x, lit| {
                let there = |by: usize| u16::from(stamp.near(row.at(x + by))).wrapping_mul(bright);
                let ends = [there(0), there(APART), there(2 * APART)];
                let mut lights = [0; AT_ONCE];
                for (lights, ends) in lights.chunks_mut(APART).zip(ends.windows(2)) {
                    let step = (i32::from(ends[1]) - i32::from(ends[0])) >> APART.ilog2();
                    for (by, light) in (0u16..).zip(lights) {
                        *light = ends[0].wrapping_add((step as u16).wrapping_mul(by));
                    }
                }
                brighten(lit, &given(&lights, &ground[x..], gives_back));
            });
        }
    }

    /// A ring of `glow` round `at`, `far` from it, `wide` to each side, and `bright` at most.
    pub(super) fn ring(
        &mut self,
        at: (f32, f32),
        (far, wide): (f32, f32),
        (glow, bright): (Glow, f32),
    ) {
        let out = far + wide;
        for y in inside((at.1 - out / TALL, at.1 + out / TALL), 0, self.height()) {
            let dy = (y as f32 + 0.5 - at.1) * TALL;
            let side = |far: f32| (far * far - dy * dy).max(0.0).sqrt();
            let (outer, inner) = (side(out), side((far - wide).max(0.0)));
            for part in [(at.0 - outer, at.0 - inner), (at.0 + inner, at.0 + outer)] {
                let columns = inside(part, self.left, self.width);
                self.layer.glow(glow, y, columns, |x, lit| {
                    for (x, lit) in (x..).zip(lit) {
                        let dx = x as f32 + 0.5 - at.0;
                        let off = ((dx * dx + dy * dy).sqrt() - far) / wide;
                        let left = (1.0 - off * off).max(0.0);
                        *lit = lit.saturating_add((left * left * bright) as u8);
                    }
                });
            }
        }
    }
}
