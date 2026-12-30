//! The player's choice of who they race (docs/design/2026-12-30-smart-opponents-design.md): the
//! original's opponents or DeadRally's own ([`crate::race`]'s `smart`), in a row of the Start Racing
//! menu, with HD and without. It counts from the next race, and the host keeps it
//! ([`crate::Game::smart_opponents`]).

use super::practice::PRACTICE_ROW;
use super::{MOVE_SOUND, Menu, State, Submenu};

fn row_text(smart: bool) -> &'static [u8] {
    if smart {
        b"Opponents: Smart"
    } else {
        b"Opponents: Original"
    }
}

impl Menu {
    /// Whether the player can choose, and which there are now.
    pub(crate) fn set_smart_opponents(&mut self, smart: Option<bool>) {
        self.smart_opponents = smart;
        self.fit_start_menu();
        self.write_opponents();
    }

    /// Whether the player can choose: never as the Windows version.
    pub(super) fn chooses_opponents(&self) -> bool {
        self.smart_opponents.is_some() && !self.campaign.windows_version
    }

    /// Whether the next race has DeadRally's.
    pub(super) fn races_smart_ones(&self) -> bool {
        self.chooses_opponents() && self.smart_opponents == Some(true)
    }

    /// The Start Racing menu's row for it, under the practice's.
    pub(super) fn opponents_row(&self) -> Option<usize> {
        let row = PRACTICE_ROW + usize::from(self.has_practice());
        self.chooses_opponents().then_some(row)
    }

    pub(super) fn write_opponents(&mut self) {
        if let Some(row) = self.opponents_row() {
            let start = self.submenus[Submenu::Start.table()].text;
            let text = row_text(self.races_smart_ones()).to_vec();
            self.graphics.set_row(start, row, text);
        }
    }

    /// Enter on the row.
    pub(super) fn change_opponents(&mut self) -> State {
        self.smart_opponents = Some(!self.races_smart_ones());
        self.write_opponents();
        self.submenu_pass(Submenu::Start)
    }

    /// Left or Right on the row.
    pub(super) fn turn_opponents(&mut self) -> State {
        self.sound(MOVE_SOUND);
        self.change_opponents()
    }
}
