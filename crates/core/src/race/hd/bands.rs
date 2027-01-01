//! An HD picture painted in bands of a few rows, which do not need each other: so whoever has
//! threads can have several painted at once ([`crate::Helpers`]). What takes long is painted so and
//! is much the same all over the view: the track, its shadows and the buildings. It is put down
//! first, in its order ([`ToPaint`]), and then each band paints what is in it.

use std::ops::Range;

use super::making::StuckOn;
use super::picture::Picture;
use super::raster::{Point, Table, evenly, rows_of};
use crate::layer::{ROWS, Strip};
use crate::share::Helping;

/// Some rows of a picture, and the strip of its layer over them.
pub(super) struct Band<'a> {
    /// The picture's row its first one is.
    pub(super) top: usize,
    pub(super) left: usize,
    pub(super) width: usize,
    pub(super) pixels: &'a mut [u8],
    pub(super) layer: &'a mut Strip,
}

impl Band<'_> {
    /// Its rows in the picture.
    pub(super) fn its_rows(&self) -> Range<usize> {
        self.top..self.top + self.pixels.len() / self.width
    }
}

/// Parts of another picture, of the same size, taken to a band; rows are the pictures'.
impl Band<'_> {
    /// Row `y` black.
    pub(super) fn blacken(&mut self, y: usize) {
        let y = y - self.top;
        self.pixels[y * self.width..][..self.width].fill(0);
        self.layer.cover(y, 0..self.width);
    }

    /// `columns` of row `from_y` of `from`, to row `y` from column `x` on.
    pub(super) fn take_row(
        &mut self,
        (x, y): (usize, usize),
        from: &Picture,
        from_y: usize,
        columns: Range<usize>,
    ) {
        let y = y - self.top;
        let line = &from.pixels[from_y * from.width..][columns.clone()];
        self.pixels[y * self.width + x..][..line.len()].copy_from_slice(line);
        self.layer.take_row((x, y), &from.layer, from_y, columns);
    }

    /// The same for these `columns`, each no further left than the one before it.
    pub(super) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Picture,
        from_y: usize,
        columns: &[u32],
    ) {
        let y = y - self.top;
        let line = &from.pixels[from_y * from.width..][..from.width];
        let row = &mut self.pixels[y * self.width + x..][..columns.len()];
        for (pixel, &column) in row.iter_mut().zip(columns) {
            *pixel = line[column as usize];
        }
        self.layer
            .take_columns((x, y), &from.layer, from_y, columns);
    }
}

impl Picture {
    pub(super) fn bands(&mut self) -> impl Iterator<Item = Band<'_>> {
        let (left, width) = (self.left, self.width);
        let pixels = self.pixels.chunks_mut(ROWS * width);
        let bands = (0..).step_by(ROWS).zip(pixels).zip(self.layer.strips_mut());
        bands.map(move |((top, pixels), layer)| Band {
            top,
            left,
            width,
            pixels,
            layer,
        })
    }
}

/// Something that is painted, and the corners of it if it is a triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shape {
    /// Turned through the table that is painted with.
    Turned([Point; 3]),
    Flat([Point; 3], u8),
    /// With these lights at its corners.
    Solid([Point; 3], u8, [f32; 3]),
    Shaded([Point; 3], [i32; 3]),
    /// This one of the pictures stuck on the scene, with its top left there; and whether the light
    /// on what is under it lies on it too.
    StuckOn(usize, (i32, i32), bool),
}

/// What it takes of the light in the dark: all of it as much, or so much at a triangle's corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Taking {
    All(u8),
    Evenly([f32; 3]),
}

/// What is to be painted, one over the other, and which of it is in each band.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ToPaint {
    shapes: Vec<(Shape, Option<Taking>)>,
    in_bands: Vec<Vec<u32>>,
}

impl ToPaint {
    /// Nothing yet, in the memory it has.
    pub(super) fn begin(&mut self) {
        self.shapes.clear();
        self.in_bands.iter_mut().for_each(Vec::clear);
    }

    /// A triangle over what is there, if any of it is in the picture.
    pub(super) fn triangle(
        &mut self,
        to: &Picture,
        corners: [Point; 3],
        (shape, takes): (Shape, Option<Taking>),
    ) {
        let rows = rows_of(corners, (to.left, to.width), to.height());
        self.push(rows, (shape, takes));
    }

    /// The same for something in these `rows` of the picture.
    pub(super) fn push(&mut self, rows: Range<usize>, shape: (Shape, Option<Taking>)) {
        if rows.is_empty() {
            return;
        }
        let bands = rows.start / ROWS..rows.end.div_ceil(ROWS);
        if self.in_bands.len() < bands.end {
            self.in_bands.resize(bands.end, Vec::new());
        }
        for band in &mut self.in_bands[bands] {
            band.push(self.shapes.len() as u32);
        }
        self.shapes.push(shape);
    }

    /// Paints it all into `picture`, by the `helpers` if there are any.
    pub(super) fn paint(
        &self,
        picture: &mut Picture,
        (table, stuck_on): (&Table, &[StuckOn]),
        helpers: &Helping,
    ) {
        let bands = picture.bands().zip(&self.in_bands);
        helpers.each(
            bands.filter(|(_, shapes)| !shapes.is_empty()),
            |(band, shapes)| {
                for &at in *shapes {
                    let (shape, takes) = &self.shapes[at as usize];
                    band.shape(shape, *takes, (table, stuck_on));
                }
            },
        );
    }
}

impl Band<'_> {
    fn shape(
        &mut self,
        shape: &Shape,
        takes: Option<Taking>,
        (table, stuck_on): (&Table, &[StuckOn]),
    ) {
        match (takes, shape) {
            (None, _) => {}
            (Some(Taking::All(takes)), _) => self.layer.paint_as(takes),
            (Some(Taking::Evenly(takes)), &Shape::Shaded(corners, _))
            | (Some(Taking::Evenly(takes)), &Shape::Flat(corners, _))
            | (Some(Taking::Evenly(takes)), &Shape::Solid(corners, ..)) => {
                let takes = evenly(corners, takes).below(self.top);
                self.layer.paint_evenly(takes);
            }
            // Of the ground, or as high all over.
            (Some(Taking::Evenly(_)), Shape::Turned(_) | Shape::StuckOn(..)) => {}
        }
        match *shape {
            Shape::Turned(corners) => self.turn(corners, table),
            Shape::Flat(corners, colour) => self.flat(corners, colour),
            Shape::Solid(corners, colour, lights) => self.solid(corners, colour, lights),
            Shape::Shaded(corners, colours) => self.shaded(corners, colours),
            Shape::StuckOn(which, at, shaded) => {
                if let StuckOn::Made(cutout) = &stuck_on[which] {
                    self.paint_cutout(cutout, at, shaded);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::Air;
    use crate::share::tests::backwards;

    /// Buildings and a shadow across several bands are the same whoever paints which band first, by
    /// day and in the dark: or walls would flicker from frame to frame.
    #[test]
    fn bands_are_the_same_in_any_order() {
        const SIDE: usize = 3 * ROWS + 20;
        let far = SIDE as f32 + 9.0;
        let wall = [(-5.0, -9.0), (far, 40.3), (30.6, far)];
        let roof = [(10.2, 20.1), (90.7, 100.4), (3.3, 180.8)];
        let mut table = [0; 256];
        table[70] = 90;
        let table = Table::new(table);
        let painted = |dark: bool, helpers: &Helping| {
            let mut picture = Picture::new(SIDE, SIDE);
            if dark {
                picture.layer.set_air(Air::default(), 0);
            }
            let mut to_paint = ToPaint::default();
            to_paint.begin();
            let evenly = dark.then_some(Taking::Evenly([-20.0, -90.0, -50.0]));
            for (corners, shape, takes) in [
                (wall, Shape::Solid(wall, 70, [-30.0, 9.0, 25.0]), evenly),
                (roof, Shape::Shaded(roof, [60, 80, 72]), evenly),
                (wall, Shape::Turned(wall), None),
            ] {
                to_paint.triangle(&picture, corners, (shape, takes));
            }
            to_paint.paint(&mut picture, (&table, &[]), helpers);
            picture
        };
        for dark in [false, true] {
            let picture = painted(dark, &Helping::default());
            assert!(picture == painted(dark, &backwards()), "dark: {dark}");
        }
    }
}
