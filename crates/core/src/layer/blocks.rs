//! The pixels of a layer, kept only where there are some: in blocks of a few pixels next to each
//! other in a row. As large as its picture, the one of an HD race's track would be 30 MB for the
//! edges of a few mines.

use std::ops::Range;

use super::used::{BLOCK, Used};
use super::{EMPTY, Pixel};

type Block = [Pixel; BLOCK];

#[derive(Debug)]
pub(super) struct Blocks {
    used: Used,
    /// How many blocks a row has, and for each that is used which of `pixels` it is.
    across: usize,
    which: Vec<u32>,
    pixels: Vec<Block>,
    /// Those of `pixels` that are no block's any more.
    free: Vec<u32>,
}

fn is_empty(pixels: &[Pixel]) -> bool {
    pixels.as_flattened().iter().fold(0, |all, part| all | part) == 0
}

impl Blocks {
    pub(super) fn new(width: usize, height: usize) -> Blocks {
        let across = width.div_ceil(BLOCK);
        Blocks {
            used: Used::new(width, height),
            across,
            which: vec![0; across * height],
            pixels: Vec::new(),
            free: Vec::new(),
        }
    }

    pub(super) fn height(&self) -> usize {
        self.which.len() / self.across
    }

    pub(super) fn is_empty(&self) -> bool {
        self.used.is_empty()
    }

    /// Whether there may be something in `columns` of row `y`.
    #[inline]
    pub(super) fn has_any(&self, y: usize, columns: &Range<usize>) -> bool {
        self.used.has_any(y, columns)
    }

    /// Whether there may be something in `columns` of these `rows`.
    #[inline]
    pub(super) fn has_some_in(&self, rows: Range<usize>, columns: &Range<usize>) -> bool {
        self.used.has_some_in(rows, columns)
    }

    /// What is in `columns` of row `y`, block after block where there may be something: the column
    /// it starts at, and its pixels.
    #[inline]
    pub(super) fn parts(
        &self,
        y: usize,
        columns: Range<usize>,
    ) -> impl Iterator<Item = (usize, &[Pixel])> {
        let which = &self.which[y * self.across..][..self.across];
        self.used.of(y, columns).map(|part| {
            let block = &self.pixels[which[part.start / BLOCK] as usize];
            (part.start, &block[part.start % BLOCK..][..part.len()])
        })
    }

    /// The same, to be changed.
    #[inline]
    pub(super) fn change(
        &mut self,
        y: usize,
        columns: Range<usize>,
        mut change: impl FnMut(usize, &mut [Pixel]),
    ) {
        let which = &self.which[y * self.across..][..self.across];
        for part in self.used.of(y, columns) {
            let block = &mut self.pixels[which[part.start / BLOCK] as usize];
            change(part.start, &mut block[part.start % BLOCK..][..part.len()]);
        }
    }

    /// The same for all of `columns`, which may all have something then.
    #[inline]
    pub(super) fn fill(
        &mut self,
        y: usize,
        columns: Range<usize>,
        mut change: impl FnMut(usize, &mut [Pixel]),
    ) {
        let mut first = columns.start;
        while first < columns.end {
            let next = ((first / BLOCK + 1) * BLOCK).min(columns.end);
            let block = self.block(y, first / BLOCK);
            change(first, &mut block[first % BLOCK..][..next - first]);
            first = next;
        }
    }

    /// Block `at` of row `y`, in use from now on.
    #[inline]
    fn block(&mut self, y: usize, at: usize) -> &mut Block {
        let which = &mut self.which[y * self.across + at];
        if self.used.add(y, at) {
            if let Some(free) = self.free.pop() {
                *which = free;
                self.pixels[free as usize] = [EMPTY; BLOCK];
            } else {
                *which = self.pixels.len() as u32;
                self.pixels.push([EMPTY; BLOCK]);
            }
        }
        &mut self.pixels[*which as usize]
    }

    /// `columns` of row `y` are empty.
    #[inline(always)]
    pub(super) fn cover(&mut self, y: usize, columns: Range<usize>) {
        if self.used.has_any(y, &columns) {
            self.clear(y, columns);
        }
    }

    fn clear(&mut self, y: usize, columns: Range<usize>) {
        let which = &self.which[y * self.across..][..self.across];
        self.used.empty(y, columns, |part| {
            let which = which[part.start / BLOCK];
            if part.len() < BLOCK {
                // Whether something is left takes longer to find out than to leave it at that.
                self.pixels[which as usize][part.start % BLOCK..][..part.len()].fill(EMPTY);
                return false;
            }
            self.free.push(which);
            true
        });
    }

    /// `pixels` from column `x` of row `y` on, over what is there.
    #[inline]
    pub(super) fn replace(&mut self, (x, y): (usize, usize), pixels: &[Pixel]) {
        let end = x + pixels.len();
        let mut first = x;
        while first < end {
            let next = ((first / BLOCK + 1) * BLOCK).min(end);
            let part = &pixels[first - x..next - x];
            if is_empty(part) {
                self.cover(y, first..next);
            } else {
                self.block(y, first / BLOCK)[first % BLOCK..][..part.len()].copy_from_slice(part);
            }
            first = next;
        }
    }

    /// `columns` of row `from_y` of `from`, to row `y` from column `x` on, over what is there.
    #[inline]
    pub(super) fn take_row(
        &mut self,
        (x, y): (usize, usize),
        from: &Blocks,
        from_y: usize,
        columns: Range<usize>,
    ) {
        let to = |column: usize| x + column - columns.start;
        let mut done = columns.start;
        for (at, pixels) in from.parts(from_y, columns.clone()) {
            self.cover(y, to(done)..to(at));
            match <&Block>::try_from(pixels) {
                // As it is, which the status bar's are.
                Ok(block) if to(at) % BLOCK == 0 => *self.block(y, to(at) / BLOCK) = *block,
                _ => self.replace((to(at), y), pixels),
            }
            done = at + pixels.len();
        }
        self.cover(y, to(done)..to(columns.end));
    }

    /// The same for these `columns`, each no further left than the one before it.
    pub(super) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Blocks,
        from_y: usize,
        columns: &[u32],
    ) {
        self.cover(y, x..x + columns.len());
        let which = &from.which[from_y * from.across..][..from.across];
        for places in from.used.taken(from_y, columns) {
            self.fill(y, x + places.start..x + places.end, |to, pixels| {
                for (pixel, &column) in pixels.iter_mut().zip(&columns[to - x..]) {
                    let column = column as usize;
                    // One of a block that has nothing may be between two that have.
                    if from.used.has(from_y, column / BLOCK) {
                        *pixel = from.pixels[which[column / BLOCK] as usize][column % BLOCK];
                    }
                }
            });
        }
    }

    #[inline]
    pub(super) fn pixel(&self, (x, y): (usize, usize)) -> Pixel {
        if self.used.has(y, x / BLOCK) {
            let which = self.which[y * self.across + x / BLOCK];
            self.pixels[which as usize][x % BLOCK]
        } else {
            EMPTY
        }
    }

    #[inline]
    pub(super) fn put(&mut self, (x, y): (usize, usize), pixel: Pixel) {
        if pixel != EMPTY || self.used.has(y, x / BLOCK) {
            self.block(y, x / BLOCK)[x % BLOCK] = pixel;
        }
    }
}

impl Clone for Blocks {
    fn clone(&self) -> Blocks {
        let mut blocks = Blocks::new(BLOCK, 1);
        blocks.clone_from(self);
        blocks
    }

    /// In the memory it has.
    fn clone_from(&mut self, from: &Blocks) {
        self.used.clone_from(&from.used);
        self.across = from.across;
        self.which.clone_from(&from.which);
        self.pixels.clone_from(&from.pixels);
        self.free.clone_from(&from.free);
    }
}

impl PartialEq for Blocks {
    /// By what they have, not by where it is kept.
    fn eq(&self, other: &Blocks) -> bool {
        let ours = |blocks: &Blocks, other: &Blocks| {
            (0..blocks.height()).all(|y| {
                let mut parts = blocks.parts(y, 0..blocks.across * BLOCK);
                parts.all(|(x, pixels)| {
                    let theirs = other.parts(y, x..x + BLOCK).next();
                    theirs.map_or(is_empty(pixels), |(_, theirs)| theirs == pixels)
                })
            })
        };
        (self.across, self.which.len()) == (other.across, other.which.len())
            && ours(self, other)
            && ours(other, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Pixel = [5, 50, 50];

    /// The layer is used again for each frame, for hours: what a frame no longer needs is what the
    /// next one takes, and is empty by then, or the last frame's edges would come up in it.
    #[test]
    fn what_is_free_is_used_again_and_empty() {
        let mut blocks = Blocks::new(100, 4);
        for frame in 0..5 {
            for y in 0..4 {
                blocks.fill(y, 10 + frame..60, |x, pixels| {
                    let own = |(at, pixel): (usize, &mut Pixel)| *pixel = [(x + at) as u8, 1, 1];
                    pixels.iter_mut().enumerate().for_each(own);
                });
            }
            assert_eq!(blocks.pixels.len(), 4 * 4, "frame {frame}");
            assert_eq!(blocks.pixel((10 + frame, 3)), [10 + frame as u8, 1, 1]);
            assert_eq!(blocks.pixel((9 + frame, 3)), EMPTY);
            assert_eq!(blocks.pixel((60, 3)), EMPTY);
            for y in 0..4 {
                blocks.cover(y, 0..100);
            }
            assert!(blocks.is_empty());
        }
    }

    /// The soft edges in an HD race are a few pixels here and there in each row: what is between
    /// them is not blended, whatever is painted over them.
    #[test]
    fn what_is_between_the_edges_costs_nothing() {
        let used = |blocks: &Blocks| blocks.parts(0, 0..80).map(|(x, _)| x).collect::<Vec<_>>();
        let mut blocks = Blocks::new(80, 1);
        for x in [1, 3, 70] {
            blocks.replace((x, 0), &[A]);
        }
        assert_eq!(used(&blocks), [0, 64]);
        blocks.cover(0, 0..2);
        assert_eq!(used(&blocks), [0, 64], "one is left");
        let mut same = blocks.clone();
        same.fill(0, 20..30, |_, _| {});
        assert!(same == blocks && blocks == same, "the same pixels");
        same.replace((1, 0), &[[5, 1, 1]]);
        assert!(same != blocks && blocks != same);
        same.replace((0, 0), &[EMPTY; 40]);
        assert_eq!(used(&same), [64]);
        same.replace((14, 0), &[A, EMPTY, EMPTY, EMPTY]);
        assert_eq!((used(&same), same.pixel((14, 0))), (vec![0, 64], A));
    }
}
