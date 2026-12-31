//! The way to the next gold on the practice's page ([`super::practice_page`]): with one of the six
//! cars as it is sold, how many of the circuits' golds the player has with it, and which of the
//! others is nearest, where N goes. Not with the player's own car, whose times change as it does.
//! It takes the place of the game's personal bests, which are of the player's own cars.

use deadrally_gamedata::practice::AS_SOLD;
use deadrally_gamedata::save_game::in_hundredths;

use super::Menu;
use super::personal_best::{HEADINGS, PRACTICE_TABLE};
use crate::canvas::{Canvas, at};
use crate::medals::{Goals, Medal};

/// The lines under the heading: how far apart, below the first of the table's.
const LINE_STEP: usize = 24;

/// How the golds stand with a car: those won, all there are, and of the others the one with the
/// least missing, its page and the hundredths its best lap is too slow; none where no lap is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Golds {
    pub(super) won: usize,
    pub(super) all: usize,
    pub(super) nearest: Option<(usize, Option<u32>)>,
}

/// From each page's best lap, `[0; 3]` without one, and its times. The nearest is the one with the
/// fewest hundredths missing; those never driven come last, in the pages' order.
pub(super) fn golds(pages: impl Iterator<Item = (Option<[u32; 3]>, Goals)>) -> Golds {
    let missing: Vec<Option<Option<u32>>> = pages
        .map(|(lap, goals)| {
            let gold = in_hundredths(goals.time(Medal::Gold));
            let missing = lap.map(|lap| in_hundredths(lap).saturating_sub(gold));
            (missing != Some(0)).then_some(missing)
        })
        .collect();
    let still = missing.iter().enumerate();
    let still = still.filter_map(|(page, missing)| missing.map(|missing| (page, missing)));
    Golds {
        won: missing.iter().filter(|missing| missing.is_none()).count(),
        all: missing.len(),
        nearest: still.min_by_key(|(_, missing)| missing.unwrap_or(u32::MAX)),
    }
}

/// What is missing to a gold, in hundredths, where there is a lap.
pub(super) fn missing_text(missing: Option<u32>) -> Vec<u8> {
    missing.map_or(b"NOT DRIVEN YET".to_vec(), |missing| {
        let (seconds, hundredths) = (missing / 100, missing % 100);
        format!("{seconds}.{hundredths:02} SECONDS TOO SLOW").into_bytes()
    })
}

impl Menu {
    /// The golds with the page's car, if that is one as it is sold.
    fn golds(&self) -> Option<Golds> {
        let (car, own) = self.practice_car();
        let pages = self.assets.menu.texts.hall_of_fame.circuit_order.len() + 1;
        let of = |page| {
            let circuit = self.page_circuit(page);
            let lap = self.practice.best.lap(circuit, AS_SOLD + car);
            (lap, Goals::of(circuit, car, 0, 0))
        };
        (!own).then(|| golds((0..pages).map(of)))
    }

    /// The page N goes to from page `index`: the nearest gold's, if it is another.
    pub(super) fn next_gold(&self, index: usize) -> Option<usize> {
        let (page, _) = self.golds()?.nearest?;
        (page != index).then_some(page)
    }

    /// The part of page `index` on them; whether there is one.
    pub(super) fn draw_golds(&self, canvas: &mut Canvas, index: usize) -> bool {
        let Some(golds) = self.golds() else {
            return false;
        };
        let (y, rows, _) = PRACTICE_TABLE;
        let heading = format!("GOLDS WITH THIS CAR: {} OF {}", golds.won, golds.all);
        let (left, right) = HEADINGS;
        self.draw_heading(canvas, heading.as_bytes(), (left, y, right - left));
        let lines = match golds.nearest {
            None => vec![b"NONE IS MISSING".to_vec()],
            Some((page, missing)) => {
                let name = self.circuit_name(page).to_ascii_uppercase();
                let missing = missing_text(missing);
                let key: &[u8] = if page == index {
                    b"ENTER DRIVES IT"
                } else {
                    b"N GOES THERE"
                };
                let nearest = [b"NEAREST MISSING: ", name.as_slice()].concat();
                vec![nearest, missing, key.to_vec()]
            }
        };
        let medium = &self.graphics.medium;
        for (line, text) in lines.iter().enumerate() {
            let pen = (left + right) / 2 - medium.width(text) / 2;
            medium.draw(canvas, text, at(pen, y + rows + LINE_STEP * line));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lap that takes `more` hundredths than the gold's time.
    fn lap(goals: Goals, more: i32) -> Option<[u32; 3]> {
        let gold = in_hundredths(goals.time(Medal::Gold));
        Some([0, 0, gold.wrapping_add_signed(more)])
    }

    /// N leads to where the least is missing, and to a circuit nobody has driven only when there is
    /// no other; a gold won is none to go for, however near.
    #[test]
    fn the_nearest_gold_is_the_one_with_the_least_missing() {
        let goals: Vec<Goals> = (0..4).map(|circuit| Goals::of(circuit, 2, 0, 0)).collect();
        let of = |laps: [Option<i32>; 4]| {
            let laps = laps.iter().zip(&goals);
            golds(laps.map(|(more, &goals)| (more.and_then(|more| lap(goals, more)), goals)))
        };
        let stand = |won, nearest| Golds {
            won,
            all: 4,
            nearest,
        };
        let some = of([None, Some(250), Some(42), Some(0)]);
        assert_eq!(some, stand(1, Some((2, Some(42)))));
        assert_eq!(
            of([Some(-5), None, None, Some(0)]),
            stand(2, Some((1, None)))
        );
        assert_eq!(of([None; 4]), stand(0, Some((0, None))));
        assert_eq!(of([Some(-1); 4]), stand(4, None));
    }
}
