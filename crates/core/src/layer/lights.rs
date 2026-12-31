//! The light on a picture in the dark ([`super::sky`]) and the water on its ground, a corner of their
//! cells for each few pixels, and what the pixels between them have.

use std::ops::Range;

use super::dark::{AHEAD, LIGHT, SPRAY, WATER};
use super::lamps::{Lamp, Light, Point, RAYS, Row};
use super::sky::{CELL, PUDDLE};
use super::used::BLOCK;

/// How far each of a cell's pixels is from its left corner.
const PARTS: [u16; 4 * CELL] = {
    let mut parts = [0; 4 * CELL];
    let mut at = 0;
    while at < parts.len() {
        parts[at] = (at / 4) as u16;
        at += 1;
    }
    parts
};

/// The light on a picture, red, green and blue in 64ths of a day's, and the water on its ground: for the
/// corners of cells of [`CELL`] pixels, row after row.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Lights {
    /// How far right of the first cell's corner, and down, the picture's first pixel is.
    pub(crate) off: (usize, usize),
    /// How many corners there are in a row.
    pub(crate) across: usize,
    /// The light there is without the `lamps`, whose light is worked out as it is needed; and how
    /// much of all of it is not seen.
    pub(crate) cells: Vec<[u8; 4]>,
    pub(crate) lamps: Vec<Lamp>,
    pub(crate) unseen: u8,
    /// How deep the water is, from [`PUDDLE`] on to be seen, and how much spray hangs over it, of
    /// 255; nothing where it does not rain.
    pub(crate) water: Vec<[u8; 2]>,
}

impl Lights {
    /// Between which rows of corners the picture's row `y` is, and how far from the first.
    pub(super) fn rows(&self, y: usize) -> (usize, usize) {
        ((y + self.off.1) / CELL, (y + self.off.1) % CELL)
    }

    /// The light on the corners of row `row`, all the lamps' too, into `cells`.
    pub(super) fn lit(&self, row: usize, cells: &mut Vec<[u8; 4]>, with: &mut Row) {
        cells.clear();
        cells.extend_from_slice(&self.cells[row * self.across..][..self.across]);
        for lamp in &self.lamps {
            lamp.add(row, self.off, cells, with);
        }
        for channel in cells.as_flattened_mut() {
            *channel = channel.saturating_sub(self.unseen);
        }
    }

    /// Works the lamps' light out for all of them, so that [`Lights::at`] has it.
    pub(crate) fn settle(&mut self) {
        let (mut cells, mut with) = (Vec::new(), Row::default());
        for row in 0..self.cells.len() / self.across.max(1) {
            self.lit(row, &mut cells, &mut with);
            self.cells[row * self.across..][..self.across].copy_from_slice(&cells);
        }
        self.lamps.clear();
        self.unseen = 0;
    }

    /// A light all round `at` that ends `far` from there.
    pub(crate) fn round(&mut self, at: Point, far: f32, light: Light) {
        let rows = self.of_rows();
        self.lamps.push(Lamp::round(at, far, light, rows));
    }

    /// A car's two headlights from `at` between them the way `way`, `far` ahead but for where the
    /// `rays` end.
    pub(crate) fn beam(&mut self, from: (Point, Point, f32), rays: [f32; RAYS], light: Light) {
        let rows = self.of_rows();
        self.lamps.push(Lamp::beam(from, rays, light, rows));
    }

    /// How far above the picture the first row of corners is, and how many there are.
    fn of_rows(&self) -> (usize, usize) {
        (self.off.1, self.cells.len() / self.across)
    }

    /// Marks in `blocks` where there may be any [`LIGHT`], [`WATER`] and [`SPRAY`] in the rows of
    /// the picture between the corners' `row`, whose light is `above`, and the next, whose is
    /// `below`, by way of what each of the `corners` has.
    pub(super) fn mark(
        &self,
        (row, above, below): (usize, &[[u8; 4]], &[[u8; 4]]),
        corners: &mut Vec<u8>,
        blocks: &mut [u8],
    ) {
        corners.clear();
        // A block that is cut at the picture's side may go on past the last corner.
        corners.resize(self.across + BLOCK / CELL, 0);
        for (mark, (above, below)) in corners.iter_mut().zip(above.iter().zip(below)) {
            let [r, g, b, _] = *above;
            let [red, green, blue, _] = *below;
            let any = r | g | b | red | green | blue;
            *mark = if any != 0 { LIGHT } else { 0 };
        }
        if !self.water.is_empty() {
            let water = self.water[row * self.across..].iter();
            let water = water.zip(&self.water[(row + 1) * self.across..]);
            for (mark, (above, below)) in corners[..self.across].iter_mut().zip(water) {
                let is_deep = above[0] > PUDDLE || below[0] > PUDDLE;
                *mark |= if is_deep { WATER } else { 0 };
                *mark |= if above[1] | below[1] != 0 { SPRAY } else { 0 };
            }
        }
        // A block begins in every other cell and reaches into the third from there.
        let around = corners.array_windows::<{ BLOCK / CELL + 2 }>();
        for (block, corners) in blocks.iter_mut().zip(around.step_by(BLOCK / CELL)) {
            *block = corners.iter().fold(0, |all, marks| all | marks);
        }
    }

    /// What the corners of a row of the picture so far `down` from those `above` it have, in
    /// [`CELL`]ths, between them and those `below`: the light, or the water.
    pub(super) fn corners<const EACH: usize>(
        (above, below): (&[[u8; EACH]], &[[u8; EACH]]),
        down: usize,
        corners: &mut Vec<[u16; EACH]>,
    ) {
        let (upper, lower) = ((CELL - down) as u16, down as u16);
        corners.resize(above.len(), [0; EACH]);
        let of = above.as_flattened().iter().zip(below.as_flattened());
        for (corner, (&above, &below)) in corners.as_flattened_mut().iter_mut().zip(of) {
            *corner = (u16::from(above).wrapping_mul(upper))
                .wrapping_add(u16::from(below).wrapping_mul(lower));
        }
    }

    /// The water on `columns`, or where `which` is 1 the spray over it, between the `corners` of
    /// their row; it goes on a little further.
    pub(super) fn water_between<'a>(
        &self,
        corners: &[[u16; 2]],
        which: usize,
        columns: Range<usize>,
        water: &'a mut [u8],
    ) -> &'a [u8] {
        let from = columns.start + self.off.0;
        let cells = (from % CELL + columns.len() + AHEAD).div_ceil(CELL);
        let pairs = corners[from / CELL..].windows(2).take(cells);
        for (pixels, pair) in water.as_chunks_mut::<CELL>().0.iter_mut().zip(pairs) {
            let (left, right) = (pair[0][which], pair[1][which]);
            for (part, pixel) in (0u16..).zip(pixels) {
                let sum = left
                    .wrapping_mul((CELL as u16).wrapping_sub(part))
                    .wrapping_add(right.wrapping_mul(part));
                *pixel = (sum >> 6) as u8;
            }
        }
        &water[from % CELL..]
    }

    /// The light on `columns`, evenly between the `corners` of their row; and a
    /// little further.
    pub(super) fn between<'a>(
        &self,
        corners: &[[u16; 4]],
        columns: Range<usize>,
        light: &'a mut [[u8; 4]],
    ) -> &'a [[u8; 4]] {
        let (first, off) = (
            (columns.start + self.off.0) / CELL,
            (columns.start + self.off.0) % CELL,
        );
        let cells = (off + columns.len() + AHEAD).div_ceil(CELL);
        let pairs = corners[first..].windows(2).take(cells);
        for (pixels, pair) in light.as_chunks_mut::<CELL>().0.iter_mut().zip(pairs) {
            let mut sides = [[0; 4 * CELL]; 2];
            for (side, corner) in sides.iter_mut().zip(pair) {
                for pixel in side.as_chunks_mut::<4>().0 {
                    *pixel = *corner;
                }
            }
            let sides = sides[0].iter().zip(&sides[1]).zip(&PARTS);
            for (channel, ((&left, &right), &part)) in
                pixels.as_flattened_mut().iter_mut().zip(sides)
            {
                let sum = left
                    .wrapping_mul((CELL as u16).wrapping_sub(part))
                    .wrapping_add(right.wrapping_mul(part));
                *channel = (sum >> 6) as u8;
            }
        }
        &light[off..]
    }

    /// The light and the water at a place in the picture, once they are settled.
    pub(crate) fn at(&self, (x, y): (i32, i32)) -> ([u8; 4], [u8; 2]) {
        let (x, y) = (x + self.off.0 as i32, y + self.off.1 as i32);
        let down = self.cells.len() / self.across.max(1);
        let cell = CELL as i32;
        let (column, row) = (x.div_euclid(cell), y.div_euclid(cell));
        if column < 0 || row < 0 || column as usize + 1 >= self.across || row as usize + 1 >= down {
            return ([0; 4], [0; 2]);
        }
        let parts = (x.rem_euclid(cell), y.rem_euclid(cell));
        let first = row as usize * self.across + column as usize;
        let light = mixed(&self.cells, (first, self.across), parts);
        let water = if self.water.is_empty() {
            [0; 2]
        } else {
            mixed(&self.water, (first, self.across), parts)
        };
        (light, water)
    }
}

impl Clone for Lights {
    fn clone(&self) -> Lights {
        let mut lights = Lights::default();
        lights.clone_from(self);
        lights
    }

    /// In the memory it has.
    fn clone_from(&mut self, from: &Lights) {
        (self.off, self.across, self.unseen) = (from.off, from.across, from.unseen);
        self.cells.clone_from(&from.cells);
        self.lamps.clone_from(&from.lamps);
        self.water.clone_from(&from.water);
    }
}

/// What is between the corner `first`, the one right of it and the two `across` further on, so far
/// `right` and `below` of the first.
fn mixed<const EACH: usize>(
    of: &[[u8; EACH]],
    (first, across): (usize, usize),
    (right, below): (i32, i32),
) -> [u8; EACH] {
    let cell = CELL as i32;
    std::array::from_fn(|k| {
        let row =
            |at: usize| i32::from(of[at][k]) * (cell - right) + i32::from(of[at + 1][k]) * right;
        ((row(first) * (cell - below) + row(first + across) * below) / (cell * cell)) as u8
    })
}
