//! DeadRally's automatic save (docs/design/2026-12-30-autosave-design.md): after each race of a
//! game, in the shop's first wait, the game goes into a slot of its own, which "Load Game" shows
//! as a ninth row. Its file is a saved game's with what the original leaves out of one after it.

use deadrally_gamedata::save_game::{AUTOSAVE_SLOT, SLOTS, SaveGame};

use super::draw::{MenuTable, SLOTS_MENU};
use super::slots::{playable, player_of};
use super::{Menu, Submenu};
use crate::campaign::{Campaign, LastCircuits};

/// The name in the file, and before the driver's on the row.
const NAME: &[u8] = b"Autosave";
/// Nine rows, a line closer together, so that they stay on the screen's part that the menus
/// and the shop restore (rows 96 to 366).
const NINE_ROWS: MenuTable = MenuTable {
    rows: SLOTS + 1,
    y: 96,
    row_height: 27,
    height: 269,
    active: [true; 9],
    ..SLOTS_MENU
};

/// The widest a row's text can be, up to where the highlight's box ends.
const ROW_WIDTH: usize = 340;

/// What the file ends with: a tag, then what a saved game leaves out, a byte each.
const TAG: &[u8; 4] = b"DRAS";
const LEFT_OUT: usize = 15;
const END: usize = TAG.len() + LEFT_OUT;

/// What a saved game leaves out, from an automatic save's file; `None` when it is not a whole one.
fn left_out(file: &[u8]) -> Option<&[u8; LEFT_OUT]> {
    file.last_chunk::<END>()?.strip_prefix(TAG)?.first_chunk()
}

impl Campaign {
    /// What a saved game leaves out and the game that goes on has: the sponsors' wins in a row,
    /// the hitman's chance, the circuits offered last, the sign-up's border, the market's stock,
    /// whether the player led already, and which of a new game's hints are still to come.
    fn left_out(&self) -> [u8; LEFT_OUT] {
        let LastCircuits([easy, medium, hard]) = self.last_circuits;
        let [mines, spikes, rocket, sabotage] = self.stock;
        [
            self.win_streak,
            self.hitman_chance,
            easy,
            medium,
            hard,
            self.selected_race as i32,
            mines,
            spikes,
            rocket,
            sabotage,
            i32::from(self.was_leading),
            i32::from(self.warn_medium),
            i32::from(self.warn_hard),
            i32::from(self.underground_popup),
            i32::from(self.race_welcome),
        ]
        .map(|number| number as u8)
    }

    fn put_back(&mut self, left_out: &[u8; LEFT_OUT]) {
        let numbers = left_out.map(|byte| i32::from(byte as i8));
        let [streak, hitman, easy, medium, hard, race, rest @ ..] = numbers;
        let [mines, spikes, rocket, sabotage, flags @ ..] = rest;
        self.win_streak = streak;
        self.hitman_chance = hitman;
        self.last_circuits = LastCircuits([easy, medium, hard]);
        self.selected_race = race.clamp(0, 2) as usize;
        self.stock = [mines, spikes, rocket, sabotage];
        [
            self.was_leading,
            self.warn_medium,
            self.warn_hard,
            self.underground_popup,
            self.race_welcome,
        ] = flags.map(|flag| flag != 0);
    }
}

impl Menu {
    /// The game saves itself from now on, but as the Windows version; `file` is the automatic
    /// save the host found, and a damaged one is as good as none.
    pub(crate) fn save_itself(&mut self, file: Option<Vec<u8>>) {
        self.saves_itself = !self.campaign.windows_version;
        self.slot_files[AUTOSAVE_SLOT] = file.filter(|file| {
            self.saves_itself && left_out(file).is_some() && playable(&SaveGame::decode(file))
        });
    }

    /// In the first wait of the shop after a race's results, whichever way they led there: the
    /// news, the points and the sponsors' and deals' popups are over, and nothing has been
    /// bought. Not when the last popup ended the game. `rand()` stays where it is: the file's
    /// key is the one a save by hand would draw next.
    pub(super) fn save_after_race(&mut self) {
        if !std::mem::take(&mut self.autosave_due) || self.shop.game_over {
            return;
        }
        let key = (self.campaign.rand.clone().next() % 255) as u8;
        let mut file = self.game_file(NAME, key);
        file.extend(TAG);
        file.extend(self.campaign.left_out());
        self.keep_file(AUTOSAVE_SLOT, file);
    }

    /// An automatic save loaded goes on as the game that was saved, with what `file` holds after
    /// a saved game's bytes.
    pub(super) fn take_left_out(&mut self, file: &[u8]) {
        if let Some(left_out) = left_out(file) {
            self.campaign.put_back(left_out);
        }
    }

    /// Gives the slots to load from a row for the automatic save while there is one; without one,
    /// and to save into, they are the original's eight.
    pub(super) fn fit_slots(&mut self, purpose: Submenu) {
        let file = self.slot_files[AUTOSAVE_SLOT]
            .as_deref()
            .filter(|_| purpose == Submenu::Load);
        let slots = &mut self.submenus[purpose.table()];
        let table = if file.is_some() {
            NINE_ROWS
        } else {
            SLOTS_MENU
        };
        let selected = Some(slots.selected).filter(|&row| row < table.rows);
        *slots = MenuTable {
            selected: selected.unwrap_or(0),
            ..table
        };
        if let Some(driver) = file.and_then(|file| player_of(&SaveGame::decode(file))) {
            let mut row = [NAME, b" ", driver.name()].concat();
            while self.graphics.big_a.width(&row) > ROW_WIDTH {
                row.pop();
            }
            self.graphics.set_row(table.text, AUTOSAVE_SLOT, row);
        }
    }
}
