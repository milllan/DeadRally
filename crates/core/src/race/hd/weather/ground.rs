//! What the weather knows of a track, made from its picture and its mask: which places its painted
//! lamps light, where walls stop a headlight, and where the rain stands in puddles. All of it for
//! squares of 2x2 of the original's pixels, one for each corner of the light's cells
//! ([`crate::layer::Lights`]).

use std::ops::Range;
use std::rc::Rc;

use deadrally_gamedata::image::{Image, Palette};

use super::super::SCALE;
use crate::layer::{CELL, PUDDLE, smooth};
use crate::race::smart::Beside;
use crate::race::water::{self, Water, blurred};

/// A square's side in the original's pixels.
pub(super) const SQUARE: usize = CELL / SCALE;
const _: () = assert!(SQUARE == water::SQUARE && PUDDLE == water::PUDDLE);

/// A track's squares as they are taken from its pictures when the race loads.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::race::hd) struct Squares {
    across: usize,
    down: usize,
    /// How bright each is, and whether it is a wall.
    bright: Vec<u8>,
    walls: Vec<bool>,
}

impl Squares {
    pub(in crate::race::hd) fn new(track: &Image, mask: &Image, palette: &Palette) -> Squares {
        let bright = palette.0.map(|[r, g, b]| {
            // In 8 bits.
            ((4 * (77 * u32::from(r) + 150 * u32::from(g) + 29 * u32::from(b))) >> 8) as u8
        });
        let width = track.width as usize;
        let (across, down) = (width / SQUARE, track.height as usize / SQUARE);
        let mut squares = Squares {
            across,
            down,
            bright: Vec::with_capacity(across * down),
            walls: water::walls(mask),
        };
        for rows in track.pixels.chunks_exact(SQUARE * width) {
            let (above, below) = rows.split_at(width);
            let columns = above.as_chunks::<SQUARE>().0.iter();
            for (above, below) in columns.zip(below.as_chunks::<SQUARE>().0) {
                let of = |pixel: u8| u32::from(bright[usize::from(pixel)]);
                let sum = of(above[0]) + of(above[1]) + of(below[0]) + of(below[1]);
                squares.bright.push((sum / 4) as u8);
            }
        }
        squares.walls.resize(across * down, false);
        squares
    }
}

/// What is worked out of them when the race first has a weather.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ground {
    pub(super) across: usize,
    pub(super) down: usize,
    pub(super) walls: Vec<bool>,
    /// How much of a lamp's light there is by day, of 255.
    pub(super) lamps: Vec<u8>,
    /// Where the water stands: from [`PUDDLE`] on it shows.
    pub(super) water: Rc<Water>,
    /// How bright the road is by day, of 255: half of it is brighter.
    pub(super) usual: f32,
}

impl Ground {
    /// With the `water` of the race, or that of its `course` where the race knows none.
    pub(super) fn new(squares: &Squares, course: &[Beside], water: Option<Rc<Water>>) -> Ground {
        let Squares {
            across,
            down,
            ref bright,
            ref walls,
        } = *squares;
        let bright: Vec<f32> = bright.iter().map(|&bright| f32::from(bright)).collect();
        // What is small and bright is a line on the road; a lamp's light is wide.
        let wide = blurred(&blurred(&bright, across, 4), across, 3);
        let road = wide.iter().zip(walls).filter(|(_, wall)| !**wall);
        let mut road: Vec<f32> = road.map(|(bright, _)| *bright).collect();
        road.sort_by(f32::total_cmp);
        let of = |part: usize| road.get(road.len() * part / 100).copied().unwrap_or(0.0);
        let (usual, most) = (of(50).max(1.0), of(98));
        // A track without lamps has about the same light everywhere.
        let lamps = wide.iter().map(|&bright| {
            let from = usual + (most - usual) * 0.3;
            if most < usual * 1.9 {
                0
            } else {
                (smooth(from, usual + (most - usual) * 0.95, bright) * 255.0) as u8
            }
        });
        Ground {
            across,
            down,
            lamps: lamps.collect(),
            water: water.unwrap_or_else(|| Rc::new(Water::new(walls, across, course))),
            walls: walls.clone(),
            usual,
        }
    }

    /// Which square is at column `x` and row `y`, if one is.
    #[inline]
    pub(super) fn square(&self, (x, y): (i32, i32)) -> Option<usize> {
        let is_inside = x >= 0 && y >= 0 && x < self.across as i32 && y < self.down as i32;
        is_inside.then(|| y as usize * self.across + x as usize)
    }

    /// Which of `count` columns from that of the square `first` on, `down` rows below it, are on the
    /// track, and their squares; if any are.
    pub(super) fn squares(
        &self,
        first: (i32, i32),
        down: usize,
        count: usize,
    ) -> Option<(Range<usize>, Range<usize>)> {
        let row = usize::try_from(first.1 + down as i32).ok()?;
        let from = usize::try_from(-first.0).unwrap_or(0);
        let to = usize::try_from(self.across as i32 - first.0)
            .ok()?
            .min(count);
        let is_there = row < self.down && from < to;
        is_there.then(|| {
            let start = row * self.across + (first.0 + from as i32) as usize;
            (from..to, start..start + to - from)
        })
    }

    /// Whether there is a wall, or nothing.
    #[inline]
    pub(super) fn is_wall(&self, at: (i32, i32)) -> bool {
        self.square(at).is_none_or(|at| self.walls[at])
    }
}
