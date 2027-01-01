//! The pause's box in an HD race: DeadRally's own frame, chequers and "DEATH RALLY", with the
//! box's lines where the original writes them.

use std::sync::OnceLock;

use super::super::pause::{self, BOX_HEIGHT, BOX_WIDTH};
use super::letters::{BLACK, Ink, LOGO, Letters, SMALL, at};
use super::picture::Picture;
use super::shapes::{ACROSS, DOWN, blend, frame, inside};
use super::{SCALE, TIMES};
use crate::trig::sin;

/// The first line's row and column, and the rows from one to the next (0x40650C).
const FIRST: (i32, i32) = (6, 6);
const LINE: i32 = 8;

/// The box without its lines, the same in every race: it takes as long as a few ticks, so it is
/// drawn once for all, and best before the first ([`super::ahead_of_races`]).
pub(super) fn empty() -> &'static Picture {
    static EMPTY: OnceLock<Picture> = OnceLock::new();
    EMPTY.get_or_init(draw_empty)
}

fn draw_empty() -> Picture {
    let letters = &mut Letters::default();
    let mut picture = Picture::new(BOX_WIDTH * SCALE, BOX_HEIGHT * SCALE);
    let (width, height) = (BOX_WIDTH as f32, BOX_HEIGHT as f32);
    let all = [0.0, 0.0, width, height];
    let rim = [0.0, 0.0, width - 1.0, height - 1.0];
    let wave = |at: f32| sin(f64::from(at)) as f32;
    picture.draw(all, |(x, y)| {
        let across = (x + 3.0 * wave(y * 0.06 + 1.0)) / 8.0;
        let down = (y + 3.0 * wave(x * 0.03)) / 8.0;
        // How far from the nearest line between two squares, less than 0 in every other one.
        let off = |at: f32, size: f32| {
            let at = at.rem_euclid(2.0);
            let near = at.min(2.0 - at).min((at - 1.0).abs()) * 8.0 * size;
            if at < 1.0 { near } else { -near }
        };
        let (a, b) = (off(across, ACROSS), off(down, DOWN));
        let light = if (a < 0.0) == (b < 0.0) { 1.0 } else { -1.0 };
        let dark = inside(light * a.abs().min(b.abs()));
        (blend(blend(6.0, 5.2, y / height), BLACK, dark), 1.0)
    });
    picture.draw(all, |at| {
        let distance = frame(at, rim, 10.0);
        let line = inside(-distance - 26.0);
        let lit = at.0 < 3.0 && at.1 < height - 3.0 || at.1 < 3.0;
        let far = (at.0 / width).max(at.1 / height);
        let colour = if lit { blend(9.6, 6.6, far) } else { 6.0 };
        let colour = if distance > 0.0 { BLACK } else { colour };
        (colour, line)
    });
    let ink = Ink {
        top: 8.6,
        foot: 7.6,
        edge: 1.0,
        by: 1.0,
    };
    letters.write(&mut picture, b"DEATH", at(37, 10), LOGO, ink);
    letters.write(&mut picture, b"RALLY", at(37, 39), LOGO, ink);
    picture
}

/// The square `tile` of the box in its place on `to`.
pub(super) fn put(tile: &pause::Shown, of: &Picture, to: &mut Picture) {
    const SIDE: usize = pause::TILE * SCALE;
    // To the nearest, as the original: a landed tile is a little off its place.
    let at = |at: i32| ((i64::from(at) * i64::from(TIMES) + 0x8000) >> 16) as i32;
    let at = (at(tile.x), at(tile.y));
    let from = (tile.column * SCALE, tile.row * SCALE);
    to.paint_part((of, from, (SIDE, SIDE)), at);
}

/// `lines` written into the box.
pub(super) fn write(picture: &mut Picture, letters: &mut Letters, lines: &[Vec<u8>]) {
    for (row, line) in (0..).map(|line| FIRST.1 + LINE * line).zip(lines) {
        letters.write(picture, line, at(FIRST.0, row), SMALL, Ink::WHITE);
    }
}
