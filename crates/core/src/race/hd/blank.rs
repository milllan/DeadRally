//! The status bar without what changes on it, put together from its [`panels`]: once with
//! everything on it lit and once with nothing.

use super::super::hud::{Shown, UnderTurbo};
use super::super::intro::HUD;
use super::letters::{BLACK, Letters};
use super::panels;
use super::picture::Picture;
use super::{HEIGHT, SCALE};

/// The rows the opponents' boards start at, and theirs.
pub(super) const BOARDS: usize = 104;
pub(super) const BOARD: usize = 32;
/// The car's picture, the original's: its size, and the part of it that is the car.
pub(super) const CAR: (usize, usize) = (64, 21);
/// Left of this column and from this row on what it is called is written over it.
pub(super) const NAMED: (usize, usize) = (34, 14);
/// A pixel of the "DAMAGE" written there that is as bright as any of it.
pub(super) const LIT: (usize, usize) = (5, 16);
pub(super) const TURBO: usize = 35;
pub(super) const WEAPONS: usize = 47;
pub(super) const TIME: i32 = 44;

/// The first of the ten entries of the driver in place `slot` on the grid.
pub(super) fn ramp(slot: usize) -> f32 {
    (15 + 10 * slot) as f32
}

/// The boards with the bars full and the opponents' strips free, "DAMAGE" in the ramp of `lit`.
pub(super) fn full(letters: &mut Letters, shown: &Shown, lit: f32) -> Picture {
    let mut picture = Picture::new(HUD * SCALE, HEIGHT);
    picture.pixels.fill(4);
    let own = ramp(shown.boards[0].slot);
    panels::instruments(&mut picture, own, 41.0);
    panels::label(&mut picture, letters, b"MPH", (24, 23), own + 5.0);
    panels::turbo_label(&mut picture, letters, own, 28);
    panels::turbo(&mut picture, TURBO as f32, true);
    if matches!(shown.instruments.under_turbo, UnderTurbo::Time(_)) {
        panels::time_label(&mut picture, letters, TIME);
    } else {
        panels::between_bars(&mut picture, 42.0);
        panels::weapons(&mut picture, WEAPONS as f32, true);
    }
    panels::player(&mut picture, letters, shown.laps.is_some());
    panels::damage_label(&mut picture, letters, (3, 66), lit);
    panels::name(&mut picture, letters, &shown.boards[0].name, (3, 2));
    if shown.laps.is_none() {
        panels::nobody(&mut picture, BOARDS as f32);
        return picture;
    }
    for place in 1..=3 {
        let top = (BOARDS + BOARD * (place - 1)) as i32;
        // A place without a car has the next driver's board, darkened.
        let board = shown.boards.get(place);
        let slot = board.map_or(place, |board| board.slot);
        panels::opponent(&mut picture, letters, top, ramp(slot));
        if let Some(board) = board {
            panels::name(&mut picture, letters, &board.name, (3, top + 2));
        } else {
            let area = [0.0, top as f32, HUD as f32, (top + BOARD as i32) as f32];
            picture.draw(area, |_| (BLACK, 0.72));
        }
    }
    picture
}

/// `full` with the bars empty and the strips covered.
pub(super) fn empty(letters: &mut Letters, shown: &Shown, full: &Picture) -> Picture {
    let mut picture = full.clone();
    panels::turbo(&mut picture, TURBO as f32, false);
    if matches!(shown.instruments.under_turbo, UnderTurbo::Weapons { .. }) {
        panels::weapons(&mut picture, WEAPONS as f32, false);
    }
    let tops = (BOARDS..).step_by(BOARD);
    for (top, board) in tops.zip(&shown.boards[1..]) {
        panels::covered(&mut picture, top as i32);
        panels::name(&mut picture, letters, &board.name, (3, top as i32 + 2));
    }
    picture
}

/// The car of one of the original's pictures of it without the frame and the name under it.
pub(super) fn car_alone(picture: &[u8]) -> Vec<u8> {
    let pixels = picture.iter().enumerate();
    let alone = pixels.map(|(at, &pixel)| {
        let (x, y) = (at % CAR.0, at / CAR.0);
        let named = (72..80).contains(&pixel) || x < NAMED.0 && y >= NAMED.1;
        let inside = (4..60).contains(&x) && (3..18).contains(&y) && !named;
        if inside { pixel } else { 4 }
    });
    alone.collect()
}
