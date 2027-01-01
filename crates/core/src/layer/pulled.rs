//! Squares of a picture pulled to other places of it, as the effect power-up's waves pull an HD
//! race's view apart: some 16,000 in a frame, each from a row and a column of its own. To take each
//! of their rows by itself, and to look in each plane each time what is there, takes ten times as
//! long as to paint the picture. So each plane takes all the squares of eight rows, one after the
//! other and each whole, and looks only then where it has something.

use std::ops::Range;

use super::blocks::Blocks;
use super::plane::Plane;
use super::takes::Takes;
use super::under::Under;
use super::used::BLOCK;
use super::{Layer, ROWS, Strip};

/// A square's side. Its rows are all in one strip.
pub(crate) const SIDE: usize = 8;
const _: () = assert!(ROWS.is_multiple_of(SIDE));

/// A square pulled to a place in rows of its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Square {
    /// The columns it is pulled to, [`SIDE`] of them, or fewer where it is cut off at the right.
    pub(crate) x: usize,
    pub(crate) count: usize,
    /// The column and the row its top left is pulled from; all of it is in the picture.
    pub(crate) from: (usize, usize),
}

impl Square {
    /// The strips its rows are from, one or two: which, the first of its rows there, and those of
    /// the square.
    #[inline]
    fn parts(&self) -> impl Iterator<Item = (usize, usize, Range<usize>)> {
        let (strip, first) = (self.from.1 / ROWS, self.from.1 % ROWS);
        let cut = SIDE.min(ROWS - first);
        let parts = [(strip, first, 0..cut), (strip + 1, 0, cut..SIDE)];
        parts.into_iter().filter(|(.., rows)| !rows.is_empty())
    }

    /// Takes its `rows` from `from`, whose first is that the first of them is there, to `to`, whose
    /// first is its own; both have rows of `width`.
    #[inline]
    fn take(&self, to: &mut [u8], from: &[u8], (width, rows): (usize, Range<usize>)) {
        let mut to = &mut to[rows.start * width + self.x..];
        let mut from = &from[self.from.0..];
        for left in (0..rows.len()).rev() {
            match (to.first_chunk_mut::<SIDE>(), from.first_chunk::<SIDE>()) {
                (Some(to), Some(from)) if self.count == SIDE => *to = *from,
                _ => to[..self.count].copy_from_slice(&from[..self.count]),
            }
            if left > 0 {
                (to, from) = (&mut to[width..], &from[width..]);
            }
        }
    }
}

/// The `squares` of a picture's pixels `from` to `to`, its rows of `width` from the squares' first on.
pub(crate) fn pull(to: &mut [u8], from: &[u8], width: usize, squares: &[Square]) {
    for square in squares {
        square.take(to, &from[square.from.1 * width..], (width, 0..SIDE));
    }
}

/// The columns the `squares`, from left to right, are pulled to, and those between.
fn columns_of(squares: &[Square]) -> Range<usize> {
    let ends = squares.first().zip(squares.last());
    ends.map_or(0..0, |(first, last)| first.x..last.x + last.count)
}

/// Squares and the strips they are pulled from.
struct Pulled<'a> {
    squares: &'a [Square],
    strips: &'a [Strip],
    /// The number of the first of those.
    first: usize,
}

impl<'a> Pulled<'a> {
    fn new(squares: &'a [Square], from: &'a Layer) -> Pulled<'a> {
        let rows = || squares.iter().map(|square| square.from.1);
        let first = rows().min().unwrap_or(0) / ROWS;
        let last = rows().max().map_or(0, |row| (row + SIDE - 1) / ROWS);
        Pulled {
            squares,
            strips: &from.strips[first..=last],
            first,
        }
    }

    /// To row `y` and those below it of `to`, which are as usual where the squares go; `of` is the
    /// plane of a strip.
    fn plane(&self, to: &mut Plane, y: usize, of: impl Fn(&'a Strip) -> Option<&'a Plane>) {
        let has_some = |strip| of(strip).is_some_and(|plane| !plane.is_empty());
        if !self.strips.iter().any(has_some) {
            return;
        }
        let width = to.width();
        // The blocks that are written to.
        let mut written = vec![false; width.div_ceil(BLOCK)];
        let below = to.rows_from_mut(y);
        for square in self.squares {
            let columns = square.from.0..square.from.0 + square.count;
            for (strip, first, rows) in square.parts() {
                let plane = of(&self.strips[strip - self.first]);
                let in_rows = first..first + rows.len();
                // To leave the others alone spares the memory, which is what this waits for.
                let Some(plane) = plane.filter(|plane| plane.has_some_in(in_rows, &columns)) else {
                    continue;
                };
                square.take(below, plane.rows_from(first), (width, rows));
                written[square.x / BLOCK] = true;
                written[(square.x + square.count - 1) / BLOCK] = true;
            }
        }
        for (block, _) in written
            .iter()
            .enumerate()
            .filter(|(_, is_written)| **is_written)
        {
            to.look_over(y..y + SIDE, block);
        }
    }

    /// The same for what is in the strips' blocks.
    fn blocks(&self, to: &mut Blocks, y: usize) {
        if self.strips.iter().all(|strip| strip.blocks.is_empty()) {
            return;
        }
        for square in self.squares {
            let columns = square.from.0..square.from.0 + square.count;
            for (strip, first, rows) in square.parts() {
                let from = &self.strips[strip - self.first].blocks;
                if !from.has_some_in(first..first + rows.len(), &columns) {
                    continue;
                }
                for (from_y, y) in (first..).zip(y + rows.start..y + rows.end) {
                    if !from.has_any(from_y, &columns) {
                        continue;
                    }
                    for (x, pixels) in from.parts(from_y, columns.clone()) {
                        to.replace((square.x + x - columns.start, y), pixels);
                    }
                }
            }
        }
    }
}

impl Layer {
    /// A new picture is painted over the last one, of parts of the one under `from`, each in the
    /// light there is at its new place; what is painted besides does with that what the last thing
    /// painted there did. What the last picture had is still there ([`Strip::empty`]).
    pub(crate) fn begin_in_light_of(&mut self, from: &Layer) {
        self.begin();
        self.forget_ahead();
        let Some(sky) = &from.sky else {
            self.forget_sky();
            return;
        };
        self.sky().clone_from(sky);
        for (strip, from) in self.strips.iter_mut().zip(&from.strips) {
            if let Some(from) = &from.takes {
                strip.takes().paint_like(from);
            }
        }
    }
}

impl Strip {
    /// Nothing is in these `columns` any more.
    pub(crate) fn empty(&mut self, columns: &Range<usize>) {
        for y in 0..self.blocks.height() {
            self.blocks.cover(y, columns.clone());
            if let Some(under) = &mut self.under {
                under.reset(y, columns.clone());
            }
            if let Some(takes) = &mut self.takes {
                takes.reset(y, columns.clone());
            }
        }
    }

    /// The `squares` of `from`, from left to right, to row `y` and those below it, where nothing is.
    pub(crate) fn pull(&mut self, y: usize, squares: &[Square], from: &Layer) {
        if squares.is_empty() {
            return;
        }
        let pulled = Pulled::new(squares, from);
        if pulled.strips.iter().any(|strip| strip.under.is_some()) {
            self.under().pull(y, &pulled);
        }
        if pulled.strips.iter().any(|strip| strip.takes.is_some()) {
            self.takes().pull(y, &pulled);
        }
        pulled.blocks(&mut self.blocks, y);
    }
}

impl Under {
    fn pull(&mut self, y: usize, pulled: &Pulled) {
        pulled.plane(&mut self.shade, y, |strip| {
            Some(&strip.under.as_ref()?.shade)
        });
        for at in 0..self.glows.len() {
            pulled.plane(&mut self.glows[at], y, |strip| {
                Some(&strip.under.as_ref()?.glows[at])
            });
        }
        let columns = columns_of(pulled.squares);
        for y in y..y + SIDE {
            for at in 0..self.glows.len() {
                let mut lit = self.glows[at].of(y, columns.clone());
                if let Some(first) = lit.next() {
                    let end = lit.last().map_or(first.end, |last| last.end);
                    self.widen(y, &(first.start..end));
                }
            }
        }
    }
}

impl Takes {
    fn pull(&mut self, y: usize, pulled: &Pulled) {
        pulled.plane(&mut self.light, y, |strip| {
            Some(&strip.takes.as_ref()?.light)
        });
        pulled.plane(&mut self.rain, y, |strip| Some(&strip.takes.as_ref()?.rain));
        for y in y..y + SIDE {
            self.look_for_own(y, columns_of(pulled.squares));
        }
    }
}
