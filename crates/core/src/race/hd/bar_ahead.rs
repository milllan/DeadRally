//! What an HD race will show, made a little in each tick, and in which order. Of the original's
//! status bar made sharp, while the cars wait for the lights: each place's medal on each board,
//! which roll several at once as cars pass each other, and the needle at each of its marks. The
//! original's drawing draws them into a buffer of its own.

use deadrally_gamedata::RacePanel;

use super::super::buffer::{Buffer, HEIGHT, Layout};
use super::super::hud::{self, HudImages, Player, Shown, UnderTurbo};
use super::super::intro::HUD;
use super::Hd;
use super::moment::Piece;

/// The pictures of the medals, rolling ones too; and the gauge's marks.
const MEDALS: usize = 22;
const MARKS: usize = 162;
/// So many of each a tick: they take about as long as a tick's share of the track.
const MEDALS_A_TICK: usize = 2;
const MARKS_A_TICK: usize = 6;

impl Hd {
    /// The next bar to make ahead, the race's with another medal on one of its boards or, `marks`,
    /// the needle elsewhere; none when there is none left.
    fn next_ahead(&mut self, marks: bool) -> Option<(Shown, f32)> {
        if self.panel != RacePanel::Sharp {
            return None;
        }
        let mut shown = self.next.pieces.iter().find_map(|piece| match piece {
            Piece::StatusBar(shown, _) => Some(shown.clone()),
            _ => None,
        })?;
        let step = self.bars_ahead;
        let boards = shown.boards.len();
        // A practice has no places.
        let medals = shown.laps.map_or(0, |_| MEDALS * boards);
        if step >= if marks { medals + MARKS } else { medals } {
            return None;
        }
        self.bars_ahead += 1;
        if step < medals {
            shown.boards[step % boards].medal = step / boards;
        }
        let mark = step.saturating_sub(medals) as f32;
        Some((shown, (mark + 0.5) / MARKS as f32))
    }
}

impl Buffer {
    /// A tick's share made of what the HD picture will show, if there is any left: of one thing
    /// only, or the tick would take too long, and first of what shows first. The bars only while
    /// the cars are `waiting` for the lights; they are drawn with the original's `images`.
    pub(in crate::race) fn make_some(&mut self, images: &HudImages, waiting: bool) {
        let Some(hd) = &mut self.hd else {
            return;
        };
        if hd.make_wanted() || hd.make_near() || hd.slick && hd.slick_look.make_soon() {
            return;
        }
        if waiting && self.make_bars(images, false) {
            return;
        }
        let far = self.hd.as_mut().is_some_and(|hd| hd.make_far());
        if far || waiting && self.make_bars(images, true) {
            return;
        }
        if let Some(hd) = self.hd.as_ref().filter(|hd| hd.slick) {
            hd.slick_look.make_fire();
        }
    }

    /// Some more made of what the sharp bar will show, its medals or, `marks`, the needle; whether
    /// there was any left.
    fn make_bars(&mut self, images: &HudImages, marks: bool) -> bool {
        for made in 0..if marks { MARKS_A_TICK } else { MEDALS_A_TICK } {
            let next = self.hd.as_mut().and_then(|hd| hd.next_ahead(marks));
            let Some((shown, speed)) = next else {
                return made > 0;
            };
            let mines = match shown.instruments.under_turbo {
                UnderTurbo::Weapons { mines, .. } => Some(mines),
                UnderTurbo::Time(_) => None,
            };
            // On the grid the bars are full.
            const FULL: i32 = 102_400;
            let player = Player {
                speed,
                engine: 1.0,
                weapons: mines.is_some(),
                weapons_bar: FULL,
                turbo_bar: FULL,
                mines: mines.unwrap_or(0),
                time: 0,
            };
            let mut buffer = Buffer::new(Layout::ORIGINAL);
            hud::draw(
                &mut buffer,
                images,
                HUD as i64,
                shown.boards,
                &player,
                shown.laps,
            );
            let pixels = buffer.top_part(0, (HUD, HEIGHT));
            if let Some(hd) = &mut self.hd {
                hd.original_boards.make_ahead(&pixels);
            }
        }
        true
    }
}
