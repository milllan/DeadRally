//! Parts of one HD picture taken to another, the true colours with them.

use std::ops::Range;

use super::picture::Picture;

impl Picture {
    /// Takes these `columns` of row `from_y` of `from`, one after another, to row `y` from column
    /// `x` on, where it is black.
    pub(super) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Picture,
        from_y: usize,
        columns: impl DoubleEndedIterator<Item = usize> + Clone,
    ) {
        let line = &from.pixels[from_y * from.width..(from_y + 1) * from.width];
        let row = &mut self.pixels[y * self.width + x..(y + 1) * self.width];
        for (pixel, column) in row.iter_mut().zip(columns.clone()) {
            *pixel = line[column];
        }
        let mut ends = columns.clone();
        let first = ends.next().unwrap_or(0);
        let last = ends.next_back().unwrap_or(first);
        if from.layer.has(from_y, first..last + 1) {
            self.layer
                .take_columns((x, y), &from.layer, from_y, columns);
        }
    }

    /// Takes `columns` of `rows` of `from`, a picture of its size, true colours and all.
    pub(super) fn take_from(
        &mut self,
        from: &Picture,
        (columns, rows): (Range<usize>, Range<usize>),
    ) {
        for y in rows {
            let row = y * self.width;
            let places = row + columns.start..row + columns.end;
            self.pixels[places.clone()].copy_from_slice(&from.pixels[places]);
            let to = (columns.start, y);
            self.layer.take_row(to, &from.layer, y, columns.clone());
        }
    }

    /// Paints a part of `picture`, opaque, with its true colours: from this column and row, so
    /// many of them, its top left at `at`; what falls outside is left out.
    pub(super) fn paint_part(
        &mut self,
        (picture, from, size): (&Picture, (usize, usize), (usize, usize)),
        (x, y): (i32, i32),
    ) {
        let skipped = usize::try_from(-i64::from(x)).unwrap_or(0).min(size.0);
        let left = usize::try_from(x).unwrap_or(0).min(self.width);
        let shown = (size.0 - skipped).min(self.width - left);
        let first = from.0 + skipped;
        for (to, row) in (y..).zip(from.1..from.1 + size.1) {
            let Some(to) = usize::try_from(to).ok().filter(|&to| to < self.height()) else {
                continue;
            };
            let line = &picture.pixels[row * picture.width + first..][..shown];
            self.pixels[to * self.width + left..][..shown].copy_from_slice(line);
            let columns = first..first + shown;
            self.layer
                .take_row((left, to), &picture.layer, row, columns);
        }
    }

    /// The same for the whole of it.
    pub(super) fn paint_picture(&mut self, picture: &Picture, at: (i32, i32)) {
        let size = (picture.width, picture.height());
        self.paint_part((picture, (0, 0), size), at);
    }
}
