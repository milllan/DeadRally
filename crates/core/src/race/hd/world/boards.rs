//! The boards over a view in 3D, which has the track under them: what is laid over the picture from
//! above ([`Piece::is_over_the_view`]) painted by the same painters, but onto a picture that is
//! clear ([`super::sheer`]).

use std::ops::Range;
use std::sync::Arc;

use deadrally_gamedata::image::Palette;

use super::super::cutout::Cutout;
use super::super::field::MARGIN;
use super::super::letters::{Ink, Letters, SMALL};
use super::super::moment::{Between, Piece};
use super::super::picture::Picture;
use super::super::{HEIGHT, Hd, SCALE, Sheet, pause_box};
use super::sheer::{CELL, NOTHING, Sheer};
use crate::frame::colours;
use crate::race::hud::SMALL_ROWS;
use crate::race::intro::HUD;
use crate::race::pause;
use crate::world::{self, Area, BoardsPicture, Rgba};

/// See [`add`]: sixteen cells.
const SLACK: usize = 16 * CELL.0 * CELL.1;
/// The status bar's columns, some whole cells.
const BAR: usize = HUD * SCALE;
/// A picture stuck on a building.
pub(super) fn cutout(cutout: &Cutout, palette: &Palette) -> world::Picture {
    let picture = &cutout.picture;
    let mut sheer = Sheer::new(Picture::new(picture.width, picture.height()));
    let bands = sheer.picture.bands();
    bands.for_each(|mut band| band.paint_cutout(cutout, (0, 0), false));
    sheer.whole_picture(palette)
}

/// Picture `which` of `sheet`, which has shown, in the middle of its soft edge.
pub(super) fn small(hd: &Hd, sheet: Sheet, which: usize, palette: &Palette) -> world::Picture {
    let edge = MARGIN * SCALE;
    let (width, height) = sheet.size();
    let size = (width * SCALE + 2 * edge, height * SCALE + 2 * edge);
    let mut sheer = Sheer::new(Picture::new(size.0, size.1));
    if let Some(effect) = hd.effects[sheet.index()].get(which) {
        sheer
            .picture
            .paint_effect(effect, (edge as i32, edge as i32));
    }
    sheer.whole_picture(palette)
}

/// What a power-up gave, in the letters it has over the track.
pub(super) fn word(text: &[u8], palette: &Palette) -> world::Picture {
    // Room for the letters' dark edge.
    let edge = MARGIN as i32 * 2;
    let (width, height) = (SMALL.cell * text.len() as i32, SMALL.cell);
    let mut sheer = Sheer::new(Picture::new(
        (width + 2 * edge) as usize,
        (height + 2 * edge) as usize,
    ));
    let mut letters = Letters::default();
    letters.write(&mut sheer.picture, text, (edge, edge), SMALL, Ink::WHITE);
    sheer.whole_picture(palette)
}

impl Hd {
    /// The boards for this moment, once [`Hd::look`] has placed the view: `paint` paints a piece.
    pub(in crate::race::hd) fn paint_boards(
        &mut self,
        between: &Between,
        mut paint: impl FnMut(&mut Hd, &Piece),
    ) {
        let Some(mut own) = self.three_d.take() else {
            return;
        };
        let sheer = &mut own.boards.painted;
        let (bar, of) = (HUD * SCALE, (self.width, HEIGHT));
        // All in, the status bar stays from picture to picture.
        let stays = std::mem::replace(&mut self.bar_stays, false) && self.left == bar as i32;
        sheer.picture.left = if stays { bar } else { 0 };
        sheer.clear();
        // The painters paint into the race's picture.
        std::mem::swap(&mut self.picture, &mut sheer.picture);
        self.picture.layer.begin();
        for piece in &between.shown.pieces {
            // What a power-up gave has its place on the track, which the view alone knows.
            if !piece.is_over_the_view() || matches!(piece, Piece::Note(..)) {
                continue;
            }
            if let Piece::Told(told) = piece {
                // So none of those is in its way here.
                self.show_told(told, &[]);
                continue;
            }
            paint(self, piece);
            match piece {
                Piece::StatusBar(..) => {
                    sheer.cover(of, (0, 0), (self.left as usize, HEIGHT));
                }
                Piece::SmallBoard(..) => {
                    sheer.cover(of, (0, 0), (bar, SMALL_ROWS * SCALE));
                }
                Piece::Picture { sheet, at, .. } => {
                    let (width, height) = sheet.size();
                    let at = self.top_left(*sheet, *at, between);
                    sheer.cover(of, at, (width * SCALE, height * SCALE));
                }
                _ => {}
            }
        }
        std::mem::swap(&mut self.picture, &mut sheer.picture);
        let changed = std::mem::take(&mut self.changed);
        if stays {
            for rows in changed {
                own.boards.bar.change(rows);
            }
        } else {
            own.boards.bar.change(0..HEIGHT);
        }
        self.three_d = Some(own);
    }

    /// The boards with the pause's box over them, as [`Hd::show_box`] puts its `tiles`.
    pub(in crate::race::hd) fn box_over_boards(&mut self, tiles: &[pause::Shown]) {
        self.paint_due_boards();
        let Some(own) = &mut self.three_d else {
            return;
        };
        let Target {
            painted, under_box, ..
        } = &mut own.boards;
        under_box.picture.copy(&painted.picture);
        under_box.whole.clone_from(&painted.whole);
        for tile in tiles {
            // The box has none of the clear entry, so it hides what it covers without a word of it.
            pause_box::put(tile, &self.pause_box, &mut under_box.picture);
        }
    }
}

/// The boards of a race that shows its world: as they were painted last, and with the pause's box
/// over them.
#[derive(Clone, Debug)]
pub(super) struct Target {
    painted: Sheer,
    under_box: Sheer,
    bar: Bar,
}

/// Which rows of the status bar have changed since when: it is most of what there is to turn into
/// colours, and all in it stays from picture to picture but for a needle and a clock.
#[derive(Clone, Debug)]
struct Bar {
    /// For each row of cells a number that grows as something in it changes, from 1 up.
    rows: Vec<u32>,
    now: u32,
    /// Another one for each race, so that no other's numbers are taken for these.
    race: Arc<()>,
}

impl Bar {
    fn change(&mut self, rows: Range<usize>) {
        self.now += 1;
        let cells = rows.start / CELL.1..rows.end.div_ceil(CELL.1);
        for row in &mut self.rows[cells] {
            *row = self.now;
        }
    }
}

impl Target {
    pub(super) fn new(width: usize) -> Target {
        let sheer = || Sheer::new(Picture::beside(HUD * SCALE, width, HEIGHT));
        Target {
            painted: sheer(),
            under_box: sheer(),
            bar: Bar {
                rows: vec![1; HEIGHT.div_ceil(CELL.1)],
                now: 1,
                race: Arc::default(),
            },
        }
    }

    pub(super) fn shown<'a>(&'a self, under_box: bool, palette: &Palette) -> Boards<'a> {
        Boards {
            sheer: if under_box {
                &self.under_box
            } else {
                &self.painted
            },
            palette: colours(&palette.0),
            bar: (!under_box).then_some(&self.bar),
        }
    }
}

/// The boards over the view.
#[derive(Clone, Debug)]
pub struct Boards<'a> {
    sheer: &'a Sheer,
    palette: [Rgba; 256],
    /// None with the pause's box over them, which can lie on it.
    bar: Option<&'a Bar>,
}

impl Boards<'_> {
    /// Writes what has changed into the `kept` picture of the boards, which starts empty and is
    /// written by nobody else, and tells which parts of it those are.
    pub fn write(&self, kept: &mut BoardsPicture) -> Vec<Area> {
        let picture = &self.sheer.picture;
        let (width, height) = (picture.width, picture.height());
        let (across, down) = (width.div_ceil(CELL.0), height.div_ceil(CELL.1));
        if (kept.width, kept.height) != (width, height) {
            *kept = BoardsPicture {
                width,
                height,
                pixels: vec![[0; 4]; width * height],
                used: vec![false; across * down],
                ..BoardsPicture::default()
            };
        }
        let same = |bar: &&Bar| {
            let race = kept.race.as_ref();
            race.is_some_and(|race| Arc::ptr_eq(race, &bar.race)) && kept.palette == self.palette
        };
        let known = self.bar.filter(same).is_some();
        if !known {
            kept.bar = vec![0; down];
        }
        // Whether what the pixels are made of tells whether they are the same.
        let as_before = kept.whole == self.sheer.whole && kept.palette == self.palette;
        kept.whole.clone_from(&self.sheer.whole);
        kept.made_of.resize(width * height, NOTHING);
        kept.race = self.bar.map(|bar| Arc::clone(&bar.race));
        kept.palette.clear();
        kept.palette.extend_from_slice(&self.palette);
        let mut changed: Vec<Area> = Vec::new();
        for (row, before) in kept.used.chunks_mut(across).enumerate() {
            // The status bar's cells as they are, if nothing in them is new.
            let now = self.bar.map_or(0, |bar| bar.rows[row]);
            let stays = now > 0 && kept.bar[row] == now;
            kept.bar[row] = now;
            let first = if stays { BAR } else { 0 };
            let top = row * CELL.1;
            let mut used = vec![false; across];
            self.sheer.mark((first, top), &mut used);
            for (cell, (used, before)) in used.into_iter().zip(before).enumerate() {
                let x = cell * CELL.0;
                if x < first || !(used || *before) {
                    continue;
                }
                *before = used;
                let area = Area {
                    x,
                    y: top,
                    width: CELL.0.min(width - x),
                    height: CELL.1.min(height - top),
                };
                let mut other = false;
                for y in top..top + area.height {
                    let (mut colours, mut made_of) = ([[0; 4]; CELL.0], [[0; 4]; CELL.0]);
                    let (colours, made_of) =
                        (&mut colours[..area.width], &mut made_of[..area.width]);
                    self.sheer.made_of((x, y), made_of);
                    let before = &mut kept.made_of[y * width + x..][..area.width];
                    if as_before && *before == *made_of {
                        continue;
                    }
                    before.copy_from_slice(made_of);
                    if used {
                        self.sheer.row((x, y), &self.palette, colours);
                    }
                    let kept = &mut kept.pixels[y * width + x..][..area.width];
                    if *kept != *colours {
                        kept.copy_from_slice(colours);
                        other = true;
                    }
                }
                if other {
                    add(&mut changed, area);
                }
            }
        }
        changed
    }
}

/// `area` among the others, made one with those near it: to take one part over costs a frontend about
/// as much as to take over so many pixels ([`SLACK`]) more.
fn add(areas: &mut Vec<Area>, area: Area) {
    let mut new = area;
    while let Some(at) = areas.iter().position(|area| {
        let both = round(*area, new);
        size(both) <= size(*area) + size(new) + SLACK
    }) {
        new = round(areas.swap_remove(at), new);
    }
    areas.push(new);
}

fn size(area: Area) -> usize {
    area.width * area.height
}

/// What has both in it.
fn round(one: Area, other: Area) -> Area {
    let (x, y) = (one.x.min(other.x), one.y.min(other.y));
    Area {
        x,
        y,
        width: (one.x + one.width).max(other.x + other.width) - x,
        height: (one.y + one.height).max(other.y + other.height) - y,
    }
}
