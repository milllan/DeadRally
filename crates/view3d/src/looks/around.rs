//! What stands round a track, where its picture has ended: more of the same town, ridges, mesas or
//! trees, near enough to move against the sky and never so near that a camera behind a car at the
//! track's edge would be in one.

use deadrally_core::world::Face;

use super::facades::{Corner, Kind, Walls, facet};
use super::leaves::crown;
use super::space::{
    V3, add, cross, encoded, length, light, linear, mixed, part, places, sub, times, unit,
};
use crate::place::Place;

/// Nothing stands nearer than this to the track's picture: the high camera is 18 m behind its car.
const FREE: f32 = 16.0;

/// It for a track of so many metres, in the colours of the scene's own `faces`.
pub fn around(walls: &mut Walls, faces: &[Face], size: [f32; 2], place: Place, beyond: [f32; 3]) {
    match place {
        Place::City | Place::Works => town(walls, &colours(faces), size, place),
        Place::Rock => ridge(walls, size, stone(beyond, 0.9), [3.5, 26.0], false),
        Place::Desert => ridge(walls, size, stone(beyond, 0.75), [0.6, 15.0], true),
        Place::Jungle => {
            ridge(walls, size, [22, 34, 12], [3.0, 12.0], false);
            trees(walls, size);
        }
    }
}

fn stone(beyond: [f32; 3], much: f32) -> [u8; 3] {
    beyond.map(|part| encoded(part * much))
}

/// The colours the scene's walls have, the commonest by area first, without the brightest and the
/// black.
fn colours(faces: &[Face]) -> Vec<[u8; 3]> {
    let mut all: Vec<([u8; 3], f32)> = Vec::new();
    for face in faces {
        let [a, b, c] = places(face);
        let across = cross(sub(b, a), sub(c, a));
        let area = length(across);
        let colour = face.colours[0];
        let bright = light(colour.map(linear));
        let green = i32::from(colour[1]) > i32::from(colour[0]) * 5 / 4 + 8;
        if unit(across)[1].abs() > 0.3 || green || !(0.002..0.12).contains(&bright) {
            continue;
        }
        match all.iter_mut().find(|(known, _)| *known == colour) {
            Some((_, sum)) => *sum += area,
            None => all.push((colour, area)),
        }
    }
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.truncate(6);
    if all.is_empty() {
        all.push(([52, 48, 46], 1.0));
    }
    all.into_iter().map(|(colour, _)| colour).collect()
}

/// Blocks in three rows round the track, the higher the farther.
fn town(walls: &mut Walls, colours: &[[u8; 3]], size: [f32; 2], place: Place) {
    // How far off a row stands, how deep it is, and how high its houses are.
    const ROWS: [(f32, f32, [f32; 2]); 3] = [
        (FREE, 11.0, [4.0, 9.0]),
        (FREE + 22.0, 17.0, [8.0, 19.0]),
        (FREE + 58.0, 26.0, [15.0, 44.0]),
    ];
    let mut number = 0;
    for (row, &(off, deep, [least, most])) in ROWS.iter().enumerate() {
        // Clockwise round the picture.
        let (w, h) = (size[0] + 2.0 * off, size[1] + 2.0 * off);
        for (from, along, out, long) in [
            ([-off, -off], [1.0, 0.0], [0.0, -1.0], w),
            ([size[0] + off, -off], [0.0, 1.0], [1.0, 0.0], h),
            ([size[0] + off, size[1] + off], [-1.0, 0.0], [0.0, 1.0], w),
            ([-off, size[1] + off], [0.0, -1.0], [-1.0, 0.0], h),
        ] {
            let mut at = -deep;
            while at < long + deep {
                number += 1;
                let of = |k: u32| part(number, 900 + k);
                let wide = (8.0 + 15.0 * of(1)) * (1.0 + row as f32 * 0.35);
                let back = of(2) * 5.0 * (1.0 + row as f32);
                let depth = deep * (0.7 + 0.5 * of(3));
                let mut high = least + (most - least) * of(4) * of(4);
                if matches!(place, Place::Works) {
                    high *= 0.72;
                }
                let gap = if of(5) < 0.22 { 7.0 } else { 0.9 + 1.5 * of(6) };
                let corner = |a: f32, o: f32| {
                    [
                        from[0] + along[0] * a + out[0] * o,
                        from[1] + along[1] * a + out[1] * o,
                    ]
                };
                let base = [
                    corner(at, back),
                    corner(at + wide, back),
                    corner(at + wide, back + depth),
                    corner(at, back + depth),
                ];
                let colour = colours[(of(7) * colours.len() as f32) as usize % colours.len()];
                block(walls, base, [0.0, high], colour, (number, row, place));
                if of(8) < 0.55 && row > 0 {
                    // Something on its roof: stairs, a tank, a storey set back.
                    let part = |a: f32, b: f32| {
                        let m = |k: usize| base.iter().map(|p| p[k]).sum::<f32>() / 4.0;
                        base.map(|p| {
                            let to = |k: usize, by: f32| m(k) + (p[k] - m(k)) * by;
                            [to(0, a), to(1, b)]
                        })
                    };
                    let up = high * (0.12 + 0.25 * of(9)) + 1.0;
                    let smaller = 0.35 + 0.4 * of(10);
                    block(
                        walls,
                        part(smaller, smaller),
                        [high, high + up],
                        colour,
                        (number + 5000, row, place),
                    );
                }
                at += wide + gap;
                if number % 6 == 0 {
                    walls.ends.push(walls.corners.len());
                }
            }
            walls.ends.push(walls.corners.len());
        }
    }
}

/// A house on the ground plan `base`, clockwise as seen from above.
fn block(
    walls: &mut Walls,
    base: [[f32; 2]; 4],
    [low, high]: [f32; 2],
    colour: [u8; 3],
    (number, row, place): (u32, usize, Place),
) {
    let chance = (mixed(number, 3) & 255) as u8;
    let shade = |by: f32| {
        let [r, g, b] = colour.map(|c| (f32::from(c) * by) as u8);
        [r, g, b, 255]
    };
    let middle = [0, 1].map(|k| base.iter().map(|p| p[k]).sum::<f32>() / 4.0);
    for side in 0..4 {
        let (a, b) = (base[side], base[(side + 1) % 4]);
        let mut right = [b[0] - a[0], b[1] - a[1]];
        let long = right[0].hypot(right[1]);
        right = right.map(|part| part / long);
        let mut out = [right[1], -right[0]];
        let from_middle = [
            (a[0] + b[0]) / 2.0 - middle[0],
            (a[1] + b[1]) / 2.0 - middle[1],
        ];
        if out[0] * from_middle[0] + out[1] * from_middle[1] < 0.0 {
            out = out.map(|part| -part);
        }
        let columns = ((long - 0.9) / 2.7).round().max(1.0);
        let rows = ((high - low) / 3.1).round().max(1.0);
        let grid = [0.45, 0.0, (long - 0.9) / columns, (high - low) / rows];
        let first = walls.cells.len() as u32;
        let (columns, rows) = (columns.min(60.0) as usize, rows.min(60.0) as usize);
        for cell in 0..columns * rows {
            let chance = mixed(number * 4 + side as u32, cell as u32);
            let lit = if matches!(place, Place::City) {
                0.24
            } else {
                0.10
            };
            let what = match part(chance, 1) {
                x if x < lit => 6,
                x if x < lit + 0.12 => 0,
                x if x < lit + 0.18 => 5,
                _ if matches!(place, Place::Works) && part(chance, 2) < 0.6 => 0,
                _ => 1,
            };
            walls.cells.push(what | (chance >> 9) as u8 & 0xF8);
        }
        let corner = |along: f32, up: f32| Corner {
            place: [a[0] + right[0] * along, up, a[1] + right[1] * along],
            normal: [out[0], 0.0, out[1]],
            colour: shade([1.0, 0.86, 0.72, 0.9][side]),
            wall: [along, up - low],
            size: [long, high - low],
            grid,
            kind: if row == 0 { Kind::House } else { Kind::Far },
            cells: [columns as u8, rows as u8],
            chance,
            first,
        };
        let four = [
            corner(0.0, low),
            corner(long, low),
            corner(long, high),
            corner(0.0, high),
        ];
        walls.corners.extend([0, 1, 2, 0, 2, 3].map(|n| four[n]));
    }
    let roof = base.map(|[x, z]| Corner {
        place: [x, high, z],
        normal: [0.0, 1.0, 0.0],
        colour: shade(0.8),
        wall: [x, z],
        size: [20.0, 20.0],
        grid: [0.0; 4],
        kind: Kind::Roof,
        cells: [0; 2],
        chance,
        first: 0,
    });
    walls.corners.extend([0, 1, 2, 0, 2, 3].map(|n| roof[n]));
}

/// Hills all round, `heights` high near and far; in steps like mesas, or in peaks.
fn ridge(walls: &mut Walls, size: [f32; 2], colour: [u8; 3], heights: [f32; 2], steps: bool) {
    const OFF: [f32; 7] = [3.0, 13.0, 24.0, 38.0, 60.0, 95.0, 150.0];
    const ROUND: usize = 132;
    let place = |n: usize, row: usize| -> V3 {
        let n = n % ROUND;
        let angle = n as f32 / ROUND as f32 * std::f32::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        // Round a rectangle with round corners.
        let off = OFF[row]
            + if row == 0 {
                0.0
            } else {
                (part(n as u32, row as u32) - 0.5) * 7.0
            };
        let square = |v: f32| v.signum() * v.abs().powf(0.55);
        let (hx, hz) = (size[0] / 2.0, size[1] / 2.0);
        let x = hx + square(cos) * (hx + off * 1.1);
        let z = hz + square(sin) * (hz + off * 1.1);
        let wave = |k: f32, seed: f32| 0.5 + 0.5 * (angle * k + seed + (angle * 3.0).sin()).sin();
        let mut up = 0.5 * wave(5.0, row as f32 * 1.7)
            + 0.25 * wave(11.0, row as f32 * 2.9)
            + 0.45 * part((n * 8 + row) as u32, 77);
        if steps {
            up = if up > 0.72 { 1.0 } else { up * 0.22 };
        }
        let grow = (OFF[row] / 95.0).min(1.0);
        let high = match row {
            0 => -0.3,
            6 => heights[1] * 0.3 * up,
            _ => heights[0] * up + (heights[1] - heights[0]) * up * grow,
        };
        [x, high, z]
    };
    let normal = |n: usize, row: usize| {
        let at = |dn: i32, dr: i32| {
            let n = (n as i32 + dn).rem_euclid(ROUND as i32) as usize;
            place(n, (row as i32 + dr).clamp(0, OFF.len() as i32 - 1) as usize)
        };
        let across = cross(sub(at(1, 0), at(-1, 0)), sub(at(0, 1), at(0, -1)));
        let across = unit(across);
        if across[1] < 0.0 {
            times(across, -1.0)
        } else {
            across
        }
    };
    for n in 0..ROUND {
        for row in 0..OFF.len() - 1 {
            let corner = |dn: usize, dr: usize| {
                let (n, row) = (n + dn, row + dr);
                let at = place(n, row);
                let by = 0.75 + 0.5 * part(((n % ROUND) * 8 + row) as u32, 5);
                let [r, g, b] = colour.map(|c| (f32::from(c) * by).min(255.0) as u8);
                Corner {
                    place: at,
                    normal: normal(n % ROUND, row),
                    colour: [r, g, b, 255],
                    wall: [at[0] + at[2], at[1]],
                    size: [10.0; 2],
                    grid: facet([r, g, b]),
                    kind: Kind::Rock,
                    cells: [0; 2],
                    chance: 9,
                    first: 0,
                }
            };
            let four = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
            walls.corners.extend([0, 1, 2, 0, 2, 3].map(|n| four[n]));
        }
        if n % 12 == 11 {
            walls.ends.push(walls.corners.len());
        }
    }
}

/// Trees as the original's are: a trunk and a rough ball of leaves, in two rows.
fn trees(walls: &mut Walls, size: [f32; 2]) {
    let around = 2.0 * (size[0] + size[1]);
    let count = (around / 3.4) as u32;
    for number in 0..count {
        let of = |k: u32| part(number, 700 + k);
        let mut along = (number as f32 + of(0)) / count as f32 * around;
        let off = 6.0 + 22.0 * of(1) * of(1).sqrt();
        let (w, h) = (size[0], size[1]);
        let at = if along < w {
            [along, -off]
        } else if along < w + h {
            along -= w;
            [w + off, along]
        } else if along < 2.0 * w + h {
            along -= w + h;
            [along, h + off]
        } else {
            along -= 2.0 * w + h;
            [-off, along]
        };
        let high = 5.0 + 7.0 * of(2);
        // Nobody comes near those further off.
        let cuts = if off < 11.0 { 2 } else { 1 };
        tree(walls, [at[0], 0.0, at[1]], high, (number, cuts));
        if number % 9 == 8 || number + 1 == count {
            walls.ends.push(walls.corners.len());
        }
    }
}

fn tree(walls: &mut Walls, foot: V3, high: f32, (number, cuts): (u32, usize)) {
    let of = |k: u32| part(number, 800 + k);
    let wide = high * (0.28 + 0.14 * of(1));
    let middle = add(foot, [0.0, high - wide * 0.8, 0.0]);
    let green = [22.0 + 20.0 * of(2), 38.0 + 26.0 * of(3), 10.0];
    const ACROSS: usize = 7;
    const UP: usize = 4;
    let mut facets = Vec::with_capacity(ACROSS * UP * 2);
    let ball = |n: usize, row: usize| -> V3 {
        let n = n % ACROSS;
        let turn = (n as f32 + 0.5 * (row % 2) as f32) / ACROSS as f32 * std::f32::consts::TAU;
        let up = row as f32 / UP as f32 * std::f32::consts::PI;
        let rough = if row == 0 || row == UP {
            0.9
        } else {
            0.78 + 0.45 * part(number * 64 + (row * ACROSS + n) as u32, 31)
        };
        [
            turn.cos() * up.sin() * rough,
            -up.cos() * 0.8 * rough,
            turn.sin() * up.sin() * rough,
        ]
    };
    for row in 0..UP {
        for n in 0..ACROSS {
            let four = [
                ball(n, row),
                ball(n + 1, row),
                ball(n + 1, row + 1),
                ball(n, row + 1),
            ];
            let four = four.map(|at| add(middle, times(at, wide)));
            facets.extend([[0, 2, 1], [0, 3, 2]].map(|three| three.map(|k| four[k])));
        }
    }
    let crown = crown(&facets, cuts, number);
    walls.leaves(crown.as_deref().unwrap_or_default(), (green, 255));
    let thick = 0.16 + 0.1 * of(5);
    for side in 0..4 {
        let turn = |n: usize| {
            let (sin, cos) = (n as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            [cos * thick, 0.0, sin * thick]
        };
        let (a, b) = (turn(side), turn(side + 1));
        let up = [0.0, high - wide, 0.0];
        let four = [a, b, add(b, up), add(a, up)];
        for k in [0, 1, 2, 0, 2, 3] {
            let place = add(foot, four[k]);
            walls.corners.push(Corner {
                place,
                normal: unit(add(a, b)),
                colour: [44, 30, 16, 255],
                wall: [place[0] + place[2], place[1]],
                size: [2.0, high],
                grid: [0.0; 4],
                kind: Kind::Plain,
                cells: [0; 2],
                chance: (number & 255) as u8,
                first: 0,
            });
        }
    }
}
