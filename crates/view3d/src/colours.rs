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
    Tables {
        light: std::array::from_fn(|byte| {
            let part = byte as f32 / 255.0;
            if part <= 0.040_45 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        }),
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

/// Smaller and smaller copies of a tile, each half as large as the last, down to one pixel; the tile
/// itself is not among them. The fourth part of its pixels is a number and no light. Tiles lie on a grid of their own size, so no copy's pixel has something
/// of two tiles, and each tile can be put in alone.
pub fn smaller(tile: &[Rgba]) -> Vec<Vec<Rgba>> {
    let part = |&[r, g, b, own]: &Rgba| {
        let [r, g, b] = light([r, g, b]);
        [r, g, b, f32::from(own)]
    };
    let mut last: Vec<[f32; 4]> = tile.iter().map(part).collect();
    let mut side = TILE;
    let mut all = Vec::new();
    while side > 1 {
        let half = side / 2;
        let mean = |at: usize| {
            let (x, y) = (at % half * 2, at / half * 2);
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
            let four = four.map(|(across, down)| last[(y + down) * side + x + across]);
            std::array::from_fn(|k| four.iter().map(|pixel| pixel[k]).sum::<f32>() / 4.0)
        };
        let next: Vec<[f32; 4]> = (0..half * half).map(mean).collect();
        let pixel = |&[r, g, b, own]: &[f32; 4]| {
            let [r, g, b, _] = colour([r, g, b]);
            [r, g, b, (own + 0.5) as u8]
        };
        all.push(next.iter().map(pixel).collect());
        (last, side) = (next, half);
    }
    all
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
        let all = smaller(&tile);
        assert_eq!(all.len(), 6);
        assert_eq!(all[5], [[188, 188, 188, 255]]);
        let plain = smaller(&[[30, 90, 200, 70]; TILE * TILE]);
        assert!(
            plain
                .iter()
                .flatten()
                .all(|&pixel| pixel == [30, 90, 200, 70])
        );
    }
}
