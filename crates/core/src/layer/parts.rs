//! Parts of one layer taken to another, and whole ones.

use std::ops::Range;

use super::{EMPTY, Layer, Pixel};

/// How many columns are taken at once.
const AT_ONCE: usize = 16;

impl Layer {
    /// Whether row `y` may have something in `columns`.
    pub(crate) fn has(&self, y: usize, columns: Range<usize>) -> bool {
        self.blocks.has(y, columns)
    }

    /// What is in `columns` of row `y`, a few pixels at a time where there may be something, and the
    /// column of the first of those.
    #[inline]
    pub(crate) fn parts(
        &self,
        y: usize,
        columns: Range<usize>,
    ) -> impl Iterator<Item = (usize, &[Pixel])> {
        self.blocks.parts(y, columns)
    }

    /// Takes the pixel at column `from_x` of row `from_y` of `from` to column `x` of row `y`,
    /// which is empty.
    pub(crate) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Layer,
        (from_x, from_y): (usize, usize),
    ) {
        let pixel = from.pixel(from_x, from_y);
        if pixel != EMPTY {
            self.put(x, y, pixel);
        }
    }

    /// The same for these `columns`, each no further left than the one before it, from column `x`
    /// of row `y` on.
    pub(crate) fn take_columns(
        &mut self,
        (mut x, y): (usize, usize),
        from: &Layer,
        from_y: usize,
        mut columns: impl Iterator<Item = usize>,
    ) {
        let mut some = [0; AT_ONCE];
        while x < self.width {
            let mut count = 0;
            for (to, column) in some[..AT_ONCE.min(self.width - x)]
                .iter_mut()
                .zip(&mut columns)
            {
                *to = column;
                count += 1;
            }
            let some = &some[..count];
            let (Some(&first), Some(&last)) = (some.first(), some.last()) else {
                return;
            };
            // They are close together: of two blocks or three.
            let mut near = [EMPTY; 4 * AT_ONCE];
            if last - first < near.len() {
                let mut is_some = false;
                for (at, pixels) in from.parts(from_y, first..last + 1) {
                    near[at - first..][..pixels.len()].copy_from_slice(pixels);
                    is_some = true;
                }
                if is_some {
                    let mut taken = [EMPTY; AT_ONCE];
                    for (to, column) in taken.iter_mut().zip(some) {
                        *to = near[column - first];
                    }
                    self.replace((x, y), &taken[..count]);
                }
            } else {
                for (at, &column) in some.iter().enumerate() {
                    self.take((x + at, y), from, (column, from_y));
                }
            }
            x += count;
        }
    }

    /// Takes `columns` of row `from_y` of `from` whole, to row `y` from column `x` on.
    #[inline]
    pub(crate) fn take_row(
        &mut self,
        (x, y): (usize, usize),
        from: &Layer,
        from_y: usize,
        columns: Range<usize>,
    ) {
        self.blocks.take_row((x, y), &from.blocks, from_y, columns);
    }
}

impl PartialEq for Layer {
    fn eq(&self, other: &Layer) -> bool {
        self.width == other.width && self.blocks == other.blocks
    }
}

impl Clone for Layer {
    fn clone(&self) -> Layer {
        Layer {
            width: self.width,
            split: self.split,
            blocks: self.blocks.clone(),
            ahead: super::Ahead::NOTHING,
        }
    }

    fn clone_from(&mut self, from: &Layer) {
        (self.width, self.split) = (from.width, from.split);
        self.blocks.clone_from(&from.blocks);
        self.forget_ahead();
    }
}
