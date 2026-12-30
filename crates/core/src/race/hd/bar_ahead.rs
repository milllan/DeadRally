//! What the original's status bar made sharp will show, made while the cars wait for the lights:
//! each place's medal on each board, which roll several at once as cars pass each other, and the
//! needle at each of its marks. The original's drawing draws them into a buffer of its own.

use deadrally_gamedata::RacePanel;

use super::super::buffer::{Buffer, HEIGHT, Layout};
use super::super::hud::{self, HudImages, Player, Shown, UnderTurbo};
use super::super::intro::HUD;
use super::Hd;
use super::moment::Piece;

/// The pictures of the medals, rolling ones too; and the gauge's marks.
const MEDALS: usize = 22;
const MARKS: usize = 162;
/// So many a tick: they take less than the track's squares did before them.
const EACH_TICK: usize = 2;

impl Hd {
    /// The next bar to make ahead, the race's with another medal on one of its boards or the needle
    /// elsewhere, once the track is made; none when there is none left.
    fn next_ahead(&mut self) -> Option<(Shown, f32)> {
        if self.panel != RacePanel::Sharp || self.making.is_some() {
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
        if step >= medals + MARKS {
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
    /// Makes some more of what the sharp bar will show, with the original's `images`.
    pub(in crate::race) fn make_bars_ahead(&mut self, images: &HudImages) {
        for _ in 0..EACH_TICK {
            let Some((shown, speed)) = self.hd.as_mut().and_then(|hd| hd.next_ahead()) else {
                return;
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
    }
}
