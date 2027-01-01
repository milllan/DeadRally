//! What the player of a drive presses on the way: every key that changes the look, some of them where
//! the race stands or the original's picture shows, and all that stops the race for a while.

use deadrally_gamedata::{HdPicture, LOOK_AHEAD_MOST};

use crate::Key;

/// The switches of an HD game that the frontend has (`crates/deadrally/src/switches.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Slick,
    Panel,
    Ahead,
    Original,
}

impl Look {
    pub(super) fn turned(self, mut picture: HdPicture) -> HdPicture {
        match self {
            Look::Slick => picture.slick = !picture.slick,
            Look::Panel => picture.panel = picture.panel.next(),
            Look::Ahead => {
                picture.look_ahead = (picture.look_ahead + 1) % (LOOK_AHEAD_MOST + 1);
            }
            Look::Original => {}
        }
        picture
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// Held for so many ticks; and one only in a race, not in a practice.
    Key(Key, u32),
    InRace(Key, u32),
    /// And one for the page of the help that only an HD race has.
    InHd(Key, u32),
    Look(Look),
}

/// When what is pressed, in ticks from the race's first. The cars start at about 350.
pub(super) const SCRIPT: &[(u32, Act)] = &[
    (60, Act::Look(Look::Slick)),
    (120, Act::Look(Look::Slick)),
    // The status bar away, and back.
    (420, Act::Key(Key::Tab, 5)),
    (560, Act::Key(Key::Tab, 5)),
    (640, Act::Look(Look::Slick)),
    (680, Act::Look(Look::Panel)),
    (720, Act::Look(Look::Panel)),
    (760, Act::Look(Look::Panel)),
    (800, Act::Look(Look::Ahead)),
    (840, Act::Key(Key::M, 5)),
    (880, Act::Key(Key::N, 5)),
    (940, Act::Key(Key::N, 5)),
    (1_000, Act::Look(Look::Slick)),
    (1_040, Act::Key(Key::N, 5)),
    (1_100, Act::Key(Key::N, 5)),
    (1_140, Act::Key(Key::M, 5)),
    // The scene's pictures and the shadows.
    (1_160, Act::Key(Key::F4, 5)),
    (1_190, Act::Key(Key::F5, 5)),
    (1_220, Act::Key(Key::F4, 5)),
    (1_250, Act::Key(Key::F5, 5)),
    (1_280, Act::Look(Look::Original)),
    (1_300, Act::Look(Look::Slick)),
    (1_320, Act::Key(Key::N, 5)),
    (1_360, Act::Look(Look::Original)),
    (1_380, Act::Look(Look::Slick)),
    (1_400, Act::Key(Key::N, 5)),
    (1_440, Act::Key(Key::N, 5)),
    (1_480, Act::Key(Key::N, 5)),
    // The pause, in it other looks, and on.
    (1_520, Act::Key(Key::P, 5)),
    (1_620, Act::Look(Look::Slick)),
    (1_640, Act::Look(Look::Original)),
    (1_660, Act::Look(Look::Original)),
    (1_680, Act::Look(Look::Slick)),
    (1_700, Act::Key(Key::Enter, 5)),
    // The box that asks whether to leave: no.
    (1_900, Act::InRace(Key::Escape, 5)),
    (2_050, Act::InRace(Key::Enter, 5)),
    // The help, its three pages, and on.
    (2_250, Act::Key(Key::F1, 5)),
    (2_420, Act::InHd(Key::Enter, 5)),
    (2_450, Act::Look(Look::Slick)),
    (2_470, Act::Look(Look::Slick)),
    (2_590, Act::Key(Key::Enter, 5)),
    (2_760, Act::Key(Key::Enter, 5)),
    // A practice starts again, and once more as soon as it has.
    (2_900, Act::Key(Key::Backspace, 5)),
    (2_960, Act::Key(Key::Backspace, 5)),
    (3_300, Act::Look(Look::Original)),
    (3_340, Act::Key(Key::Backspace, 5)),
    (3_380, Act::Look(Look::Original)),
];
/// It is over then.
pub(super) const OVER: u32 = 3_600;
