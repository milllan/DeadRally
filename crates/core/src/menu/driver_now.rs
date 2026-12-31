//! Who drives in DeadRally's races outside the campaign, the practice and the Quick Race
//! (docs/design/2026-12-31-quick-race-design.md): the game's player while one is on, and without
//! one whoever played last, as far as that is known.

use super::Menu;
use super::licence::{START_COLOUR, START_FACE};

/// Who has never had a licence.
const NOBODY: &[u8] = b"Player";
const LAST: i32 = crate::campaign::DRIVERS as i32;

/// The name, `COPPER.PAL`'s entry of the car's colour, the place in the ranking and the face.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DriverNow {
    pub(super) name: Vec<u8>,
    pub(super) colour: usize,
    pub(super) rank: i32,
    pub(super) face: usize,
}

impl Menu {
    /// The game's player; or the one the main menu would go on with; or the last game's, ended
    /// since the start; or nobody, in the colour and with the face every licence begins with.
    pub(super) fn driver_now(&self) -> DriverNow {
        let player = self.campaign.player();
        let saved = self.autosave_driver();
        // Once a game has ended its player's place among the drivers may be another's.
        let last = saved.as_ref().or(self.last_player.as_ref());
        let record = last.filter(|_| !self.campaign.started).unwrap_or(player);
        if record.name().is_empty() {
            return DriverNow {
                name: NOBODY.to_ascii_uppercase(),
                colour: START_COLOUR as usize,
                rank: LAST,
                face: START_FACE,
            };
        }
        DriverNow {
            name: record.name().to_ascii_uppercase(),
            colour: record.colour.clamp(0, 255) as usize,
            rank: record.rank,
            face: record.face.max(0) as usize,
        }
    }

    /// The menus' palette composed for that driver's colour, which the cars on the pages have.
    pub(super) fn compose_for_driver(&mut self) {
        let colour = self.assets.menu.copper.0[self.driver_now().colour];
        self.palette.set_colour(colour);
        self.palette.compose();
    }
}
