//! When the list of the keys shows along a race's foot: as the race begins, long enough to be read,
//! and then it fades and leaves the track to itself. K brings it back for as long as the player wants
//! it and takes it away again; F6 does the same, also for who drives with K.

use deadrally_core::{TICK_NANOS, TrackView};
use sdl3::keyboard::Scancode;

const SECOND: u32 = (1_000_000_000 / TICK_NANOS) as u32;
/// How long it shows as a race begins, its fading included, and how long that takes.
const AT_FIRST: u32 = 10 * SECOND;
const FADES: u32 = SECOND;
/// It answers a key that changes something, so it stays for that long at least.
const ANSWERS: u32 = 3 * SECOND;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyStrip {
    /// Whether the race under way has begun with it.
    begun: bool,
    /// The ticks it still shows.
    left: u32,
    /// Whether the player has asked for it: then it does not fade.
    stays: bool,
}

impl KeyStrip {
    /// `ticks` have gone by, in a race when `racing`, whose track moves when `moves`: a pause or the
    /// help takes nothing of its time. Races begin with it when `wanted`.
    pub fn pass(&mut self, ticks: u32, (racing, moves): (bool, bool), wanted: bool) {
        if !racing {
            *self = KeyStrip::default();
        } else if moves {
            if !self.begun {
                self.begun = true;
                self.left = if wanted { AT_FIRST } else { 0 };
            }
            self.left = self.left.saturating_sub(ticks);
        }
    }

    /// Whether `key` is its own in a race that shows on `track`: K while that moves and does not
    /// drive with it, F6 in a pause and behind the help too.
    pub fn has(key: Scancode, track: Option<TrackView>) -> bool {
        key == Scancode::F6 || key == Scancode::K && track.is_some_and(|track| track.list_key)
    }

    /// Its key pressed: it goes, or comes back to stay, also from its fading.
    pub fn turn(&mut self) {
        self.stays = !(self.stays || self.left > FADES);
        self.left = 0;
    }

    /// A key that is on it pressed, which it answers if it shows.
    pub fn answer(&mut self) {
        if self.left > 0 {
            self.left = self.left.max(ANSWERS);
        }
    }

    /// How much of it is there, of 255.
    pub fn shows(&self) -> u8 {
        if self.stays {
            255
        } else {
            (self.left.min(FADES) * 255 / FADES) as u8
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RACE: (bool, bool) = (true, true);
    const PAUSE: (bool, bool) = (true, false);
    const MENU: (bool, bool) = (false, false);

    /// Each race begins with it, also the next one; a pause takes nothing of its time and does not
    /// bring it back.
    #[test]
    fn a_race_begins_with_it_and_it_fades() {
        let mut strip = KeyStrip::default();
        for _ in 0..2 {
            strip.pass(1, MENU, true);
            assert_eq!(strip.shows(), 0);
            strip.pass(1, RACE, true);
            assert_eq!(strip.shows(), 255);
            strip.pass(AT_FIRST, PAUSE, true);
            assert_eq!(strip.shows(), 255);
            strip.pass(AT_FIRST - FADES / 2, RACE, true);
            assert!((1..255).contains(&strip.shows()));
            strip.pass(FADES, RACE, true);
            strip.pass(1, PAUSE, true);
            strip.pass(1, RACE, true);
            assert_eq!(strip.shows(), 0);
        }
    }

    /// The key always does what the player sees it do: away with it while it is there, back to stay
    /// once it fades or is gone, and also where races do not begin with it.
    #[test]
    fn its_key_takes_it_away_and_brings_it_back_to_stay() {
        for wanted in [true, false] {
            let mut strip = KeyStrip::default();
            strip.pass(1, RACE, wanted);
            if wanted {
                strip.turn();
            }
            assert_eq!(strip.shows(), 0);
            strip.turn();
            strip.pass(100 * AT_FIRST, RACE, wanted);
            assert_eq!(strip.shows(), 255);
            strip.turn();
            assert_eq!(strip.shows(), 0);
        }
        let mut strip = KeyStrip::default();
        strip.pass(AT_FIRST - FADES / 2, RACE, true);
        strip.turn();
        strip.pass(AT_FIRST, RACE, true);
        assert_eq!(strip.shows(), 255, "from its fading");
    }

    /// What a key has changed is read on it, so it does not go meanwhile; hidden it stays hidden,
    /// and a note says it.
    #[test]
    fn it_stays_to_answer_a_key() {
        let mut strip = KeyStrip::default();
        strip.answer();
        assert_eq!(strip.shows(), 0);
        strip.pass(AT_FIRST - 5, RACE, true);
        strip.answer();
        strip.pass(ANSWERS - FADES, RACE, true);
        assert_eq!(strip.shows(), 255);
        strip.pass(FADES, RACE, true);
        assert_eq!(strip.shows(), 0);
    }
}
