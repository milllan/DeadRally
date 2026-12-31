//! What DeadRally adds to the game round the races and to their sound, as the player sets it on the
//! page "Game" in Configure or in the config file.

use crate::Config;

/// Each on or off; all off is the original's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameSettings {
    /// Whether a key goes on at once where the original waits between the shop and a race.
    pub quick_screens: bool,
    /// Whether an HD game's screens and boards show what is at stake.
    pub stakes: bool,
    /// Whether the game saves itself after each race.
    pub autosave: bool,
    /// Whether a race's sounds come from where they are.
    pub stereo: bool,
    /// Whether a race pauses and the game is silent while its window is without the focus.
    pub pause_unfocused: bool,
    /// Whether each race of the campaign has a sky of its own, to look at.
    pub changing_sky: bool,
    /// Whether one Escape leads past the intro and the logos to the main menu.
    pub quick_start: bool,
}

impl GameSettings {
    /// As a game starts with `config`: on, but what the player has turned off.
    #[must_use]
    pub fn of(config: &Config) -> GameSettings {
        GameSettings {
            quick_screens: config.quick_screens.unwrap_or(true),
            stakes: config.stakes.unwrap_or(true),
            autosave: config.autosave.unwrap_or(true),
            stereo: config.stereo.unwrap_or(true),
            pause_unfocused: config.pause_unfocused.unwrap_or(true),
            // The original's day is every race's until the player wants it otherwise.
            changing_sky: config.changing_sky.unwrap_or(false),
            quick_start: config.quick_start.unwrap_or(true),
        }
    }

    /// Each setting's key in the file, and its value there.
    #[must_use]
    pub fn settings(&self) -> [(&'static str, String); 7] {
        [
            ("quick_screens", self.quick_screens.to_string()),
            ("stakes", self.stakes.to_string()),
            ("autosave", self.autosave.to_string()),
            ("stereo", self.stereo.to_string()),
            ("pause_unfocused", self.pause_unfocused.to_string()),
            ("changing_sky", self.changing_sky.to_string()),
            ("quick_start", self.quick_start.to_string()),
        ]
    }
}
