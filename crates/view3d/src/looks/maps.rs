//! What the view knows of a track's ground besides its picture, worked out from that once a race:
//! where its painted lamps shine, where its edges are, and the colour it goes on in where the
//! picture has none.

use deadrally_core::world::SCALE;

use super::space::{Picture, Rgb, encoded, light, linear, smooth};
use crate::place::Place;

/// Small pictures of the ground, each as wide and high as `size` says.
#[derive(Clone, Debug)]
pub struct Maps {
    /// One pixel for each 2x2 of the ground's own: how far on the bright side of an edge it is
    /// (128 is the edge itself), how much of an edge there is, and which way the bright side is.
    pub edges: Map,
    /// One for each of the original's: the light of the lamps painted there, and in the alpha
    /// how far off the picture's black is, 0 where there is no ground at all.
    pub lamps: Map,
    /// The same size: the ground's colour with its light taken out, spread into what is black.
    pub land: Map,
    /// How bright the road is by day, linear: half of the ground is brighter.
    pub usual: f32,
    /// What lies past the picture's sides: the middle of what is there.
    pub beyond: Rgb,
}

#[derive(Clone, Debug)]
pub struct Map {
    pub size: [usize; 2],
    /// Four bytes a pixel.
    pub pixels: Vec<u8>,
}

/// Brighter than this, of the brightest a light can be, a pixel counts as ground at all.
const BLACK: f32 = 0.0012;

impl Maps {
    pub fn new(ground: Picture, place: Place) -> Maps {
        std::thread::scope(|scope| {
            // That takes as long as all the rest.
            let edges = scope.spawn(|| edges(ground));
            let rest = Maps::but_edges(ground, place);
            let edges = edges.join().expect("nothing in it can fail");
            Maps { edges, ..rest }
        })
    }

    /// All but the edges, which are still to come.
    fn but_edges(ground: Picture, place: Place) -> Maps {
        let table: Vec<f32> = (0..=255).map(linear).collect();
        let (width, height) = (ground.width / SCALE, ground.height / SCALE);
        // The original's pixels again, linear.
        let mut own: Vec<Rgb> = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0.0; 3];
                for dy in 0..SCALE {
                    let from = ((y * SCALE + dy) * ground.width + x * SCALE) * 4;
                    for pixel in ground.pixels[from..from + SCALE * 4].as_chunks::<4>().0 {
                        for (sum, &byte) in sum.iter_mut().zip(pixel) {
                            *sum += table[usize::from(byte)];
                        }
                    }
                }
                own.push(sum.map(|part| part / (SCALE * SCALE) as f32));
            }
        }
        let lamps = Lamps::new(&own, width, place);
        let land = land(&own, width, lamps.usual);
        let beyond = beyond(&own, &land, width);
        Maps {
            edges: Map {
                size: [0; 2],
                pixels: Vec::new(),
            },
            lamps: Map {
                size: [width, height],
                pixels: lamps.pixels,
            },
            land: Map {
                size: [width, height],
                pixels: land
                    .iter()
                    .flat_map(|c| [encoded(c[0]), encoded(c[1]), encoded(c[2]), 255])
                    .collect(),
            },
            usual: lamps.usual,
            beyond,
        }
    }
}

struct Lamps {
    pixels: Vec<u8>,
    usual: f32,
}

impl Lamps {
    /// As the picture from above finds them by night (`race/hd/weather/ground.rs`): what is small
    /// and bright is a line on the road, a lamp's light is wide.
    fn new(own: &[Rgb], width: usize, place: Place) -> Lamps {
        let wide = blurred(&blurred(own, width, 7), width, 6);
        let mut road: Vec<f32> = wide.iter().map(|&c| light(c).sqrt()).collect();
        road.retain(|&bright| bright > BLACK.sqrt() * 1.5);
        road.sort_by(f32::total_cmp);
        let of = |part: usize| road.get(road.len() * part / 100).copied().unwrap_or(0.05);
        let (usual, most) = (of(50), of(98));
        // Out in the rocks and the sand what is bright is stone.
        let has_lamps = !matches!(place, Place::Rock | Place::Desert) && most > usual * 1.35;
        let mut pixels = Vec::with_capacity(own.len() * 4);
        for (wide, own) in wide.iter().zip(own) {
            let bright = light(*wide).sqrt();
            let much = if has_lamps {
                smooth(
                    usual + (most - usual) * 0.3,
                    usual + (most - usual) * 1.05,
                    bright,
                )
            } else {
                0.0
            };
            // Its colour, as bright as a lamp's.
            let most = wide[0].max(wide[1]).max(wide[2]).max(1e-5);
            let warm = wide.map(|part| encoded((part / most) * 0.85 + 0.15));
            pixels.extend(warm.map(|part| (f32::from(part) * much) as u8));
            pixels.push((smooth(0.0, BLACK * 2.0, light(*own)) * 255.0) as u8);
        }
        Lamps {
            pixels,
            usual: usual * usual,
        }
    }
}

/// Each place's colour as if `usual`ly lit, those that are black taking their neighbours'.
fn land(own: &[Rgb], width: usize, usual: f32) -> Vec<Rgb> {
    // Weighed by how much colour there is to see, and smoothed ever wider until all have some.
    let mut sum: Vec<[f32; 4]> = own
        .iter()
        .map(|c| {
            let bright = light(*c);
            let much = smooth(usual * 0.12, usual * 0.8, bright);
            let to = usual / bright.max(1e-6);
            [c[0] * to * much, c[1] * to * much, c[2] * to * much, much]
        })
        .collect();
    let mut all = vec![[0.0f32; 4]; own.len()];
    for by in [2, 5, 12, 26, 55] {
        sum = blurred4(&sum, width, by);
        for (all, sum) in all.iter_mut().zip(&sum) {
            let left = (1.0 - all[3]).max(0.0);
            let take = (sum[3] * 3.0).min(left);
            if sum[3] > 1e-5 {
                for k in 0..3 {
                    all[k] += sum[k] / sum[3] * take;
                }
                all[3] += take;
            }
        }
    }
    all.iter()
        .map(|c| std::array::from_fn(|k| c[k] / c[3].max(1e-4)))
        .collect()
}

/// The middle colour along the picture's sides.
fn beyond(own: &[Rgb], land: &[Rgb], width: usize) -> Rgb {
    let height = own.len() / width;
    let sides = (0..width)
        .flat_map(|x| [x, (height - 1) * width + x])
        .chain((0..height).flat_map(|y| [y * width, y * width + width - 1]));
    let (mut sum, mut count) = ([0.0; 3], 0.0);
    for at in sides {
        for (sum, part) in sum.iter_mut().zip(land[at]) {
            *sum += part;
        }
        count += 1.0;
    }
    sum.map(|part| part / count)
}

/// Where the picture goes from dark to bright at once: the sides of lines, arrows and kerbs. Close
/// up they are drawn sharp along the middle of the picture's own soft step.
fn edges(ground: Picture) -> Map {
    let (width, height) = (ground.width / 2, ground.height / 2);
    let mut bright = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0u32;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let at = ((y * 2 + dy) * ground.width + x * 2 + dx) * 4;
                let p = &ground.pixels[at..at + 3];
                sum += 54 * u32::from(p[0]) + 183 * u32::from(p[1]) + 19 * u32::from(p[2]);
            }
            bright.push(sum as f32 / (4.0 * 255.0 * 256.0));
        }
    }
    let soft = blurred1(&blurred1(&bright, width, 1), width, 1);
    let (low, high) = std::thread::scope(|scope| {
        let low = scope.spawn(|| extreme(&soft, width, 4, f32::min));
        let high = extreme(&soft, width, 4, f32::max);
        (low.join().expect("nothing in it can fail"), high)
    });
    let mut pixels = Vec::with_capacity(width * height * 4);
    for at in 0..width * height {
        let (x, y) = (at % width, at / width);
        let range = high[at] - low[at];
        let side = if range > 1e-4 {
            (soft[at] - low[at]) / range
        } else {
            0.5
        };
        // Twice as bright and more, and bright at all: not the grain of the asphalt.
        let much = smooth(0.10, 0.24, range) * smooth(0.25, 0.6, range / high[at].max(1e-3));
        let left = soft[at - usize::from(x > 0)];
        let right = soft[at + usize::from(x + 1 < width)];
        let above = soft[if y > 0 { at - width } else { at }];
        let below = soft[if y + 1 < height { at + width } else { at }];
        let (dx, dy) = (right - left, below - above);
        let long = dx.hypot(dy).max(1e-6);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        pixels.extend([
            byte(side),
            byte(much),
            byte(0.5 + 0.5 * dx / long),
            byte(0.5 + 0.5 * dy / long),
        ]);
    }
    Map {
        size: [width, height],
        pixels,
    }
}

/// The mean over `by` to each side, both ways, the sides' values going on past them.
fn blurred_by<const N: usize>(values: &[[f32; N]], width: usize, by: usize) -> Vec<[f32; N]> {
    let pass = |from: &[[f32; N]], count: usize, step: usize, lines: usize, next: usize| {
        let mut to = vec![[0.0; N]; from.len()];
        let share = 1.0 / (2 * by + 1) as f32;
        for line in 0..lines {
            let at = |n: isize| line * next + n.clamp(0, count as isize - 1) as usize * step;
            let mut sum = [0.0f32; N];
            for n in -(by as isize)..=by as isize {
                for k in 0..N {
                    sum[k] += from[at(n)][k];
                }
            }
            for n in 0..count as isize {
                to[at(n)] = sum.map(|part| part * share);
                let (come, gone) = (from[at(n + by as isize + 1)], from[at(n - by as isize)]);
                for k in 0..N {
                    sum[k] += come[k] - gone[k];
                }
            }
        }
        to
    };
    let height = values.len() / width;
    let across = pass(values, width, 1, height, width);
    pass(&across, height, width, width, 1)
}

fn blurred(values: &[Rgb], width: usize, by: usize) -> Vec<Rgb> {
    blurred_by(values, width, by)
}

fn blurred4(values: &[[f32; 4]], width: usize, by: usize) -> Vec<[f32; 4]> {
    blurred_by(values, width, by)
}

fn blurred1(values: &[f32], width: usize, by: usize) -> Vec<f32> {
    let single: Vec<[f32; 1]> = values.iter().map(|&v| [v]).collect();
    blurred_by(&single, width, by)
        .iter()
        .map(|v| v[0])
        .collect()
}

/// The least or the most within `by` to each side, both ways.
fn extreme(values: &[f32], width: usize, by: usize, of: impl Fn(f32, f32) -> f32) -> Vec<f32> {
    // Many at once, which the processor can do with whole rows.
    let all = |to: &mut [f32], from: &[f32]| {
        for (value, &other) in to.iter_mut().zip(from) {
            *value = of(*value, other);
        }
    };
    let height = values.len() / width;
    let mut across = values.to_vec();
    for (row, from) in across
        .chunks_exact_mut(width)
        .zip(values.chunks_exact(width))
    {
        for off in 1..=by.min(width - 1) {
            all(row, &from[off..]);
            all(&mut row[off..], from);
        }
    }
    let mut out = across.clone();
    for (y, row) in out.chunks_exact_mut(width).enumerate() {
        for near in y.saturating_sub(by)..(y + by + 1).min(height) {
            all(row, &across[near * width..][..width]);
        }
    }
    out
}
