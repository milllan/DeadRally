//! What is at stake, in the menus of an HD game (docs/design/2026-12-31-stakes-design.md): on the
//! sign-up the points of each race and how far the campaign is. All of it from the numbers the game
//! itself goes by, in the original's letters.

use deadrally_gamedata::text::GAP;

use super::Menu;
use super::draw::{PANEL_TEXT, Panel};
use super::results::POINTS;
use super::sign_up::COLUMN;
use crate::campaign::Racer;
use crate::canvas::{Canvas, at};

/// The races' points stand between the upper corners of the boxes for their entries, as far above
/// the first entry as that is above the second; the boxes' first column and their width to the
/// line at their right.
const POINTS_Y: usize = 258;
const BOX: (usize, usize) = (22, 146);
/// The columns of a line of the shop's text: what a word on missing money clears.
const DEAL_WIDTH: usize = 346;

impl Menu {
    /// Shows it from now on or not ([`crate::Game::set_stakes`]).
    pub(crate) fn set_stakes(&mut self, on: bool) {
        self.stakes = on;
    }

    /// Whether it shows: in an HD game alone.
    pub(super) fn shows_stakes(&self) -> bool {
        self.stakes && self.has_hd_extras()
    }

    /// The bottom panel as the sign-up has it: its first line, which has nothing or the last one's
    /// word once more, free for where the campaign stands.
    pub(super) fn sign_up_panel(&self) -> Panel {
        if self.shows_stakes() {
            self.panel.without_the_first_line()
        } else {
            self.panel.clone()
        }
    }

    /// The sign-up's: over the entries of each race the points of its first three places, as the
    /// results write them; and where the campaign stands, on the panel's first line.
    pub(super) fn draw_sign_up_stakes(&self, canvas: &mut Canvas) {
        if !self.shows_stakes() {
            return;
        }
        let medium = &self.graphics.medium;
        for (race, [first, second, third]) in POINTS.into_iter().enumerate() {
            let text = format!("+{first} +{second} +{third}").into_bytes();
            let left = BOX.0 + COLUMN * race;
            let middle = left + BOX.1.saturating_sub(medium.width(&text)) / 2;
            medium.draw(canvas, &text, at(middle, POINTS_Y));
        }
        let (x, y) = PANEL_TEXT;
        self.graphics
            .write_text(canvas, self.standing().as_bytes(), at(x, y));
    }

    /// The place on the grid of the driver the hitman pays for, for the race's boards to mark, as
    /// the books look for them after it; none without such a deal.
    pub(super) fn contract_to_show(&self) -> Option<usize> {
        let campaign = &self.campaign;
        let hunted = |racer: &Racer| racer.driver == campaign.hit_victim;
        let marks = self.shows_stakes() && campaign.hit > 0;
        marks.then(|| campaign.racers.iter().rposition(hunted))?
    }

    /// What the car in the shop's box costs the player: what the dealer gives for their own, what is
    /// then to pay or comes back, and the money after it or what is missing. For the last line of
    /// the car's text, which the original leaves empty.
    pub(super) fn car_deal(&self, car: usize) -> Vec<u8> {
        let refund = self.refund();
        let due = self.due_for(car);
        let left = i64::from(self.campaign.player().money) - i64::from(due);
        let deal = if due < 0 {
            format!("[${}{{ back", due.unsigned_abs())
        } else {
            format!("pay [${due}{{")
        };
        let rest = if left < 0 { "short" } else { "left" };
        let text = format!("Refund [${refund}{{, {deal}, {rest} [${}{{", left.abs());
        self.fitted(&text, DEAL_WIDTH)
    }

    /// `text`, for the small letters, with its words closer together where it would be wider.
    fn fitted(&self, text: &str, width: usize) -> Vec<u8> {
        let small = &self.graphics.small[1];
        let shown: Vec<u8> = text.bytes().filter(|c| !b"[{".contains(c)).collect();
        let over = small.width(&shown).saturating_sub(width);
        let spaces = shown.iter().filter(|&&c| c == b' ').count().max(1);
        let between = small.width(b" ").saturating_sub(over.div_ceil(spaces));
        if over == 0 {
            return text.into();
        }
        let words: Vec<&[u8]> = text.as_bytes().split(|&c| c == b' ').collect();
        words.join(&vec![GAP; between][..])
    }

    /// Which race of the campaign comes, counted as the Hall of Fame counts them; how many points
    /// the player is behind; and the fewest races they have won a campaign of this difficulty in,
    /// if they have.
    fn standing(&self) -> String {
        let player = self.campaign.player();
        let race = player.races.wrapping_add(1);
        let behind = self.campaign.best_other_points() - player.points;
        let behind = match behind {
            0 => "Level with the leader".to_owned(),
            1 => "[1{ point to the leader".to_owned(),
            _ => format!("[{behind}{{ points to the leader"),
        };
        let difficulty = self.config.difficulty();
        let best = (0..self.config.hall_of_fame_len())
            .map(|rank| self.config.hall_of_fame(rank))
            .filter(|(name, _, level)| {
                name.eq_ignore_ascii_case(player.name()) && *level == difficulty
            })
            .map(|(_, races, _)| races)
            .min();
        let best = best.map_or(String::new(), |best| {
            format!(" Best campaign: [{best}{{ races.")
        });
        format!("Race [{race}{{. {behind}.{best}")
    }
}
