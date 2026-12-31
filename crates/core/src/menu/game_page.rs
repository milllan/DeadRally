//! DeadRally's page of the game (docs/design/2026-12-31-menu-help-design.md), from Configure of an
//! HD game: what DeadRally adds to the game round the races and to their sound, each on or off
//! ([`super::pages`]). Each is where the game itself looks at it, so the page, T in a race and the
//! host, which keeps them ([`crate::Game::game_settings`]), cannot disagree.

use deadrally_gamedata::{GameSettings, HdPicture, Sky};

use super::Menu;
use crate::race::{SKY_KEY, STEREO_KEY};

/// The page's rows: those a player meets in each round first, and last the one that counts only
/// from the next start.
const QUICK_SCREENS_ROW: usize = 0;
const STAKES_ROW: usize = 1;
const AUTOSAVE_ROW: usize = 2;
const STEREO_ROW: usize = 3;
const PAUSE_ROW: usize = 4;
/// The sky N turns too, which is the HD picture's, with the changing one after the storm.
const SKY_ROW: usize = 5;
const QUICK_START_ROW: usize = 6;
const SETTINGS: usize = 7;

/// What the rows say, under the `sky` set for all races.
pub(super) fn rows(settings: &GameSettings, sky: Sky) -> [String; SETTINGS] {
    let row = |name: &str, on: bool| format!("{name}: {}", if on { "On" } else { "Off" });
    let mut rows = [const { String::new() }; SETTINGS];
    rows[QUICK_SCREENS_ROW] = row("Skip Waits", settings.quick_screens);
    rows[STAKES_ROW] = row("Show Stakes", settings.stakes);
    rows[AUTOSAVE_ROW] = row("Autosave", settings.autosave);
    rows[STEREO_ROW] = row("Stereo", settings.stereo);
    rows[PAUSE_ROW] = row("Pause When Away", settings.pause_unfocused);
    rows[SKY_ROW] = format!(
        "Sky: {}",
        match sky {
            _ if settings.changing_sky => "Changing",
            Sky::Day => "Day",
            Sky::Night => "Night",
            Sky::Rain => "Rain",
            Sky::Storm => "Storm",
        }
    );
    rows[QUICK_START_ROW] = row("Quick Start", settings.quick_start);
    rows
}

impl Menu {
    /// The settings as they are now.
    pub(crate) fn game_settings(&self) -> GameSettings {
        GameSettings {
            quick_screens: self.quick_screens,
            stakes: self.stakes,
            autosave: self.saves_itself,
            stereo: self.sound.stereo == Some(true),
            pause_unfocused: self.pauses_unfocused,
            changing_sky: self.changes_sky,
            quick_start: self.starts_quick,
        }
    }

    /// What the host has said of them before there was a menu, but the stereo, which the sound has
    /// brought along.
    pub(crate) fn begin_with(&mut self, settings: &GameSettings) {
        self.quick_screens = settings.quick_screens;
        self.stakes = settings.stakes;
        self.turn_autosave(settings.autosave);
        self.pauses_unfocused = settings.pause_unfocused;
        self.changes_sky = settings.changing_sky;
        self.starts_quick = settings.quick_start;
    }

    /// The next sky for all races, or the one before; a changing one is after the last and before the
    /// first.
    fn turn_sky(&mut self, on: bool) {
        let [first, .., last] = Sky::ALL;
        let sky = if on { last } else { first };
        if !self.changes_sky && self.picture.sky == sky {
            self.changes_sky = true;
            return;
        }
        let sky = match (std::mem::take(&mut self.changes_sky), on) {
            (true, true) => first,
            (true, false) => last,
            (false, true) => self.picture.sky.next(),
            // Round to the one before.
            (false, false) => self.picture.sky.next().next().next(),
        };
        self.set_picture(HdPicture {
            sky,
            ..self.picture
        });
    }

    /// The setting of the page's row `row` off when it is on, and on when it is off; or the one after
    /// it when `on`, or before.
    pub(super) fn turn_game_setting(&mut self, row: usize, on: bool) {
        match row {
            QUICK_SCREENS_ROW => self.quick_screens = !self.quick_screens,
            STAKES_ROW => self.stakes = !self.stakes,
            AUTOSAVE_ROW => self.turn_autosave(!self.saves_itself),
            STEREO_ROW => self.sound.stereo = Some(self.sound.stereo != Some(true)),
            PAUSE_ROW => self.pauses_unfocused = !self.pauses_unfocused,
            SKY_ROW => self.turn_sky(on),
            _ => self.starts_quick = !self.starts_quick,
        }
    }

    /// What the page's row `row` does as it is now, for the foot of the screen; none for the last,
    /// which is the original's.
    pub(super) fn game_row_explained(&self, row: usize) -> Option<&'static str> {
        let settings = self.game_settings();
        // T may be one of the player's controls, and stays that.
        let t_drives = self.drives_with(STEREO_KEY);
        if row == SKY_ROW {
            return Some(self.sky_explained());
        }
        let (is_on, on, off) = match row {
            QUICK_SCREENS_ROW => (
                settings.quick_screens,
                "Enter or Space skips the waits before and after a race.",
                "The waits round a race are as long as in the original.",
            ),
            STAKES_ROW => (
                settings.stakes,
                "You see points, the hunted driver and a car's full cost.",
                "Points, contracts and trade-ins show as in the original.",
            ),
            AUTOSAVE_ROW => (
                settings.autosave,
                "The game saves itself after each race, in its own slot.",
                "The game is saved only when you save it.",
            ),
            STEREO_ROW if t_drives => (
                settings.stereo,
                "You hear on which side a shot or a blast is.",
                "Shots and blasts all sound from the middle.",
            ),
            STEREO_ROW => (
                settings.stereo,
                "You hear on which side a shot or blast is. T in a race.",
                "Shots and blasts sound from the middle. T in a race.",
            ),
            PAUSE_ROW => (
                settings.pause_unfocused,
                "A race pauses when you switch to another window.",
                "Races and sound go on when you switch to another window.",
            ),
            QUICK_START_ROW => (
                settings.quick_start,
                "At the next start, one Esc leads to the main menu.",
                "At the next start, each Esc skips only one screen.",
            ),
            _ => return None,
        };
        Some(if is_on { on } else { off })
    }

    /// Where the sky shows; a Quick Race chooses its own.
    fn sky_explained(&self) -> &'static str {
        let text = match self.picture.sky {
            _ if self.changes_sky => "Each campaign race has another sky. It drives as ever.",
            Sky::Day => "Campaign and practice are by day. N in a race.",
            Sky::Night => "Campaign and practice are by night. N in a race.",
            Sky::Rain => "Campaign and practice are in the rain. N in a race.",
            Sky::Storm => "Campaign and practice are in a storm. N in a race.",
        };
        // N may be one of the player's controls, and stays that.
        let no_key = text.strip_suffix(" N in a race.");
        no_key.filter(|_| self.drives_with(SKY_KEY)).unwrap_or(text)
    }
}
