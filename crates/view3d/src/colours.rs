//! The race's colours are sRGB bytes; light adds up in what they stand for. The chip does that by
//! itself for its textures; here it is done for what is worked out before: the smaller copies of a
//! tile, and colours that go to the shaders as numbers.

use std::sync::LazyLock;

use deadrally_core::world::{Picture, Rgba, TILE};

/// So many steps from dark to light, to go back by.
const STEPS: usize = 4096;

struct Tables {
    light: [f32; 256],
    byte: Vec<u8>,
    /// The light as a part of [`WHOLE`].
    whole: [u32; 256],
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let byte = |step: usize| {
        let light = step as f32 / (STEPS - 1) as f32;
        let part = if light <= 0.003_130_8 {
            light * 12.92
        } else {
            1.055 * light.powf(1.0 / 2.4) - 0.055
        };
        (part * 255.0 + 0.5) as u8
    };
    let light: [f32; 256] = std::array::from_fn(|byte| {
        let part = byte as f32 / 255.0;
        if part <= 0.040_45 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    Tables {
        whole: light.map(|light| (light * WHOLE + 0.5) as u32),
        light,
        byte: (0..STEPS).map(byte).collect(),
    }
});

/// The light of a colour.
pub fn light(colour: [u8; 3]) -> [f32; 3] {
    colour.map(|byte| TABLES.light[usize::from(byte)])
}

fn colour(light: [f32; 3]) -> Rgba {
    let byte = |part: f32| TABLES.byte[((part * (STEPS - 1) as f32 + 0.5) as usize).min(STEPS - 1)];
    let [r, g, b] = light.map(byte);
    [r, g, b, 255]
}

/// The bytes of a tile and its copies laid out for the chip ([`with_copies`]): rows of so many, as a copy
/// from a buffer wants them.
pub const ROW: usize = 256;
pub const BLOCK: usize = ROW * (TILE + TILE / 2);
/// Light as a whole number, so that a tile is worked out in some microseconds.
const WHOLE: f32 = 1_048_560.0;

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
    let tables = &*TABLES;
    let start = to.len();
    to.extend_from_slice(tile.as_flattened());
    to.resize(start + BLOCK, 0);
    let mut last = [[0u32; 4]; TILE * TILE];
    for (last, &[r, g, b, own]) in last.iter_mut().zip(tile) {
        let [r, g, b] = [r, g, b].map(|part| tables.whole[usize::from(part)]);
        *last = [r, g, b, u32::from(own) << 12];
    }
    let mut pixel = [0; 4];
    for level in 1..=TILE.ilog2() {
        let side = TILE >> level;
        let first = start + place_of(level);
        for y in 0..side {
            for x in 0..side {
                // They lie closer together from level to level, in the same place.
                let at = |down: usize, across: usize| (y * 2 + down) * side * 2 + x * 2 + across;
                let four = [at(0, 0), at(0, 1), at(1, 0), at(1, 1)].map(|at| last[at]);
                let mean: [u32; 4] = std::array::from_fn(|k| {
                    (four[0][k] + four[1][k] + four[2][k] + four[3][k]) / 4
                });
                last[y * side + x] = mean;
                let step = |part: u32| (part as usize * (STEPS - 1) + 524_280) / 1_048_560;
                let [r, g, b, own] = mean;
                let [r, g, b] = [r, g, b].map(|part| tables.byte[step(part)]);
                pixel = [r, g, b, ((own + 2048) >> 12) as u8];
                to[first + y * ROW + x * 4..][..4].copy_from_slice(&pixel);
            }
        }
    }
    pixel
}

/// A picture with clear parts as the chip mixes it, each colour less by as much as is clear, and its
/// smaller copies down to one pixel: else what is clear would show at a sign's edges as black.
pub fn see_through(picture: &Picture) -> Vec<Picture> {
    let part = |pixel: &Rgba| {
        let there = f32::from(pixel[3]) / 255.0;
        let [r, g, b] = light([pixel[0], pixel[1], pixel[2]]);
        [r * there, g * there, b * there, there]
    };
    copies(picture, part)
}

/// A picture whose fourth part is no more than one of its numbers, and its smaller copies.
pub fn copies_of(picture: &Picture) -> Vec<Picture> {
    let part = |pixel: &Rgba| {
        let [r, g, b] = light([pixel[0], pixel[1], pixel[2]]);
        [r, g, b, f32::from(pixel[3]) / 255.0]
    };
    copies(picture, part)
}

fn copies(picture: &Picture, part: impl Fn(&Rgba) -> [f32; 4]) -> Vec<Picture> {
    let mut last: Vec<[f32; 4]> = picture.pixels.iter().map(part).collect();
    let (mut width, mut height) = (picture.width, picture.height);
    let mut all = Vec::new();
    loop {
        let pixel = |&[r, g, b, there]: &[f32; 4]| {
            let [r, g, b, _] = colour([r, g, b]);
            [r, g, b, (there * 255.0 + 0.5) as u8]
        };
        all.push(Picture {
            width,
            height,
            pixels: last.iter().map(pixel).collect(),
        });
        if width <= 1 && height <= 1 {
            return all;
        }
        let half = [width, height].map(|side| (side / 2).max(1));
        let mean = |at: usize| {
            let (x, y) = (at % half[0] * 2, at / half[0] * 2);
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(across, down)| {
                let place = ((x + across).min(width - 1), (y + down).min(height - 1));
                last[place.1 * width + place.0]
            });
            std::array::from_fn(|k| four.iter().map(|pixel| pixel[k]).sum::<f32>() / 4.0)
        };
        last = (0..half[0] * half[1]).map(mean).collect();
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
