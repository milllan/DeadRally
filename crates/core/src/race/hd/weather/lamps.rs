//! The lights of a race by night: every car's lamps, front and back, what burns and what is fired,
//! the pick-ups and the mines, and the lamps painted into the track. They go into the picture's
//! light ([`crate::layer::Lights`]), a corner of its cells for each 8 pixels.

use super::super::slick::{Point, TALL, smooth};
use super::ground::Ground;
use crate::layer::{CELL, Lights, WHOLE};

/// Red, green and blue: 1 shows what is there as by day.
pub(super) type Light = [f32; 3];

/// The most light there is anywhere.
const MOST: f32 = 1.9;
/// How wide a headlight's rays spread to each side, for a step ahead, and how many there are.
const SPREAD: f32 = 0.8;
const RAYS: usize = 33;
/// How far behind the lamps the rays come together, in pixels.
const BEHIND: f32 = 46.0;
/// How far a wall is lit where a ray meets it.
const INTO: (f32, f32) = (14.0, 78.0);

/// The light on a picture as it is put together, and where that is on the track.
pub(super) struct Lamps<'a> {
    pub(super) lights: &'a mut Lights,
    /// The track's square at the first corner.
    pub(super) first: (i32, i32),
    pub(super) ground: &'a Ground,
}

impl Lamps<'_> {
    /// Adds what `light` has at the picture's place of each corner of the rows between `top` and
    /// `foot`, where `across` says of a row from which column to which there may be some.
    fn add(
        &mut self,
        (top, foot): (f32, f32),
        across: impl Fn(f32) -> (f32, f32),
        light: impl Fn(f32, f32) -> f32,
        colour: Light,
    ) {
        /// The part of a light that is not seen.
        const LEAST: f32 = 1.0 / 128.0;
        let columns = self.lights.across;
        let down = self.lights.cells.len() / columns;
        let off = (self.lights.off.0 as f32, self.lights.off.1 as f32);
        let corners = |from: f32, to: f32, off: f32, count: usize| {
            let at = |place: f32| (place + off) * (1.0 / CELL as f32);
            let first = at(from).clamp(0.0, count as f32) as usize;
            first..(at(to).clamp(-1.0, count as f32 - 1.0) + 1.0) as usize
        };
        let colour = colour.map(|part| part.min(MOST) * WHOLE);
        for row in corners(top, foot, off.1, down) {
            let y = (row * CELL) as f32 - off.1;
            let (from, to) = across(y);
            let within = corners(from, to, off.0, columns);
            if within.is_empty() {
                continue;
            }
            let first = within.start;
            let cells = &mut self.lights.cells[row * columns..][within];
            for (column, cell) in (first..).zip(cells) {
                let much = light((column * CELL) as f32 - off.0, y);
                if much < LEAST {
                    continue;
                }
                for (cell, part) in cell.iter_mut().zip(colour) {
                    // The more there is, the less another light adds: in a fight a car keeps its
                    // colour.
                    let there = f32::from(*cell);
                    let left = 1.0 - there * (1.0 / (MOST * WHOLE));
                    *cell = (there + part * much * left.max(0.0)) as i32 as u8;
                }
            }
        }
    }

    /// A light all round `at` that ends `far` from there.
    pub(super) fn round(&mut self, at: Point, far: f32, light: Light) {
        let whole = 1.0 / (far * far);
        let across = |y: f32| {
            let dy = (y - at.1) * TALL;
            let side = (far * far - dy * dy).max(0.0).sqrt();
            (at.0 - side, at.0 + side)
        };
        let rows = (at.1 - far / TALL, at.1 + far / TALL);
        let there = |x: f32, y: f32| {
            let (dx, dy) = (x - at.0, (y - at.1) * TALL);
            let left = (1.0 - (dx * dx + dy * dy) * whole).max(0.0);
            left * left
        };
        self.add(rows, across, there, light);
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
            let cell =
                |at: f32, off: f32, first: i32| ((at + off) / CELL as f32).floor() as i32 + first;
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
        /// How far each lamp is from the middle, how much further its light is for a step ahead,
        /// and how wide that is to each side, and how much wider.
        const ASIDE: (f32, f32) = (20.0, 0.08);
        const WIDE: (f32, f32) = (24.0, 0.36);
        /// How far behind the lamps it begins.
        const BACK: f32 = 8.0;
        let rays = self.rays(at, way, far);
        let edge = (ASIDE.0 + WIDE.0, ASIDE.1 + WIDE.1);
        let ends = [-1.0, 1.0].map(|side: f32| {
            let aside = (edge.0 + edge.1 * far) * side;
            at.1 + (way.1 * far + way.0 * aside) / TALL
        });
        let start = (edge.0 / TALL, at.1 - way.1 * BACK / TALL);
        let rows = (
            ends[0].min(ends[1]).min(start.1 - start.0),
            ends[0].max(ends[1]).max(start.1 + start.0),
        );
        // On a row how far ahead and how far aside a place is changes evenly.
        let across = |y: f32| {
            let dy = (y - at.1) * TALL;
            let (ahead, side) = (dy * way.1, dy * way.0);
            let (mut from, mut to) = (-far * 1.5, far * 1.5);
            for (inside, more) in [
                (ahead + BACK, way.0),
                (far - ahead, -way.0),
                (edge.0 + edge.1 * ahead - side, edge.1 * way.0 + way.1),
                (edge.0 + edge.1 * ahead + side, edge.1 * way.0 - way.1),
            ] {
                if more.abs() < 1e-6 {
                    if inside <= 0.0 {
                        to = from;
                    }
                } else if more > 0.0 {
                    from = from.max(-inside / more);
                } else {
                    to = to.min(-inside / more);
                }
            }
            (at.0 + from, at.0 + to)
        };
        let there = |x: f32, y: f32| {
            let (dx, dy) = (x - at.0, (y - at.1) * TALL);
            let ahead = dx * way.0 + dy * way.1;
            let side = dy * way.0 - dx * way.1;
            let narrow = 1.0 / (WIDE.0 + WIDE.1 * ahead.max(0.0));
            let lamp = |middle: f32| {
                let off = (side - middle) * narrow;
                let there = (1.0 - off * off).max(0.0);
                there * there
            };
            let aside = ASIDE.0 + ASIDE.1 * ahead;
            let there = lamp(aside) + lamp(-aside);
            if there <= 0.0 {
                return 0.0;
            }
            // Between two rays.
            let ray = (side / ((ahead + BEHIND) * SPREAD) + 1.0) * ((RAYS - 1) as f32 / 2.0);
            let ray = ray.clamp(0.0, RAYS as f32 - 1.01);
            let first = ray as usize;
            let reach = rays[first] + (rays[first + 1] - rays[first]) * (ray - first as f32);
            let left = (1.0 - ahead / far).max(0.0);
            there
                * left
                * (0.3 + 0.7 * left)
                * smooth(-BACK, 26.0, ahead)
                * smooth(reach + INTO.1, reach + INTO.0, ahead)
        };
        self.add(rows, across, there, light);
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
        let ground = Ground::new(&squares);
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
            [700, 830, 1000].map(|x| lights.at((x, y as i32)).0[0])
        };
        let (free, stopped) = (lit(1200.0), lit(400.0));
        assert_eq!(free[0], stopped[0], "before it");
        assert!(stopped[1] > 0, "the wall itself");
        assert!(free[2] > 0 && stopped[2] == 0, "{free:?} {stopped:?}");
    }
}
