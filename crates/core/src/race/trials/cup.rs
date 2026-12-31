//! Cups nobody plays (`deadrally-headless races --cup`): how many a driver wins with each car, and
//! how long they stay open.

use deadrally_gamedata::Sky;
use deadrally_gamedata::assets::Assets;

use super::{Pilot, Rules, quick};
use crate::campaign::Rand;
use crate::cup::{Cup, points};

/// How a cup went, the drivers in their places on the grid, the player the last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cupped {
    /// Each race's places.
    pub places: [[i32; 4]; 4],
    /// Who won it, and who led before the last race.
    pub winner: usize,
    pub leader: usize,
    /// Whether another than the leader could still win it then, and the player.
    pub open: bool,
    pub open_to_player: bool,
    /// Whether the points of the first two were the same at the end.
    pub equal: bool,
}

/// The cup of `seed` in `car`, that of the four `seasons` or the ordinary one, driven as [`quick`]'s races are.
///
/// # Panics
///
/// If a track does not decode ([`Assets::load`] does not look at it).
pub fn cup(
    assets: &Assets,
    (car, seasons): (usize, bool),
    pilots: (Pilot, Pilot),
    seed: u32,
) -> Cupped {
    let order = &assets.menu.texts.hall_of_fame.circuit_order;
    let mut cup = Cup::new(&mut Rand::new(seed), order, None);
    cup.seasons = seasons;
    let mut cupped = Cupped::default();
    for (race, circuit) in cup.circuits.into_iter().enumerate() {
        if race + 1 == cup.circuits.len() {
            let table = cup.table();
            // The first place against the last, and with as many points the last race decides.
            let could = |slot: usize| cup.points(slot) + points(1) >= cup.points(table[0]);
            cupped.leader = table[0];
            cupped.open = could(table[1]);
            cupped.open_to_player = could(3);
        }
        let drives = quick(
            assets,
            (circuit, car),
            pilots,
            4 * seed + race as u32,
            (Rules::Laps, cup.sky(race).is_some_and(Sky::is_wet)),
        );
        cupped.places[race] = std::array::from_fn(|slot| drives[slot].place);
        cup.race_over(cupped.places[race]);
    }
    let table = cup.table();
    cupped.winner = table[0];
    cupped.equal = cup.points(table[0]) == cup.points(table[1]);
    cupped
}
