//! The pictures of the race's effects, made from the original's ([`super::effects`] paints them):
//! their shades running on into each other and their outlines drawn through the middle of its
//! staircases ([`super::field`]), with soft edges. As large and as bright as the original's.
//!
//! Smoke is so small and thin that its steps are most of what one sees: its outlines are a disc,
//! a ring and an arc, as wide as the original's, over the original's greys.

use std::ops::Range;

use super::SCALE;
use super::enlarge::Source;
use super::field::{MARGIN, cover, shades};
use crate::layer::Pixel;

/// How much of the pixels round a place has to be there for the outline to be there, and how
/// wide its edge is in the same measure. By count: as large as the original's, to a fiftieth.
pub(super) const OUTLINE: f32 = 0.46;
const EDGE: f32 = 0.3;
/// How wide the edge of smoke is, in the original's pixels.
const SMOKE_EDGE: f32 = 0.55;
/// A fire's shades, dark to bright; a mine's light has them too.
const FIRE: std::ops::RangeInclusive<u8> = 55..=63;

/// Pixels next to each other in a row of an effect: which columns, and whether they hide all that
/// is under them, as in the effect's middle, or a part, as at its edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) columns: Range<usize>,
    pub(super) whole: bool,
}

/// An effect's picture at the HD picture's size, `MARGIN` larger than the original's at each
/// side; empty until it first shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Effect {
    pub(super) width: usize,
    /// Where it has something, row for row.
    pub(super) rows: Vec<Vec<Run>>,
    /// Each pixel's entry, and what the layer has over it: in the middle the next shade and how
    /// much of the pixel that is, at the edge the effect itself.
    pub(super) entries: Vec<u8>,
    pub(super) over: Vec<Pixel>,
}

impl Effect {
    /// The original's picture `source` enlarged.
    pub(super) fn of(source: Source) -> Effect {
        let there = cover(source, |_| true);
        let there = there.iter().map(|cover| (cover - OUTLINE) / EDGE + 0.5);
        Effect::new(source, there)
    }

    /// The puff of smoke `source`, the `which`th as it ages.
    pub(super) fn smoke(source: Source, which: usize) -> Effect {
        let width = (source.width + 2 * MARGIN) * SCALE;
        let place = |at: usize| (at as f32 + 0.5) / SCALE as f32 - MARGIN as f32;
        let places = (0..).map(|at| (place(at % width), place(at / width)));
        Effect::new(
            source,
            places.map(|at| 0.5 - outside_puff(which, at) / SMOKE_EDGE),
        )
    }

    /// In the shades of `source`, as much of each pixel (0 to 1) as `there` says.
    fn new(source: Source, there: impl Iterator<Item = f32>) -> Effect {
        let width = (source.width + 2 * MARGIN) * SCALE;
        let shades = shades(source, |_| true);
        let hides = there.map(|there| (there.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        let pixels = shades.iter().zip(hides).map(|(&shade, hides)| {
            let (entry, over) = pixel(shade, hides);
            (hides, entry, over)
        });
        Effect::of_pixels(width, pixels)
    }

    /// Of `width` columns, each pixel how much it hides of what is under it, its entry, and what
    /// the layer has there.
    pub(super) fn of_pixels(width: usize, pixels: impl Iterator<Item = (u8, u8, Pixel)>) -> Effect {
        let (hides, (entries, over)): (Vec<u8>, _) = pixels
            .map(|(hides, entry, over)| (hides, (entry, over)))
            .unzip();
        Effect {
            width,
            rows: hides.chunks(width).map(runs).collect(),
            entries,
            over,
        }
    }
}

/// A pixel in `shade`, a place between two entries, that hides so much of what is under it.
pub(super) fn pixel(shade: f32, hides: u8) -> (u8, Pixel) {
    let entry = (shade + 0.5) as u8;
    if hides < 255 {
        // The layer has no place for a second shade here.
        return (entry, [entry, hides, hides]);
    }
    let off = shade - f32::from(entry);
    let next = if off < 0.0 {
        entry - 1
    } else {
        entry.saturating_add(1)
    };
    match (off.abs() * 255.0) as u8 {
        0 => (entry, [0; 3]),
        part => (entry, [next, part, part]),
    }
}

/// Where a row that hides so much of what is under it has something.
fn runs(hides: &[u8]) -> Vec<Run> {
    let kind = |hides: u8| (hides != 0, hides == 255);
    let mut at = 0;
    let same = hides.chunk_by(|&a, &b| kind(a) == kind(b)).map(|same| {
        at += same.len();
        (same[0], at - same.len()..at)
    });
    let there = same.filter(|(hides, _)| *hides != 0);
    there
        .map(|(hides, columns)| Run {
            columns,
            whole: hides == 255,
        })
        .collect()
}

/// How far (`x`, `y`) of the original's picture is outside the `which`th puff: the disc it starts
/// as, the ring it opens to, and the arc that is left of it. Their sizes and places are those of
/// what the original's pictures cover.
fn outside_puff(which: usize, (x, y): (f32, f32)) -> f32 {
    let from = |(at_x, at_y): (f32, f32)| {
        let (x, y) = (x - at_x, y - at_y);
        (x * x + y * y).sqrt()
    };
    match which {
        0 => from((3.55, 3.45)) - 2.2,
        1 => (from((3.5, 3.5)) - 2.0).abs() - 0.6,
        _ => {
            const MIDDLE: (f32, f32) = (3.5, 4.5);
            const ROUND: f32 = 2.05;
            let line = if y < MIDDLE.1 {
                (from(MIDDLE) - ROUND).abs()
            } else {
                // Past its two ends.
                from((MIDDLE.0 - ROUND, MIDDLE.1)).min(from((MIDDLE.0 + ROUND, MIDDLE.1)))
            };
            line - 0.65
        }
    }
}

/// The mine's picture `source` enlarged for the track, which has one entry for each pixel: its
/// body, and over it its light.
pub(super) fn mine(source: Source) -> Vec<u8> {
    let is_light = |entry| FIRE.contains(&entry);
    let (body, browns) = (
        cover(source, |_| true),
        shades(source, |entry| !is_light(entry)),
    );
    let (light, reds) = (cover(source, is_light), shades(source, is_light));
    let (width, border) = (source.width * SCALE, MARGIN * SCALE);
    let inside = |at: usize| (at / width + border) * (width + 2 * border) + at % width + border;
    (0..width * source.height * SCALE)
        .map(inside)
        .map(|at| {
            if light[at] > OUTLINE {
                (reds[at] + 0.5) as u8
            } else if body[at] > OUTLINE {
                (browns[at] + 0.5) as u8
            } else {
                0
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(pixels: &[u8]) -> Source<'_> {
        Source {
            pixels,
            width: 8,
            height: 8,
            clear: true,
        }
    }

    /// How much the pixel at `at` hides.
    fn hides(effect: &Effect, at: usize) -> u8 {
        let mut runs = effect.rows[at / effect.width].iter();
        let run = runs.find(|run| run.columns.contains(&(at % effect.width)));
        run.map_or(0, |run| if run.whole { 255 } else { effect.over[at][2] })
    }

    /// How many of the original's pixels an effect covers.
    fn covered(effect: &Effect) -> f32 {
        let hides = (0..effect.entries.len()).map(|at| f32::from(hides(effect, at)));
        hides.sum::<f32>() / 255.0 / 16.0
    }

    /// An effect hides as much of the track as the original's: more, and mines and corners would
    /// be harder to see. Its middle hides what is under it, its edge a part.
    #[test]
    fn an_effect_is_as_large_as_the_original_s() {
        let disc: [u8; 64] = std::array::from_fn(|at| {
            let (x, y) = (at as i32 % 8 * 2 - 7, at as i32 / 8 * 2 - 7);
            if x * x + y * y < 30 { 60 } else { 0 }
        });
        let there = disc.iter().filter(|&&entry| entry != 0).count() as f32;
        let effect = Effect::of(source(&disc));
        assert!((covered(&effect) / there - 1.0).abs() < 0.04);
        let kinds = |whole| effect.rows.iter().flatten().any(|run| run.whole == whole);
        assert!(kinds(true) && kinds(false));
    }

    /// The puffs' outlines are ours: they must stay in the original's 8x8 pixels, and the ring
    /// and the arc open in the middle, or what is under a puff is hidden longer.
    #[test]
    fn a_puff_of_smoke_opens_and_goes() {
        let middle = 20 * 40 + 18;
        let puffs = [0, 1, 2].map(|which| Effect::smoke(source(&[8; 64]), which));
        assert_eq!(
            (hides(&puffs[0], middle), hides(&puffs[1], middle)),
            (255, 0)
        );
        for (puff, there) in puffs.iter().zip([15.0, 15.0, 10.0]) {
            assert!((covered(puff) - there).abs() < 1.0, "{}", covered(puff));
            let runs = puff.rows.iter().flatten();
            assert!(
                runs.into_iter()
                    .all(|run| run.columns.start >= 4 && run.columns.end <= 36)
            );
            let outside = puff.rows[..4].iter().chain(&puff.rows[36..]);
            assert!(outside.into_iter().all(Vec::is_empty));
        }
        let lowest = |puff: &Effect| puff.rows.iter().rposition(|row| !row.is_empty());
        assert!(lowest(&puffs[2]) < lowest(&puffs[1]));
    }

    /// Two shades of a pixel are the one between them, and at the edge there is one, as much of
    /// the pixel as the effect has there.
    #[test]
    fn a_pixel_has_two_shades_or_an_edge() {
        assert_eq!(pixel(60.25, 255), (60, [61, 63, 63]));
        assert_eq!(pixel(60.75, 255), (61, [60, 63, 63]));
        assert_eq!(pixel(60.0, 255), (60, [0; 3]));
        assert_eq!(pixel(60.75, 100), (61, [61, 100, 100]));
        let run = |columns, whole| Run { columns, whole };
        assert_eq!(
            runs(&[0, 9, 80, 255, 255, 40, 0, 0, 255]),
            [
                run(1..3, false),
                run(3..5, true),
                run(5..6, false),
                run(8..9, true)
            ]
        );
    }

    /// The mine is painted into the track: only entries of its own two colours, whichever lie
    /// between them in the palette (a mine with green in it), as large as the original's.
    #[test]
    fn a_mine_has_its_own_colours_and_size() {
        let picture: [u8; 64] = std::array::from_fn(|at| match (at % 8, at / 8) {
            (3 | 4, 3 | 4) => 59,
            (1..=6, 1..=6) => 80 + (at % 6) as u8,
            _ => 0,
        });
        let mine = mine(source(&picture));
        assert_eq!(mine.len(), 32 * 32);
        let count = |entries: std::ops::RangeInclusive<u8>| {
            mine.iter().filter(|entry| entries.contains(entry)).count()
        };
        let (light, body) = (count(FIRE), count(80..=85));
        assert_eq!(light + body + count(0..=0), 32 * 32);
        assert!((48..=72).contains(&light), "{light}");
        assert!((light + body).abs_diff(36 * 16) < 40, "{}", light + body);
        assert_eq!(mine[16 * 32 + 16], 59);
    }
}
