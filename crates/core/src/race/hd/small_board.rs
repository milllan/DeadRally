//! The HD race's small board, over the view while the status bar is away: the status bar's bars
//! and the damage, as the original's.

use super::super::hud::{Instruments, UnderTurbo};
use super::super::intro::HUD;
use super::SCALE;
use super::blank::ramp;
use super::figures;
use super::letters::Letters;
use super::panels;
use super::picture::Picture;
use super::shapes::{frame, inside};
use super::status_bar::Moving;

const WIDTH: usize = HUD * SCALE;
const HEIGHT: usize = 32 * SCALE;
const TURBO: usize = 7;
const WEAPONS: usize = 19;

#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    full: Picture,
    empty: Picture,
    picture: Picture,
    shown: (Instruments, Moving),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct SmallBoard {
    /// The player's place on the grid, whose colours it has.
    slot: usize,
    drawn: Option<Box<Drawn>>,
}

impl SmallBoard {
    pub(super) fn set_slot(&mut self, slot: usize) {
        self.slot = slot;
    }

    fn board(&self, letters: &mut Letters, weapons: bool, full: bool) -> Picture {
        let mut picture = Picture::new(WIDTH, HEIGHT);
        picture.pixels.fill(4);
        let own = ramp(self.slot);
        let area = [0.0, 0.0, 63.7, 13.0];
        picture.draw(area, |at| {
            let down = 1.0 - at.1 / 9.0;
            (
                own + 2.4 * down.max(0.0),
                inside(frame(at, area, 14.0)) * down.clamp(0.0, 1.0),
            )
        });
        panels::turbo_label(&mut picture, letters, own, 1);
        panels::turbo(&mut picture, TURBO as f32, full);
        panels::raised(
            &mut picture,
            [0.0, 22.0, 63.7, 32.0],
            (7.2, 5.8),
            (14.0, 10.0),
        );
        if weapons {
            panels::between_bars(&mut picture, 14.0);
            panels::weapons(&mut picture, WEAPONS as f32, full);
        } else {
            panels::time_label(&mut picture, letters, 16);
        }
        // Red here for every car.
        panels::damage_label(&mut picture, letters, (3, 26), 76.0);
        picture
    }

    /// The small board showing `shown`, its bars as `moving` has them.
    pub(super) fn draw(
        &mut self,
        letters: &mut Letters,
        shown: &Instruments,
        moving: Moving,
    ) -> &Picture {
        let weapons = matches!(shown.under_turbo, UnderTurbo::Weapons { .. });
        let known = self.drawn.take();
        let fresh = known.is_none();
        let mut drawn = known.unwrap_or_else(|| {
            let full = self.board(letters, weapons, true);
            Box::new(Drawn {
                empty: self.board(letters, weapons, false),
                picture: full.clone(),
                full,
                shown: (*shown, moving),
            })
        });
        if fresh || drawn.shown != (*shown, moving) {
            update(letters, &mut drawn, shown, moving);
        }
        &self.drawn.insert(drawn).picture
    }
}

fn update(letters: &mut Letters, drawn: &mut Drawn, shown: &Instruments, moving: Moving) {
    let Drawn {
        full,
        empty,
        picture,
        shown: before,
    } = drawn;
    *before = (*shown, moving);
    picture.take_from(full, (0..WIDTH, 0..HEIGHT));
    for (row, rows, columns) in [(TURBO, 6, moving.turbo), (WEAPONS, 3, moving.weapons)] {
        if row == WEAPONS && matches!(shown.under_turbo, UnderTurbo::Time(_)) {
            continue;
        }
        let end = ((4.0 + columns) * SCALE as f32).round() as usize;
        let rows = row * SCALE..(row + rows) * SCALE;
        picture.take_from(empty, (end.min(WIDTH)..WIDTH, rows));
    }
    match shown.under_turbo {
        UnderTurbo::Weapons { mines, .. } => figures::mines(picture, mines, 13),
        UnderTurbo::Time(shown) => figures::time(picture, letters, shown, 16),
    }
    figures::damage(picture, letters, shown.damage, 56, 22);
}
