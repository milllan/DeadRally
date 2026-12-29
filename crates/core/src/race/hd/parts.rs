//! Parts of one HD picture taken to another, the true colours with them.

use std::ops::Range;

use super::PLACES;
use super::SCALE;
use super::picture::Picture;

impl Picture {
    /// Shows `track` from column `x` of row `y` on, from column `left` on; what of it goes on past
    /// the track's sides stays.
    pub(super) fn show_track(&mut self, track: &Picture, (x, y): (usize, usize), left: usize) {
        let across = (self.width - left).min(track.width - x);
        let rows = track.pixels.chunks(track.width).skip(y);
        for (row, line) in self.pixels.chunks_mut(self.width).zip(rows) {
            row[left..left + across].copy_from_slice(&line[x..x + across]);
        }
        for row in 0..self.height().min(track.height() - y) {
            let columns = x..x + across;
            self.layer
                .take_row((left, row), &track.layer, y + row, columns);
        }
    }

    /// A pixel of the original's from now on, whose top left is (`x`, `y`), as `square` has it.
    pub(super) fn put_square(&mut self, (x, y): (usize, usize), square: &[u8; PLACES]) {
        for (y, line) in (y..).zip(square.as_chunks::<SCALE>().0) {
            self.pixels[y * self.width + x..][..SCALE].copy_from_slice(line);
        }
    }

    /// Takes these `columns` of row `from_y` of `from`, each no further left than the one before it,
    /// to row `y` from column `x` on.
    pub(super) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Picture,
        from_y: usize,
        columns: &[u32],
    ) {
        let line = &from.pixels[from_y * from.width..][..from.width];
        let row = &mut self.pixels[y * self.width + x..][..columns.len()];
        for (pixel, &column) in row.iter_mut().zip(columns) {
            *pixel = line[column as usize];
        }
        self.layer
            .take_columns((x, y), &from.layer, from_y, columns);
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
