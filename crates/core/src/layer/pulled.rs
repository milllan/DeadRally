//! Squares of a picture pulled to other places of it, as the effect power-up's waves pull an HD
//! race's view apart: some 16,000 in a frame, each from a row and a column of its own. To take each
//! of their rows by itself, and to look in each plane each time what is there, takes ten times as
//! long as to paint the picture. So where each plane has something is put down once a frame, for
//! eight rows at a time ([`Pulled`]), and each takes all the squares of eight rows that may have
//! some of it, one after the other and each whole.

use std::ops::Range;

use super::blocks::Blocks;
use super::plane::Plane;
use super::takes::Takes;
use super::under::Under;
use super::used::{BLOCK, Used};
use super::{Layer, ROWS, Strip};

/// A square's side. The rows it is pulled to are all in one strip.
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

/// Where one of a layer's planes may have something, [`SIDE`] rows at once: a bit for each block.
#[derive(Debug)]
struct Somewhere {
    bits: Vec<u64>,
    /// How many of those some rows have.
    words: usize,
}

impl Somewhere {
    /// By what `of` tells of each strip; none if the plane has nothing at all.
    fn new<'a>(from: &'a Layer, of: impl Fn(&'a Strip) -> Option<&'a Used>) -> Option<Somewhere> {
        let words = from.strips.iter().find_map(&of)?.words();
        // And none below the last, for a square that ends there.
        let mut bits = vec![0; (from.height.div_ceil(SIDE) + 1) * words];
        for (strip, bits) in from.strips.iter().zip(bits.chunks_mut(ROWS / SIDE * words)) {
            for (y, row) in of(strip).into_iter().flat_map(Used::rows).enumerate() {
                let bits = &mut bits[y / SIDE * words..][..words];
                for (bits, row) in bits.iter_mut().zip(row) {
                    *bits |= row;
                }
            }
        }
        let has_some = bits.iter().any(|&bits| bits != 0);
        has_some.then_some(Somewhere { bits, words })
    }

    /// Whether there may be something where `square` is pulled from.
    #[inline]
    fn is_at(&self, square: &Square) -> bool {
        let rows = &self.bits[square.from.1 / SIDE * self.words..][..2 * self.words];
        let (above, below) = rows.split_at(self.words);
        let has_some = |column: usize| {
            let (word, bit) = (column / BLOCK / 64, column / BLOCK % 64);
            (above[word] | below[word]) >> bit & 1 != 0
        };
        has_some(square.from.0) || has_some(square.from.0 + square.count - 1)
    }
}

/// A plane in each of a layer's strips that has one, and where it has something.
#[derive(Debug)]
struct Planes<'a> {
    of_strips: Vec<Option<&'a Plane>>,
    somewhere: Somewhere,
}

/// A layer whose squares are pulled to another one: what it has of its parts, where there is any.
#[derive(Debug)]
pub(crate) struct Pulled<'a> {
    strips: &'a [Strip],
    blocks: Option<Somewhere>,
    shade: Option<Planes<'a>>,
    glows: [Option<Planes<'a>>; 2],
    light: Option<Planes<'a>>,
    rain: Option<Planes<'a>>,
}

impl<'a> Planes<'a> {
    /// What `of` gives of each strip.
    fn new(from: &'a Layer, of: impl Fn(&'a Strip) -> Option<&'a Plane>) -> Option<Planes<'a>> {
        Some(Planes {
            somewhere: Somewhere::new(from, |strip| Some(of(strip)?.used()))?,
            of_strips: from.strips.iter().map(of).collect(),
        })
    }

    /// The `squares` to row `y` and those below it of `to`, which are as usual where they go.
    fn pull(&self, (to, y): (&mut Plane, usize), squares: &[Square]) {
        let width = to.width();
        // The blocks that are written to.
        let mut written = vec![false; width.div_ceil(BLOCK)];
        let below = to.rows_from_mut(y);
        for square in squares
            .iter()
            .filter(|&square| self.somewhere.is_at(square))
        {
            for (strip, first, rows) in square.parts() {
                if let Some(plane) = self.of_strips[strip] {
                    square.take(below, plane.rows_from(first), (width, rows));
                }
            }
            written[square.x / BLOCK] = true;
            written[(square.x + square.count - 1) / BLOCK] = true;
        }
        let blocks = written.iter().enumerate();
        for (block, _) in blocks.filter(|(_, is_written)| **is_written) {
            to.look_over(y..y + SIDE, block);
        }
    }
}

impl<'a> Pulled<'a> {
    pub(crate) fn new(from: &'a Layer) -> Pulled<'a> {
        let glow =
            |at: usize| Planes::new(from, move |strip| Some(&strip.under.as_ref()?.glows[at]));
        Pulled {
            strips: &from.strips,
            blocks: Somewhere::new(from, |strip| Some(strip.blocks.used())),
            shade: Planes::new(from, |strip| Some(&strip.under.as_ref()?.shade)),
            glows: [glow(0), glow(1)],
            light: Planes::new(from, |strip| Some(&strip.takes.as_ref()?.light)),
            rain: Planes::new(from, |strip| Some(&strip.takes.as_ref()?.rain)),
        }
    }

    /// The `squares` of what is in the strips' blocks.
    fn blocks(&self, (to, y): (&mut Blocks, usize), squares: &[Square]) {
        let Some(somewhere) = &self.blocks else {
            return;
        };
        for square in squares.iter().filter(|square| somewhere.is_at(square)) {
            let columns = square.from.0..square.from.0 + square.count;
            for (strip, first, rows) in square.parts() {
                let from = &self.strips[strip].blocks;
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
    pub(crate) fn pull(&mut self, y: usize, squares: &[Square], from: &Pulled) {
        if from.shade.is_some() || from.glows.iter().any(Option::is_some) {
            self.under().pull(y, squares, from);
        }
        if from.light.is_some() || from.rain.is_some() {
            self.takes().pull(y, squares, from);
        }
        from.blocks((&mut self.blocks, y), squares);
    }
}

impl Under {
    fn pull(&mut self, y: usize, squares: &[Square], from: &Pulled) {
        if let Some(shade) = &from.shade {
            shade.pull((&mut self.shade, y), squares);
        }
        for (at, glow) in from.glows.iter().enumerate() {
            let Some(glow) = glow else {
                continue;
            };
            glow.pull((&mut self.glows[at], y), squares);
            for y in y..y + SIDE {
                let mut lit = self.glows[at].of(y, columns_of(squares));
                if let Some(first) = lit.next() {
                    let end = lit.last().map_or(first.end, |last| last.end);
                    self.widen(y, &(first.start..end));
                }
            }
        }
    }
}

impl Takes {
    fn pull(&mut self, y: usize, squares: &[Square], from: &Pulled) {
        if let Some(light) = &from.light {
            light.pull((&mut self.light, y), squares);
            for y in y..y + SIDE {
                self.look_for_own(y, columns_of(squares));
            }
        }
        if let Some(rain) = &from.rain {
            rain.pull((&mut self.rain, y), squares);
        }
    }
}
