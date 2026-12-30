//! Which way the lines and edges of a picture run ([`lines`]), and what blends the pixels round a
//! place along such a line and not across it ([`Kernels`]): a slope that rises by one pixel in
//! six comes out as straight as one that rises by one in one, and a line one pixel wide stays
//! whole. Gravel, asphalt and grass have no line that runs on, and [`lines`] says so.

use super::sharper::{AROUND, Colour, Places, SIDE, difference};
use super::{FINEST, coarser};
use crate::trig::{cos, sin};

/// How many ways a line may run, half round.
const WAYS: usize = 32;
/// How far a kernel reaches across its line and along it, in the original's pixels.
const ACROSS: f64 = 0.85;
const ALONG: f64 = 3.4;
/// How alike the ways round a pixel have to be for a line to begin to be one, and to be one
/// whole, squared.
const NO_LINE: f32 = 0.3;
const LINE: f32 = 0.55;
/// The changes of colour that are as good as none.
const NO_CHANGE: f32 = 0.5;
/// How much the pixel's own neighbours have to differ, by the changes further round it, for the
/// line to be at it and not beside it, where the grain goes on.
const BESIDE: f32 = 0.5;
const AT: f32 = 2.0;

/// How much of a line there is at a pixel (0 to 1), and which way the colours change there, as
/// [`Kernels::along`] takes it.
pub(crate) type Line = [f32; 4];

/// The nearest of the nine pixels round one along `line`, one way: the other way it is as far
/// before the middle one as this is after it. None where there is no line.
pub(super) fn next_along(line: Line) -> Option<usize> {
    // The first number is how much more the colours change across than down, the second how much
    // they change both ways at once: as much as at twice the angle.
    let (across, both) = (line[1], line[2]);
    let next = match (both.abs() > across.abs(), both > 0.0, across > 0.0) {
        (true, true, _) => 2,
        (true, false, _) => 4,
        (false, _, true) => 3,
        (false, _, false) => 1,
    };
    (line[0] > 0.0).then_some(next)
}

/// From 0 to 1 between `from` and `to`, without a corner at either.
fn eased(value: f32, from: f32, to: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// The lines at the pixels of a picture whose pixels are `colour`, rows of `width`; `ends` the
/// darkest and the brightest colour next to each; `faint` see [`super::sharper::Manner`].
///
/// How the colours change across and down, multiplied by each other and summed over the pixels
/// near (a structure tensor), says how much the changes all go one way, and which.
pub(super) fn lines<'a>(
    (width, height): (usize, usize),
    colour: impl Fn(usize) -> &'a Colour,
    ends: impl Fn(usize) -> [&'a Colour; 2],
    faint: Option<[f32; 2]>,
) -> Vec<Line> {
    /// Two pixels' mean, then five by how near they are.
    const NEAR: [f32; 6] = [0.031_25, 0.156_25, 0.312_5, 0.312_5, 0.156_25, 0.031_25];
    let mut found = vec![[0.0; 4]; width * height];
    // Red, green and blue (and what is there) of this row and the next, each on its own, so that
    // the compiler works out many at once.
    let mut rows = [0, 1].map(|_| [0; 4].map(|_| vec![0.0f32; width]));
    let read = |row: &mut [Vec<f32>; 4], y: usize| {
        let [red, green, blue, there] = row;
        let row = red.iter_mut().zip(green).zip(blue).zip(there);
        for (at, (((red, green), blue), there)) in (y * width..).zip(row) {
            [*red, *green, *blue, *there] = *colour(at);
        }
    };
    read(&mut rows[1], 0);
    // The changes between four pixels at first; those of six rows, blended across.
    let mut changes = [0; 3].map(|_| vec![0.0f32; width]);
    let mut wide = [0; 6].map(|_| [0; 3].map(|_| vec![0.0f32; width]));
    for y in 0..height - 1 {
        rows.swap(0, 1);
        read(&mut rows[1], y + 1);
        for changes in &mut changes {
            changes.fill(0.0);
        }
        let [all_across, all_down, all_both] = &mut changes;
        for (row, next) in rows[0].iter().zip(&rows[1]) {
            let (a, b) = (&row[..width - 1], &row[1..]);
            let (c, d) = (&next[..width - 1], &next[1..]);
            for x in 0..width - 1 {
                let (one, other) = (d[x] - a[x], c[x] - b[x]);
                let (across, down) = ((one - other) * 0.5, (one + other) * 0.5);
                all_across[x] += across * across;
                all_down[x] += down * down;
                all_both[x] += across * down;
            }
        }
        for (to, from) in wide[y % 6].iter_mut().zip(&changes) {
            sum_six(&mut to[3..width - 2], |k| &from[k..], &NEAR);
        }
        // It ends the six rows round the one three above.
        let Some(middle) = (y + 1).checked_sub(3).filter(|_| y >= 5) else {
            continue;
        };
        for (k, to) in changes.iter_mut().enumerate() {
            sum_six(to, |row| &wide[(y + 1 + row) % 6][k], &NEAR);
        }
        let [across, down, both] = changes.each_ref().map(|changes| &changes[..width]);
        for x in 3..width - 3 {
            let (across, down, both) = (across[x], down[x], both[x]);
            let (all, x_way, y_way) = (across + down, across - down, 2.0 * both);
            let alike = (x_way * x_way + y_way * y_way) / ((all + NO_CHANGE) * (all + NO_CHANGE));
            if alike > NO_LINE {
                let at = middle * width + x;
                let [dark, bright] = ends(at);
                let range: f32 = difference(bright, dark).iter().map(|by| by * by).sum();
                let mut there = eased(alike, NO_LINE, LINE) * eased(range / all, BESIDE, AT);
                if let Some([from, to]) = faint {
                    there *= eased(range, from, to);
                }
                found[at] = [there, x_way, y_way, 0.0];
            }
        }
    }
    found
}

/// The sums of the numbers at the same place in six rows, each times its row's.
#[inline(always)]
fn sum_six<'a>(to: &mut [f32], rows: impl Fn(usize) -> &'a [f32], by: &[f32; 6]) {
    let count = to.len();
    let [a, b, c, d, e, f] = [0, 1, 2, 3, 4, 5].map(|row| &rows(row)[..count]);
    for x in 0..count {
        to[x] = (a[x] + f[x]) * by[0] + (b[x] + e[x]) * by[1] + (c[x] + d[x]) * by[2];
    }
}

/// Which way colours change that change so much more across than down (`x`), and so much both ways
/// at once (`y`): 0 across, half of [`WAYS`] down.
fn way(x: f32, y: f32) -> usize {
    /// The tangents of the ways halfway between two of them, up to an eighth round.
    const HALFWAY: [f32; 4] = [0.098_491_4, 0.303_346_7, 0.534_511_1, 0.820_678_8];
    const QUARTER: usize = WAYS / 4;
    let (near, far) = (x.abs().min(y.abs()), x.abs().max(y.abs()));
    let steps: usize = HALFWAY
        .iter()
        .map(|half| usize::from(near > half * far))
        .sum();
    let first = if x.abs() >= y.abs() {
        steps
    } else {
        QUARTER - steps
    };
    let half = if x >= 0.0 { first } else { 2 * QUARTER - first };
    if y >= 0.0 { half } else { (WAYS - half) % WAYS }
}

/// For each way a line may run the pixels round one that count for its places, and how much for
/// each.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kernels<const P: usize> {
    /// Their columns and rows, and that.
    counts: Vec<((usize, usize), Places<P>)>,
    /// Where each way's start in that, and end.
    starts: Vec<usize>,
}

impl<const P: usize> Kernels<P> {
    pub(super) fn new() -> Kernels<P> {
        /// Less than this is not seen.
        const LEAST: f64 = 0.02;
        const PLACES: usize = FINEST * FINEST;
        let mut kernels = Kernels {
            counts: Vec::new(),
            starts: vec![0],
        };
        let off = |place: usize| (place as f64 + 0.5) / FINEST as f64 - 0.5 + (SIDE / 2) as f64;
        let bell = |away: f64| {
            let left = (1.0 - away * away).max(0.0);
            left * left
        };
        for way in 0..WAYS {
            let turn = std::f64::consts::PI * way as f64 / WAYS as f64;
            let (cos, sin) = (cos(turn), sin(turn));
            let count = |at: usize, place: usize| {
                let x = (at % SIDE) as f64 - off(place % FINEST);
                let y = (at / SIDE) as f64 - off(place / FINEST);
                let (across, along) = (x * cos + y * sin, y * cos - x * sin);
                let count = bell(across / ACROSS) * bell(along / ALONG);
                if count > LEAST { count } else { 0.0 }
            };
            let all: [f64; PLACES] =
                std::array::from_fn(|place| (0..AROUND).map(|at| count(at, place)).sum());
            let counts = (0..AROUND).map(|at| {
                let parts: [f32; PLACES] =
                    std::array::from_fn(|place| (count(at, place) / all[place]) as f32);
                ((at % SIDE, at / SIDE), coarser(&parts))
            });
            let some =
                |(_, parts): &((usize, usize), Places<P>)| parts.iter().any(|&part| part > 0.0);
            kernels.counts.extend(counts.filter(some));
            kernels.starts.push(kernels.counts.len());
        }
        kernels
    }

    /// The colours at the places of a pixel, along `line`; `around` tells the colour of the pixels
    /// round it by their column and row, of `SIDE` each.
    #[inline(always)]
    pub(super) fn along<'a, const N: usize>(
        &self,
        line: Line,
        around: impl Fn((usize, usize)) -> &'a Colour,
    ) -> [Places<P>; N] {
        let way = way(line[1], line[2]);
        let mut colours = [[0.0; P]; N];
        for (at, parts) in &self.counts[self.starts[way]..self.starts[way + 1]] {
            for (to, from) in colours.iter_mut().zip(around(*at)) {
                for (to, part) in to.iter_mut().zip(parts) {
                    *to += from * part;
                }
            }
        }
        colours
    }
}
