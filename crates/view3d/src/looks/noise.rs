//! The grain of all surfaces, made once when the program starts: three tiling pictures whose
//! smaller levels fade to an even grey, so that what is far or small neither flickers nor swims.
//! 128 is "nothing here" in every channel but the cracks (255).
//!
//! Layer 0, the ground's: red, asphalt's small stones, lit from the upper left as the original's
//! ground is; green, pebbles; blue, cracks; alpha, clouds of light and dark.
//! Layer 1: red, blades of grass; green, what runs down a wall; blue and alpha, the slopes of
//! ruffled water.
//! Layer 2: red, leaves that lie over one another; green, how far up they are, 0 where there is none;
//! blue, scratches and dents of a wall; alpha, its stains.

use wgpu::{Texture, TextureFormat};

use super::space::{part, smooth};
use crate::chip::Chip;
use crate::together::together;

const SIDE: usize = 1024;
const LAYERS: usize = 3;

/// It on the chip.
pub fn grain(chip: &Chip) -> Texture {
    let levels = levels();
    let kind = (levels.len() as u32, TextureFormat::Rgba8Unorm);
    let grain = chip.textures(SIDE as u32, LAYERS as u32, kind);
    for (level, all) in (0..).zip(&levels) {
        let layers = all.chunks_exact(all.len() / LAYERS);
        for (layer, bytes) in (0..).zip(layers) {
            chip.put_layer(
                (&grain, level, layer),
                (bytes, [SIDE as u32 >> level; 2]),
                4,
            );
        }
    }
    grain
}

/// Its levels, the largest first; each has all the layers, one after the other, as RGBA.
fn levels() -> Vec<Vec<u8>> {
    let mut layers = std::thread::scope(|scope| {
        let layers = [ground, other, leaves].map(|layer| scope.spawn(layer));
        layers.map(|layer| layer.join().expect("nothing in it can fail"))
    });
    let mut levels = Vec::new();
    let mut side = SIDE;
    loop {
        levels.push(layers.concat());
        if side == 1 {
            return levels;
        }
        layers = layers.map(|layer| half(&layer, side));
        side /= 2;
    }
}

fn half(from: &[u8], side: usize) -> Vec<u8> {
    let to = side / 2;
    let mut out = Vec::with_capacity(to * to * 4);
    for y in 0..to {
        for x in 0..to {
            for k in 0..4 {
                let at = |dx: usize, dy: usize| {
                    u32::from(from[((y * 2 + dy) * side + x * 2 + dx) * 4 + k])
                };
                out.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
            }
        }
    }
    out
}

/// Stones on a grid of `cells` each way, one in each cell somewhere: for a place the nearest
/// one's height (1 in its middle, 0 between two), its number, and how far the edge is.
struct Stones {
    cells: usize,
    at: Vec<[f32; 2]>,
    seed: u32,
}

impl Stones {
    fn new(cells: usize, seed: u32) -> Stones {
        let at = (0..cells * cells)
            .map(|n| [part(n as u32, seed), part(n as u32, seed + 1)])
            .collect();
        Stones { cells, at, seed }
    }

    /// At (`x`, `y`), each 0 to 1 across the picture: the distance to the nearest and the second
    /// nearest stone's middle in cells, and the nearest one's number.
    fn near(&self, x: f32, y: f32) -> (f32, f32, u32) {
        let n = self.cells as i32;
        let (x, y) = (x * n as f32, y * n as f32);
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let (mut first, mut second, mut which) = (81.0f32, 81.0f32, 0);
        for j in cy - 1..=cy + 1 {
            let row = around(j, n) * self.cells;
            for i in cx - 1..=cx + 1 {
                let cell = row + around(i, n);
                let [dx, dy] = self.at[cell];
                let (dx, dy) = (i as f32 + dx - x, j as f32 + dy - y);
                // Squared, until it is known which they are.
                let far = dx * dx + dy * dy;
                if far < first {
                    second = first;
                    first = far;
                    which = cell as u32;
                } else if far < second {
                    second = far;
                }
            }
        }
        (first.sqrt(), second.sqrt(), which)
    }
}

/// `at` on a ring of `n` from 0 on; it is no further off than that.
fn around(at: i32, n: i32) -> usize {
    let at = if at < 0 { at + n } else { at };
    (if at < n { at } else { at - n }) as usize
}

/// Smooth hills that tile, so many across and down, by how high each corner between them is: that is asked
/// for at every place of the picture.
struct Hills {
    across: usize,
    down: usize,
    high: Vec<f32>,
}

impl Hills {
    /// `cells` each way.
    fn new(cells: usize, seed: u32) -> Hills {
        Hills::stretched(cells, cells, seed)
    }

    fn stretched(across: usize, down: usize, seed: u32) -> Hills {
        let high = |at: usize| part((at / across * 4096 + at % across) as u32, seed);
        Hills {
            across,
            down,
            high: (0..across * down).map(high).collect(),
        }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x * self.across as f32, y * self.down as f32);
        let (cx, cy) = (x.floor(), y.floor());
        let (across, down) = (self.across as i32, self.down as i32);
        let columns = [0, 1].map(|i| around(cx as i32 + i, across));
        let (tx, ty) = (smooth(0.0, 1.0, x - cx), smooth(0.0, 1.0, y - cy));
        let row = |j: i32| {
            let row = around(cy as i32 + j, down) * self.across;
            let [left, right] = columns.map(|column| self.high[row + column]);
            left + (right - left) * tx
        };
        let above = row(0);
        above + (row(1) - above) * ty
    }
}

/// Hills on hills, 0 to 1, about 0.5.
struct Clouds(Vec<(f32, Hills)>);

impl Clouds {
    fn new(cells: usize, octaves: u32, seed: u32) -> Clouds {
        let share = |octave: u32| 0.55f32.powi(octave as i32);
        let all: f32 = (0..octaves).map(share).sum();
        let hills = |octave| {
            let of = Hills::new(cells << octave, seed + octave);
            (share(octave) / all, of)
        };
        Clouds((0..octaves).map(hills).collect())
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        self.0
            .iter()
            .map(|(share, hills)| share * hills.at(x, y))
            .sum()
    }
}

/// `each` of every place, 0 to 1 both ways.
fn places(each: impl Fn(f32, f32) -> f32 + Sync) -> Vec<f32> {
    let place = |at: usize| (at as f32 + 0.5) / SIDE as f32;
    let rows: Vec<usize> = (0..SIDE).collect();
    let row = |&y: &usize| -> Vec<f32> {
        let y = place(y);
        (0..SIDE).map(|x| each(place(x), y)).collect()
    };
    together(&rows, row).concat()
}

/// What a height looks like lit from the upper left.
fn lit(height: &[f32], strong: f32) -> Vec<f32> {
    let at = |x: usize, y: usize| height[(y % SIDE) * SIDE + x % SIDE];
    (0..SIDE * SIDE)
        .map(|n| {
            let (x, y) = (n % SIDE + SIDE, n / SIDE + SIDE);
            let slope = at(x + 1, y) - at(x - 1, y) + at(x, y + 1) - at(x, y - 1);
            0.5 + slope * strong
        })
        .collect()
}

/// Four channels as bytes, each moved so that its middle is 0.5 (the third is left).
fn packed(channels: [Vec<f32>; 4], middle: [bool; 4]) -> Vec<u8> {
    let mut out = vec![0; SIDE * SIDE * 4];
    for (k, (channel, middle)) in channels.iter().zip(middle).enumerate() {
        let mean = channel.iter().sum::<f32>() / channel.len() as f32;
        let by = if middle { 0.5 - mean } else { 0.0 };
        for (pixel, value) in out.as_chunks_mut::<4>().0.iter_mut().zip(channel) {
            pixel[k] = ((value + by).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    out
}

fn ground() -> Vec<u8> {
    let small = Stones::new(170, 11);
    let grit = Stones::new(300, 17);
    let asphalt = places(|x, y| {
        let (first, second, which) = small.near(x, y);
        let (f2, s2, w2) = grit.near(x, y);
        // Some stones show, the tar lies over the others.
        let shows = part(which, small.seed + 5);
        let stone = smooth(0.0, 0.35, second - first) * smooth(0.45, 0.8, shows);
        let fine = smooth(0.0, 0.3, s2 - f2) * part(w2, 3);
        stone * (0.55 + 0.6 * part(which, 77)) + fine * 0.35
    });
    let relief = lit(&asphalt, -0.42);
    let stones: Vec<f32> = asphalt
        .iter()
        .zip(&relief)
        .map(|(up, lit)| lit + (up - 0.3) * 0.42)
        .collect();
    let (large, little) = (Stones::new(46, 23), Stones::new(105, 29));
    let bends = Hills::new(60, 5);
    let pebbles = places(|x, y| {
        let bend = (bends.at(x, y) - 0.5) * 0.006;
        let (first, second, which) = large.near(x + bend, y - bend);
        let (f2, s2, w2) = little.near(x, y + bend);
        let there = smooth(0.35, 0.6, part(which, 31));
        let size = 0.35 + 0.25 * part(which, 37);
        let big = smooth(size, size * 0.4, first) * smooth(0.0, 0.25, second - first) * there;
        let small = smooth(0.0, 0.4, s2 - f2) * (0.3 + 0.5 * part(w2, 41));
        big.max(small * 0.34 * smooth(0.25, 0.6, part(w2, 59)))
    });
    let relief = lit(&pebbles, -1.7);
    let gravel: Vec<f32> = pebbles
        .iter()
        .zip(&relief)
        .map(|(up, lit)| lit + (up - 0.3) * 0.5)
        .collect();
    let (plates, splits) = (Stones::new(6, 43), Stones::new(17, 47));
    let warps = [51, 61].map(|seed| Clouds::new(8, 4, seed));
    let (theres, fines) = (Clouds::new(5, 3, 71), Clouds::new(4, 3, 79));
    let thins = Hills::new(40, 73);
    let cracks = places(|x, y| {
        let [wx, wy] = warps.each_ref().map(|warp| (warp.at(x, y) - 0.5) * 0.09);
        let (wx, wy) = (x + wx, y + wy);
        let (first, second, _) = plates.near(wx, wy);
        let (f2, s2, _) = splits.near(wx, wy);
        // A crack is thin, comes and goes, and a few have finer ones beside them.
        let there = smooth(0.42, 0.62, theres.at(x, y));
        let thin = 0.010 + 0.012 * thins.at(x, y);
        let main = smooth(thin, thin * 0.25, second - first) * there;
        let fine = smooth(0.030, 0.006, s2 - f2) * smooth(0.6, 0.72, fines.at(x, y));
        1.0 - main.max(fine * 0.7)
    });
    let clouds = Clouds::new(4, 7, 83);
    let clouds = places(|x, y| 0.5 + (clouds.at(x, y) - 0.5) * 1.9);
    packed([stones, gravel, cracks, clouds], [true, true, false, true])
}

fn other() -> Vec<u8> {
    // Blades: short strokes that lean one way or the other.
    let mut grass = vec![0.0f32; SIDE * SIDE];
    for blade in 0..26_000u32 {
        let of = |k: u32| part(blade, 100 + k);
        let (x, y) = (of(0) * SIDE as f32, of(1) * SIDE as f32);
        let lean = (of(2) - 0.5) * 1.5;
        let long = 14.0 + 26.0 * of(3);
        let bright = 0.25 + 0.75 * of(4);
        for step in 0..long as usize {
            let t = step as f32 / long;
            let at_x = x + lean * t * long * (0.4 + 0.6 * t);
            let at_y = y - step as f32;
            let half = (2.2 * (1.0 - t)).max(0.6);
            for dx in -(half as i32)..=half as i32 {
                let px = (at_x as i32 + dx).rem_euclid(SIDE as i32) as usize;
                let py = (at_y as i32).rem_euclid(SIDE as i32) as usize;
                let side = 0.75 - 0.25 * dx as f32 / half.max(1.0);
                // The upper part of a blade gets the light, its foot is in the others' shade.
                grass[py * SIDE + px] = bright * side * (0.3 + 0.7 * t);
            }
        }
    }
    // Long down and narrow across: streaks that start anywhere.
    let narrow = Hills::stretched(120, 9, 203);
    let wide = Hills::stretched(34, 5, 211);
    let (bends, broken) = (Hills::new(9, 201), Clouds::new(12, 4, 217));
    let runs = places(|x, y| {
        let bend = (bends.at(x, y) - 0.5) * 0.012;
        let streaks = narrow.at(x + bend, y) * 0.30 + wide.at(x + bend, y) * 0.38;
        streaks + broken.at(x, y) * 0.32
    });
    let water = Clouds::new(14, 4, 301);
    let water = places(|x, y| water.at(x, y));
    let at = |x: usize, y: usize| water[(y % SIDE) * SIDE + x % SIDE];
    let slope = |dx: usize, dy: usize| -> Vec<f32> {
        (0..SIDE * SIDE)
            .map(|n| {
                let (x, y) = (n % SIDE, n / SIDE);
                0.5 + (at(x + dx, y + dy) - at(x + SIDE - dx, y + SIDE - dy)) * 9.0
            })
            .collect()
    };
    packed([grass, runs, slope(1, 0), slope(0, 1)], [true; 4])
}

/// One leaf after the other, each over the last ones: the lower ones are in the upper ones' shade.
fn leaves() -> Vec<u8> {
    const COUNT: u32 = 5200;
    let mut light = vec![0.05f32; SIDE * SIDE];
    let mut up = vec![0.0f32; SIDE * SIDE];
    for leaf in 0..COUNT {
        let of = |k: u32| part(leaf, 500 + k);
        let (x, y) = (of(0) * SIDE as f32, of(1) * SIDE as f32);
        let long = 17.0 + 17.0 * of(2);
        let wide = long * (0.30 + 0.16 * of(3));
        let (sin, cos) = (of(4) * std::f32::consts::TAU).sin_cos();
        let level = leaf as f32 / COUNT as f32;
        let bright = (0.25 + 0.75 * level) * (0.6 + 0.4 * of(5));
        let far = long as i32 + 1;
        for dy in -far..=far {
            for dx in -far..=far {
                let (dx, dy) = (dx as f32, dy as f32);
                let (along, aside) = ((dx * cos + dy * sin) / long, dy * cos - dx * sin);
                // Widest before its middle, and pointed.
                let half = (1.0 - along * along) * (1.0 - 0.35 * along) * wide;
                if along.abs() > 1.0 || aside.abs() > half {
                    continue;
                }
                let px = (x + dx).rem_euclid(SIDE as f32) as usize % SIDE;
                let py = (y + dy).rem_euclid(SIDE as f32) as usize % SIDE;
                // A rib along it, and one half turned to the light.
                let rib = smooth(1.6, 0.3, aside.abs());
                let side = if aside * cos < 0.0 { 1.0 } else { 0.76 };
                light[py * SIDE + px] = bright * side * (0.92 + 0.3 * rib) * (1.0 - 0.18 * along);
                up[py * SIDE + px] = 0.2 + 0.8 * level;
            }
        }
    }
    let scratches = {
        let mut marks = vec![0.5f32; SIDE * SIDE];
        for mark in 0..1500u32 {
            let of = |k: u32| part(mark, 600 + k);
            let (x, y) = (of(0) * SIDE as f32, of(1) * SIDE as f32);
            let (sin, cos) = ((of(2) - 0.5) * 1.1).sin_cos();
            let long = 8.0 + 170.0 * of(3) * of(3) * of(3);
            let deep = (of(4) - 0.62) * 0.9;
            for step in 0..long as usize {
                let t = step as f32;
                let at = |v: f32| v.rem_euclid(SIDE as f32) as usize % SIDE;
                let fade = 1.0 - t / long;
                marks[at(y + t * sin) * SIDE + at(x + t * cos)] += deep * fade;
                marks[at(y + t * sin + 1.0) * SIDE + at(x + t * cos)] -= deep * fade * 0.6;
            }
        }
        let pits = Stones::new(64, 617);
        let dents = places(|x, y| {
            let (first, _, which) = pits.near(x, y);
            let size = 0.14 + 0.3 * part(which, 619);
            smooth(size, size * 0.4, first) * smooth(0.93, 0.95, part(which, 621))
        });
        let relief = lit(&dents, 0.8);
        let both = marks.iter().zip(&relief).zip(&dents);
        both.map(|((mark, lit), dent)| mark + lit - 0.5 - 0.16 * dent)
            .collect()
    };
    let stains = Clouds::new(7, 5, 631);
    let stains = places(|x, y| 0.5 + (stains.at(x, y) - 0.5) * 2.2);
    packed([light, up, scratches, stains], [true, false, true, true])
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Far off it is one even grey: were a channel's middle elsewhere, the ground would grow lighter
    /// or darker as one drives up to it. And it goes on from one side to the other without a seam.
    #[test]
    fn it_fades_to_nothing_and_tiles() {
        let levels = levels();
        let last = levels.last().unwrap();
        for (layer, channels) in last.as_chunks::<4>().0.iter().enumerate() {
            for (k, &value) in channels.iter().enumerate() {
                let near = match (layer, k) {
                    (0, 2) => 225..=255,
                    // Hardly a place has no leaf, and most have one that lies far up.
                    (2, 1) => 130..=230,
                    _ => 120..=136,
                };
                assert!(near.contains(&value), "layer {layer}, channel {k}: {value}");
            }
        }
        // Clouds: the step over the sides is no larger than those inside.
        let at = |x: usize, y: usize| i32::from(levels[0][(y * SIDE + x) * 4 + 3]);
        let step = |x: usize, next: usize| {
            (0..SIDE)
                .map(|y| (at(x, y) - at(next, y)).abs())
                .max()
                .unwrap()
        };
        assert!(step(SIDE - 1, 0) <= step(500, 501) + 3);
    }
}
