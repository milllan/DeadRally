//! A picture of the original's as colours at 4 times its size each way, as near to it as can be:
//! where a line or an edge runs through, blended along it and no wider than it was
//! ([`super::angles`]); anywhere else, as in gravel and grass, by a cubic that keeps each pixel's
//! own colour, so the grain is as strong and as fine as it was. Which palette entries show it is
//! the choice of [`super::entries`].

use super::SCALE;
use super::angles::{Kernels, Line, lines};
use super::edges::{between, ends, steeper};

/// A colour as the enlarging compares them: red, green and blue by how much a difference in each
/// counts, and how much of the picture is there, for clear ones.
pub(super) type Colour = [f32; 4];

/// The places in a pixel of the original's.
pub(super) const PLACES: usize = SCALE * SCALE;
/// A number for each of them.
pub(super) type Places = [f32; PLACES];
/// The pixels round one that count for its colours, `SIDE` rows of as many; and how far off the
/// furthest is that counts for it at all.
pub(super) const SIDE: usize = 7;
pub(super) const AROUND: usize = SIDE * SIDE;
pub(super) const BORDER: usize = SIDE / 2 + 1;
/// How far from a pixel's middle its places are taken to be where there is no line, a little
/// nearer than they are: the grain would be weaker, as a place blends more than one pixel.
const OFF: [f32; SCALE] = [-0.32, -0.08, 0.08, 0.32];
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
pub(super) fn lesser(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline(always)]
pub(super) fn greater(a: f32, b: f32) -> f32 {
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
/// place across one, and by how much: Catmull and Rom's.
fn cubic() -> [(usize, [f32; 4]); SCALE] {
    OFF.map(|at| {
        let (first, one) = if at < 0.0 { (0, at + 1.0) } else { (1, at) };
        let (two, three) = (one * one, one * one * one);
        let by = [
            2.0 * two - one - three,
            2.0 - 5.0 * two + 3.0 * three,
            one + 4.0 * two - 3.0 * three,
            three - two,
        ];
        (first, by.map(|by| by / 2.0))
    })
}

/// A picture as it is blended, rows of `width` with [`BORDER`] more at each side.
pub(super) struct Sharper<'a> {
    kernels: &'a Kernels,
    cubic: [(usize, [f32; 4]); SCALE],
    width: usize,
    /// Its pixels, and the colour of each.
    pixels: &'a [u16],
    colours: &'a [Colour],
    /// The darkest and the brightest of the pixels round each.
    ends: Vec<[u16; 2]>,
    lines: Vec<Line>,
    /// Five rows of it enlarged across, the last ones, four places of each channel after the other;
    /// and the row the next is.
    wide: Vec<Vec<[[f32; SCALE]; 4]>>,
    next: usize,
}

impl<'a> Sharper<'a> {
    pub(super) fn new(
        kernels: &'a Kernels,
        (pixels, width): (&'a [u16], usize),
        colours: &'a [Colour],
    ) -> Sharper<'a> {
        let ends = ends(pixels, width, colours);
        let of = |pixel: u16| &colours[usize::from(pixel)];
        let size = (width, pixels.len() / width);
        let lines = lines(size, |at| of(pixels[at]), |at| ends[at].map(of));
        Sharper {
            kernels,
            cubic: cubic(),
            width,
            pixels,
            colours,
            ends,
            lines,
            wide: vec![vec![[[0.0; SCALE]; 4]; width]; 5],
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
                let mut places = [[0.0; 4]; SCALE];
                blend(&mut places[0], [a, b, c, d], &self.cubic[0].1);
                blend(&mut places[1], [a, b, c, d], &self.cubic[1].1);
                blend(&mut places[2], [b, c, d, e], &self.cubic[2].1);
                blend(&mut places[3], [b, c, d, e], &self.cubic[3].1);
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
    /// red first, then all of green, and so on, so that the compiler works out many at once.
    #[inline(always)]
    pub(super) fn pixel<const N: usize>(&self, (x, y): (usize, usize)) -> [Places; N] {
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
            return self.blended((x, y));
        }
        let there = between(&near);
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
        steeper(&mut along, &ends);
        if near.iter().any(|&there| there < 1.0) {
            let blended: [Places; N] = self.blended((x, y));
            for (to, blended) in along.iter_mut().zip(blended) {
                for ((to, blended), there) in to.iter_mut().zip(blended).zip(there) {
                    *to = blended + (*to - blended) * there;
                }
            }
        }
        along
    }

    /// The colours at the places of the pixel at column `x` of row `y` where there is no line.
    fn blended<const N: usize>(&self, (x, y): (usize, usize)) -> [Places; N] {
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
        let rows: [&[[f32; SCALE]; 4]; 5] = std::array::from_fn(|k| &self.wide[(y - 2 + k) % 5][x]);
        let mut colours = [[0.0; PLACES]; N];
        for (k, colours) in colours.iter_mut().enumerate() {
            let (low, high) = (corners(&nine[k], lesser), corners(&nine[k], greater));
            for (y, to) in colours.as_chunks_mut::<SCALE>().0.iter_mut().enumerate() {
                let (first, by) = &self.cubic[y];
                let four = [
                    &rows[*first][k],
                    &rows[first + 1][k],
                    &rows[first + 2][k],
                    &rows[first + 3][k],
                ];
                blend(to, four, by);
                let (low, high) = (&low[y / 2], &high[y / 2]);
                for x in 0..SCALE {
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
fn corners(nine: &[f32; 9], better: impl Fn(f32, f32) -> f32) -> [[f32; SCALE]; 2] {
    let two = |row: usize| {
        [
            better(nine[row], nine[row + 1]),
            better(nine[row + 1], nine[row + 2]),
        ]
    };
    let (above, middle, below) = (two(0), two(3), two(6));
    let four = |a: [f32; 2], b: [f32; 2]| {
        let (left, right) = (better(a[0], b[0]), better(a[1], b[1]));
        [left, left, right, right]
    };
    [four(above, middle), four(middle, below)]
}
