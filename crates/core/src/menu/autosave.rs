//! DeadRally's automatic save (docs/design/2026-12-30-autosave-design.md): after each race of a
//! game, in the shop's first wait, the game goes into a slot of its own, which "Load Game" shows
//! as a ninth row. Its file is a saved game's with what the original leaves out of one after it.
//! While no game is on, the main menu has a row that goes on with it at once
//! (docs/design/2026-12-30-quick-start-design.md).

use deadrally_gamedata::save_game::{AUTOSAVE_SLOT, SLOTS, SaveGame};

use super::draw::{CONTINUE_MENU, MAIN_MENU, MenuTable, SLOTS_MENU};
use super::slots::{playable, player_of};
use super::{Menu, QUICK_RACE_ROW, State, Submenu};
use crate::campaign::{Campaign, Driver, LastCircuits};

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

/// Before the driver's name on the main menu's row.
const CONTINUE: &[u8] = b"Continue";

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
    /// save the host found, and a damaged one is as good as none. It stays here while the player
    /// has turned that off.
    pub(crate) fn save_itself(&mut self, file: Option<Vec<u8>>) {
        self.saves_itself = !self.campaign.windows_version;
        self.slot_files[AUTOSAVE_SLOT] = file.filter(|file| {
            self.saves_itself && left_out(file).is_some() && playable(file).is_some()
        });
        self.fit_main_menu();
        // The highlight starts there.
        self.main.selected = 0;
    }

    /// Whether it does from now on. Off, nothing is saved and the rows for the last save are gone,
    /// until it is on again.
    pub(super) fn turn_autosave(&mut self, on: bool) {
        let on = on && !self.campaign.windows_version;
        if on != self.saves_itself {
            self.saves_itself = on;
            self.fit_main_menu();
        }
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

    /// The automatic save, while there is one to go on with: the file [`Menu::continue_game`] loads.
    pub(super) fn autosave_file(&self) -> Option<&[u8]> {
        let file = self.slot_files[AUTOSAVE_SLOT].as_deref();
        file.filter(|_| self.saves_itself)
    }

    /// Its player.
    pub(super) fn autosave_driver(&self) -> Option<Driver> {
        player_of(&SaveGame::decode(self.autosave_file()?))
    }

    /// Gives the slots to load from a row for the automatic save while there is one; without one,
    /// and to save into, they are the original's eight.
    pub(super) fn fit_slots(&mut self, purpose: Submenu) {
        let driver = self.autosave_driver();
        let driver = driver.filter(|_| purpose == Submenu::Load);
        let slots = &mut self.submenus[purpose.table()];
        let table = if driver.is_some() {
            NINE_ROWS
        } else {
            SLOTS_MENU
        };
        let selected = Some(slots.selected).filter(|&row| row < table.rows);
        *slots = MenuTable {
            selected: selected.unwrap_or(0),
            ..table
        };
        if let Some(driver) = driver {
            self.set_driver_row(&table, AUTOSAVE_SLOT, NAME, &driver);
        }
    }

    /// Row `row` of `menu` says `what` and the driver's name, cut where the highlight's box ends.
    fn set_driver_row(&mut self, menu: &MenuTable, row: usize, what: &[u8], driver: &Driver) {
        let widest = menu.width - 32 - 11;
        let mut text = [what, b" ", driver.name()].concat();
        while self.graphics.big_a.width(&text) > widest {
            text.pop();
        }
        self.graphics.set_row(menu.text, row, text);
    }

    /// Whether the main menu's first row goes on with the automatic save.
    pub(super) fn continues(&self) -> bool {
        self.main.text == CONTINUE_MENU.text
    }

    /// Gives the main menu the row that goes on with the automatic save, while there is one and no
    /// game is on, and takes it away otherwise: the menu is then the original's. The highlight
    /// stays on the row it is on. And its second row is the Quick Race while there is one.
    pub(super) fn fit_main_menu(&mut self) {
        let quick = self.offers_quick_race();
        self.name_quick_race(quick);
        let (row, continues) = (self.main.selected, self.continues());
        let driver = self.autosave_driver();
        let Some(driver) = driver.filter(|_| !self.campaign.started) else {
            self.main = MenuTable {
                selected: row.saturating_sub(usize::from(continues)),
                ..MAIN_MENU
            };
            self.main.active[QUICK_RACE_ROW] = quick;
            return;
        };
        self.set_driver_row(&CONTINUE_MENU, 0, CONTINUE, &driver);
        for row in 0..MAIN_MENU.rows {
            let text = self.graphics.row(MAIN_MENU.text, row).to_vec();
            self.graphics.set_row(CONTINUE_MENU.text, row + 1, text);
        }
        self.main = MenuTable {
            selected: row + usize::from(!continues),
            ..CONTINUE_MENU
        };
        self.main.active[QUICK_RACE_ROW + 1] = quick;
    }

    /// The main menu's row: the automatic save's game, and its shop at once.
    pub(super) fn continue_game(&mut self) -> State {
        self.load(AUTOSAVE_SLOT);
        // The shop and what comes after it leave the line at the foot as it is, which was this row's.
        self.show_foot(None);
        // As at the end of the box that says so after any other load.
        self.let_go_quick_keys();
        self.enter_shop()
    }
}
