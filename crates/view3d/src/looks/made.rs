//! What the looks have of a track, all of it made once from its scene and its ground.

use std::sync::Arc;

use deadrally_core::world::{Rgba, SCALE, Track3d};
use wgpu::{Buffer, BufferUsages, Texture, TextureFormat, TextureView};

use super::facades::{Corner, Walls};
use super::lamps::{self, Lamp};
use super::lumps::Lump;
use super::maps::{Map, Maps};
use super::space::Picture;
use super::{around, closed};
use crate::air::Land;
use crate::chip::{COLOUR, Chip, PLAIN};
use crate::ground::Metres;
use crate::place::Place;
use crate::signs;

/// The cells of the houses' walls are in rows of so many.
const CELLS: u32 = 1024;

/// A track's ground without what a race has left on it.
#[derive(Clone, Debug, Default)]
pub struct Ground {
    pub width: usize,
    pub pixels: Vec<Rgba>,
}

pub struct TrackLooks {
    /// The track they are of; another race on the same can have them too.
    pub track: Arc<Track3d>,
    pub land: Land,
    pub(super) corners: Buffer,
    pub(super) lumps: Vec<Lump>,
    pub(super) lamps: Buffer,
    pub(super) lamps_count: u32,
    pub clean: TextureView,
    pub edges: TextureView,
    pub lit: TextureView,
    pub colours: TextureView,
    pub cells: TextureView,
}

impl TrackLooks {
    pub fn new(chip: &Chip, track: &Arc<Track3d>, ground: &Ground) -> TrackLooks {
        let number = track.number;
        let size = track.size.map(|side| (side / SCALE) as f32);
        let faces = &track.faces;
        let place = Place::of(number);
        let picture = Picture {
            width: ground.width,
            height: ground.pixels.len() / ground.width,
            pixels: ground.pixels.as_flattened(),
        };
        let (mut maps, mut walls) = std::thread::scope(|scope| {
            let maps = scope.spawn(|| Maps::new(picture, place));
            let walls = Walls::new(faces, &closed::sides(faces, size, place), place);
            (maps.join().expect("nothing in it can fail"), walls)
        });
        if signs::over_embers(track) {
            maps.leave_out();
        }
        // Nothing else of the lamps' fourth part is needed from here on.
        let fourths = maps.lamps.pixels.iter_mut().skip(3).step_by(4);
        fourths
            .zip(&maps.speckled)
            .for_each(|(part, &speckled)| *part = speckled);
        // The lamps of the Arena and the jungle are the tips of great hooks.
        let hooks = matches!(number, 0 | 9);
        let lamps = lamps::find(faces, &mut walls.corners, &maps.lamps, hooks);
        lamps::pools(&mut maps.lamps, &lamps);
        let own = walls.corners.len();
        around::around(&mut walls, faces, track.metres(), place, maps.beyond);

        let mut bytes = Vec::with_capacity(walls.corners.len() * Corner::BYTES);
        for corner in &walls.corners {
            corner.write(&mut bytes);
        }
        let corners = chip.buffer(bytes.len().max(4) as u64, BufferUsages::VERTEX);
        chip.queue.write_buffer(&corners, 0, &bytes);
        let lumps = Lump::all(&walls, own);
        let mut cells = walls.cells;
        let rows = (cells.len() as u32).div_ceil(CELLS).max(1);
        cells.resize((rows * CELLS) as usize, 0);
        let in_walls = chip.texture([CELLS, rows], (1, TextureFormat::R8Uint));
        chip.put_level((&in_walls, 0), (&cells, [CELLS, rows]), 1);
        let view = |texture: Texture| texture.create_view(&Default::default());
        TrackLooks {
            track: Arc::clone(track),
            land: Land {
                usual: maps.usual,
                beyond: maps.beyond,
            },
            corners,
            lumps,
            lamps: chip.numbers(numbers(&lamps).as_flattened(), BufferUsages::VERTEX),
            lamps_count: lamps.len() as u32,
            clean: view(on_chip(chip, &maps.clean, COLOUR)),
            edges: view(on_chip(chip, &maps.edges, PLAIN)),
            lit: view(on_chip(chip, &maps.lamps, PLAIN)),
            colours: view(on_chip(chip, &maps.land, COLOUR)),
            cells: view(in_walls),
        }
    }
}

fn numbers(lamps: &[Lamp]) -> Vec<[f32; 8]> {
    let lamp = |lamp: &Lamp| {
        let ([x, y, z], [r, g, b]) = (lamp.at, lamp.colour);
        [x, y, z, lamp.wide, r, g, b, 0.0]
    };
    lamps.iter().map(lamp).collect()
}

/// A map with all its smaller copies, those of colours with as much light.
fn on_chip(chip: &Chip, map: &Map, format: TextureFormat) -> Texture {
    let levels = levels(map, format == COLOUR);
    let size = map.size.map(|side| side as u32);
    let texture = chip.texture(size, (levels.len() as u32, format));
    for (level, bytes) in (0..).zip(&levels) {
        let size = size.map(|side| (side >> level).max(1));
        chip.put_level((&texture, level), (bytes, size), 4);
    }
    texture
}

/// A `colour`'s bytes are nearly the roots of its light: their squares add up as that does.
fn levels(map: &Map, colour: bool) -> Vec<Vec<u8>> {
    let mut levels = vec![map.pixels.clone()];
    let [mut width, mut height] = map.size;
    while width > 1 || height > 1 {
        let last = &levels[levels.len() - 1];
        let (w, h) = ((width / 2).max(1), (height / 2).max(1));
        let mut next = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                for k in 0..4 {
                    let at = |dx: usize, dy: usize| {
                        let (x, y) = ((x * 2 + dx).min(width - 1), (y * 2 + dy).min(height - 1));
                        u32::from(last[(y * width + x) * 4 + k])
                    };
                    let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                    next.push(if colour && k < 3 {
                        let light = four.iter().map(|byte| byte * byte).sum::<u32>();
                        ((light as f32 * 0.25).sqrt() + 0.5) as u8
                    } else {
                        ((four.iter().sum::<u32>() + 2) / 4) as u8
                    });
                }
            }
        }
        levels.push(next);
        (width, height) = (w, h);
    }
    levels
}
