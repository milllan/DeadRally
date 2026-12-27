//! An HD picture as it is painted: palette indices, and the true colours over them. Everything
//! opaque goes into the indices and covers the colours that were there, so what is painted
//! later lies over a shadow painted before it.

use deadrally_gamedata::car_pictures::SHADOW;

use crate::layer::Layer;

/// How much of the ground a car's shadow hides, of 255. By eye: the lines on a light track still
/// show through it, and it still shows on a dark one.
const SHADE: u8 = 153;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Picture {
    pub(super) width: usize,
    pub(super) pixels: Vec<u8>,
    pub(super) layer: Layer,
}

/// The rows of a picture (its pixels and its width) with its top left at (`x`, `y`) of another
/// `across` wide: for each the other's row and column it starts at, and what of it is inside.
fn rows(
    (picture, width): (&[u8], usize),
    (x, y): (i32, i32),
    across: usize,
) -> impl Iterator<Item = (usize, usize, &[u8])> {
    let skipped = usize::try_from(-i64::from(x)).unwrap_or(0).min(width);
    let left = usize::try_from(x).unwrap_or(0).min(across);
    let shown = (width - skipped).min(across - left);
    let above = usize::try_from(-i64::from(y)).unwrap_or(0);
    let top = usize::try_from(y).unwrap_or(0);
    let lines = picture.chunks(width).skip(above).enumerate();
    lines.map(move |(row, line)| (top + row, left, &line[skipped..skipped + shown]))
}

/// `picture` (its 0 bytes left out when `clear`) with its top left at `at` of `to`, rows of
/// `stride`; what falls outside is left out.
pub(super) fn paint(
    to: &mut [u8],
    stride: usize,
    picture: (&[u8], usize),
    at: (i32, i32),
    clear: bool,
) {
    let height = to.len() / stride;
    for (y, left, line) in rows(picture, at, stride).take_while(|(y, ..)| *y < height) {
        let row = &mut to[y * stride + left..][..line.len()];
        if clear {
            for (pixel, &new) in row.iter_mut().zip(line) {
                // Written either way, so that the compiler does many at once.
                *pixel = if new == 0 { *pixel } else { new };
            }
        } else {
            row.copy_from_slice(line);
        }
    }
}

impl Picture {
    pub(super) fn new(width: usize, height: usize) -> Picture {
        Picture {
            width,
            pixels: vec![0; width * height],
            layer: Layer::new(width, height),
        }
    }

    pub(super) fn copy(&mut self, from: &Picture) {
        self.pixels.copy_from_slice(&from.pixels);
        self.layer.clone_from(&from.layer);
    }

    /// Black all over.
    pub(super) fn clear(&mut self) {
        self.pixels.fill(0);
        self.layer.clear();
    }

    /// `count` pixels from column `x` of row `y` black.
    pub(super) fn blacken(&mut self, (x, y): (usize, usize), count: usize) {
        self.pixels[y * self.width + x..][..count].fill(0);
        self.layer.cover(y, x..x + count);
    }

    /// Takes these `columns` of row `from_y` of `from`, one after another, to row `y` from column
    /// `x` on, where it is black.
    pub(super) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Picture,
        from_y: usize,
        columns: impl Iterator<Item = usize> + Clone,
    ) {
        let line = &from.pixels[from_y * from.width..(from_y + 1) * from.width];
        let row = &mut self.pixels[y * self.width + x..(y + 1) * self.width];
        for (pixel, column) in row.iter_mut().zip(columns.clone()) {
            *pixel = line[column];
        }
        if from.layer.has_row(from_y) {
            for (x, column) in (x..).zip(columns) {
                self.layer.take((x, y), &from.layer, (column, from_y));
            }
        }
    }

    fn height(&self) -> usize {
        self.pixels.len() / self.width
    }

    /// [`paint`] into it.
    pub(super) fn paint(&mut self, picture: (&[u8], usize), at: (i32, i32), clear: bool) {
        paint(&mut self.pixels, self.width, picture, at, clear);
        if self.layer.is_empty() {
            return;
        }
        let height = self.height();
        for (y, left, line) in rows(picture, at, self.width).take_while(|(y, ..)| *y < height) {
            if clear {
                self.layer.cover_by(y, left, line);
            } else {
                self.layer.cover(y, left..left + line.len());
            }
        }
    }

    /// The same for a car's picture: where it is [`SHADOW`], what is under it is darkened.
    pub(super) fn paint_car(&mut self, picture: (&[u8], usize), at: (i32, i32)) {
        let height = self.height();
        for (y, left, line) in rows(picture, at, self.width).take_while(|(y, ..)| *y < height) {
            let row = &mut self.pixels[y * self.width + left..][..line.len()];
            for (pixel, &new) in row.iter_mut().zip(line) {
                *pixel = if new == 0 || new == SHADOW {
                    *pixel
                } else {
                    new
                };
            }
            self.layer.darken((y, left), line, SHADOW, SHADE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car of 4x1: a wheel, two pixels of shadow, and a clear one.
    const CAR: [u8; 4] = [4, SHADOW, SHADOW, 0];

    /// A shadow leaves the ground's colour where it is, darkened; the next car's body lies over
    /// it, and so do a wall and what is not clear of a picture on it. Under any of them it would
    /// show as a dark patch on a roof.
    #[test]
    fn a_shadow_lies_on_the_ground_and_under_what_comes_later() {
        let under = |paint: fn(&mut Picture)| {
            let mut picture = Picture::new(8, 2);
            picture.pixels.fill(30);
            picture.paint_car((&CAR, 4), (1, 0));
            assert_eq!(picture.pixels[..8], [30, 4, 30, 30, 30, 30, 30, 30]);
            paint(&mut picture);
            let hides = picture.layer.hides();
            assert_eq!(hides[8..], [0; 8]);
            (picture.pixels[..8].to_vec(), hides[..8].to_vec())
        };
        const S: u8 = SHADE;
        assert_eq!(under(|_| {}).1, [0, 0, S, S, 0, 0, 0, 0]);
        // The next car, its shadow over the first one's.
        let (pixels, hides) = under(|picture| picture.paint_car((&CAR, 4), (2, 0)));
        assert_eq!(pixels, [30, 4, 4, 30, 30, 30, 30, 30]);
        assert_eq!(hides, [0, 0, 0, S, S, 0, 0, 0]);
        const WALL: [(f32, f32); 3] = [(-9.0, -9.0), (3.0, -9.0), (3.0, 99.0)];
        assert_eq!(
            under(|picture| picture.flat(WALL, 9)).1,
            [0, 0, 0, S, 0, 0, 0, 0]
        );
        // A headlight or a building's shadow turns the ground, and leaves the car's shadow.
        assert_eq!(
            under(|picture| picture.turn(WALL, &[7; 256])).1,
            [0, 0, S, S, 0, 0, 0, 0]
        );
        for (clear, left) in [(true, S), (false, 0)] {
            let mut picture = Picture::new(8, 2);
            picture.paint_car((&CAR, 4), (1, 0));
            picture.paint((&[0, 9], 2), (2, 0), clear);
            assert_eq!(picture.layer.hides()[2..4], [left, 0], "clear: {clear}");
        }
    }

    /// A car half out of the picture has its shadow cut with it.
    #[test]
    fn a_shadow_across_the_picture_s_side_is_cut() {
        let mut picture = Picture::new(8, 2);
        for at in [(-2, 0), (6, 1), (8, 0), (0, 2), (0, -1)] {
            picture.paint_car((&CAR, 4), at);
        }
        let mut hides = [0; 16];
        hides[0] = SHADE;
        hides[15] = SHADE;
        assert_eq!(picture.layer.hides(), hides);
    }
}
