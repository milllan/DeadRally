//! The track's ground on the chip: one large texture, taken over tile by tile as the core has them
//! ([`deadrally_core::world::Ground`]), and the smaller copies of each with it.

use std::sync::Arc;

use deadrally_core::world::{Ground, Rgba, SCALE, TILE, Tile, Track3d, World};
use wgpu::{BindGroup, Buffer, BufferUsages, RenderPass, RenderPipeline, Texture, TextureView};
use wgpu::{VertexBufferLayout, VertexStepMode, vertex_attr_array};

use crate::air::bright;
use crate::chip::{COLOUR, Chip, Over};
use crate::colours::{light, smaller};
use crate::maths::Vec3;

/// The levels of the texture: a tile's own, and its copies down to one pixel. There are none beyond
/// that, for which tiles would have to be mixed.
const LEVELS: u32 = TILE.ilog2() + 1;
/// How far the ground goes on past the track, in metres: further than anything is seen.
const PAST: f32 = 700.0;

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
    view: TextureView,
    skin: BindGroup,
    corners: Buffer,
    /// The number of each tile that is on the chip; 0 for one that is not there or holds something of
    /// a single frame.
    kept: Vec<u32>,
    across: usize,
    /// Each tile's light all in all.
    means: Vec<[f32; 3]>,
    whole: bool,
}

impl GroundTexture {
    pub fn new(chip: &Chip, track: &Arc<Track3d>, blank: &Texture) -> GroundTexture {
        let tiles = track.size.map(|side| side.div_ceil(TILE));
        let size = tiles.map(|tiles| (tiles * TILE) as u32);
        let texture = chip.texture(size, (LEVELS, COLOUR));
        let far = track.metres();
        let [left, top] = [-PAST; 2];
        let [right, foot] = far.map(|side| side + PAST);
        let four = [[left, top], [left, foot], [right, foot], [right, top]];
        let corners = [0, 1, 2, 0, 2, 3].map(|at: usize| [four[at][0], 0.0, four[at][1]]);
        GroundTexture {
            track: Arc::clone(track),
            skin: chip.skin(&texture, blank, true),
            corners: chip.numbers(corners.as_flattened(), BufferUsages::VERTEX),
            kept: vec![0; tiles[0] * tiles[1]],
            across: tiles[0],
            means: vec![[0.0; 3]; tiles[0] * tiles[1]],
            whole: false,
            view: texture.create_view(&Default::default()),
            texture,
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
            self.put(chip, which, &tiles.tile(which));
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
                self.put(chip, *which, pixels);
                self.kept[*which] = 0;
            }
        }
    }

    fn put(&mut self, chip: &Chip, which: usize, pixels: &[Rgba]) {
        let place = [which % self.across, which / self.across].map(|at| (at * TILE) as u32);
        let copies = smaller(pixels);
        let levels = std::iter::once(pixels).chain(copies.iter().map(Vec::as_slice));
        for (level, pixels) in (0..).zip(levels) {
            let at = (place[0] >> level, place[1] >> level);
            chip.put((&self.texture, level), at, (pixels, TILE as u32 >> level));
        }
        if let Some(&[[r, g, b, _]]) = copies.last().map(Vec::as_slice) {
            self.means[which] = light([r, g, b]);
        }
    }

    /// The texture as the shaders have it.
    pub fn view(&self) -> &TextureView {
        &self.view
    }

    /// How bright half of the tiles are at most.
    pub fn usual(&self) -> f32 {
        let mut all: Vec<f32> = self.means.iter().map(|&mean| bright(mean)).collect();
        all.sort_by(f32::total_cmp);
        all.get(all.len() / 2).copied().unwrap_or(0.0)
    }

    /// Whether every tile has been there once.
    pub fn is_whole(&self) -> bool {
        self.whole
    }

    /// Each tile's light all in all.
    pub fn means(&self) -> &[[f32; 3]] {
        &self.means
    }

    /// The light of the ground along the track's sides, all in all: what it goes on as past them.
    pub fn beyond(&self) -> [f32; 3] {
        let down = self.means.len() / self.across;
        let sides = self.means.iter().enumerate().filter(|(which, _)| {
            let (x, y) = (which % self.across, which / self.across);
            x == 0 || y == 0 || x + 1 == self.across || y + 1 == down
        });
        let (sum, count) = sides.fold(([0.0; 3], 0.0), |(sum, count), (_, mean)| {
            (std::array::from_fn(|k| sum[k] + mean[k]), count + 1.0f32)
        });
        sum.map(|part| part / count.max(1.0))
    }

    /// Its pictures are those of what is drawn from now on, also for what has none.
    pub fn bind(&self, pass: &mut RenderPass) {
        pass.set_bind_group(1, &self.skin, &[]);
    }

    pub fn draw(&self, pass: &mut RenderPass) {
        self.bind(pass);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.draw(0..6, 0..1);
    }
}

pub fn pipeline(chip: &Chip) -> RenderPipeline {
    let corner = VertexBufferLayout {
        array_stride: 12,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3],
    };
    let source = include_str!("shaders/ground.wgsl");
    chip.pipeline(source, &[corner], Over::Hides { one_sided: false })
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
