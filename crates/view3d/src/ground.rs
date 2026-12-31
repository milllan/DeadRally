//! The track's ground on the chip: one large texture, taken over tile by tile as the core has them
//! ([`deadrally_core::world::Ground`]), and the smaller copies of each with it. The texture's fourth part
//! tells how much of a pixel is as it was at the start: the looks are made from that ground, and leave
//! alone what the race has done to it since.

use std::sync::Arc;

use deadrally_core::world::{Ground, Rgba, SCALE, TILE, Tile, Track3d, World};
use wgpu::{Texture, TextureView};

use crate::chip::{COLOUR, Chip};
use crate::colours::{light, smaller};
use crate::looks;
use crate::maths::Vec3;

/// The levels of the texture: a tile's own, and its copies down to one pixel. There are none beyond
/// that, for which tiles would have to be mixed.
const LEVELS: u32 = TILE.ilog2() + 1;
/// A pixel so much brighter or darker than at the start, of 255, is all the race's.
const CHANGED: u32 = 24;

/// Where the view takes the ground's tiles from.
pub trait Tiles {
    /// How many are in a row, and each one's number, at least 1, that grows whenever it changes.
    fn revisions(&self) -> (usize, &[u32]);
    fn tile(&self, which: usize) -> Vec<Rgba>;
}

impl Tiles for Ground<'_> {
    fn revisions(&self) -> (usize, &[u32]) {
        Ground::revisions(self)
    }

    fn tile(&self, which: usize) -> Vec<Rgba> {
        Ground::tile(self, which)
    }
}

pub struct GroundTexture {
    /// The race it is of.
    pub track: Arc<Track3d>,
    texture: Texture,
    pub view: TextureView,
    /// The number of each tile that is on the chip; 0 for one that is not there or holds something of
    /// a single frame.
    kept: Vec<u32>,
    across: usize,
    /// Each tile's light all in all.
    means: Vec<[f32; 3]>,
    whole: bool,
    /// How bright each tile's pixels were as it came first; and all of the ground as it was then, until
    /// somebody takes it.
    was: Vec<Vec<u8>>,
    start: looks::Ground,
}

impl GroundTexture {
    pub fn new(chip: &Chip, track: &Arc<Track3d>) -> GroundTexture {
        let tiles = track.size.map(|side| side.div_ceil(TILE));
        let size = tiles.map(|tiles| tiles * TILE);
        let texture = chip.texture(size.map(|side| side as u32), (LEVELS, COLOUR));
        let count = tiles[0] * tiles[1];
        GroundTexture {
            track: Arc::clone(track),
            view: texture.create_view(&Default::default()),
            texture,
            kept: vec![0; count],
            across: tiles[0],
            means: vec![[0.0; 3]; count],
            whole: false,
            was: vec![Vec::new(); count],
            start: looks::Ground {
                width: size[0],
                pixels: vec![[0; 4]; size[0] * size[1]],
            },
        }
    }

    /// Takes over the tiles that are newer than those it has, `most` of them at once and those nearest
    /// to `near` first; whether it has them all now.
    pub fn take(&mut self, chip: &Chip, tiles: &dyn Tiles, near: Vec3, most: usize) -> bool {
        let (_, revisions) = tiles.revisions();
        let changed = (0..self.kept.len()).filter(|&at| revisions.get(at) != Some(&self.kept[at]));
        let mut changed: Vec<usize> = changed.collect();
        let whole = changed.len() <= most;
        if !whole {
            let middle = near.to_track().map(|at| at * SCALE as f32 / TILE as f32);
            let far = |&which: &usize| {
                let place = [which % self.across, which / self.across];
                let off = [0, 1].map(|axis| place[axis] as f32 + 0.5 - middle[axis]);
                (off[0] * off[0] + off[1] * off[1]) as u32
            };
            changed.sort_by_cached_key(far);
            changed.truncate(most);
        }
        for which in changed {
            self.put(chip, which, tiles.tile(which));
            self.kept[which] = revisions.get(which).copied().unwrap_or(0);
        }
        self.whole |= whole;
        whole
    }

    /// The ground for the frame of `world`: what is new in it, and over that what holds for this frame
    /// alone.
    pub fn take_frame(&mut self, chip: &Chip, tiles: &dyn Tiles, world: &World, most: usize) {
        let player = world.cars.get(world.view.player);
        let near = player.map_or(Vec3::default(), |car| Vec3::on_track(car.at));
        // Those would be put in twice.
        let now = |which: usize| tiles.revisions().1.get(which).copied().unwrap_or(0);
        for tile in &world.painted {
            if let Some(kept) = self.kept.get_mut(tile.which) {
                *kept = now(tile.which);
            }
        }
        self.take(chip, tiles, near, most);
        for Tile { which, pixels } in &world.painted {
            if *which < self.kept.len() {
                self.put(chip, *which, pixels.clone());
                self.kept[*which] = 0;
            }
        }
    }

    fn put(&mut self, chip: &Chip, which: usize, mut pixels: Vec<Rgba>) {
        let place = [which % self.across, which / self.across].map(|at| at * TILE);
        let was = &mut self.was[which];
        if was.is_empty() {
            was.extend(pixels.iter().map(bright));
            for (row, line) in pixels.as_chunks::<TILE>().0.iter().enumerate() {
                let first = (place[1] + row) * self.start.width + place[0];
                if let Some(to) = self.start.pixels.get_mut(first..first + TILE) {
                    to.copy_from_slice(line);
                }
            }
        } else {
            for (pixel, &was) in pixels.iter_mut().zip(&*was) {
                let off = u32::from(bright(pixel).abs_diff(was));
                pixel[3] = 255 - (off * 255 / CHANGED).min(255) as u8;
            }
        }
        let copies = smaller(&pixels);
        let levels = std::iter::once(&pixels).chain(&copies);
        for (level, pixels) in (0..).zip(levels) {
            let at = place.map(|at| at as u32 >> level);
            let side = TILE as u32 >> level;
            chip.put((&self.texture, level), (at[0], at[1]), (pixels, side));
        }
        if let Some(&[[r, g, b, _]]) = copies.last().map(Vec::as_slice) {
            self.means[which] = light([r, g, b]);
        }
    }

    /// Whether every tile has been there once.
    pub fn is_whole(&self) -> bool {
        self.whole
    }

    /// All of the ground as it came first, which is there to be taken once.
    pub fn start(&mut self) -> looks::Ground {
        std::mem::take(&mut self.start)
    }

    /// Each tile's light all in all.
    // The effects' (view3d-fight).
    #[allow(dead_code)]
    pub fn means(&self) -> &[[f32; 3]] {
        &self.means
    }
}

/// How bright a pixel is, of 255.
fn bright(&[r, g, b, _]: &Rgba) -> u8 {
    ((54 * u32::from(r) + 183 * u32::from(g) + 19 * u32::from(b)) >> 8) as u8
}

/// A track's size in the view's measure.
pub trait Metres {
    fn metres(&self) -> [f32; 2];
}

impl Metres for Track3d {
    fn metres(&self) -> [f32; 2] {
        let far = Vec3::on_track(self.size.map(|side| (side / SCALE) as f64));
        [far.0[0], far.0[2]]
    }
}
