//! Where the rain stands on a track in puddles (docs/design/2026-12-31-wet-road-design.md): on the
//! inside of some bends, at one side of the long straights, and in the hollows beside the road; the
//! middle of the road is dry everywhere. It is made from the track's mask and its road alone and the
//! same in every race. A wet road drives by it ([`super::driving`]) and the HD picture's rain shows
//! it ([`super::hd`]), so the puddles that slow a car are those that are seen.

use deadrally_gamedata::image::{Image, Palette};

use super::hd::{Noise, mixed};
use super::smart::Beside;
use crate::layer::smooth;

/// A square's side in the original's pixels.
pub(super) const SQUARE: usize = 2;
/// The water there is at least where there is a puddle.
pub(super) const PUDDLE: u8 = 128;
/// The kinds of ground below this are walls (`race/driving.rs`).
const WALL: u8 = 4;
/// The road's points are 8 pixels apart: a bend turns the road by at least so much (the sine) from
/// `NEAR` points before to `NEAR` after it.
const NEAR: usize = 4;
const BEND: f64 = 0.3;
/// Nothing stands so many points before and after the grid, for a fair start; and the fewest from
/// one puddle to the next.
const START: (usize, usize) = (18, 14);
const APART: usize = 13;
/// So many points without a bend have one at a side.
const STRAIGHT: usize = 22;
/// How far a puddle goes along the road, in points either way, and what of the road's side between
/// its middle and its edge it leaves dry; at least so many pixels.
const LONG: (f64, f64) = (4.4, 7.2);
const DRY: f64 = 0.2;
const DRY_LEAST: f64 = 8.0;
/// How far above and under its edge the water counts for its shape, and how steep that then is.
const ROUND: f32 = 60.0;
const STEEP: f32 = 2.6;

/// The water on a track, by squares of 2x2 of its pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Water {
    across: usize,
    /// How deep it is, from [`PUDDLE`] on to be seen and driven through.
    pub(super) deep: Vec<u8>,
}

/// The squares of a track's `mask` that are walls.
pub(super) fn walls(mask: &Image) -> Vec<bool> {
    let width = mask.width as usize;
    let rows = mask.pixels.chunks_exact(SQUARE * width);
    let squares = rows.flat_map(|row| {
        let first = row[..width].iter().step_by(SQUARE).take(width / SQUARE);
        first.map(|kind| kind & 15 < WALL)
    });
    squares.collect()
}

/// `values` of rows of `across` with each the mean of those up to `by` from it, both ways.
pub(super) fn blurred(values: &[f32], across: usize, by: usize) -> Vec<f32> {
    let down = values.len() / across;
    let along = |from: &[f32], count: usize, step: usize, first: usize, to: &mut [f32]| {
        let at = |k: usize| from[first + k.min(count - 1) * step];
        let mut sum: f32 = (0..by).map(at).sum::<f32>() + at(0) * (by + 1) as f32;
        for k in 0..count {
            sum += at(k + by) - at(k.saturating_sub(by + 1));
            to[first + k * step] = sum / (2 * by + 1) as f32;
        }
    };
    let mut rows = vec![0.0; values.len()];
    for y in 0..down {
        along(values, across, 1, y * across, &mut rows);
    }
    let mut both = vec![0.0; values.len()];
    for x in 0..across {
        along(&rows, down, across, x, &mut both);
    }
    both
}

/// A puddle: the road's point in its middle, the side it is on (1 the left, -1 the right), and how
/// many points it goes either way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Puddle {
    point: usize,
    side: f64,
    long: f64,
}

/// The puddles on the road: in the sharpest place of a bend on its inside, and on long straights.
fn puddles(road: &[Beside]) -> Vec<Puddle> {
    let n = road.len();
    // How far the road turns to its left about each point.
    let turns: Vec<f64> = (0..n)
        .map(|i| {
            let (a, b) = (road[(i + n - NEAR) % n].across, road[(i + NEAR) % n].across);
            a[1] * b[0] - a[0] * b[1]
        })
        .collect();
    let mut found: Vec<Puddle> = Vec::new();
    let is_free = |point: usize| point >= START.1 && point + START.0 < n;
    let long = |point: usize| {
        let part = f64::from(mixed(point as i32, 23) % 1000) / 1000.0;
        LONG.0 + (LONG.1 - LONG.0) * part
    };
    // The sharpest first.
    let mut bends: Vec<usize> = (0..n).filter(|&i| turns[i].abs() > BEND).collect();
    bends.sort_by(|&a, &b| turns[b].abs().total_cmp(&turns[a].abs()).then(a.cmp(&b)));
    for point in bends.into_iter().filter(|&point| is_free(point)) {
        if found
            .iter()
            .all(|other| other.point.abs_diff(point) >= APART)
        {
            found.push(Puddle {
                point,
                side: turns[point].signum(),
                long: long(point),
            });
        }
    }
    let mut since = START.1;
    for point in START.1..n {
        let near = |k: usize| turns[k % n].abs() > BEND / 2.0;
        if near(point)
            || found
                .iter()
                .any(|other| other.point.abs_diff(point) < APART)
        {
            since = point;
        } else if point - since >= STRAIGHT && is_free(point) {
            let side = if mixed(point as i32, 7) & 1 == 0 {
                1.0
            } else {
                -1.0
            };
            let long = long(point);
            found.push(Puddle { point, side, long });
            since = point;
        }
    }
    found
}

impl Water {
    /// The water on a track whose squares are `across` in a row and these `walls`, with this `road`;
    /// without one it stands anywhere.
    pub(super) fn new(walls: &[bool], across: usize, road: &[Beside]) -> Water {
        let noise = Noise::new();
        let near_walls: Vec<f32> = walls
            .iter()
            .map(|&wall| f32::from(u8::from(wall)))
            .collect();
        let near_walls = blurred(&near_walls, across, 3);
        let places = Places::new(walls.len(), across, road);
        let puddles = puddles(road);
        // By the point of the road, those that reach it.
        let mut by_point: Vec<Vec<Puddle>> = vec![Vec::new(); road.len()];
        for puddle in &puddles {
            let far = puddle.long.ceil() as usize + 2;
            let end = (puddle.point + far + 1).min(road.len());
            let reached = &mut by_point[puddle.point.saturating_sub(far)..end];
            reached.iter_mut().for_each(|point| point.push(*puddle));
        }
        let deep = (0..walls.len()).map(|at| {
            let (x, y) = ((at % across) as f32, (at / across) as f32);
            // Wide and smooth, as water lies; the noise's smallest hills would be a cloud's.
            let wide = noise.hills((x / 13.0 + 0.4, y / 9.0 + 0.7), 64, 3);
            let small = noise.hills((x / 5.5 + 9.3, y / 4.5 + 2.1), 64, 17);
            let rough = wide * 0.74 + small * 0.26;
            let hollow = (rough - near_walls[at] * 0.4 - 0.72) * 420.0;
            let Some(place) = places.0[at] else {
                return hollow;
            };
            // On the road and just beside it only where a puddle is.
            let beside = smooth(2.0, 16.0, place.beyond);
            let mut deep = if beside > 0.0 {
                hollow.min(127.0) - (1.0 - beside) * 255.0
            } else {
                -128.0
            };
            for puddle in &by_point[place.point] {
                let along = (place.along - puddle.point as f64) / puddle.long;
                let side = &road[puddle.point];
                let edge = if puddle.side > 0.0 {
                    side.left
                } else {
                    side.right
                };
                let dry = (edge * DRY).max(DRY_LEAST);
                let off = f64::from(place.off) * puddle.side;
                // From the road's edge in to where it is dry, as a half of an egg.
                let wide = (edge - dry).max(1.0);
                let within = ((edge - off) / wide).max(0.0);
                let far = (along * along + within * within).sqrt() as f32;
                let there = (1.06 - far + (rough - 0.5) * 0.9) * 230.0;
                // Never past what stays dry, however the noise lies.
                let shore = (off - dry) as f32 * 26.0 - (rough - 0.2).max(0.0) * 420.0;
                let end = (edge + 14.0 - off) as f32 * 20.0 - rough * 300.0;
                deep = deep.max(there.min(shore).min(end));
            }
            deep
        });
        // Water has no corners: what is wet about each square says how deep it is there.
        let deep: Vec<f32> = deep.map(|deep| deep.clamp(-ROUND, ROUND)).collect();
        let deep = blurred(&blurred(&deep, across, 3), across, 3);
        let deep = deep.iter().zip(walls).map(|(&deep, &wall)| {
            let deep = 128.0 + deep * STEEP;
            if wall {
                0
            } else {
                deep.clamp(0.0, 255.0) as u8
            }
        });
        Water {
            across,
            deep: deep.collect(),
        }
    }

    /// The puddles painted into the original's picture of the `track`, so that who turns to that sees
    /// what they drive through: greyer and lighter than the road, most at the left and upper edge.
    pub(super) fn paint(&self, track: &mut Image, palette: &Palette) {
        let [inside, edge] = [(0.45, 21), (0.6, 40)].map(|(part, grey)| wet(palette, part, grey));
        let width = track.width as usize;
        let is_wet = |x: usize, y: usize| {
            let at = y / SQUARE * self.across + x / SQUARE;
            x / SQUARE < self.across && self.deep.get(at).is_some_and(|&deep| deep >= PUDDLE)
        };
        for (y, row) in track.pixels.chunks_exact_mut(width).enumerate() {
            for x in (0..width).filter(|&x| is_wet(x, y)) {
                let is_edge = x == 0 || !is_wet(x - 1, y) || y > 0 && !is_wet(x, y - 1);
                let table = if is_edge { &edge } else { &inside };
                row[x] = table[usize::from(row[x])];
            }
        }
    }

    /// Water of so many squares wherever `is_wet` says so of the track's pixel there.
    #[cfg(test)]
    pub(super) fn where_it(
        (across, down): (usize, usize),
        is_wet: impl Fn(f32, f32) -> bool,
    ) -> Water {
        let square = |at: usize| (at * SQUARE) as f32 + 1.0;
        let deep = (0..across * down).map(|at| {
            let wet = is_wet(square(at % across), square(at / across));
            if wet { 255 } else { 0 }
        });
        Water {
            across,
            deep: deep.collect(),
        }
    }

    /// Whether a puddle is under the track's pixel at (`x`, `y`).
    pub(super) fn is_at(&self, x: f64, y: f64) -> bool {
        let (column, row) = (x / SQUARE as f64, y / SQUARE as f64);
        if !(0.0..self.across as f64).contains(&column) || row < 0.0 {
            return false;
        }
        let deep = self.deep.get(row as usize * self.across + column as usize);
        deep.is_some_and(|&deep| deep >= PUDDLE)
    }
}

/// What each colour of the track's `palette` is with this `part` of a bluish `grey` in it, as near as
/// the palette has it.
fn wet(palette: &Palette, part: f32, grey: u8) -> [u8; 256] {
    /// The cars' own colours, which are another race's others.
    const CARS: std::ops::Range<usize> = 15..55;
    let water = [grey, grey + grey / 10, grey + grey / 4].map(f32::from);
    std::array::from_fn(|entry| {
        let of = palette.0[entry];
        let wanted: [f32; 3] =
            std::array::from_fn(|k| f32::from(of[k]) * (1.0 - part) + water[k] * part);
        let off = |other: &usize| {
            let off = |k: usize| f32::from(palette.0[*other][k]) - wanted[k];
            (0..3).map(|k| off(k) * off(k)).sum::<f32>()
        };
        let others = (1..256).filter(|other| !CARS.contains(other));
        let nearest = others.min_by(|a, b| off(a).total_cmp(&off(b)));
        nearest.unwrap_or(entry) as u8
    })
}

/// Where a square is to the road: its nearest point, how far along the road that is in points, how
/// far to the left of its middle, and how far past the edge there, in pixels.
#[derive(Clone, Copy, Debug)]
struct Place {
    point: usize,
    along: f64,
    off: f32,
    beyond: f32,
    far: f64,
}

/// Those of all squares as near the road as a puddle on it goes.
struct Places(Vec<Option<Place>>);

impl Places {
    fn new(count: usize, across: usize, road: &[Beside]) -> Places {
        const REACH: f64 = 80.0;
        const TALL: f64 = 1.2;
        let mut places: Vec<Option<Place>> = vec![None; count];
        let down = count / across;
        let side = SQUARE as f64;
        for (point, beside) in road.iter().enumerate() {
            let [x, y] = beside.at;
            let ahead = [-beside.across[1], beside.across[0]];
            let columns = |by: f64| ((x + by) / side).clamp(0.0, across as f64) as usize;
            let rows = |by: f64| ((y + by) / TALL / side).clamp(0.0, down as f64) as usize;
            for row in rows(-REACH)..rows(REACH) {
                for column in columns(-REACH)..columns(REACH) {
                    let d = [
                        (column as f64 + 0.5) * side - x,
                        (row as f64 + 0.5) * side * TALL - y,
                    ];
                    let far = d[0] * d[0] + d[1] * d[1];
                    let place = &mut places[row * across + column];
                    if far > REACH * REACH || place.is_some_and(|other| other.far <= far) {
                        continue;
                    }
                    let off = d[0] * beside.across[0] + d[1] * beside.across[1];
                    let along = (d[0] * ahead[0] + d[1] * ahead[1]) / Beside::STEP;
                    let edge = if off > 0.0 { beside.left } else { beside.right };
                    *place = Some(Place {
                        point,
                        along: point as f64 + along.clamp(-0.5, 0.5),
                        off: off as f32,
                        beyond: (off.abs() - edge) as f32,
                        far,
                    });
                }
            }
        }
        Places(places)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACROSS: usize = 520;

    /// A round road of 1040 x 880 pixels, driven with its middle on the left.
    fn ring() -> Vec<Beside> {
        let points = 345;
        let point = |i: i32| {
            let round = f64::from(i) * std::f64::consts::TAU / f64::from(points);
            let (sin, cos) = (crate::trig::sin(round), crate::trig::cos(round));
            Beside {
                at: [520.0 + 440.0 * cos, 520.0 - 440.0 * sin],
                across: [-cos, sin],
                left: 45.0,
                right: 45.0,
            }
        };
        (0..points).map(point).collect()
    }

    /// There is a way round every puddle, and none at the start; and there are some. A road wet from
    /// edge to edge could only be endured.
    #[test]
    fn the_middle_of_the_road_is_dry_and_its_sides_are_not() {
        let road = ring();
        let water = Water::new(&vec![false; ACROSS * 440], ACROSS, &road);
        let is_wet = |point: &Beside, off: f64| {
            let [x, y] = [0, 1].map(|k| point.at[k] + point.across[k] * off);
            water.is_at(x, y / 1.2)
        };
        let sides = |point: &Beside| (-40..=40).any(|off| is_wet(point, off.into()));
        for point in &road {
            assert!((-6..=6).all(|off| !is_wet(point, off.into())), "{point:?}");
        }
        assert!(
            !road[..8].iter().chain(&road[337..]).any(sides),
            "the start"
        );
        let wet = road.iter().filter(|point| sides(point)).count();
        assert!((40..250).contains(&wet), "{wet}");
        assert!(!water.is_at(-1.0, 5.0) && !water.is_at(1e9, 5.0) && !water.is_at(5.0, 1e9));
    }
}
