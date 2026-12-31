//! Quick Races nobody plays, to see whether the player's rivals make a fair fight of it
//! (`deadrally-headless races --quick`).

use deadrally_gamedata::assets::Assets;

use super::{Drive, Field, Pilot, Rules, Trial, drive};
use crate::campaign::Rand;
use crate::rivals::Meeting;

/// The Quick Race by `rules` on `circuit`, its road `wet` or dry, in `car`, the player's car driven by `player` and the others by
/// `opponents`: each car's drive, the player's the last.
///
/// # Panics
///
/// If the track does not decode ([`Assets::load`] does not look at it).
pub fn quick(
    assets: &Assets,
    (circuit, car): (usize, usize),
    (player, opponents): (Pilot, Pilot),
    seed: u32,
    (rules, wet): (Rules, bool),
) -> Vec<Drive> {
    let menu = &assets.menu;
    let meeting = Meeting::of(car);
    let (drivers, place) = meeting.grid(menu, (b"PLAYER".to_vec(), [63; 3]), car);
    let trial = Trial {
        circuit,
        seed,
        difficulty: 0,
        race: meeting.race,
        rank: 20,
        player,
        opponents,
        even: false,
        rules,
        wet,
    };
    let field = Field {
        drivers,
        player: place,
        money: false,
    };
    // Each race another one.
    let mut rand = Rand::new(108 * seed + (6 * circuit + car) as u32);
    drive(assets, &trial, field, &mut rand, |_, _, _| {}).1
}
