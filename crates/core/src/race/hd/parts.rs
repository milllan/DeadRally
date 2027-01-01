//! Parts of one HD picture taken to another, the true colours with them.

use std::ops::Range;

use super::PLACES;
use super::SCALE;
use super::picture::Picture;
use crate::share::Helping;

impl Picture {
    /// Shows `track` from column `x` of row `y` on, from column `left` on; what of it goes on past
    /// the track's sides stays.
    pub(super) fn show_track(
        &mut self,
        track: &Picture,
        ((x, y), left): ((usize, usize), usize),
        helpers: &Helping,
    ) {
        let (width, across) = (self.width, (self.width - left).min(track.width - x));
        let high = track.height() - y;
        helpers.each(self.bands(), |band| {
            let rows = band.pixels.chunks_mut(width).enumerate();
            for (row, pixels) in rows.take(high.saturating_sub(band.top)) {
                let from = y + band.top + row;
                let line = &track.pixels[from * track.width..][..track.width];
                pixels[left..left + across].copy_from_slice(&line[x..x + across]);
                let columns = x..x + across;
                band.layer
                    .take_row((left, row), &track.layer, from, columns);
            }
        });
    }

    /// A pixel of the original's from now on, whose top left is (`x`, `y`), as `square` has it.
    pub(super) fn put_square(&mut self, (x, y): (usize, usize), square: &[u8; PLACES]) {
        for (y, line) in (y..).zip(square.as_chunks::<SCALE>().0) {
            self.pixels[y * self.width + x..][..SCALE].copy_from_slice(line);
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
