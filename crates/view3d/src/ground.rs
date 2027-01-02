//! The track's ground on the chip: one large texture, taken over tile by tile as the core has them
//! ([`deadrally_core::world::Ground`]), and the smaller copies of each with it. The texture's fourth part
//! tells how much of a pixel is the track's own: the looks are made from that alone, however late in a race
//! they are, and leave what the race has left on it as it is.

use std::sync::Arc;

use deadrally_core::world::{Ground, Rgba, SCALE, TILE, Tile, Track3d, World};
use wgpu::{Buffer, BufferUsages, CommandEncoder, Texture, TextureFormat, TextureView};

use crate::camera::Seen;
use crate::chip::{COLOUR, Chip};
use crate::colours::{BLOCK, ROW, light, place_of, with_copies};
use crate::looks;
use crate::maths::Vec3;

/// The levels of the texture: a tile's own, and its copies down to one pixel. There are none beyond
/// that, for which tiles would have to be mixed.
const LEVELS: u32 = TILE.ilog2() + 1;
/// Of the tiles that have changed a frame takes over so many of those near the player's car, one more of
/// those, and one of the others. Near is less than so many metres away.
const NEAR: u32 = 60;
const NEAREST: usize = 6;
/// Those with a part less than so many metres away from it come with the very frame: a mark begins at its
/// wheels.
const UNDER: u32 = 5;
/// The view comes back if the last frame is so many of the race's ticks ago, a quarter of a second: all that
/// has changed meanwhile and is in sight comes with the frame, and so many more tiles with each after it.
const AWAY: f64 = 18.0;
const BEHIND: usize = 32;
/// Past its sides the track is seen as in a mirror for less than so many metres (`looks/shaders/ground.wgsl`).
const MIRRORED: f32 = 10.0;
/// A pixel one of whose colours is so far off the track's own, of 255, is all the race's: two steps of the
/// palette, for on a dark road a tire's mark is no more.
const CHANGED: u32 = 8;
/// A tile has so many squares in a row, of one of the original's pixels each, that are told to have
/// something of a picture or not.
const SQUARES: usize = TILE / SCALE;
/// So many tiles go to the chip in one go.
const AT_ONCE: usize = 64;

/// Where the view takes the ground's tiles from.
pub trait Tiles {
    /// How many are in a row, and each one's number, at least 1, that grows whenever it changes.
    fn revisions(&self) -> (usize, &[u32]);
    fn tile(&self, which: usize) -> Vec<Rgba>;
    /// The same before the race left anything on it; none if it has not.
    fn clean(&self, which: usize) -> Option<Vec<Rgba>>;
    /// That with the pictures alone that the race has left there, its craters and mines; none if it has
    /// left none.
    fn pictured(&self, which: usize) -> Option<Vec<Rgba>>;
    /// How many pictures those are.
    fn pictures(&self, which: usize) -> u32 {
        u32::from(self.pictured(which).is_some())
    }
}

impl Tiles for Ground<'_> {
    fn revisions(&self) -> (usize, &[u32]) {
        Ground::revisions(self)
    }

    fn tile(&self, which: usize) -> Vec<Rgba> {
        Ground::tile(self, which)
    }

    fn clean(&self, which: usize) -> Option<Vec<Rgba>> {
        Ground::clean(self, which)
    }

    fn pictured(&self, which: usize) -> Option<Vec<Rgba>> {
        Ground::pictured(self, which)
    }

    fn pictures(&self, which: usize) -> u32 {
        Ground::pictures(self, which)
    }
}

pub struct GroundTexture {
    /// The race it is of.
    pub track: Arc<Track3d>,
    texture: Texture,
    pub view: TextureView,
    /// Where the race has painted pictures into it, in [`SQUARES`]: they have their own colours, where a
    /// tire's mark darkens the road's.
    pictures: Texture,
    pub pictured: TextureView,
    /// The number of each tile that is on the chip; 0 for one that is not there or holds something of
    /// a single frame.
    kept: Vec<u32>,
    /// How many pictures there are in each of them.
    with: Vec<u32>,
    /// Those that hold something of the last frame alone.
    over: Vec<usize>,
    /// The race's clock in the last frame, and whether it has stood since the one before.
    ticks: Option<f64>,
    stands: bool,
    /// What had changed out of sight as the view came back, the nearest last; and whether the last frame was
    /// without something that has changed.
    behind: Vec<usize>,
    is_behind: bool,
    across: usize,
    /// Each tile's light all in all.
    means: Vec<[f32; 3]>,
    /// The last that had its turn of those near the car but not nearest to it, and of those far off.
    turns: [usize; 2],
    /// Whether each tile has been here, and how many have not.
    was: Vec<bool>,
    missing: usize,
    /// All of the ground without that, if the looks are to be made from it, until somebody takes it.
    start: Option<looks::Ground>,
    /// The tiles on their way to the chip and their bytes, all of them in one go: a way for each of their
    /// copies would take longer than all else.
    sent: Vec<usize>,
    bytes: Vec<u8>,
    way: Buffer,
}

/// From the middle of a tile to its corner.
fn half() -> Vec3 {
    Vec3::on_track([TILE as f64 / SCALE as f64 / 2.0; 2])
}

/// How far the nearest part of the tile with this `middle` is from there, in metres and squared.
fn far(middle: Vec3, from: Vec3) -> u32 {
    let (off, half) = (middle - from, half());
    let gap = [0, 2].map(|axis| (off.0[axis].abs() - half.0[axis]).max(0.0));
    (gap[0] * gap[0] + gap[1] * gap[1]) as u32
}

/// The one of these tiles whose turn it is after the `last`.
fn next(tiles: &[(u32, usize)], last: &mut usize) -> Option<usize> {
    let of = || tiles.iter().map(|&(_, which)| which);
    let next = of().filter(|which| which > last).min().or(of().min())?;
    *last = next;
    Some(next)
}

impl GroundTexture {
    /// `starts` if the looks are to be made from it.
    pub fn new(chip: &Chip, track: &Arc<Track3d>, starts: bool) -> GroundTexture {
        let tiles = track.size.map(|side| side.div_ceil(TILE));
        let size = tiles.map(|tiles| tiles * TILE);
        let texture = chip.texture(size.map(|side| side as u32), (LEVELS, COLOUR));
        let squares = tiles.map(|tiles| (tiles * SQUARES) as u32);
        // A texture nobody has put anything into is all 0.
        let pictures = chip.texture(squares, (1, TextureFormat::R8Unorm));
        let count = tiles[0] * tiles[1];
        GroundTexture {
            track: Arc::clone(track),
            view: texture.create_view(&Default::default()),
            texture,
            pictured: pictures.create_view(&Default::default()),
            pictures,
            kept: vec![0; count],
            with: vec![0; count],
            over: Vec::new(),
            ticks: None,
            stands: false,
            behind: Vec::new(),
            is_behind: false,
            across: tiles[0],
            means: vec![[0.0; 3]; count],
            turns: [0; 2],
            was: vec![false; count],
            missing: count,
            start: starts.then(|| looks::Ground {
                width: size[0],
                pixels: vec![[0; 4]; size[0] * size[1]],
            }),
            sent: Vec::new(),
            bytes: Vec::new(),
            way: chip.buffer((AT_ONCE * BLOCK) as u64, BufferUsages::COPY_SRC),
        }
    }

    /// Takes over tiles before the race shows: those that have never been here, and then those that have
    /// changed since, which is less for its first frame. At `most` so many; whether there were any. It does
    /// not have to come to an end: a race in the rain changes more than could be taken over.
    pub fn take(&mut self, chip: &Chip, tiles: &dyn Tiles, most: usize) -> bool {
        let all = 0..self.was.len();
        let mut these: Vec<usize> = all.filter(|&which| !self.was[which]).take(most).collect();
        if these.is_empty() {
            let (_, revisions) = tiles.revisions();
            let all = 0..self.kept.len();
            let changed = all.filter(|&at| revisions.get(at) != Some(&self.kept[at]));
            // They take turns, or the first would keep the others waiting.
            let last = self.turns[1];
            let (after, before): (Vec<_>, Vec<_>) = changed.partition(|&which| which > last);
            these = after.into_iter().chain(before).take(most).collect();
            self.turns[1] = these.last().copied().unwrap_or(last);
        }
        let any = !these.is_empty();
        if any {
            self.take_these(chip, tiles, these.into_iter());
            self.send_now(chip);
        }
        any
    }

    /// The tiles that are newer than those it has, those nearest to the player's car first: how far off each
    /// one's nearest part is, in metres and squared, and which.
    fn changed(&self, tiles: &dyn Tiles, world: &World) -> Vec<(u32, usize)> {
        let player = world.cars.get(world.view.player);
        let car = player.map_or(Vec3::default(), |car| Vec3::on_track(car.at));
        let (_, revisions) = tiles.revisions();
        let changed = (0..self.kept.len()).filter(|&at| revisions.get(at) != Some(&self.kept[at]));
        let mut changed: Vec<_> = changed
            .map(|which| (far(self.middle(which), car), which))
            .collect();
        changed.sort_unstable();
        changed
    }

    /// The middle of a tile on the ground.
    fn middle(&self, which: usize) -> Vec3 {
        let middle = |at: usize| (at + TILE / 2) as f64 / SCALE as f64;
        Vec3::on_track(self.place(which).map(middle))
    }

    /// Whether any of a tile is in sight, or of what is seen of it past the track's side, as in a mirror.
    fn is_seen(&self, which: usize, seen: &Seen) -> bool {
        let Vec3([x, _, z]) = self.middle(which);
        let images = |at: f32, size: f32| {
            let past = [-at, 2.0 * size - at].into_iter();
            std::iter::once(at)
                .chain(past.filter(move |&at| at > -MIRRORED && at < size + MIRRORED))
        };
        let [wide, deep] = self.track.metres();
        images(x, wide)
            .any(|x| images(z, deep).any(|z| seen.shows(Vec3::new(x, 0.0, z), half().length())))
    }

    fn take_these(&mut self, chip: &Chip, tiles: &dyn Tiles, which: impl Iterator<Item = usize>) {
        for which in which {
            let (tile, clean) = (tiles.tile(which), tiles.clean(which));
            if !self.was[which] {
                self.begin(which, clean.as_ref().unwrap_or(&tile).clone());
            }
            self.put_pictures(chip, which, (tiles.pictured(which), clean.as_deref()));
            self.put(chip, which, (tile, clean.as_deref()));
            self.kept[which] = tiles.revisions().1.get(which).copied().unwrap_or(0);
            self.with[which] = tiles.pictures(which);
        }
    }

    /// The ground for the frame of `world` as it is `seen`, whose `commands` begin with it: what is new
    /// under the player's car and what has a new picture in it, a crater or a mine, and over that what
    /// holds for this frame alone. If the view was away, all else that is in sight too.
    pub fn take_frame(
        &mut self,
        (chip, commands): (&Chip, &mut CommandEncoder),
        tiles: &dyn Tiles,
        (world, seen): (&World, &Seen),
    ) {
        let since = self.ticks.replace(world.ticks);
        let since = since.map_or(f64::MAX, |last| (world.ticks - last).abs());
        self.stands = since <= 0.0;
        let over = std::mem::take(&mut self.over);
        let changed = self.changed(tiles, world).into_iter();
        let (now, later): (Vec<_>, Vec<_>) = changed.partition(|&(far, which)| {
            let is_new = far < UNDER * UNDER || tiles.pictures(which) != self.with[which];
            // What the last frame alone had is off again too.
            let is_new = is_new || over.contains(&which);
            is_new || since > AWAY && self.is_seen(which, seen)
        });
        if since > AWAY {
            self.behind = later.into_iter().rev().map(|(_, which)| which).collect();
        }
        // Those would be put in twice.
        let painted = |which: usize| world.painted.iter().any(|tile| tile.which == which);
        let now = now.into_iter().map(|(_, which)| which);
        self.take_these(chip, tiles, now.filter(|&which| !painted(which)));
        for Tile { which, pixels } in &world.painted {
            if *which < self.kept.len() {
                let clean = tiles.clean(*which).unwrap_or_else(|| tiles.tile(*which));
                self.put_pictures(chip, *which, (tiles.pictured(*which), Some(&clean)));
                self.put(chip, *which, (pixels.clone(), Some(&clean)));
                self.kept[*which] = 0;
                self.over.push(*which);
            }
        }
        self.send(chip, commands);
    }

    /// What else is new, for the next frame. To be called while the chip is at work on this one, when there
    /// is nothing to do but to wait for it.
    pub fn take_next(&mut self, chip: &Chip, tiles: &dyn Tiles, world: &World) {
        let mut changed = self.changed(tiles, world);
        changed.retain(|(_, which)| !self.over.contains(which));
        self.is_behind = !changed.is_empty();
        let near = changed.partition_point(|(far, _)| *far < NEAR * NEAR);
        // While the race stands there is time for more.
        let (near, most) = if self.stands {
            (changed.len(), AT_ONCE)
        } else {
            (near, NEAREST)
        };
        let (near, far) = changed.split_at(near);
        let (nearest, near) = near.split_at(near.len().min(most));
        // In the rain the marks go out some seconds after the car, bit by bit all along the way behind it:
        // the others take their turn, those that may be in sight among themselves.
        let [of_near, of_far] = &mut self.turns;
        let others = [next(near, of_near), next(far, of_far)];
        let nearest = nearest.iter().map(|&(_, which)| which);
        let mut these: Vec<usize> = nearest.chain(others.into_iter().flatten()).collect();
        let behind = self
            .behind
            .split_off(self.behind.len().saturating_sub(BEHIND));
        let is_left = |which: &usize| changed.iter().any(|(_, other)| other == which);
        for which in behind.into_iter().filter(is_left) {
            if !these.contains(&which) {
                these.push(which);
            }
        }
        if !these.is_empty() {
            self.take_these(chip, tiles, these.into_iter());
            self.send_now(chip);
        }
    }

    /// Whether the last frame was without something that has changed: while the race stands another one has
    /// to be drawn for it.
    pub fn is_behind(&self) -> bool {
        self.is_behind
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

    /// Where a tile begins on the ground.
    fn place(&self, which: usize) -> [usize; 2] {
        [which % self.across, which / self.across].map(|at| at * TILE)
    }

    /// A tile that has never been here, without what the race has left on it.
    fn begin(&mut self, which: usize, mut clean: Vec<Rgba>) {
        let place = self.place(which);
        go_on(&mut clean, place, self.track.size);
        self.was[which] = true;
        self.missing -= 1;
        let Some(start) = &mut self.start else {
            return;
        };
        for (row, line) in clean.as_chunks::<TILE>().0.iter().enumerate() {
            let first = (place[1] + row) * start.width + place[0];
            if let Some(to) = start.pixels.get_mut(first..first + TILE) {
                to.copy_from_slice(line);
            }
        }
    }

    /// The `pixels` of a tile, and what it was without what the race has left on it, if it has left any.
    fn put(
        &mut self,
        chip: &Chip,
        which: usize,
        (mut pixels, clean): (Vec<Rgba>, Option<&[Rgba]>),
    ) {
        // Most of a tile is as it was.
        pixels.iter_mut().for_each(|pixel| pixel[3] = 255);
        let both = pixels.iter_mut().zip(clean.into_iter().flatten());
        for (pixel, clean) in both.filter(|(pixel, clean)| pixel[..3] != clean[..3]) {
            pixel[3] = own(pixel, clean);
        }
        go_on(&mut pixels, self.place(which), self.track.size);
        if self.sent.len() == AT_ONCE {
            self.send_now(chip);
        }
        let [r, g, b, _] = with_copies(&pixels, &mut self.bytes);
        self.sent.push(which);
        self.means[which] = light([r, g, b]);
    }

    /// How much of the texture the track takes across and down, which goes on past it to whole tiles, and
    /// the texture's own columns and rows.
    pub fn share(&self) -> [f32; 4] {
        let [wide, high] = [self.texture.width(), self.texture.height()].map(|side| side as f32);
        let [across, down] = self.track.size.map(|side| side as f32);
        [across / wide, down / high, wide, high]
    }

    /// Which of a tile's squares have something of the pictures the race has painted into it, if it has
    /// any: it was `clean`, and is `pictured` with them.
    fn put_pictures(
        &self,
        chip: &Chip,
        which: usize,
        (pictured, clean): (Option<Vec<Rgba>>, Option<&[Rgba]>),
    ) {
        let (Some(pictured), Some(clean)) = (pictured, clean) else {
            return;
        };
        let mut squares = [0; SQUARES * SQUARES];
        for (at, (pixel, clean)) in pictured.iter().zip(clean).enumerate() {
            if own(pixel, clean) < 255 {
                squares[at / TILE / SCALE * SQUARES + at % TILE / SCALE] = 255;
            }
        }
        let [x, y] = [which % self.across, which / self.across].map(|at| (at * SQUARES) as u32);
        let to = (&self.pictures, 0, [x, y, 0]);
        chip.put_bytes(to, (&squares, SQUARES as u32), 1);
    }

    /// Whether every tile has been there once.
    pub fn is_whole(&self) -> bool {
        self.missing == 0
    }

    /// All of the ground without what the race has left on it, which is there to be taken once.
    pub fn start(&mut self) -> Option<looks::Ground> {
        self.start.take()
    }

    /// Each tile's light all in all.
    pub fn means(&self) -> &[[f32; 3]] {
        &self.means
    }
}

/// The last pixels of the tile that begins at `place` go on where a track of this `size` ends in it.
fn go_on(pixels: &mut [Rgba], place: [usize; 2], size: [usize; 2]) {
    let [across, down] = [0, 1].map(|axis| size[axis] - place[axis]);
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

/// How much of a pixel, of 255, is the track's own, which was `clean` there. By its colours and not by how
/// bright it is: blood is as bright as many a road.
fn own(pixel: &Rgba, clean: &Rgba) -> u8 {
    let off = (0..3).map(|k| u32::from(pixel[k].abs_diff(clean[k])));
    255 - (off.max().unwrap_or(0) * 255 / CHANGED).min(255) as u8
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Blood on one of the roads, by its palette: both are 42 bright, and by that alone there were holes in
    /// a bloody track.
    #[test]
    fn blood_is_the_race_s_on_a_road_as_bright() {
        let (road, blood) = ([56, 40, 32, 255], [132, 20, 0, 255]);
        assert_eq!(own(&blood, &road), 0);
        assert_eq!(own(&road, &road), 255);
        // The soft side of a mark is the race's in part.
        assert!((100..200).contains(&own(&[60, 40, 32, 255], &road)));
    }

    /// A mark goes over the sides of tiles: were one of them left out whose middle is farther off, it would
    /// come in pieces.
    #[test]
    fn a_tile_is_as_near_as_its_nearest_part() {
        let (car, half) = (Vec3::new(50.0, 0.0, 40.0), half());
        let beside = |by: f32| car + Vec3::new(half.0[0] + by, 0.0, half.0[2] * 0.5);
        assert!(far(beside(3.6), car) < UNDER * UNDER);
        assert!(far(beside(5.1), car) >= UNDER * UNDER);
        assert_eq!(far(beside(-0.5), car), 0);
    }

    /// In the rain hundreds of tiles change behind the cars with every frame: each of them gets its turn,
    /// also when others come in between, and none waits for more than there are.
    #[test]
    fn every_tile_gets_its_turn() {
        let tiles = [(900, 7), (700, 2), (800, 40), (650, 13)];
        let mut last = 0;
        let mut turns = |tiles: &[(u32, usize)], count: usize| -> Vec<usize> {
            (0..count).filter_map(|_| next(tiles, &mut last)).collect()
        };
        assert_eq!(turns(&tiles, 5), [2, 7, 13, 40, 2]);
        assert_eq!(turns(&tiles[..2], 3), [7, 2, 7]);
        assert!(turns(&[], 1).is_empty());
    }
}
