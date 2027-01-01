//! The line at the foot of an HD game's menus (docs/design/2026-12-31-menu-help-design.md): on a row
//! DeadRally added it says in a sentence what that does, in the place and the letters of the
//! original's word on the keys, which stands there on all the others.

use std::borrow::Cow;

use deadrally_gamedata::dr_cfg::KEY_COUNT;

use super::draw::Panel;
use super::pages::{GAME_ROW, PICTURE_ROW};
use super::practice::PRACTICE_ROW;
use super::{Menu, Submenu, picture};
use crate::canvas::{WIDTH, at};
use crate::race::{MAP_KEY, VIEW_KEY};

/// The panel's rows of the screen, which [`super::draw::Graphics::panel_text`] draws.
const PANEL_TOP: usize = 380;
const PANEL_LINES: usize = 89;

impl Menu {
    /// Whether `key` is one of the player's controls, and then nothing else in a race.
    pub(super) fn drives_with(&self, key: u8) -> bool {
        (0..KEY_COUNT).any(|control| self.config.key(control) == u32::from(key))
    }

    /// What the row chosen in `menu`, or in the main menu, does, as it is set now, or which game it
    /// goes on with; none for the original's own.
    fn explained(&self, menu: Option<Submenu>) -> Option<Cow<'static, str>> {
        let Some(menu) = menu else {
            if let Some(line) = self.continue_explained() {
                return Some(line.into());
            }
            let chosen = self.quick_race_row() == Some(self.main.selected);
            let text = "One race or a cup of four, at once, in any car, with guns.";
            return chosen.then_some(text.into());
        };
        self.row_explained(menu).map(Cow::Borrowed)
    }

    fn row_explained(&self, menu: Submenu) -> Option<&'static str> {
        let table = &self.submenus[menu.table()];
        let row = table.selected;
        if row + 1 == table.rows {
            return None;
        }
        match (menu, row) {
            (Submenu::Start, row) if self.opponents_row() == Some(row) => {
                Some(if self.races_smart_ones() {
                    "They drive and shoot better, from the next race on."
                } else {
                    "They drive as in the original, from the next race on."
                })
            }
            (Submenu::Start, PRACTICE_ROW) => {
                Some("Drive alone for medals, with your best lap as a ghost.")
            }
            (Submenu::Configure, PICTURE_ROW) => Some(if self.drives_with(VIEW_KEY) {
                "Choose how the races look and what they show."
            } else {
                // Its page has no row for that.
                "Choose how the races look. V in a race shows them in 3D."
            }),
            (Submenu::Configure, GAME_ROW) => {
                Some("Choose how the game waits, saves, sounds and pauses.")
            }
            (Submenu::Picture, row) => {
                picture::explained(&self.picture, row, self.drives_with(MAP_KEY))
            }
            (Submenu::Game, row) => self.game_row_explained(row),
            _ => None,
        }
    }

    /// The bottom panel with the word on the row chosen in `menu`, or in the main menu; none in a game
    /// without HD, whose panel stays as it is.
    pub(super) fn foot(&self, menu: Option<Submenu>) -> Option<Panel> {
        if !self.has_hd_extras() {
            return None;
        }
        let text = self.explained(menu);
        Some(text.map_or_else(|| self.panel.clone(), |text| self.panel.with_foot(&text)))
    }

    /// It written into the screen buffer.
    pub(super) fn write_foot(&mut self, menu: Option<Submenu>) {
        if let Some(panel) = self.foot(menu) {
            self.graphics.panel_text(&mut self.screen, &panel);
        }
    }

    /// It written and shown, as the highlight has moved in `menu`.
    pub(super) fn show_foot(&mut self, menu: Option<Submenu>) {
        if self.has_hd_extras() {
            self.write_foot(menu);
            self.shown
                .copy_from(&self.screen, at(0, PANEL_TOP), WIDTH, PANEL_LINES);
        }
    }
}
