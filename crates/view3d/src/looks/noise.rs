//! The grain of all surfaces, made once when the program starts: two tiling pictures whose
//! smaller levels fade to an even grey, so that what is far or small neither flickers nor swims.
//! 128 is "nothing here" in every channel but the cracks (255).
//!
//! Layer 0, the ground's: red, asphalt's small stones, lit from the upper left as the original's
//! ground is; green, pebbles; blue, cracks; alpha, clouds of light and dark.
//! Layer 1: red, blades of grass; green, what runs down a wall; blue and alpha, the slopes of
//! ruffled water.

use wgpu::{Texture, TextureFormat};

use super::space::{part, smooth};
use crate::chip::Chip;
use crate::together::together;

const SIDE: usize = 1024;
const LAYERS: usize = 2;

/// It on the chip.
pub fn grain(chip: &Chip) -> Texture {
    let levels = levels();
    let kind = (levels.len() as u32, TextureFormat::Rgba8Unorm);
    let grain = chip.textures(SIDE as u32, LAYERS as u32, kind);
    for (level, both) in (0..).zip(&levels) {
        let layers = both.chunks_exact(both.len() / LAYERS);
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

/// Its levels, the largest first; each has both layers, one after the other, as RGBA.
fn levels() -> Vec<Vec<u8>> {
    let mut layers = [ground(), other()];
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
                let is_cracks = (layer, k) == (0, 2);
                let near = if is_cracks { 225..=255 } else { 120..=136 };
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
