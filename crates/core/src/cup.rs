//! DeadRally's cup (docs/design/2026-12-31-cup-design.md): four Quick Races on four circuits against
//! the same three rivals, with points for the places. Its circuits, its table and its winner; the
//! menus play it ([`crate::menu`]), and `deadrally-headless races --cup` runs many of them.

mod chance;

use deadrally_gamedata::Sky;

use crate::campaign::Rand;
use crate::menu::results::POINTS;

pub(crate) const RACES: usize = 4;
const DRIVERS: usize = 4;
/// The skies of a Four Seasons Cup's races.
const SEASONS: [Sky; RACES] = [Sky::Day, Sky::Rain, Sky::Night, Sky::Storm];

/// A race's places, in the places on the grid.
pub(crate) type Places = [i32; DRIVERS];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cup {
    pub(crate) circuits: [usize; RACES],
    /// Whether it is a Four Seasons Cup, each race under a sky of its own.
    pub(crate) seasons: bool,
    raced: Vec<Places>,
}

impl Cup {
    /// A cup on four of the circuits in `order`, none of them the same track as another turned
    /// round, nor one of the `last` cup's.
    pub(crate) fn new(rand: &mut Rand, order: &[u8], last: Option<&Cup>) -> Cup {
        let tracks = order.len() / 2;
        let mut left: Vec<usize> = order.iter().map(|&circuit| usize::from(circuit)).collect();
        if let Some(last) = last {
            left.retain(|circuit| !last.circuits.contains(circuit));
        }
        let circuits = std::array::from_fn(|_| {
            let circuit = left[rand.next() as usize % left.len()];
            left.retain(|other| other % tracks != circuit % tracks);
            circuit
        });
        Cup {
            circuits,
            seasons: false,
            raced: Vec::new(),
        }
    }

    /// How many of its races are over, and with that which is the next.
    pub(crate) fn raced(&self) -> usize {
        self.raced.len()
    }

    /// The sky of race `race`, where the cup has one for it.
    pub(crate) fn sky(&self, race: usize) -> Option<Sky> {
        SEASONS.get(race).copied().filter(|_| self.seasons)
    }

    pub(crate) fn over(&self) -> bool {
        self.raced() == RACES
    }

    /// The next race is over with these places.
    pub(crate) fn race_over(&mut self, places: Places) {
        self.raced.push(places);
    }

    /// The place of the driver on the grid's place `slot` in race `race`, once it is over.
    pub(crate) fn place(&self, race: usize, slot: usize) -> Option<i32> {
        self.raced.get(race).map(|places| places[slot])
    }

    pub(crate) fn points(&self, slot: usize) -> i32 {
        self.raced.iter().map(|places| points(places[slot])).sum()
    }

    /// The drivers by their places on the grid, the best first. Of two with as many points the one
    /// who was better in the last race is before the other.
    pub(crate) fn table(&self) -> [usize; DRIVERS] {
        let mut table = std::array::from_fn(|slot| slot);
        let last = self.raced.last();
        table.sort_by_key(|&slot| (-self.points(slot), last.map(|places| places[slot])));
        table
    }
}

/// The points of a place, wrecked or not: those of the campaign's hard race.
pub(crate) fn points(place: i32) -> i32 {
    let [.., hard] = POINTS;
    hard.get(place as usize - 1).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER: [u8; 18] = [0, 7, 3, 1, 2, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17];

    /// A player who has just raced a cup must not get one of its circuits in the next, nor within a
    /// cup the same road twice, the other way round.
    #[test]
    fn a_cup_has_four_roads_and_the_next_one_other_circuits() {
        let mut rand = Rand::new(7);
        let mut last: Option<Cup> = None;
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..300 {
            let cup = Cup::new(&mut rand, &ORDER, last.as_ref());
            let roads: std::collections::BTreeSet<_> =
                cup.circuits.iter().map(|circuit| circuit % 9).collect();
            assert_eq!(roads.len(), RACES);
            if let Some(last) = &last {
                let again = |circuit| last.circuits.contains(circuit);
                assert!(!cup.circuits.iter().any(again));
            }
            seen.extend(cup.circuits);
            last = Some(cup);
        }
        assert_eq!(seen.len(), ORDER.len(), "each comes some time");
    }

    /// There is one winner, whatever the points: the last race is what is left in the memory.
    #[test]
    fn equal_points_go_by_the_last_race() {
        let mut cup = Cup::new(&mut Rand::new(1), &ORDER, None);
        assert_eq!(cup.table(), [0, 1, 2, 3], "the grid");
        for places in [[1, 2, 3, 4], [1, 2, 3, 4], [2, 1, 4, 3], [2, 1, 4, 3]] {
            assert!(!cup.over());
            cup.race_over(places);
        }
        assert!(cup.over());
        assert_eq!(cup.points(0), cup.points(1));
        assert_eq!(cup.table()[..2], [1, 0]);
        assert_eq!((cup.place(2, 2), cup.place(3, 3)), (Some(4), Some(3)));
    }
}
