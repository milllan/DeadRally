//! The pictures stuck on the HD race's buildings: made as the track is ([`super::painter`]), with
//! what is clear in them left out and a soft edge round the rest.

use super::effect_pictures::{Run, runs};
use super::effects::edge;
use super::picture::Picture;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Cutout {
    /// Those of its pixels that hide a part of what is under them have themselves over them, as
    /// much.
    pub(super) picture: Picture,
    /// Where it has something, row for row.
    rows: Vec<Vec<Run>>,
}

impl Cutout {
    /// Of `picture`, whose rows are still to come.
    pub(super) fn new(picture: Picture) -> Cutout {
        Cutout {
            picture,
            rows: Vec::new(),
        }
    }

    /// The next rows, whose pixels hide so much of what is under them.
    pub(super) fn add_rows(&mut self, hides: &[u8]) {
        self.rows.extend(hides.chunks(self.picture.width).map(runs));
    }
}

impl Picture {
    /// `cutout` over the picture, its top left at (`x`, `y`); what falls outside is left out. With
    /// `shaded` the light and shade on what it is stuck on lie on it too.
    pub(super) fn paint_cutout(&mut self, cutout: &Cutout, (x, y): (i32, i32), shaded: bool) {
        let from = &cutout.picture;
        let inside = |at: i32| {
            usize::try_from(at)
                .unwrap_or(0)
                .clamp(self.left, self.width)
        };
        for (row, (y, runs)) in (y..self.height() as i32).zip(&cutout.rows).enumerate() {
            let Ok(y) = usize::try_from(y) else {
                continue;
            };
            for run in runs {
                let columns =
                    inside(x + run.columns.start as i32)..inside(x + run.columns.end as i32);
                if columns.is_empty() {
                    continue;
                }
                let first = (columns.start as i32 - x) as usize;
                let of_picture = first..first + columns.len();
                let entries = &from.pixels[row * from.width..][of_picture.clone()];
                if run.whole {
                    self.pixels[y * self.width..][columns.clone()].copy_from_slice(entries);
                    if shaded {
                        self.layer.cover_shaded(y, columns);
                        continue;
                    }
                    let to = (columns.start, y);
                    self.layer.take_row(to, &from.layer, row, of_picture);
                    continue;
                }
                for (at, line) in from.layer.parts(row, of_picture) {
                    let at = columns.start + at - first;
                    self.layer.change(y, at..at + line.len(), |x, over| {
                        for (over, new) in over.iter_mut().zip(&line[x - at..]) {
                            *over = edge(*over, *new);
                        }
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::EMPTY;

    /// A sign's posts stand on the ground, which shows between them and through their soft edges,
    /// and nothing of a sign that is partly under the status bar or past the picture's sides shows
    /// there.
    #[test]
    fn what_is_clear_shows_the_ground() {
        // Each row clear, an edge, whole with a second entry in it, and clear.
        let mut picture = Picture::new(20, 20);
        picture.pixels.fill(9);
        let mut hides = vec![0; 20 * 20];
        for row in 0..20 {
            hides[row * 20 + 4] = 100;
            hides[row * 20 + 5..row * 20 + 15].fill(255);
            picture.layer.put(4, row, [9, 100, 100]);
            picture.layer.put(7, row, [8, 50, 50]);
        }
        let mut sign = Cutout::new(picture);
        sign.add_rows(&hides);
        for (left, at) in [(0, (6, 3)), (16, (6, 3)), (0, (-6, -5)), (0, (30, 30))] {
            let mut to = Picture::new(40, 40);
            to.pixels.fill(1);
            for y in 0..40 {
                to.layer.replace((0, y), &[[2, 60, 60]; 40]);
            }
            let before = to.clone();
            to.left = left;
            to.paint_cutout(&sign, at, false);
            for (place, (&entry, &old)) in to.pixels.iter().zip(&before.pixels).enumerate() {
                let (x, y) = (place % 40, place / 40);
                let (column, row) = (x as i32 - at.0, y as i32 - at.1);
                let shown = x >= left && (0..20).contains(&row);
                let over = to.layer.pixel(x, y);
                match column {
                    4 if shown => assert_eq!((entry, over[2]), (1, 136)),
                    7 if shown => assert_eq!((entry, over), (9, [8, 50, 50])),
                    5..15 if shown => assert_eq!((entry, over), (9, EMPTY)),
                    _ => assert_eq!((entry, over), (old, [2, 60, 60]), "({x}, {y})"),
                }
            }
        }
    }
}
