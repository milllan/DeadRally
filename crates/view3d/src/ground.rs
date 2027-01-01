//! The track's ground on the chip: one large texture, taken over tile by tile as the core has them
//! ([`deadrally_core::world::Ground`]), and the smaller copies of each with it. The texture's fourth part
//! tells how much of a pixel is as it was at the start: the looks are made from that ground, and leave
//! alone what the race has done to it since.

use std::sync::Arc;

use deadrally_core::world::{Ground, Rgba, SCALE, TILE, Tile, Track3d, World};
use wgpu::{Buffer, BufferUsages, CommandEncoder, Texture, TextureView};

use crate::chip::{COLOUR, Chip};
use crate::colours::{BLOCK, ROW, light, place_of, with_copies};
use crate::looks;
use crate::maths::Vec3;

/// The levels of the texture: a tile's own, and its copies down to one pixel. There are none beyond
/// that, for which tiles would have to be mixed.
const LEVELS: u32 = TILE.ilog2() + 1;
/// What is further than so many tiles from the player's car, some 60 m, is hardly seen: only so many of
/// those that have changed are taken over in a frame.
const SEEN: u32 = 24;
const FAR_OFF: usize = 2;
/// A pixel so much brighter or darker than at the start, of 255, is all the race's.
const CHANGED: u32 = 24;
/// So many tiles go to the chip in one go.
const AT_ONCE: usize = 64;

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
    /// The last of those far from the car that had its turn.
    turn: usize,
    /// How bright each tile's pixels were as it came first; and all of the ground as it was then, until
    /// somebody takes it.
    was: Vec<Vec<u8>>,
    start: looks::Ground,
    /// The tiles on their way to the chip and their bytes, all of them in one go: a way for each of their
    /// copies would take longer than all else.
    sent: Vec<usize>,
    bytes: Vec<u8>,
    way: Buffer,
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
            turn: 0,
            was: vec![Vec::new(); count],
            start: looks::Ground {
                width: size[0],
                pixels: vec![[0; 4]; size[0] * size[1]],
            },
            sent: Vec::new(),
            bytes: Vec::new(),
            way: chip.buffer((AT_ONCE * BLOCK) as u64, BufferUsages::COPY_SRC),
        }
    }

    /// Takes over the tiles that are newer than those it has, `most` of them at once and those nearest
    /// to `near` first; whether it has them all now.
    pub fn take(&mut self, chip: &Chip, tiles: &dyn Tiles, near: Vec3, most: usize) -> bool {
        let whole = self.take_new(chip, tiles, near, most);
        self.send_now(chip);
        whole
    }

    fn take_new(&mut self, chip: &Chip, tiles: &dyn Tiles, near: Vec3, most: usize) -> bool {
        let mut changed = self.changed(tiles, near);
        let whole = changed.len() <= most;
        changed.truncate(most);
        self.take_these(chip, tiles, changed.into_iter().map(|(_, which)| which));
        self.whole |= whole;
        whole
    }

    /// The tiles that are newer than those it has, those nearest to `near` first: how far off each is, in
    /// tiles and squared, and which.
    fn changed(&self, tiles: &dyn Tiles, near: Vec3) -> Vec<(u32, usize)> {
        let (_, revisions) = tiles.revisions();
        let changed = (0..self.kept.len()).filter(|&at| revisions.get(at) != Some(&self.kept[at]));
        let middle = near.to_track().map(|at| at * SCALE as f32 / TILE as f32);
        let far = |which: usize| {
            let place = [which % self.across, which / self.across];
            let off = [0, 1].map(|axis| place[axis] as f32 + 0.5 - middle[axis]);
            (off[0] * off[0] + off[1] * off[1]) as u32
        };
        let mut changed: Vec<_> = changed.map(|which| (far(which), which)).collect();
        changed.sort_unstable();
        changed
    }

    fn take_these(&mut self, chip: &Chip, tiles: &dyn Tiles, which: impl Iterator<Item = usize>) {
        for which in which {
            self.put(chip, which, tiles.tile(which));
            self.kept[which] = tiles.revisions().1.get(which).copied().unwrap_or(0);
        }
    }

    /// The ground for the frame of `world`, whose `commands` begin with it: what is new in it, and over
    /// that what holds for this frame alone.
    pub fn take_frame(
        &mut self,
        (chip, commands): (&Chip, &mut CommandEncoder),
        tiles: &dyn Tiles,
        world: &World,
        most: usize,
    ) {
        let player = world.cars.get(world.view.player);
        let near = player.map_or(Vec3::default(), |car| Vec3::on_track(car.at));
        // Those would be put in twice.
        let now = |which: usize| tiles.revisions().1.get(which).copied().unwrap_or(0);
        for tile in &world.painted {
            if let Some(kept) = self.kept.get_mut(tile.which) {
                *kept = now(tile.which);
            }
        }
        let changed = self.changed(tiles, near);
        let (close, far) = changed.split_at(changed.partition_point(|(far, _)| *far < SEEN * SEEN));
        // In the rain the marks go out some seconds after the car, all along the way behind it: what is
        // that far off takes its turn, each time from where the last ones were.
        let mut far: Vec<usize> = far.iter().map(|&(_, which)| which).collect();
        far.sort_unstable();
        let had = far.partition_point(|&which| which <= self.turn);
        far.rotate_left(had);
        far.truncate(FAR_OFF);
        self.turn = far.last().copied().unwrap_or(self.turn);
        let close = close.iter().map(|&(_, which)| which).take(most);
        self.take_these(chip, tiles, close.chain(far));
        for Tile { which, pixels } in &world.painted {
            if *which < self.kept.len() {
                self.put(chip, *which, pixels.clone());
                self.kept[*which] = 0;
            }
        }
        self.send(chip, commands);
    }

    /// The tiles put in go to the chip with these `commands`; only once with the same ones.
    fn send(&mut self, chip: &Chip, commands: &mut CommandEncoder) {
        if self.sent.is_empty() {
            return;
        }
        chip.queue.write_buffer(&self.way, 0, &self.bytes);
        for (number, which) in self.sent.iter().enumerate() {
            let place = [which % self.across, which / self.across].map(|at| (at * TILE) as u32);
            for level in 0..LEVELS {
                let from = (number * BLOCK + place_of(level)) as u64;
                let at = place.map(|at| at >> level);
                let side = TILE as u32 >> level;
                let to = (&self.texture, level, at);
                chip.copy(commands, (&self.way, from, ROW as u32), to, side);
            }
        }
        self.sent.clear();
        self.bytes.clear();
    }

    /// The same by themselves.
    fn send_now(&mut self, chip: &Chip) {
        let mut commands = chip.device.create_command_encoder(&Default::default());
        self.send(chip, &mut commands);
        chip.queue.submit([commands.finish()]);
    }

    fn put(&mut self, chip: &Chip, which: usize, mut pixels: Vec<Rgba>) {
        let place = [which % self.across, which / self.across].map(|at| at * TILE);
        go_on(
            &mut pixels,
            [0, 1].map(|axis| self.track.size[axis] - place[axis]),
        );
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
        if self.sent.len() == AT_ONCE {
            self.send_now(chip);
        }
        let [r, g, b, _] = with_copies(&pixels, &mut self.bytes);
        self.sent.push(which);
        self.means[which] = light([r, g, b]);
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
    pub fn means(&self) -> &[[f32; 3]] {
        &self.means
    }
}

/// A tile's last pixels go on where the track ends in it after so many.
fn go_on(pixels: &mut [Rgba], [across, down]: [usize; 2]) {
    if across < TILE {
        for row in pixels.as_chunks_mut::<TILE>().0 {
            let last = row[across - 1];
            row[across..].fill(last);
        }
    }
    if down < TILE {
        let (track, past) = pixels.split_at_mut(down * TILE);
        for row in past.as_chunks_mut::<TILE>().0 {
            row.copy_from_slice(&track[(down - 1) * TILE..]);
        }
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
