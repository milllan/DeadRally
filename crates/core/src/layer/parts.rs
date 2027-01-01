//! Parts of one layer taken to another, and whole ones.

use std::ops::Range;

use super::{Layer, Pixel};

impl Layer {
    /// What is in `columns` of row `y`, a few pixels at a time where there may be something, and the
    /// column of the first of those.
    #[inline]
    pub(crate) fn parts(
        &self,
        y: usize,
        columns: Range<usize>,
    ) -> impl Iterator<Item = (usize, &[Pixel])> {
        let (strip, y) = self.at(y);
        strip.blocks.parts(y, columns)
    }

    /// A new picture is painted over the last one, of parts of the one under `from`, or of one like it.
    pub(crate) fn begin_as(&mut self, from: &Layer) {
        self.begin();
        self.share_sky(from);
    }

    /// It has a sky if `from` has one, whose pixels are taken.
    fn share_sky(&mut self, from: &Layer) {
        if from.sky.is_some() {
            self.sky();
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
        self.share_sky(from);
        let (strip, y) = self.at_mut(y);
        strip.take_row((x, y), from, from_y, columns);
    }
}

impl PartialEq for Layer {
    fn eq(&self, other: &Layer) -> bool {
        self.width == other.width && self.strips == other.strips && self.sky == other.sky
    }
}

impl Clone for Layer {
    fn clone(&self) -> Layer {
        Layer {
            width: self.width,
            height: self.height,
            split: self.split,
            strips: self.strips.clone(),
            sky: self.sky.clone(),
            ahead: super::Ahead::NOTHING,
        }
    }

    fn clone_from(&mut self, from: &Layer) {
        (self.width, self.height, self.split) = (from.width, from.height, from.split);
        self.strips.clone_from(&from.strips);
        self.sky.clone_from(&from.sky);
        self.forget_ahead();
    }
}
