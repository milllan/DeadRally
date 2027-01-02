//! The race's colours are sRGB bytes; light adds up in what they stand for. The chip does that by
//! itself for its textures; here it is done for what is worked out before: the smaller copies of a
//! tile, and colours that go to the shaders as numbers.

use std::sync::LazyLock;

use deadrally_core::world::{Picture, Rgba, TILE};

/// So many steps from dark to light, to go back by.
const STEPS: usize = 4096;

struct Tables {
    light: [f32; 256],
    byte: [u8; STEPS],
    /// The light as a part of [`WHOLE`].
    whole: [u32; 256],
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let byte = |step: usize| encoded(step as f32 / (STEPS - 1) as f32);
    let light: [f32; 256] = std::array::from_fn(|byte| linear(byte as u8));
    Tables {
        whole: light.map(|light| (light * WHOLE + 0.5) as u32),
        light,
        byte: std::array::from_fn(byte),
    }
});

/// The light that a byte of a colour stands for, from 0 to 1.
pub fn linear(byte: u8) -> f32 {
    linear_part(f32::from(byte) / 255.0)
}

/// The same of a part from 0 to 1.
pub fn linear_part(part: f32) -> f32 {
    if part <= 0.040_45 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

/// The byte for so much light.
pub fn encoded(part: f32) -> u8 {
    (encoded_part(part) * 255.0 + 0.5) as u8
}

/// The same from 0 to 1.
pub fn encoded_part(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    if part <= 0.003_130_8 {
        part * 12.92
    } else {
        1.055 * part.powf(1.0 / 2.4) - 0.055
    }
}

/// The light of a colour.
pub fn light(colour: [u8; 3]) -> [f32; 3] {
    colour.map(|byte| TABLES.light[usize::from(byte)])
}

/// The bytes of a tile and its copies laid out for the chip ([`with_copies`]): rows of so many, as a copy
/// from a buffer wants them.
pub const ROW: usize = 256;
pub const BLOCK: usize = ROW * (TILE + TILE / 2);
/// Light as a whole number, so that a tile is worked out in some microseconds: 256 to each of the [`STEPS`].
const WHOLE: f32 = ((STEPS - 1) * 256) as f32;

/// Where in a [`BLOCK`] the copy of this level begins: the tile itself, and under it all others side by
/// side.
pub fn place_of(level: u32) -> usize {
    match level {
        0 => 0,
        _ => ROW * TILE + ROW - (ROW >> (level - 1)),
    }
}

/// `tile` and smaller and smaller copies of it, each half as large as the last, down to one pixel, added
/// to `to` as a [`BLOCK`]; that one pixel. The fourth part of its pixels is a number and no light. Tiles
/// lie on a grid of their own size, so no copy's pixel has something of two tiles, and each tile can be
/// put in alone.
pub fn with_copies(tile: &[Rgba], to: &mut Vec<u8>) -> Rgba {
    let Tables { whole, byte, .. } = &*TABLES;
    let start = to.len();
    to.resize(start + BLOCK, 0);
    let block = &mut to[start..];
    block[..ROW * TILE].copy_from_slice(tile.as_flattened());
    let (mut last, mut next) = ([[0; 4]; TILE * TILE], [[0; 4]; TILE * TILE / 4]);
    for (last, &[r, g, b, own]) in last.iter_mut().zip(tile) {
        let [r, g, b] = [r, g, b].map(|part| whole[usize::from(part)]);
        *last = [r, g, b, u32::from(own) << 12];
    }
    let mut pixel = [0; 4];
    for level in 1..=TILE.ilog2() {
        let side = TILE >> level;
        let rows = block[place_of(level)..].chunks_mut(ROW);
        let four = last.chunks_exact(side * 4).zip(next.chunks_exact_mut(side));
        for (row, (two, next)) in rows.zip(four).take(side) {
            let (above, below) = two.split_at(side * 2);
            let pairs = above
                .as_chunks::<2>()
                .0
                .iter()
                .zip(below.as_chunks::<2>().0);
            let to = next.iter_mut().zip(row.as_chunks_mut::<4>().0);
            for ((next, to), ([a, b], [c, d])) in to.zip(pairs) {
                *next = std::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) / 4);
                pixel = bytes_of(*next, byte);
                *to = pixel;
            }
        }
        last[..side * side].copy_from_slice(&next[..side * side]);
    }
    pixel
}

/// A picture with clear parts as the chip mixes it, each colour less by as much as is clear, and its
/// smaller copies down to one pixel: else what is clear would show at a sign's edges as black.
pub fn see_through(picture: &Picture) -> Vec<Picture> {
    let whole = &TABLES.whole;
    let part = |&[r, g, b, there]: &Rgba| {
        let less = |part: u8| (whole[usize::from(part)] * u32::from(there) + 127) / 255;
        [less(r), less(g), less(b), u32::from(there) << 12]
    };
    copies(picture, part)
}

/// A picture whose fourth part is no more than one of its numbers, and its smaller copies.
pub fn copies_of(picture: &Picture) -> Vec<Picture> {
    let whole = &TABLES.whole;
    let part = |&[r, g, b, own]: &Rgba| {
        let [r, g, b] = [r, g, b].map(|part| whole[usize::from(part)]);
        [r, g, b, u32::from(own) << 12]
    };
    copies(picture, part)
}

/// The bytes of light given as parts of [`WHOLE`], and of a number 4096 times as large.
fn bytes_of([r, g, b, own]: [u32; 4], byte: &[u8; STEPS]) -> Rgba {
    let [r, g, b] = [r, g, b].map(|part| byte[(part + 128) as usize / 256 % STEPS]);
    [r, g, b, ((own + 2048) >> 12) as u8]
}

fn copies(picture: &Picture, part: impl Fn(&Rgba) -> [u32; 4]) -> Vec<Picture> {
    let byte = &TABLES.byte;
    let mut last: Vec<[u32; 4]> = picture.pixels.iter().map(part).collect();
    let (mut width, mut height) = (picture.width, picture.height);
    let mut all = Vec::new();
    loop {
        all.push(Picture {
            width,
            height,
            pixels: last.iter().map(|&pixel| bytes_of(pixel, byte)).collect(),
        });
        if width <= 1 && height <= 1 {
            return all;
        }
        let half = [width, height].map(|side| (side / 2).max(1));
        let mut next = Vec::with_capacity(half[0] * half[1]);
        for y in 0..half[1] {
            let row = |down: usize| &last[(y * 2 + down).min(height - 1) * width..][..width];
            let rows = [row(0), row(1)];
            for x in 0..half[0] {
                let columns = [x * 2, (x * 2 + 1).min(width - 1)];
                let [a, b] = rows.map(|row| columns.map(|column| row[column]));
                next.push(std::array::from_fn(|k| {
                    (a[0][k] + a[1][k] + b[0][k] + b[1][k] + 2) / 4
                }));
            }
        }
        last = next;
        [width, height] = half;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Black and white squares are half as much light from afar, not the byte halfway, which is
    /// darker by half: the road would darken towards the top of the picture.
    #[test]
    fn a_smaller_copy_has_as_much_light() {
        let tile: Vec<Rgba> = (0..TILE * TILE)
            .map(|at| [[0, 0, 0, 255], [255; 4]][(at % TILE + at / TILE) % 2])
            .collect();
        let copies = |tile: &[Rgba]| {
            let mut block = Vec::new();
            let last = with_copies(tile, &mut block);
            assert_eq!(block.len(), BLOCK);
            let first = |level| -> Rgba { std::array::from_fn(|k| block[place_of(level) + k]) };
            ((0..=6).map(first).collect::<Vec<_>>(), last)
        };
        let (firsts, last) = copies(&tile);
        assert_eq!(last, [188, 188, 188, 255]);
        assert_eq!(firsts[6], last);
        let plain = [30, 90, 200, 70];
        assert_eq!(copies(&[plain; TILE * TILE]), (vec![plain; 7], plain));
    }
}
