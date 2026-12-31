//! The word on a Quick Race lost (docs/design/2026-12-31-medals-page-design.md): who won it, and
//! after the next one on the same circuit in the same car whether they were beaten this time.

use super::Menu;
use super::cup::PLAYER;
use crate::race::Standing;

/// Who is to be beaten: the race's page and car, and their place on the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rival {
    page: usize,
    car: usize,
    slot: usize,
}

/// What there is to say of the other driver at this place on the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Word {
    Won(usize),
    Beaten(usize),
    AheadAgain(usize),
}

/// The word on a race that ended so, and who is to be beaten in the next. `before` is who was, if
/// that was on this circuit in this car.
fn word(before: Option<usize>, standings: &[Standing]) -> (Option<Word>, Option<usize>) {
    let mine = standings[PLAYER].place;
    let winner = standings.iter().position(|other| other.place == 1);
    let winner = winner.filter(|&slot| slot != PLAYER);
    match before {
        Some(slot) if standings[slot].place < mine => (Some(Word::AheadAgain(slot)), before),
        Some(slot) => (Some(Word::Beaten(slot)), winner),
        None => (winner.map(Word::Won), winner),
    }
}

impl Menu {
    /// A Quick Race has ended so.
    pub(super) fn meet_again(&mut self, standings: &[Standing]) {
        let (page, car) = (self.quick_race.page, self.quick_race.car);
        let before = self.quick_race.rival;
        let before = before.filter(|rival| (rival.page, rival.car) == (page, car));
        let (word, next) = word(before.map(|rival| rival.slot), standings);
        self.quick_race.word = word;
        self.quick_race.rival = next.map(|slot| Rival { page, car, slot });
    }
}

impl Word {
    /// It with the drivers' `names` on the grid.
    pub(super) fn text(self, names: impl Fn(usize) -> Vec<u8>) -> Vec<u8> {
        match self {
            Word::Won(slot) => [&names(slot)[..], b" WON"].concat(),
            Word::Beaten(slot) => [b"YOU BEAT ", &names(slot)[..]].concat(),
            Word::AheadAgain(slot) => [&names(slot)[..], b" AGAIN"].concat(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::End;

    /// Who won stays the one to beat until they are, whoever else wins meanwhile; and beaten, it is
    /// the next winner's turn, unless that is the player.
    #[test]
    fn the_winner_is_the_one_to_beat_until_they_are() {
        let race = |places: [i32; 4]| {
            places.map(|place| Standing {
                place,
                end: End::Wrecked,
                best: None,
            })
        };
        assert_eq!(word(None, &race([2, 3, 4, 1])), (None, None));
        let lost = word(None, &race([3, 1, 4, 2]));
        assert_eq!(lost, (Some(Word::Won(1)), Some(1)));
        let again = word(Some(1), &race([1, 2, 4, 3]));
        assert_eq!(again, (Some(Word::AheadAgain(1)), Some(1)));
        let another = word(Some(1), &race([1, 3, 4, 2]));
        assert_eq!(another, (Some(Word::Beaten(1)), Some(0)));
        let won = word(Some(1), &race([2, 3, 4, 1]));
        assert_eq!(won, (Some(Word::Beaten(1)), None));
    }
}
