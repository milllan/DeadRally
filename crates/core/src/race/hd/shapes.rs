//! Shapes drawn at the HD picture's size with soft edges, for the status bar and the race's
//! text ([`super::status_bar`], [`super::letters`]). Places are in the original's pixels;
//! lengths are as on the screen, where a pixel of the original's is 20 across and 24 down (5:6).
//!
//! A colour is a palette entry, or a place between two entries next to each other: 6.4 is 6
//! with four tenths of 7. The picture holds one entry for each pixel and the layer a second over
//! it, so a soft edge or a shade between two entries is as faded, grey or bright as the palette
//! has them at that moment, as everything else in the picture.

use super::picture::Picture;
use super::{SCALE, TIMES};
use crate::layer::Pixel;

/// One of the original's pixels on the screen.
pub(super) const ACROSS: f32 = 20.0;
pub(super) const DOWN: f32 = 24.0;
/// How wide an edge is: one pixel of the HD picture.
const EDGE: f32 = 5.5;

/// A length or a place on the screen.
pub(super) type Spot = (f32, f32);

/// How much of a pixel is inside a shape whose edge is `distance` away, less than 0 inside.
pub(super) fn inside(distance: f32) -> f32 {
    (0.5 - distance / EDGE).clamp(0.0, 1.0)
}

/// How far `from` is from the middle of a box `half` as wide and high, its corners `round`.
pub(super) fn rounded_box(from: Spot, half: Spot, round: f32) -> f32 {
    let (x, y) = (from.0.abs() - half.0 + round, from.1.abs() - half.1 + round);
    let (out_x, out_y) = (x.max(0.0), y.max(0.0));
    (out_x * out_x + out_y * out_y).sqrt() + x.max(y).min(0.0) - round
}

/// The same for the original's columns and rows `left` to `right` and `top` to `bottom`.
pub(super) fn frame((x, y): Spot, [left, top, right, bottom]: [f32; 4], round: f32) -> f32 {
    let middle = ((left + right) / 2.0, (top + bottom) / 2.0);
    rounded_box(
        ((x - middle.0) * ACROSS, (y - middle.1) * DOWN),
        ((right - left) / 2.0 * ACROSS, (bottom - top) / 2.0 * DOWN),
        round,
    )
}

/// `part` of the way from `from` to `to`, not past them.
pub(super) fn blend(from: f32, to: f32, part: f32) -> f32 {
    from + (to - from) * part.clamp(0.0, 1.0)
}

/// How much of a pixel one entry over another has to be to be kept: less is not seen.
const SEEN: f32 = 2.0 / 255.0;

/// A pixel of four entries, each with its share of it: the one there is most of, and over it the
/// next with how much of the pixel that is. Of more than two the one there is least of goes to
/// the one nearest to it, which in a ramp of shades is the most alike.
pub(super) fn mixed(entries: [u8; 4], mut shares: [f32; 4]) -> (u8, Pixel) {
    for at in 1..4 {
        if let Some(same) = (0..at).find(|&before| entries[before] == entries[at]) {
            shares[same] += shares[at];
            shares[at] = 0.0;
        }
    }
    while shares.iter().filter(|&&share| share > 0.0).count() > 2 {
        let there = |at: &usize| shares[*at] > 0.0;
        let least = (0..4).filter(there);
        let least = least.min_by(|&a, &b| shares[a].total_cmp(&shares[b]));
        let least = least.unwrap_or(0);
        let others = (0..4).filter(|at| *at != least && there(at));
        let nearest = others.min_by_key(|&at| entries[at].abs_diff(entries[least]));
        shares[nearest.unwrap_or(0)] += shares[least];
        shares[least] = 0.0;
    }
    let most = (1..4).fold(
        0,
        |most, at| {
            if shares[at] > shares[most] { at } else { most }
        },
    );
    let next = (0..4).find(|&at| at != most && shares[at] > SEEN);
    let over = next.map_or([0; 3], |next| {
        let hides = (shares[next] * 255.0 + 0.5) as u8;
        [entries[next], hides, hides]
    });
    (entries[most], over)
}

/// `entry` over `under`, `by` of the pixel; the one there is more of is the one under.
pub(super) fn two(under: u8, entry: u8, by: f32) -> (u8, Pixel) {
    let hides = (by * 255.0 + 0.5) as u8;
    let (under, over, hides) = if hides < 128 {
        (under, entry, hides)
    } else {
        (entry, under, 255 - hides)
    };
    let seen = f32::from(hides) / 255.0 > SEEN;
    (under, if seen { [over, hides, hides] } else { [0; 3] })
}

/// `part` of the way from entry `low` to the next.
fn shade(low: u8, part: f32) -> (u8, Pixel) {
    two(low, low.saturating_add(1), part)
}

/// `colour` laid over a pixel, `by` of it (0 to 1).
fn laid_over((under, [over, _, hides]): (u8, Pixel), colour: f32, by: f32) -> (u8, Pixel) {
    let low = colour as u8;
    let part = colour - f32::from(low);
    if by >= 1.0 || hides == 0 && low == under {
        // The two shades of the colour alone.
        return shade(low, part * by);
    }
    if hides == 0 {
        // One shade over one entry: the nearer, unless there is as good as nothing of either.
        let (near, off) = if part < 0.5 {
            (low, part)
        } else {
            (low + 1, 1.0 - part)
        };
        if off == 0.0 {
            return two(under, near, by);
        }
    }
    let hidden = f32::from(hides) / 255.0;
    let left = 1.0 - by;
    mixed(
        [under, over, low, low.saturating_add(1)],
        [
            left * (1.0 - hidden),
            left * hidden,
            by * (1.0 - part),
            by * part,
        ],
    )
}

/// The original's picture `pixels`, `width` across, at this size: between its pixels' middles
/// their colours run into each other.
pub(super) fn enlarged(pixels: &[u8], width: usize) -> Picture {
    let height = pixels.len() / width;
    let mut picture = Picture::new(width * SCALE, height * SCALE);
    // The two pixels a place is between, and how much of the second.
    let between = |at: usize, size: usize| {
        let from = (at as f32 + 0.5) / SCALE as f32 - 0.5;
        let first = from.floor();
        let part = from - first;
        let place = |at: f32| (at.max(0.0) as usize).min(size - 1);
        (
            place(first),
            place(first + 1.0),
            part * part * (3.0 - 2.0 * part),
        )
    };
    for y in 0..height * SCALE {
        let (above, below, down) = between(y, height);
        for x in 0..width * SCALE {
            let (left, right, across) = between(x, width);
            let (index, over) = mixed(
                [(above, left), (above, right), (below, left), (below, right)]
                    .map(|(row, column)| pixels[row * width + column]),
                [
                    (1.0 - down) * (1.0 - across),
                    (1.0 - down) * across,
                    down * (1.0 - across),
                    down * across,
                ],
            );
            picture.pixels[y * width * SCALE + x] = index;
            picture.layer.put(x, y, over);
        }
    }
    picture
}

impl Picture {
    /// Lays `colour` over the pixel at (`x`, `y`), `by` of it (0 to 1).
    pub(super) fn lay(&mut self, (x, y): (usize, usize), colour: f32, by: f32) {
        if by <= 0.0 {
            return;
        }
        let at = y * self.width + x;
        let (index, over) = laid_over((self.pixels[at], self.layer.pixel(x, y)), colour, by);
        self.pixels[at] = index;
        self.layer.put(x, y, over);
    }

    /// Lays what `shape` gives for each pixel's middle, in the original's pixels, a colour and
    /// how much of it, over the original's columns and rows `left` to `right` and `top` to
    /// `bottom`.
    pub(super) fn draw(
        &mut self,
        [left, top, right, bottom]: [f32; 4],
        shape: impl Fn(Spot) -> (f32, f32),
    ) {
        let pixels = |from: f32, to: f32, size: usize| {
            let first = (from * TIMES as f32).floor().max(0.0) as usize;
            first..((to * TIMES as f32).ceil().max(0.0) as usize).min(size)
        };
        let middle = |at: usize| (at as f32 + 0.5) / SCALE as f32;
        let height = self.pixels.len() / self.width;
        for y in pixels(top, bottom, height) {
            for x in pixels(left, right, self.width) {
                let (colour, by) = shape((middle(x), middle(y)));
                self.lay((x, y), colour, by);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pixel holds two entries. Two shades of one colour over a third, or a soft edge over a
    /// shade between two, must not bring in an entry that is not there, nor lose a colour for a
    /// shade: at the edge of a white letter on green there is white and green.
    #[test]
    fn a_pixel_of_more_than_two_entries_keeps_the_colours_apart() {
        let over = |pixel, colour, by| laid_over(pixel, colour, by);
        assert_eq!(over((20, [0; 3]), 14.0, 1.0), (14, [0; 3]));
        assert_eq!(over((20, [0; 3]), 14.0, 0.0), (20, [0; 3]));
        assert_eq!(over((20, [0; 3]), 14.0, 0.25), (20, [14, 64, 64]));
        assert_eq!(over((20, [0; 3]), 14.0, 0.75), (14, [20, 64, 64]));
        assert_eq!(over((20, [0; 3]), 6.25, 1.0), (6, [7, 64, 64]));
        assert_eq!(over((6, [0; 3]), 6.5, 0.5), (6, [7, 64, 64]));
        // Half of a letter over four parts of 20 and one of 21: half white, half green.
        assert_eq!(over((20, [21, 51, 51]), 14.0, 0.5), (20, [14, 128, 128]));
        assert_eq!(over((20, [0; 3]), 12.5, 0.5), (20, [13, 128, 128]));
    }

    /// Nothing that is drawn once hides what is behind it by more than it is there: laid over
    /// again and again, an edge fills up and never wraps round.
    #[test]
    fn an_edge_laid_over_often_fills_up() {
        let mut pixel = (20, [0; 3]);
        let mut there = 0;
        for _ in 0..30 {
            pixel = laid_over(pixel, 14.0, 0.2);
            let (under, [_, _, hides]) = pixel;
            let now = if under == 14 {
                255 - i32::from(hides)
            } else {
                hides.into()
            };
            assert!(now >= there, "{pixel:?}");
            there = now;
        }
        assert!(there > 250);
    }
}
