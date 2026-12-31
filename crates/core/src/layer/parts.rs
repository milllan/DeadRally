//! Parts of one layer taken to another, and whole ones.

use std::ops::Range;

use super::{EMPTY, Layer, Pixel};

impl Layer {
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
        if let Some(from) = &from.under {
            self.under().take((x, y), from, from_y, &[from_x as u32]);
        }
        if let Some(from) = &from.sky {
            self.sky().take((x, y), from, from_y, &[from_x as u32]);
        }
    }

    /// Takes these `columns` of row `from_y` of `from`, each no further left than the one before it,
    /// to row `y` from column `x` on, over what is there.
    pub(crate) fn take_columns(
        &mut self,
        at: (usize, usize),
        from: &Layer,
        from_y: usize,
        columns: &[u32],
    ) {
        self.blocks.take(at, &from.blocks, from_y, columns);
        if let Some(from) = &from.under {
            self.under().take(at, from, from_y, columns);
        } else if let Some(under) = &mut self.under {
            under.reset(at.1, at.0..at.0 + columns.len());
        }
        if let Some(from) = &from.sky {
            self.sky().take(at, from, from_y, columns);
        } else if let Some(sky) = &mut self.sky {
            sky.cover(at.1, at.0..at.0 + columns.len());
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
        if let Some(from) = &from.under {
            self.under().take_row((x, y), from, from_y, columns.clone());
        } else if let Some(under) = &mut self.under {
            under.reset(y, x..x + columns.len());
        }
        if let Some(from) = &from.sky {
            self.sky().take_row((x, y), from, from_y, columns.clone());
        } else if let Some(sky) = &mut self.sky {
            sky.cover(y, x..x + columns.len());
        }
        self.blocks.take_row((x, y), &from.blocks, from_y, columns);
    }
}

impl PartialEq for Layer {
    fn eq(&self, other: &Layer) -> bool {
        let under = match (&self.under, &other.under) {
            (Some(ours), Some(theirs)) => ours == theirs,
            (Some(under), None) | (None, Some(under)) => under.is_usual(),
            (None, None) => true,
        };
        self.width == other.width && self.blocks == other.blocks && under && self.sky == other.sky
    }
}

impl Clone for Layer {
    fn clone(&self) -> Layer {
        Layer {
            width: self.width,
            split: self.split,
            blocks: self.blocks.clone(),
            under: self.under.clone(),
            sky: self.sky.clone(),
            ahead: super::Ahead::NOTHING,
        }
    }

    fn clone_from(&mut self, from: &Layer) {
        (self.width, self.split) = (from.width, from.split);
        self.blocks.clone_from(&from.blocks);
        self.under.clone_from(&from.under);
        self.sky.clone_from(&from.sky);
        self.forget_ahead();
    }
}
