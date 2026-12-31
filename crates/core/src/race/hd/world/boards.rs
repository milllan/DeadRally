//! The boards over a view in 3D, which has the track under them: what is laid over the picture from
//! above ([`Piece::is_over_the_view`]) painted by the same painters, but onto a picture that is
//! clear. Clear is an entry of the palette that no board has, [`CLEAR`]; the painters mix a letter's
//! soft edge with what is under it, so a pixel can be partly that, and is see-through by as much.
//! What is opaque whatever its entries, the status bar and the start's lamps, is remembered as such.

use std::ops::Range;
use std::sync::Arc;

use deadrally_gamedata::image::Palette;

use super::super::cutout::Cutout;
use super::super::field::MARGIN;
use super::super::letters::{Ink, Letters, SMALL};
use super::super::moment::{Between, Piece};
use super::super::picture::Picture;
use super::super::{HEIGHT, Hd, SCALE, Sheet, pause_box};
use crate::frame::colours;
use crate::race::hud::SMALL_ROWS;
use crate::race::intro::HUD;
use crate::race::pause;
use crate::world::{self, Area, BoardsPicture, Rgba};

const CLEAR: u8 = 255;
/// The status bar's columns, some whole cells.
const BAR: usize = HUD * SCALE;
/// The cells the boards are looked at in.
const CELL: (usize, usize) = (64, 32);

/// A picture that is clear but for what is painted on it, and the parts that are not clear anywhere.
#[derive(Clone, Debug)]
struct Sheer {
    picture: Picture,
    whole: Vec<Area>,
}

impl Sheer {
    fn new(mut picture: Picture) -> Sheer {
        picture.pixels.fill(CLEAR);
        Sheer {
            picture,
            whole: Vec::new(),
        }
    }

    /// Clear again from its picture's first column on.
    fn clear(&mut self) {
        let Picture {
            width,
            left,
            pixels,
            layer,
        } = &mut self.picture;
        for (y, row) in pixels.chunks_mut(*width).enumerate() {
            row[*left..].fill(CLEAR);
            layer.cover(y, *left..*width);
        }
        self.whole.clear();
    }

    /// Nothing at all shows through from (`x`, `y`) on, so far as that is in the picture.
    fn cover(&mut self, (x, y): (i32, i32), size: (usize, usize)) {
        let of = (self.picture.width, self.picture.height());
        self.cover_of(of, (x, y), size);
    }

    /// The same while its picture, `of` this size, is lent to the painters.
    fn cover_of(
        &mut self,
        of: (usize, usize),
        (x, y): (i32, i32),
        (width, height): (usize, usize),
    ) {
        let part = |at: i32, size: usize, most: usize| {
            let inside = |at: i32| usize::try_from(at).unwrap_or(0).min(most);
            (inside(at), inside(at + size as i32))
        };
        let (left, right) = part(x, width, of.0);
        let (top, foot) = part(y, height, of.1);
        if left < right && top < foot {
            self.whole.push(Area {
                x: left,
                y: top,
                width: right - left,
                height: foot - top,
            });
        }
    }

    /// Whether row `y` is opaque from column `x` on for `width` columns.
    fn is_whole(&self, (x, y): (usize, usize), width: usize) -> bool {
        self.whole.iter().any(|area| {
            (area.y..area.y + area.height).contains(&y)
                && area.x <= x
                && x + width <= area.x + area.width
        })
    }

    /// Whether an opaque part has something of this row from column `x` on for `width` columns.
    fn is_partly_whole(&self, (x, y): (usize, usize), width: usize) -> bool {
        self.whole.iter().any(|area| {
            (area.y..area.y + area.height).contains(&y)
                && area.x < x + width
                && x < area.x + area.width
        })
    }

    /// Marks in `used` which cells of a row of them have something, from column `first` on; `top` is
    /// their first row of pixels.
    fn mark(&self, (first, top): (usize, usize), used: &mut [bool]) {
        let width = self.picture.width;
        let rows = top..(top + CELL.1).min(self.picture.height());
        for area in &self.whole {
            if area.y < rows.end && rows.start < area.y + area.height {
                let cells = area.x.max(first) / CELL.0..(area.x + area.width).div_ceil(CELL.0);
                for cell in cells {
                    used[cell] = true;
                }
            }
        }
        for y in rows {
            let row = &self.picture.pixels[y * width..][..width];
            for (cell, used) in used.iter_mut().enumerate().skip(first / CELL.0) {
                let columns = cell * CELL.0..((cell + 1) * CELL.0).min(width);
                // All of them compared, which the compiler does many at a time.
                let other = |sum: u8, &pixel: &u8| sum | (pixel ^ CLEAR);
                *used |= row[columns].iter().fold(0, other) != 0;
            }
            for (at, line) in self.picture.layer.parts(y, first..width) {
                used[at / CELL.0] |= line.iter().any(|&over| over != [0; 3]);
            }
        }
    }

    /// The colours of these `out` pixels from (`x`, `y`) on.
    fn row(&self, (x, y): (usize, usize), palette: &[Rgba; 256], out: &mut [Rgba]) {
        let columns = x..x + out.len();
        let row = &self.picture.pixels[y * self.picture.width..][columns.clone()];
        let all = self.is_whole((x, y), out.len());
        // An opaque part may end within them.
        let some = !all && self.is_partly_whole((x, y), out.len());
        let covered = |at: usize| all || some && self.is_whole((at, y), 1);
        for (at, (out, &pixel)) in (x..).zip(out.iter_mut().zip(row)) {
            *out = if pixel != CLEAR || covered(at) {
                palette[usize::from(pixel)]
            } else {
                [0; 4]
            };
        }
        for (first, line) in self.picture.layer.parts(y, columns) {
            for (at, &over) in (first..).zip(line) {
                if over != [0; 3] {
                    out[at - x] = mixed(row[at - x], over, covered(at), palette);
                }
            }
        }
    }
}

/// The colour of a pixel of entry `under` with a light of another entry over it, and how much of it
/// there is.
fn mixed(under: u8, [over, light, hides]: [u8; 3], covered: bool, palette: &[Rgba; 256]) -> Rgba {
    let [base, add] = [under, over].map(|entry| palette[usize::from(entry)]);
    let clear = |entry: u8| entry == CLEAR && !covered;
    match (clear(under), clear(over)) {
        (false, false) => {
            let (left, light) = (255 - u32::from(hides), u32::from(light));
            let sum = |k: usize| u32::from(base[k]) * left + u32::from(add[k]) * light + 127;
            let [r, g, b] = [0, 1, 2].map(|k| (sum(k) / 255).min(255) as u8);
            [r, g, b, 255]
        }
        // What is clear has neither colour nor weight.
        (false, true) => [base[0], base[1], base[2], 255 - hides],
        (true, false) if light == hides => [add[0], add[1], add[2], hides],
        (true, false) if hides > 0 => {
            let part = |c: u8| (u32::from(c) * u32::from(light) / u32::from(hides)).min(255) as u8;
            [part(add[0]), part(add[1]), part(add[2]), hides]
        }
        _ => [0; 4],
    }
}

impl Sheer {
    /// All of it.
    fn whole_picture(&self, palette: &Palette) -> world::Picture {
        let (width, height) = (self.picture.width, self.picture.height());
        let palette = colours(&palette.0);
        let mut pixels = vec![[0; 4]; width * height];
        for (y, row) in pixels.chunks_mut(width.max(1)).enumerate() {
            self.row((0, y), &palette, row);
        }
        world::Picture {
            width,
            height,
            pixels,
        }
    }
}

/// A picture stuck on a building.
pub(super) fn cutout(cutout: &Cutout, palette: &Palette) -> world::Picture {
    let picture = &cutout.picture;
    let mut sheer = Sheer::new(Picture::new(picture.width, picture.height()));
    sheer.picture.paint_cutout(cutout, (0, 0), false);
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
            paint(self, piece);
            match piece {
                Piece::StatusBar(..) => {
                    sheer.cover_of(of, (0, 0), (self.left as usize, HEIGHT));
                }
                Piece::SmallBoard(..) => {
                    sheer.cover_of(of, (0, 0), (bar, SMALL_ROWS * SCALE));
                }
                Piece::Picture { sheet, at, .. } => {
                    let (width, height) = sheet.size();
                    let at = self.top_left(*sheet, *at, between);
                    sheer.cover_of(of, at, (width * SCALE, height * SCALE));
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
        let Some(own) = &mut self.three_d else {
            return;
        };
        let Target {
            painted, under_box, ..
        } = &mut own.boards;
        under_box.picture.copy(&painted.picture);
        under_box.whole.clone_from(&painted.whole);
        for tile in tiles {
            let at = pause_box::put(tile, &self.pause_box, &mut under_box.picture);
            under_box.cover(at, (pause_box::SIDE, pause_box::SIDE));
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
                    let mut colours = [[0; 4]; CELL.0];
                    let colours = &mut colours[..area.width];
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

/// `area` among the others, made one with those it goes on from: first the one at its left, and once a
/// row is whole with the row above.
fn add(areas: &mut Vec<Area>, area: Area) {
    match areas.last_mut() {
        Some(last)
            if (last.y, last.height) == (area.y, area.height) && last.x + last.width == area.x =>
        {
            last.width += area.width;
        }
        _ => areas.push(area),
    }
    if let [.., above, last] = areas.as_mut_slice()
        && (above.x, above.width) == (last.x, last.width)
        && above.y + above.height == last.y
    {
        above.height += last.height;
        areas.pop();
    }
}
