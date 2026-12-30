//! A picture of the original's as [`super::brush`] enlarges it.

use std::ops::Range;

use super::Source;
use super::sharper::BORDER;

/// What a pixel that is clear has more than the entry whose colour it takes.
pub(super) const CLEAR: u16 = 256;

/// A picture of the original's, going on by [`BORDER`] pixels at each side.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Original {
    pub(super) pixels: Vec<u16>,
    /// With the border.
    pub(super) width: usize,
}

impl Original {
    /// All the pixels that count for those at `columns` of `rows`, row by row: up to [`BORDER`]
    /// from them each way.
    pub(crate) fn around(
        &self,
        columns: Range<usize>,
        rows: Range<usize>,
    ) -> impl Iterator<Item = &[u16]> {
        let columns = columns.start..columns.end + 2 * BORDER;
        let from = self.pixels.chunks(self.width).skip(rows.start);
        from.take(rows.len() + 2 * BORDER)
            .map(move |row| &row[columns.clone()])
    }

    /// `source`, which has at least one pixel. A clear one has the entry of one next to it, whose
    /// colour does not run out then, and [`CLEAR`] more.
    pub(crate) fn of(source: Source) -> Original {
        let width = source.width + 2 * BORDER;
        let mut pixels = Vec::with_capacity(width * (source.height + 2 * BORDER));
        let inside = |at: usize, size: usize| at.saturating_sub(BORDER).min(size - 1);
        for y in 0..source.height + 2 * BORDER {
            let row = &source.pixels[inside(y, source.height) * source.width..][..source.width];
            pixels.extend([u16::from(row[0]); BORDER]);
            pixels.extend(row.iter().map(|&entry| u16::from(entry)));
            pixels.extend([u16::from(row[source.width - 1]); BORDER]);
        }
        if source.clear && source.pixels.contains(&0) {
            for _ in 0..BORDER {
                let before = pixels.clone();
                for at in width + 1..pixels.len() - width - 1 {
                    if before[at] % CLEAR == 0 {
                        let near = [at - 1, at + 1, at - width, at + width];
                        let near = near.map(|near| before[near] % CLEAR);
                        pixels[at] = CLEAR + near.into_iter().find(|&near| near > 0).unwrap_or(0);
                    }
                }
            }
        }
        Original { pixels, width }
    }
}
