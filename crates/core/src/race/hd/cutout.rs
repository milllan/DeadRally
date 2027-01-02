//! The pictures stuck on the HD race's buildings: made as the track is ([`super::painter`]), with
//! what is clear in them left out and a soft edge round the rest.

use deadrally_gamedata::image::Palette;

use super::bands::Band;
use super::effect_pictures::{Run, runs};
use super::effects::edge;
use super::picture::Picture;
use crate::frame::colours;
use crate::layer::Pixel;
use crate::world;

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

    /// By itself, for a view in 3D. Where it is clear only its rows say: it may have any entry of the
    /// palette as a colour.
    pub(super) fn in_colours(&self, palette: &Palette) -> world::Picture {
        let Picture {
            width,
            pixels: entries,
            layer,
            ..
        } = &self.picture;
        let palette = colours(&palette.0);
        let mut pixels = vec![[0; 4]; entries.len()];
        for (y, runs) in self.rows.iter().enumerate() {
            let here = y * width..(y + 1) * width;
            let (row, entries) = (&mut pixels[here.clone()], &entries[here]);
            for Run { columns, whole } in runs {
                for at in columns.clone() {
                    row[at] = palette[usize::from(entries[at])];
                }
                if *whole {
                    continue;
                }
                for (first, line) in layer.parts(y, columns.clone()) {
                    for (pixel, [_, _, hides]) in row[first..].iter_mut().zip(line) {
                        pixel[3] = *hides;
                    }
                }
            }
        }
        world::Picture {
            width: *width,
            height: self.picture.height(),
            pixels,
        }
    }
}

impl Band<'_> {
    /// `cutout` over the band, its top left at (`x`, `y`) of the picture; what falls outside is left out. With
    /// `shaded` the light and shade on what it is stuck on lie on it too.
    pub(super) fn paint_cutout(&mut self, cutout: &Cutout, (x, y): (i32, i32), shaded: bool) {
        let from = &cutout.picture;
        let inside = |at: i32| {
            usize::try_from(at)
                .unwrap_or(0)
                .clamp(self.left, self.width)
        };
        let (rows, top) = (self.its_rows(), self.top);
        let above = usize::try_from(rows.start as i32 - y).unwrap_or(0);
        let shown = cutout.rows.iter().enumerate().skip(above);
        for (row, runs) in shown {
            let y = (y + row as i32) as usize;
            if y >= rows.end {
                break;
            }
            let y = y - top;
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
                    if shaded {
                        self.layer.change_shaded((at, y), line, edge_shaded);
                        continue;
                    }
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

/// An edge, `new` of a pixel, `over` what is there, so much of its light as `lit` in the light and
/// shade on that.
fn edge_shaded(over: &mut Pixel, new: Pixel, lit: u8) {
    let [entry, light, hides] = edge(*over, new);
    *over = [
        entry,
        light.saturating_sub(new[1]).saturating_add(lit),
        hides,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Frame;
    use crate::layer::{EMPTY, Shading};

    /// A sign's posts stand on the ground, which shows between them and through their soft edges,
    /// and nothing of a sign that is partly under the status bar or past the picture's sides shows
    /// there.
    fn stick(to: &mut Picture, cutout: &Cutout, at: (i32, i32), shaded: bool) {
        let bands = to.bands();
        bands.for_each(|mut band| band.paint_cutout(cutout, at, shaded));
    }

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
            stick(&mut to, &sign, at, false);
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

    /// Downtown's roofs are black in entry 255, which the boards' clear picture takes for nothing: as a view
    /// in 3D has them, they had holes through which the house showed, like camouflage.
    #[test]
    fn a_sign_is_clear_only_where_it_has_nothing() {
        let mut palette = Palette::BLACK;
        palette.0[9] = [63, 0, 0];
        let entries: Vec<u8> = (0..=255).collect();
        let mut picture = Picture::new(256, 2);
        picture.pixels = entries.repeat(2);
        // The first row is all there, of the second one pixel half and the rest not.
        let mut hides = vec![255; 256];
        hides.resize(512, 0);
        hides[256 + 9] = 128;
        picture.layer.put(9, 1, [9, 128, 128]);
        let mut sign = Cutout::new(picture);
        sign.add_rows(&hides);
        let shown = sign.in_colours(&palette);
        assert_eq!((shown.width, shown.height), (256, 2));
        let (whole, rest) = shown.pixels.split_at(256);
        assert!(whole.iter().all(|pixel| pixel[3] == 255));
        assert_eq!((whole[9], whole[255]), ([252, 0, 0, 255], [0, 0, 0, 255]));
        assert_eq!(rest[9], [252, 0, 0, 128]);
        assert!(
            rest.iter()
                .enumerate()
                .all(|(at, pixel)| at == 9 || pixel[3] == 0)
        );
    }

    /// On a wall in the shade a sign's soft edges are as dark as the sign: were they not, each
    /// would have a bright line round it.
    #[test]
    fn a_sign_s_edges_have_the_light_of_the_wall() {
        let mut picture = Picture::new(12, 4);
        picture.pixels.fill(9);
        let mut hides = vec![255; 12 * 4];
        for row in 0..4 {
            hides[row * 12] = 128;
            picture.layer.put(0, row, [9, 128, 128]);
        }
        let mut sign = Cutout::new(picture);
        sign.add_rows(&hides);
        for light in [-32.0, 0.0, 20.0] {
            let mut wall = Picture::new(40, 8);
            wall.pixels.fill(9);
            for y in 0..8 {
                let shading = Shading::new(light, 0.0, 0.0);
                wall.layer
                    .strips_mut()
                    .for_each(|strip| strip.shade(y, 0..40, &shading));
            }
            stick(&mut wall, &sign, (10, 2), true);
            let mut palette = [[0; 3]; 256];
            palette[9] = [50, 40, 30];
            let frame = Frame {
                width: 40,
                height: 8,
                pixels: &wall.pixels,
                palette: &palette,
                aspect: (4, 3),
                layer: Some(&wall.layer),
                painting: None,
                film: None,
                sides: None,
            };
            let mut rgba = vec![0; 40 * 8 * 4];
            frame.write_rgba(&mut rgba);
            let row = &rgba.as_chunks::<4>().0[3 * 40..][..40];
            for (x, pixel) in row.iter().enumerate() {
                let off = pixel.iter().zip(&row[0]).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(
                    off <= Some(2),
                    "{light}, column {x}: {pixel:?} {:?}",
                    row[0]
                );
            }
        }
    }
}
