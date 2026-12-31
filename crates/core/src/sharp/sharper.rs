//! A picture of the original's as colours at `S` times its size each way, as near to it as can be:
//! where a line or an edge runs through, blended along it and no wider than it was
//! ([`super::angles`]); anywhere else, as in gravel and grass, by a cubic that keeps each pixel's
//! own colour, so the grain is as strong and as fine as it was. Which palette entries show it is
//! not decided here.

use super::angles::{Kernels, Line, lines};
use super::edges::{Order, between, ends, steeper};
use super::{FINEST, means};

/// A colour as the enlarging compares them: red, green and blue by how much a difference in each
/// counts, and how much of the picture is there, for clear ones.
pub(crate) type Colour = [f32; 4];

/// A number for each of the places in a pixel of the original's: `S` times `S`.
pub(crate) type Places<const P: usize> = [f32; P];
/// The pixels round one that count for its colours, `SIDE` rows of as many; and how far off the
/// furthest is that counts for it at all.
pub(super) const SIDE: usize = 7;
pub(super) const AROUND: usize = SIDE * SIDE;
pub(crate) const BORDER: usize = SIDE / 2 + 1;

/// What the enlarging makes of a picture's grain and shades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Manner {
    /// How far from a pixel's middle its places are taken to be where there is no line.
    off: [f32; FINEST],
    /// Between which differences of colour, squared, a line begins to be followed; none follows
    /// every one.
    faint: Option<[f32; 2]>,
}

impl Manner {
    /// For what was painted: the places a little nearer to the middle than they are. The grain
    /// would be weaker, as a place blends more than one pixel.
    pub(super) const PAINTED: Manner = Manner {
        off: [-0.32, -0.08, 0.08, 0.32],
        faint: None,
    };
    /// For a film's frames, which were rendered: shades stay smooth, and only what stands out is
    /// a line. The grain of a road that goes by has some that change with each frame: followed,
    /// they would crawl over it like worms.
    pub(super) const RENDERED: Manner = Manner {
        off: [-0.375, -0.125, 0.125, 0.375],
        faint: Some([64.0, 400.0]),
    };
}

/// As good as no line.
const FAINT: f32 = 0.1;

/// The change of each channel from `b` to `a`.
#[inline(always)]
pub(super) fn difference(a: &Colour, b: &Colour) -> Colour {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

/// The lesser of two numbers; as `f32::min`, but for what is no number, which the compiler does many
/// at once.
#[inline(always)]
pub(crate) fn lesser(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline(always)]
pub(crate) fn greater(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// `four` numbers in a row or a column of places, blended by `by`: a cubic's.
#[inline(always)]
fn blend<const COUNT: usize>(to: &mut [f32; COUNT], four: [&[f32; COUNT]; 4], by: &[f32; 4]) {
    for k in 0..COUNT {
        to[k] = four[0][k] * by[0] + four[1][k] * by[1] + four[2][k] * by[2] + four[3][k] * by[3];
    }
}

/// The first of the four pixels in a row (of those from 2 before) that a cubic blends for each
/// place across one, `off` from its middle, and by how much: Catmull and Rom's.
fn cubic<const S: usize>(off: [f32; FINEST]) -> [(usize, [f32; 4]); S] {
    let fine = off.map(|at| {
        let (first, one) = if at < 0.0 { (0, at + 1.0) } else { (1, at) };
        let (two, three) = (one * one, one * one * one);
        let by = [
            2.0 * two - one - three,
            2.0 - 5.0 * two + 3.0 * three,
            one + 4.0 * two - 3.0 * three,
            three - two,
        ];
        (first, by.map(|by| by / 2.0))
    });
    // Those of a half of the pixel blend the same four.
    let first = |place: usize| fine[place * FINEST / S].0;
    let by: [[f32; S]; 4] = std::array::from_fn(|k| means(&fine.map(|(_, by)| by[k])));
    std::array::from_fn(|place| (first(place), by.map(|by| by[place])))
}

/// A picture as it is blended, rows of `width` with [`BORDER`] more at each side.
pub(super) struct Sharper<'a, const S: usize, const P: usize> {
    kernels: &'a Kernels<P>,
    cubic: [(usize, [f32; 4]); S],
    width: usize,
    /// Its pixels, and the colour of each.
    pixels: &'a [u16],
    colours: &'a [Colour],
    /// The darkest and the brightest of the pixels round each.
    ends: Vec<[u16; 2]>,
    lines: Vec<Line>,
    /// Five rows of it enlarged across, the last ones, the places of each channel after the other;
    /// and the row the next is.
    wide: Vec<Vec<[[f32; S]; 4]>>,
    next: usize,
}

impl<'a, const S: usize, const P: usize> Sharper<'a, S, P> {
    pub(super) fn new(
        kernels: &'a Kernels<P>,
        (pixels, width): (&'a [u16], usize),
        (colours, order): (&'a [Colour], &Order),
        manner: Manner,
    ) -> Sharper<'a, S, P> {
        let ends = ends(pixels, width, order);
        let of = |pixel: u16| &colours[usize::from(pixel)];
        let size = (width, pixels.len() / width);
        let lines = lines(
            size,
            |at| of(pixels[at]),
            |at| ends[at].map(of),
            manner.faint,
        );
        Sharper {
            kernels,
            cubic: cubic(manner.off),
            width,
            pixels,
            colours,
            ends,
            lines,
            wide: vec![vec![[[0.0; S]; 4]; width]; 5],
            next: 0,
        }
    }

    /// The pixels of row `y` come next, after those of the row before it.
    pub(super) fn row(&mut self, y: usize) {
        self.next = self.next.max(y - 2);
        while self.next < y + 3 {
            let first = self.next * self.width;
            let row = &self.pixels[first..first + self.width];
            let wide = &mut self.wide[self.next % 5];
            for (to, near) in wide[2..].iter_mut().zip(row.array_windows::<5>()) {
                let [a, b, c, d, e] = near
                    .each_ref()
                    .map(|&pixel| &self.colours[usize::from(pixel)]);
                let mut places = [[0.0; 4]; S];
                for (place, to) in places.iter_mut().enumerate() {
                    let four = if place < S / 2 {
                        [a, b, c, d]
                    } else {
                        [b, c, d, e]
                    };
                    blend(to, four, &self.cubic[place].1);
                }
                for (place, colour) in places.iter().enumerate() {
                    for k in 0..4 {
                        to[k][place] = colour[k];
                    }
                }
            }
            self.next += 1;
        }
    }

    /// The colours at the places of the pixel at column `x` of row `y`: `N` numbers of each, all of
    /// red first, then all of green, and so on, so that the compiler works out many at once. With
    /// them the line they are blended along.
    #[inline(always)]
    pub(super) fn pixel<const N: usize>(&self, (x, y): (usize, usize)) -> ([Places<P>; N], Line) {
        let at = y * self.width + x;
        let mut near = [0.0; 9];
        let mut line = self.lines[at];
        for (near, lines) in near
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .zip(self.lines[at - self.width - 1..].chunks(self.width))
        {
            for (near, there) in near.iter_mut().zip(lines) {
                *near = there[0];
                // Which way it runs from pixel to pixel changes little enough for one of them.
                if line[0] == 0.0 && there[0] > 0.0 {
                    line = *there;
                }
            }
        }
        if near.iter().all(|&there| there <= FAINT) {
            return (self.blended((x, y)), [0.0; 4]);
        }
        let there = between::<S, P>(&near);
        let first = at - SIDE / 2 * self.width - SIDE / 2;
        let mut along = self.kernels.along(line, |(column, row)| {
            &self.colours[usize::from(self.pixels[first + row * self.width + column])]
        });
        let mut ends = [[[0.0; 9]; 2]; N];
        for (row, nine) in self.ends[at - self.width - 1..]
            .chunks(self.width)
            .take(3)
            .enumerate()
        {
            for (column, both) in nine[..3].iter().enumerate() {
                for (which, &end) in both.iter().enumerate() {
                    let colour = &self.colours[usize::from(end)];
                    for k in 0..N {
                        ends[k][which][row * 3 + column] = colour[k];
                    }
                }
            }
        }
        steeper::<S, P, N>(&mut along, &ends);
        if near.iter().any(|&there| there < 1.0) {
            let blended: [Places<P>; N] = self.blended((x, y));
            for (to, blended) in along.iter_mut().zip(blended) {
                for ((to, blended), there) in to.iter_mut().zip(blended).zip(there) {
                    *to = blended + (*to - blended) * there;
                }
            }
        }
        (along, line)
    }

    /// The colours at the places of the pixel at column `x` of row `y` where there is no line.
    fn blended<const N: usize>(&self, (x, y): (usize, usize)) -> [Places<P>; N] {
        // Past the four pixels a place lies between it would draw a dark rim round every painted
        // line.
        let mut nine = [[0.0; 9]; N];
        let first = (y - 1) * self.width + x - 1;
        for (row, pixels) in self.pixels[first..].chunks(self.width).take(3).enumerate() {
            for (column, &pixel) in pixels[..3].iter().enumerate() {
                let colour = &self.colours[usize::from(pixel)];
                for k in 0..N {
                    nine[k][row * 3 + column] = colour[k];
                }
            }
        }
        let rows: [&[[f32; S]; 4]; 5] = std::array::from_fn(|k| &self.wide[(y - 2 + k) % 5][x]);
        let mut colours = [[0.0; P]; N];
        for (k, colours) in colours.iter_mut().enumerate() {
            let low: [[f32; S]; 2] = corners(&nine[k], lesser);
            let high: [[f32; S]; 2] = corners(&nine[k], greater);
            for (y, to) in colours.as_chunks_mut::<S>().0.iter_mut().enumerate() {
                let (first, by) = &self.cubic[y];
                let four = [
                    &rows[*first][k],
                    &rows[first + 1][k],
                    &rows[first + 2][k],
                    &rows[first + 3][k],
                ];
                blend(to, four, by);
                let half = y * 2 / S;
                let (low, high) = (&low[half], &high[half]);
                for x in 0..S {
                    to[x] = lesser(greater(to[x], low[x]), high[x]);
                }
            }
        }
        colours
    }
}

/// The one that `better` takes of the four of `nine` numbers round each corner of the middle one,
/// for each place across it, over the middle and under it.
#[inline(always)]
fn corners<const S: usize>(nine: &[f32; 9], better: impl Fn(f32, f32) -> f32) -> [[f32; S]; 2] {
    let two = |row: usize| {
        [
            better(nine[row], nine[row + 1]),
            better(nine[row + 1], nine[row + 2]),
        ]
    };
    let (above, middle, below) = (two(0), two(3), two(6));
    let four = |a: [f32; 2], b: [f32; 2]| {
        let (left, right) = (better(a[0], b[0]), better(a[1], b[1]));
        std::array::from_fn(|place| if place < S / 2 { left } else { right })
    };
    [four(above, middle), four(middle, below)]
}
