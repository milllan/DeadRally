//! Saved games (spec M3b): the slots to load from (`loadGame` 0x42F2E0) or save into
//! (`savegameWithName` 0x42F6E0), the name prompt, and the confirmation
//! (`confirmationPopup` 0x42DC70). DreeRally `ui/loadSaveGameScreen.c`, `savegame.c`; dRally
//! `drencryption.c`.

use deadrally_gamedata::save_game::{
    self, DRIVERS_BYTES, NAME_BYTES, PersonalBest, SAVE_BYTES, SaveGame,
};

use super::draw::Focus;
use super::licence::Nickname;
use super::{MAIN_MENU, Menu, START_MENU, State, Submenu};
use crate::campaign::{DRIVER_BYTES, DRIVERS, Driver};
use crate::canvas::at;
use crate::keys;

/// The slots' rows are menu 5's.
const SLOTS_TEXT: usize = 5;
/// An empty slot sounds this when chosen to load from.
const EMPTY_SOUND: u8 = 29;

/// What follows a confirmation popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Confirmed {
    /// A game was loaded: on to the shop.
    Loaded,
    /// A game was saved: back to the Start Racing menu.
    Saved,
    /// A quick save or load: the shop's or the market's screen back as it was.
    Quick { market: bool },
}

/// What a quick save or load did (`sub_4221A0`'s result).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quick {
    Saved,
    Loaded,
    NotFound,
}

/// The player's record in `game`: any of the drivers, as the results sort them (0x422428).
pub(super) fn player_of(game: &SaveGame) -> Option<Driver> {
    let records = game.drivers.as_chunks::<DRIVER_BYTES>().0;
    let record = records.get(usize::from(game.driver_id))?;
    Some(Driver::from_bytes(record))
}

/// The game in `file`, if it can be played: a whole one, whose player holds numbers a game can have,
/// and whose other drivers can be raced against. A damaged file is as good as empty.
pub(super) fn playable(file: &[u8]) -> Option<SaveGame> {
    // What is missing of a shorter one would be read as zeros and decrypt into anything.
    let game = (file.len() >= SAVE_BYTES).then(|| SaveGame::decode(file))?;
    let mut records = game.drivers.as_chunks::<DRIVER_BYTES>().0.iter();
    let whole = records.all(|record| Driver::from_bytes(record).can_drive())
        && player_of(&game).is_some_and(|player| player.is_playable());
    whole.then_some(game)
}

impl Menu {
    /// The slots' rows as `loadGame` and `savegameWithName` fill them: a saved game's name,
    /// else the empty slot's text; the last row always the quicksave's.
    pub(super) fn open_slots(&mut self, purpose: Submenu) -> State {
        self.fit_slots(purpose);
        let texts = &self.assets.menu.texts.campaign;
        let (empty, quick) = (texts.empty_slot.clone(), texts.quicksave_slot.clone());
        for slot in 0..save_game::SLOTS {
            let row = match &self.slot_files[slot] {
                Some(file) => {
                    let name = SaveGame::decode(file).name;
                    // The name's 15 bytes go over the empty text's first ones.
                    let mut row = empty.clone();
                    row.resize(row.len().max(NAME_BYTES), 0);
                    row[..NAME_BYTES].copy_from_slice(&name);
                    let end = row.iter().position(|&b| b == 0).unwrap_or(row.len());
                    row.truncate(end);
                    row
                }
                None => empty.clone(),
            };
            self.graphics.set_row(SLOTS_TEXT, slot, row);
        }
        self.graphics
            .set_row(SLOTS_TEXT, save_game::QUICKSAVE_SLOT, quick);
        self.submenu_pass(purpose)
    }

    /// A slot chosen to load from: its game, or the empty slot's sound and the slots again.
    pub(super) fn load_slot(&mut self, slot: usize) -> State {
        if !self.load(slot) {
            self.sound(EMPTY_SOUND);
            return self.submenu_pass(Submenu::Load);
        }
        let loaded = self.assets.menu.texts.campaign.game_loaded.clone();
        self.confirm(&loaded, Confirmed::Loaded)
    }

    /// The game in `slot` is on from now on; false when there is none.
    pub(super) fn load(&mut self, slot: usize) -> bool {
        let Some(game) = self.slot_files[slot].as_deref().and_then(playable) else {
            return false;
        };
        let texts = &self.assets.menu.texts.campaign;
        let (shop, racing) = (
            texts.enter_shop_row.clone(),
            texts.continue_racing_row.clone(),
        );
        self.graphics.set_row(START_MENU.text, 0, shop);
        self.graphics.set_row(MAIN_MENU.text, 0, racing);
        let start = &mut self.submenus[Submenu::Start.table()];
        for row in [1, 2, 4] {
            start.active[row] = true;
        }
        let campaign = &mut self.campaign;
        campaign.warn_hard = false;
        campaign.warn_medium = false;
        campaign.underground_popup = false;
        campaign.welcome = false;
        campaign.started = true;
        self.fit_start_menu();
        self.fit_main_menu();
        let file = self.slot_files[slot].clone().unwrap_or_default();
        self.take_game(&game, &file);
        if slot == save_game::AUTOSAVE_SLOT {
            self.take_left_out(&file);
        }
        true
    }

    /// A slot chosen to save into: the slots dimmed, the prompt, the name entry with the
    /// slot's name unless it is empty.
    pub(super) fn ask_save_name(&mut self, slot: usize) -> State {
        self.save_slot = slot;
        self.graphics.menu(
            &mut self.screen,
            &self.submenus[Submenu::Save.table()],
            Focus::Unfocused,
            self.cursor,
        );
        self.graphics
            .popup(&mut self.screen, 120, 275, 390, 70, Focus::Focused);
        let texts = &self.assets.menu.texts.campaign;
        let prompt = texts.save_prompt.clone();
        self.graphics.small[0].draw(&mut self.screen, &prompt, at(130, 282));
        let row = self.graphics.row(SLOTS_TEXT, slot).to_vec();
        let name = if row == texts.empty_slot {
            Vec::new()
        } else {
            row
        };
        self.shown = self.screen.clone();
        // `readKeyboard`'s start: the text drawn and its width taken.
        self.graphics
            .big_b
            .draw(&mut self.screen, &name, at(130, 298));
        let width = self.graphics.big_b.width(&name);
        self.shown.copy_from(&self.screen, at(130, 298), width, 32);
        self.nickname = Nickname::save_name(name, width);
        State::Nickname
    }

    /// Escape at the name: the slots again.
    pub(super) fn save_name_cancelled(&mut self) -> State {
        self.submenu_pass(Submenu::Save)
    }

    /// A loaded game's weapons, drivers, the market's stock from the player's car and the
    /// difficulty into `dr.cfg`.
    fn take_game(&mut self, game: &SaveGame, file: &[u8]) {
        let campaign = &mut self.campaign;
        campaign.personal_best = PersonalBest::read(file);
        campaign.player_index = usize::from(game.driver_id);
        campaign.was_leading = false;
        // 0x422362, 0x42F536: a loaded game's next race shows no welcome box.
        campaign.race_welcome = false;
        campaign.use_weapons = game.use_weapons != 0;
        for (driver, record) in campaign
            .drivers
            .iter_mut()
            .zip(game.drivers.as_chunks::<DRIVER_BYTES>().0)
        {
            *driver = Driver::from_bytes(record);
        }
        campaign.stock_from_player();
        self.config.set_difficulty(u32::from(game.difficulty));
    }

    /// The game saved into `slot` under `name`, with a key from `rand()`.
    fn write_game(&mut self, slot: usize, name: &[u8]) {
        let key = (self.campaign.rand.next() % 255) as u8;
        let file = self.game_file(name, key);
        self.keep_file(slot, file);
    }

    /// The game's file under `name`, encrypted with `key`.
    pub(super) fn game_file(&self, name: &[u8], key: u8) -> Vec<u8> {
        let mut padded = [0; NAME_BYTES];
        let length = name.len().min(NAME_BYTES);
        padded[..length].copy_from_slice(&name[..length]);
        let mut drivers = Vec::with_capacity(DRIVERS_BYTES);
        for driver in &self.campaign.drivers[..DRIVERS] {
            drivers.extend_from_slice(&driver.to_bytes());
        }
        let game = SaveGame {
            driver_id: self.campaign.player_index as u8,
            use_weapons: u8::from(self.campaign.use_weapons),
            difficulty: self.config.difficulty() as u8,
            name: padded,
            drivers,
        };
        let mut file = game.encode(key);
        // DeadRally's personal best after the original's bytes, which are all it reads.
        if !self.campaign.windows_version {
            file.extend(self.campaign.personal_best.to_bytes());
        }
        file
    }

    /// `file` in slot `slot` from now on, for the host to write.
    pub(super) fn keep_file(&mut self, slot: usize, file: Vec<u8>) {
        self.slot_files[slot] = Some(file.clone());
        self.written_slots.push_back((slot, file));
    }

    /// `sub_4221A0`, each pass of the shop and the market: F2 held saves the game into the
    /// quicksave slot under its name, F3 held loads it back (a missing or damaged one is not
    /// found).
    pub(super) fn quick_keys(&mut self) -> Option<Quick> {
        let mut done = None;
        if self.keys.held(keys::F2) {
            let name = self.assets.menu.texts.campaign.quicksave_slot.clone();
            self.write_game(save_game::QUICKSAVE_SLOT, &name);
            done = Some(Quick::Saved);
        }
        if self.keys.held(keys::F3) {
            let game = self.slot_files[save_game::QUICKSAVE_SLOT]
                .as_deref()
                .and_then(playable);
            let Some(game) = game else {
                return Some(Quick::NotFound);
            };
            let file = self.slot_files[save_game::QUICKSAVE_SLOT]
                .clone()
                .unwrap_or_default();
            self.take_game(&game, &file);
            done = Some(Quick::Loaded);
        }
        done
    }

    /// After a quick save or load, the screen redrawn: the confirmation over a copy of it,
    /// which comes back when a key ends it.
    pub(super) fn quick_confirm(&mut self, quick: Quick, market: bool) -> State {
        self.saved = self.screen.clone();
        let texts = &self.assets.menu.texts.campaign;
        let text = match quick {
            Quick::Saved => texts.game_saved.clone(),
            Quick::Loaded => texts.game_loaded.clone(),
            Quick::NotFound => texts.game_not_found.clone(),
        };
        self.confirm(&text, Confirmed::Quick { market })
    }

    /// The name is in: the game saved with a key from `rand()`, the menus dimmed, the
    /// confirmation.
    pub(super) fn save_name_done(&mut self) -> State {
        let name = self.nickname.text.clone();
        self.write_game(self.save_slot, &name);
        self.graphics
            .menu(&mut self.screen, &self.main, Focus::Unfocused, self.cursor);
        for menu in [Submenu::Start, Submenu::Save] {
            self.graphics.menu(
                &mut self.screen,
                &self.submenus[menu.table()],
                Focus::Unfocused,
                self.cursor,
            );
        }
        let saved = self.assets.menu.texts.campaign.game_saved.clone();
        self.confirm(&saved, Confirmed::Saved)
    }

    /// `confirmationPopup`: the text centred in big A, "press any key" under it; a key
    /// pressed before is dropped, then the first key ends it.
    fn confirm(&mut self, text: &[u8], then: Confirmed) -> State {
        self.graphics
            .popup(&mut self.screen, 110, 210, 428, 90, Focus::Focused);
        let half = (self.graphics.big_a.width(text) / 2) as i32;
        let x = (324 - half).max(0) as usize;
        self.graphics.big_a.draw(&mut self.screen, text, at(x, 230));
        let press = self.assets.menu.texts.configure.press_any_key.clone();
        self.graphics.small[0].draw(&mut self.screen, &press, at(208, 271));
        self.shown = self.screen.clone();
        self.keys.take();
        if self.keys.take() != 0 {
            return self.confirmed(then);
        }
        State::Confirm { then }
    }

    /// A wait of the confirmation, then its key.
    pub(super) fn confirm_tick(&mut self, then: Confirmed) -> State {
        self.palette.after_wait();
        if self.keys.take() == 0 {
            return State::Confirm { then };
        }
        self.confirmed(then)
    }

    pub(super) fn let_go_quick_keys(&mut self) {
        self.keys.take();
        self.keys.release(keys::F2);
        self.keys.release(keys::F3);
    }

    /// The key that ends a confirmation; F2 and F3 count as let go (0x42DC70), so a quick
    /// save or load held through it happens once.
    fn confirmed(&mut self, then: Confirmed) -> State {
        self.let_go_quick_keys();
        match then {
            Confirmed::Loaded => self.enter_shop(),
            Confirmed::Saved => self.start_pass(),
            Confirmed::Quick { market } => {
                self.screen = self.saved.clone();
                self.shown = self.screen.clone();
                if market {
                    State::Market { second: false }
                } else {
                    State::Shop { second: false }
                }
            }
        }
    }
}
