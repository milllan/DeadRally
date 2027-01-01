//! What the help's page of an HD race's keys says (docs/design/2026-12-31-easy-to-find-design.md):
//! each key that does something in the race under way, written as the original writes its own.

use super::super::practice::{GHOST_KEY, RETRY_KEY};
use super::super::{LIST_KEY, MAP_KEY, Race, SKY_KEY, VIEW_KEY};
use super::{GLOBAL_ROWS, LINE, Lines};

const HEADING: &str = "HD KEY-DEFINITIONS";
/// The letters of one of the original's lines, a key, dots and what it does; and the spaces before
/// them.
const LETTERS: usize = 26;
const SPACES: &str = "   ";

/// The page with these `keys`, each with what it does.
fn page(keys: impl Iterator<Item = (&'static str, &'static str)>) -> Lines {
    let keys = keys.map(|(key, does)| {
        let dots = LETTERS - key.len() - does.len();
        format!("{SPACES}{key}{}{does}", ".".repeat(dots))
    });
    let heading = format!("{SPACES}{HEADING:^LETTERS$}");
    let rows = [GLOBAL_ROWS.0]
        .into_iter()
        .chain((GLOBAL_ROWS.1..).step_by(LINE));
    let lines = [heading].into_iter().chain(keys);
    rows.zip(lines.map(String::into_bytes)).collect()
}

impl Race {
    /// The page for this race; `stereo` as in [`Race::track_view`]. One of the player's own controls
    /// is that and not on it, but the frontend takes the F keys before the race sees them.
    pub(in crate::race) fn hd_keys(&self, stereo: Option<bool>) -> Lines {
        let practice = |key: u8| self.practice.is_some() && !self.own(key);
        let list = if self.own(LIST_KEY) { "F6" } else { "K" };
        let keys = [
            (practice(RETRY_KEY), "BACKSPACE", "START AGAIN"),
            (practice(GHOST_KEY), "G", "GHOST ON/OFF"),
            (true, list, "LIST OF KEYS"),
            (
                self.map().is_some() && !self.own(MAP_KEY),
                "M",
                "MAP ON/OFF",
            ),
            (
                self.sky().is_some() && !self.own(SKY_KEY),
                "N",
                "ANOTHER SKY",
            ),
            (
                self.world_ready().is_some() && !self.own(VIEW_KEY),
                "V",
                "TILTED/CHASE/BONNET",
            ),
            (self.stereo_key(stereo).is_some(), "T", "STEREO ON/OFF"),
            (true, "F7", "SLICK LOOK ON/OFF"),
            (true, "F8", "ANOTHER STATUS BAR"),
            (true, "F10", "LOOK FURTHER AHEAD"),
            (true, "F11", "ORIGINAL PICTURE"),
            (true, "INSERT", "SAVE A PICTURE"),
        ];
        page(
            keys.into_iter()
                .filter_map(|(works, key, does)| works.then_some((key, does))),
        )
    }
}
