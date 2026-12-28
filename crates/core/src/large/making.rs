//! One picture made sharp.

use super::shades::{Found, Look};
use super::{FOUR, Made, TIMES, WHOLE};
use crate::sharp::{self, Blend, Original, Source, next_along, part};

/// How much of the way back to its own colour a pixel is drawn that has another one after the
/// blending along a line, where it does not stand out from both its neighbours on the line. All the
/// way, slopes would have their steps again.
const BACK: f32 = 0.2;

/// Makes pictures, and keeps from one to the next the entries it has found for colours.
#[derive(Debug, Default)]
pub(super) struct Maker {
    found: Found,
}

impl Maker {
    /// `source` in `look`, the one of all with this `number`.
    pub(super) fn make(&mut self, look: &Look, number: usize, source: Source) -> Made {
        self.found.look_is(number);
        let width = source.width * TIMES;
        let count = width * source.height * TIMES;
        let mut pixels = vec![0; count];
        let mut all_there = vec![0; if source.clear { count } else { 0 }];
        if count > 0 && source.clear {
            self.paint::<4>(look, source, |at, entries, there| {
                put(&mut pixels, width, at, &entries);
                put(&mut all_there, width, at, &there);
            });
        } else if count > 0 {
            // The fourth number, how much is there, takes a fourth of the time.
            self.paint::<3>(look, source, |at, entries, _| {
                put(&mut pixels, width, at, &entries);
            });
        }
        Made {
            pixels: pixels.into(),
            there: source.clear.then(|| all_there.into()),
        }
    }

    /// `put` gets the entries at each pixel's places and how much of each is there, where any is.
    fn paint<const N: usize>(
        &mut self,
        look: &Look,
        source: Source,
        mut put: impl FnMut((usize, usize), [u8; FOUR], [u8; FOUR]),
    ) {
        let size = (source.width, source.height);
        let original = Original::of(source);
        let brush = &look.brush;
        brush.paint::<N>(&original, (0, 0), size, |at, found| match found {
            sharp::Found::Flat(entry, true) => put(at, [entry; FOUR], [WHOLE; FOUR]),
            sharp::Found::Flat(_, false) => {}
            sharp::Found::Blended(blend) => {
                let (entries, there) = self.blended(look, &blend, source.clear);
                put(at, entries, there);
            }
        });
    }

    /// The entries at a pixel's places, and how much of each is there.
    fn blended<const N: usize>(
        &mut self,
        look: &Look,
        blend: &Blend<FOUR, N>,
        clear: bool,
    ) -> ([u8; FOUR], [u8; FOUR]) {
        let own = look.brush.colour(blend.pixels[4]);
        let beside = next_along(blend.line)
            .map(|next| [4 - next, 4 + next].map(|at| look.brush.colour(blend.pixels[at])));
        let mut colours = *blend.colours;
        for (k, places) in colours.iter_mut().enumerate() {
            let off = own[k] - places.iter().sum::<f32>() / FOUR as f32;
            let back = beside.map_or(off, |beside| {
                let out = both(own[k] - beside[0][k], own[k] - beside[1][k]);
                off * BACK + both(off, out) * (1.0 - BACK)
            });
            *places = places.map(|colour| colour + back);
        }
        let there = colours.get(3).map_or([WHOLE; FOUR], |there| {
            there.map(|there| (part(there).clamp(0.0, 1.0) * f32::from(WHOLE) + 0.5) as u8)
        });
        let ramps = look.ramps_of(blend.near);
        let entries = std::array::from_fn(|place| {
            // The colour is the one over black: the picture's own is as much more.
            let more = f32::from(WHOLE) / f32::from(there[place].max(1));
            let colour = std::array::from_fn(|k| colours[k][place] * more);
            self.found.nearest(look, (ramps, clear), colour)
        });
        (entries, there)
    }
}

/// `four` put at the places of the pixel at (`x`, `y`) of a larger picture `width` wide.
#[inline(always)]
fn put(pixels: &mut [u8], width: usize, (x, y): (usize, usize), four: &[u8; FOUR]) {
    let at = (y * width + x) * TIMES;
    for (row, from) in four.as_chunks::<TIMES>().0.iter().enumerate() {
        pixels[at + row * width..][..TIMES].copy_from_slice(from);
    }
}

/// What two differences have in common: the lesser if they go the same way. Of a pixel's from its
/// two neighbours on a line it is how far the pixel stands out from it: a tick on a frame, a dot of
/// a dithered shade, which the blending would lose. A step in a slope is like one of the two.
fn both(a: f32, b: f32) -> f32 {
    if a * b <= 0.0 {
        0.0
    } else if a.abs() < b.abs() {
        a
    } else {
        b
    }
}

#[cfg(test)]
mod tests {
    use super::super::MenuPictures;
    use super::super::tests::{greys, letter};
    use super::*;
    use deadrally_gamedata::image::Image;

    fn whole(image: &Image, clear: bool) -> Made {
        MenuPictures::none(&greys()).get(image, clear)
    }

    /// The mean of the four pixels that the one at (`x`, `y`) has become.
    fn mean(pixels: &[u8], width: usize, (x, y): (usize, usize)) -> f32 {
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
        let at = |(dx, dy)| pixels[(2 * y + dy) * 2 * width + 2 * x + dx];
        four.map(|place| f32::from(at(place))).iter().sum::<f32>() / 4.0
    }

    /// The boxes' frames have ticks one pixel high on a line, and the faces are dithered: blended
    /// along the line and no more, both are gone.
    #[test]
    fn a_tick_on_a_line_and_a_dot_stay() {
        let ticked = |x: usize, y: usize| y > 10 || y == 10 && x % 8 == 4;
        let frame = letter(32, 20, ticked);
        let made = whole(&frame, false);
        assert!(mean(&made.pixels, 32, (12, 10)) > 40.0);
        assert!(mean(&made.pixels, 32, (8, 10)) < 20.0);
        let dots = letter(32, 20, |x, y| (x + y) % 2 == 0);
        let made = whole(&dots, false);
        let (dot, beside) = [(12, 10), (13, 10)]
            .map(|at| mean(&made.pixels, 32, at))
            .into();
        assert!(dot - beside > 30.0, "{dot} {beside}");
    }

    /// The big letters have no shades at their edges: a slope of theirs gets straight, each row's
    /// edge a step further than the one above and soft, where the original's goes in stairs.
    #[test]
    fn a_letter_s_slope_is_straight_and_soft() {
        let slope = letter(24, 24, |x, y| 2 * x > y + 6);
        let made = whole(&slope, true);
        let there = made.there.unwrap();
        let rows = there.chunks(48).skip(12).take(24);
        let edges: Vec<f32> = rows
            .map(|row| {
                row.iter()
                    .map(|&there| f32::from(there) / f32::from(WHOLE))
                    .sum()
            })
            .collect();
        for two in edges.windows(2) {
            assert!((0.1..0.9).contains(&(two[0] - two[1])), "{edges:?}");
        }
        assert!(there.iter().any(|there| (1..WHOLE).contains(there)));
    }
}
