//! The lights of a race by night: every car's lamps, front and back, what burns and what is fired,
//! the pick-ups and the mines, and the lamps painted into the track. They go into the picture's
//! light ([`crate::layer::Lights`]).

use super::ground::Ground;
use crate::layer::{BEHIND, CELL, Light, Lights, Point, RAYS, SPREAD, TALL};

/// The light on a picture as it is put together, and where that is on the track.
pub(super) struct Lamps<'a> {
    pub(super) lights: &'a mut Lights,
    /// The track's square at the first corner.
    pub(super) first: (i32, i32),
    pub(super) ground: &'a Ground,
}

impl Lamps<'_> {
    /// A light all round `at` that ends `far` from there.
    pub(super) fn round(&mut self, at: Point, far: f32, light: Light) {
        self.lights.round(at, far, light);
    }

    /// Spray that hangs over the ground round `at`, `much` of 1 in the middle and none `far` from
    /// there.
    pub(super) fn spray(&mut self, at: Point, far: f32, much: f32) {
        let columns = self.lights.across;
        let off = (self.lights.off.0 as f32, self.lights.off.1 as f32);
        let down = self.lights.water.len() / columns;
        let corners = |at: f32, far: f32, off: f32, count: usize| {
            let place = |at: f32| ((at + off) / CELL as f32).clamp(0.0, count as f32) as usize;
            place(at - far)..(place(at + far) + 1).min(count)
        };
        let within = corners(at.0, far, off.0, columns);
        let whole = 1.0 / (far * far);
        for row in corners(at.1, far / TALL, off.1, down) {
            let dy = ((row * CELL) as f32 - off.1 - at.1) * TALL;
            let first = within.start;
            let water = &mut self.lights.water[row * columns..][within.clone()];
            for (column, [_, spray]) in (first..).zip(water) {
                let dx = (column * CELL) as f32 - off.0 - at.0;
                let left = (1.0 - (dx * dx + dy * dy) * whole).max(0.0);
                // What is there already hides some of it.
                let more = (255 - *spray) as f32 * much * left;
                *spray += more as i32 as u8;
            }
        }
    }

    /// How far ahead each of the rays goes from `at` that way before a wall stops it, at most `far`.
    fn rays(&self, at: Point, way: Point, far: f32) -> [f32; RAYS] {
        let off = (self.lights.off.0 as f32, self.lights.off.1 as f32);
        let square = |x: f32, y: f32| {
            // Rounded down, but not by `floor`, a call into a library on most builds.
            let cell = |at: f32, off: f32, first: i32| {
                let at = (at + off) / CELL as f32;
                at as i32 - i32::from(at < at as i32 as f32) + first
            };
            (cell(x, off.0, self.first.0), cell(y, off.1, self.first.1))
        };
        std::array::from_fn(|ray| {
            let aside = (ray as f32 / (RAYS - 1) as f32 * 2.0 - 1.0) * SPREAD;
            let (dx, dy) = (way.0 - way.1 * aside, (way.1 + way.0 * aside) / TALL);
            // From where the rays come together, but looked at from the lamps on.
            let start = (at.0 - way.0 * BEHIND, at.1 - way.1 * BEHIND / TALL);
            let mut ahead = 0.0;
            while ahead < far {
                let on = ahead + BEHIND;
                if self
                    .ground
                    .is_wall(square(start.0 + dx * on, start.1 + dy * on))
                {
                    break;
                }
                ahead += CELL as f32;
            }
            ahead
        })
    }

    /// A car's two headlights from `at` between them the way `way`, `far` ahead.
    pub(super) fn beam(&mut self, at: Point, way: Point, far: f32, light: Light) {
        let rays = self.rays(at, way, far);
        self.lights.beam((at, way, far), rays, light);
    }
}

#[cfg(test)]
mod tests {
    use super::super::ground::Squares;
    use super::*;
    use deadrally_gamedata::image::{Image, Palette};

    /// A car's light goes no further than a wall, which it lights, and as far as it can beside it:
    /// through a wall it would give away the car behind it and light a road it cannot reach.
    #[test]
    fn a_wall_stops_a_headlight() {
        // 400x400 of the original's pixels, a wall over half its height at column 200.
        let image = |pixel: fn(usize, usize) -> u8| Image {
            width: 400,
            height: 400,
            pixels: (0..400 * 400).map(|at| pixel(at % 400, at / 400)).collect(),
        };
        let mask = image(|x, y| {
            if (200..210).contains(&x) && y < 200 {
                0
            } else {
                15
            }
        });
        let squares = Squares::new(&image(|_, _| 1), &mask, &Palette::BLACK);
        let ground = Ground::new(&squares, &[], None);
        let lit = |y: f32| {
            let mut lights = Lights {
                across: 200,
                cells: vec![[0; 4]; 200 * 200],
                ..Lights::default()
            };
            let mut lamps = Lamps {
                lights: &mut lights,
                first: (0, 0),
                ground: &ground,
            };
            lamps.beam((600.0, y), (1.0, 0.0), 560.0, [1.0; 3]);
            lights.settle();
            [700, 830, 1000].map(|x| lights.at((x, y as i32)).0[0])
        };
        let (free, stopped) = (lit(1200.0), lit(400.0));
        assert_eq!(free[0], stopped[0], "before it");
        assert!(stopped[1] > 0, "the wall itself");
        assert!(free[2] > 0 && stopped[2] == 0, "{free:?} {stopped:?}");
    }
}
