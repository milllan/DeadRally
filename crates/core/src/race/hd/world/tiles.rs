//! The ground as a view in 3D keeps it: in tiles, each with a number that grows whenever something
//! in it changes. A view asks for those that are newer than what it has, so it needs no history: one
//! that comes in the middle of a race, or has lost all it had, has every tile to ask for and is no
//! special case.

use std::collections::BTreeMap;

use deadrally_gamedata::image::Palette;

use super::super::SCALE;
use super::super::field::MARGIN;
use super::super::moment::Paint;
use super::super::picture::Picture;
use crate::Frame;
use crate::share::Helping;
use crate::world::{Rgba, TILE, Tile};

/// A place's top left on the ground, and the width and height from there.
pub(in crate::race::hd) type Area = ((i32, i32), (usize, usize));

#[derive(Clone, Debug)]
pub(in crate::race::hd) struct Tiles {
    /// How many there are in a row and in all, and each one's number, from 1 up.
    across: usize,
    revisions: Vec<u32>,
    now: u32,
}

/// The tiles that something has been painted into for good, as they were before that: a view that comes
/// late in a race can tell the track from what the race has left on it. And those with a picture in them, a
/// crater or a mine, as they would be with nothing else of the race's: it can tell that from the marks.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::race::hd) struct Clean {
    tiles: BTreeMap<usize, Picture>,
    /// With how many pictures there have been.
    pictured: BTreeMap<usize, (Picture, u32)>,
}

impl Clean {
    /// Something is about to be painted into this `area` of `ground`, whose tiles are all made.
    pub(in crate::race::hd) fn keep(&mut self, ground: &Picture, area: Area) {
        let size = [ground.width, ground.height()].map(|side| side.div_ceil(TILE));
        for which in tiles_of(area, size) {
            let tile = || taken(ground, which, size[0]);
            self.tiles.entry(which).or_insert_with(tile);
        }
    }

    /// `put` puts a picture into this `area` of a ground so wide and high, whose tiles are kept: into a
    /// picture of it whose top left is at a place of the ground.
    pub(in crate::race::hd) fn paint(
        &mut self,
        (area, size): (Area, [usize; 2]),
        put: impl Fn(&mut Picture, (i32, i32)),
    ) {
        let size = size.map(|side| side.div_ceil(TILE));
        for which in tiles_of(area, size) {
            if let Some(clean) = self.tiles.get(&which) {
                let tile = self.pictured.entry(which);
                let (tile, count) = tile.or_insert_with(|| (clean.clone(), 0));
                let corner = [which % size[0], which / size[0]].map(|at| (at * TILE) as i32);
                put(tile, corner.into());
                *count += 1;
            }
        }
    }
}

/// `area` with all of each tile it has a part of.
pub(in crate::race::hd) fn whole_tiles(((left, top), (width, height)): Area) -> Area {
    let side = TILE as i32;
    let first = [left, top].map(|from| from.div_euclid(side) * side);
    let end = [left + width as i32, top + height as i32];
    let size = [0, 1].map(|axis| (end[axis] - first[axis]).max(0) as usize);
    let [across, down] = size.map(|size| size.next_multiple_of(TILE));
    ((first[0], first[1]), (across, down))
}

/// Which tiles have a part of `area`, where so many are in a row and in a column.
fn tiles_of(
    ((left, top), (width, height)): Area,
    [across, down]: [usize; 2],
) -> impl Iterator<Item = usize> + use<> {
    let tiles = |from: i32, size: usize, count: usize| {
        let first = usize::try_from(from).unwrap_or(0) / TILE;
        let end = usize::try_from(from + size as i32).unwrap_or(0);
        first..end.div_ceil(TILE).min(count)
    };
    let columns = tiles(left, width, across);
    tiles(top, height, down).flat_map(move |y| columns.clone().map(move |x| y * across + x))
}

/// Tile `which` of a `ground` with so many in a row.
fn taken(ground: &Picture, which: usize, across: usize) -> Picture {
    let mut tile = Picture::new(TILE, TILE);
    let place = (which % across * TILE, which / across * TILE);
    // Too little for helpers to be worth their while.
    tile.show_track(ground, (place, 0), &Helping::default());
    tile
}

/// What of the ground `what` can change.
pub(in crate::race::hd) fn area(what: &Paint) -> Area {
    match what {
        Paint::Mark { step, .. } => step.area(),
        Paint::Picture { sheet, at, .. } => {
            let (edge, side) = (MARGIN * SCALE, (sheet.size().0 + 2 * MARGIN) * SCALE);
            ((at.0 - edge as i32, at.1 - edge as i32), (side, side))
        }
    }
}

impl Tiles {
    /// All of them as good as new.
    pub(super) fn new(ground: &Picture) -> Tiles {
        let across = ground.width.div_ceil(TILE);
        Tiles {
            across,
            revisions: vec![1; across * ground.height().div_ceil(TILE)],
            now: 1,
        }
    }

    /// Those that have a part of `area`.
    fn of(&self, area: Area) -> impl Iterator<Item = usize> + use<> {
        tiles_of(area, [self.across, self.revisions.len() / self.across])
    }

    /// Something in `area` has changed.
    pub(in crate::race::hd) fn touch(&mut self, area: Area) {
        self.now += 1;
        for tile in self.of(area) {
            self.revisions[tile] = self.now;
        }
    }

    /// The tiles of `ground` that `painted` changes, with that in them as `put` puts it into a
    /// picture whose top left is at a place of the ground: as the painter from above has it.
    pub(super) fn painted<'a>(
        &self,
        painted: impl Iterator<Item = &'a Paint>,
        put: impl Fn(&Paint, &mut Picture, (i32, i32)),
        (ground, palette): (&Picture, &Palette),
    ) -> Vec<Tile> {
        let mut all: Vec<(usize, Picture)> = Vec::new();
        for what in painted {
            for which in self.of(area(what)) {
                let known = all.iter().position(|(tile, _)| *tile == which);
                let at = known.unwrap_or_else(|| {
                    all.push((which, taken(ground, which, self.across)));
                    all.len() - 1
                });
                let (x, y) = self.place(which);
                put(what, &mut all[at].1, (x as i32, y as i32));
            }
        }
        let tiles = all.into_iter().map(|(which, picture)| Tile {
            which,
            pixels: colours(&picture, palette),
        });
        tiles.collect()
    }

    /// Where tile `which` begins on the ground.
    fn place(&self, which: usize) -> (usize, usize) {
        (which % self.across * TILE, which / self.across * TILE)
    }
}

/// A tile's colours, worked out as a frame's are.
fn colours(picture: &Picture, palette: &Palette) -> Vec<Rgba> {
    let frame = Frame {
        width: TILE as u32,
        height: TILE as u32,
        pixels: &picture.pixels,
        palette: &palette.0,
        aspect: (1, 1),
        layer: Some(&picture.layer).filter(|layer| !layer.is_empty()),
        painting: None,
        film: None,
        sides: None,
    };
    let mut bytes = vec![0; TILE * TILE * 4];
    frame.write_rgba(&mut bytes);
    bytes.as_chunks::<4>().0.to_vec()
}

/// The track's ground with all that has been painted into it for good ([`crate::world::World::painted`]
/// has the rest).
#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    ground: &'a Picture,
    clean: &'a Clean,
    palette: &'a Palette,
    tiles: &'a Tiles,
}

impl<'a> Ground<'a> {
    pub(super) fn new(
        (ground, clean): (&'a Picture, &'a Clean),
        palette: &'a Palette,
        tiles: &'a Tiles,
    ) -> Ground<'a> {
        Ground {
            ground,
            clean,
            palette,
            tiles,
        }
    }

    /// How many tiles are in a row, and each tile's number, row by row: it is at least 1 and grows
    /// whenever something in the tile changes.
    #[must_use]
    pub fn revisions(&self) -> (usize, &'a [u32]) {
        (self.tiles.across, &self.tiles.revisions)
    }

    /// Tile `which` as it is now: [`TILE`] rows of as many pixels. Past the track's sides it is black.
    #[must_use]
    pub fn tile(&self, which: usize) -> Vec<Rgba> {
        colours(&taken(self.ground, which, self.tiles.across), self.palette)
    }

    /// The same as it was before the race painted anything into it; none if it has not.
    #[must_use]
    pub fn clean(&self, which: usize) -> Option<Vec<Rgba>> {
        let tile = self.clean.tiles.get(&which)?;
        Some(colours(tile, self.palette))
    }

    /// The same with the pictures alone that the race has painted into it, its craters and mines, and not
    /// the tires' marks; none if there are no pictures in it.
    #[must_use]
    pub fn pictured(&self, which: usize) -> Option<Vec<Rgba>> {
        let (tile, _) = self.clean.pictured.get(&which)?;
        Some(colours(tile, self.palette))
    }

    /// How many pictures the race has painted into it so far.
    #[must_use]
    pub fn pictures(&self, which: usize) -> u32 {
        let tile = self.clean.pictured.get(&which);
        tile.map_or(0, |&(_, count)| count)
    }
}
