//! Who the player meets in DeadRally's Quick Race (docs/design/2026-12-31-quick-race-design.md): for
//! each of the six cars as it is sold, three of the game's own drivers in cars that make a fair
//! fight of it, always the same three. `deadrally-headless races --quick` runs those races.

use deadrally_gamedata::assets::MenuAssets;

use crate::race::Driver;

/// The level the player's car is set up for (0x4330A5).
const PLAYER_LEVEL: usize = 3;
const LAST: i32 = crate::campaign::DRIVERS as i32;

/// A rival: whose face and name (the original's drivers by their faces), the car with its engine,
/// tires and armour, and the place in the ranking, which says how well they drive when DeadRally's
/// own opponents do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rival {
    face: usize,
    car: usize,
    upgrades: [i32; 3],
    rank: i32,
}

/// The race for a car: the easy, medium or hard one of a sign-up, with its laps, and the game's
/// difficulty as the opponents' cars go by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Meeting {
    pub(crate) race: usize,
    level: usize,
    /// In their places on the grid, before the player.
    rivals: [Rival; 3],
}

const fn rival(face: usize, car: usize, upgrades: [i32; 3], rank: i32) -> Rival {
    Rival {
        face,
        car,
        upgrades,
        rank,
    }
}

/// By the player's car.
const MEETINGS: [Meeting; 6] = [
    Meeting {
        race: 0,
        level: 0,
        rivals: [
            rival(19, 0, [1, 0, 0], 15),
            rival(18, 0, [0, 1, 0], 10),
            rival(17, 0, [0, 1, 0], 6),
        ],
    },
    Meeting {
        race: 0,
        level: 0,
        rivals: [
            rival(16, 0, [1, 2, 1], 16),
            rival(15, 1, [1, 0, 0], 11),
            rival(14, 1, [0, 1, 0], 6),
        ],
    },
    Meeting {
        race: 1,
        level: 1,
        rivals: [
            rival(13, 1, [2, 1, 1], 18),
            rival(12, 2, [0, 0, 0], 15),
            rival(11, 2, [0, 1, 0], 12),
        ],
    },
    Meeting {
        race: 1,
        level: 1,
        rivals: [
            rival(10, 2, [2, 2, 2], 17),
            rival(9, 3, [0, 0, 0], 13),
            rival(8, 3, [0, 0, 0], 9),
        ],
    },
    Meeting {
        race: 1,
        level: 1,
        rivals: [
            rival(7, 3, [2, 2, 2], 16),
            rival(6, 4, [0, 0, 0], 11),
            rival(5, 4, [0, 0, 0], 6),
        ],
    },
    Meeting {
        race: 1,
        level: 1,
        rivals: [
            rival(3, 4, [2, 2, 2], 18),
            rival(1, 5, [0, 0, 0], 16),
            rival(0, 5, [0, 0, 0], 13),
        ],
    },
];

impl Meeting {
    pub(crate) fn of(car: usize) -> &'static Meeting {
        &MEETINGS[car]
    }

    /// The face of the driver on the grid's place `slot`, or none of the player; and their car.
    pub(crate) fn face(&self, slot: usize) -> Option<usize> {
        self.rivals.get(slot).map(|rival| rival.face)
    }

    pub(crate) fn car(&self, slot: usize) -> Option<usize> {
        self.rivals.get(slot).map(|rival| rival.car)
    }

    /// The grid with the player called `name`, in `car` as it is sold and in `colour`; and their
    /// place on it, the last. Nobody carries what the Underground Market sells.
    pub(crate) fn grid(
        &self,
        menu: &MenuAssets,
        (name, colour): (Vec<u8>, [u8; 3]),
        car: usize,
    ) -> (Vec<Driver>, usize) {
        let driver = |name, colour, level, rival: Rival| Driver {
            name,
            car: rival.car,
            level,
            rank: rival.rank,
            engine: rival.upgrades[0],
            tires: rival.upgrades[1],
            armour: rival.upgrades[2],
            damage: 0,
            rocket: 0,
            mines: 0,
            spikes: false,
            colour,
        };
        let names = &menu.texts.campaign.driver_names;
        let mut grid: Vec<Driver> = self
            .rivals
            .iter()
            .map(|&rival| {
                let name = names[rival.face].to_ascii_uppercase();
                let colour = menu.car_colours.0[rival.face];
                driver(name, colour, self.level, rival)
            })
            .collect();
        let player = rival(0, car, [0; 3], LAST);
        grid.push(driver(name, colour, PLAYER_LEVEL, player));
        let last = grid.len() - 1;
        (grid, last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A driver met with one car is not met with another in a different one, and nobody is the
    /// player's equal by name: the one whose armour counts double stays at home.
    #[test]
    fn eighteen_different_drivers_race_in_cars_the_shop_sells() {
        const DUKE: usize = 2;
        let rivals = MEETINGS.iter().flat_map(|meeting| meeting.rivals);
        let faces: std::collections::BTreeSet<_> = rivals.clone().map(|rival| rival.face).collect();
        assert_eq!(faces.len(), 18);
        assert!(!faces.contains(&DUKE));
        let sold = [
            [1, 2, 1],
            [2, 2, 2],
            [2, 3, 2],
            [3, 3, 3],
            [3, 4, 3],
            [4, 4, 4],
        ];
        for rival in rivals {
            let most = sold[rival.car].iter();
            assert!(rival.upgrades.iter().zip(most).all(|(up, most)| up <= most));
        }
    }
}
