//! The medals' table against the game it was measured in: when a circuit, a car or the driver
//! changes so much that the times no longer fit, this says so, and `deadrally-headless medals`
//! makes the table anew.

use deadrally_core::medals::{Goals, Medal, TRACKS, Track};
use deadrally_core::trials::{Alone, Hand, alone};
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::dr_cfg::ARENA;
use deadrally_gamedata::locate;

fn assets() -> Assets {
    let data = std::env::var_os("DEADRALLY_DATA").expect("DEADRALLY_DATA names the game data");
    let located = locate(None, Some(&data), None).unwrap_or_else(|error| panic!("{error}"));
    Assets::load(&located.validation).unwrap_or_else(|error| panic!("{error}"))
}

/// Were there an upgrade more or less, a player would drive for another car's times.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_table_has_every_upgrade_the_shop_sells() {
    let cars = assets().menu.texts.campaign.cars;
    for track in &TRACKS {
        for (engines, spec) in track.fastest.iter().zip(&cars) {
            assert_eq!(engines.len(), spec.upgrades[0] as usize + 1);
            for tires in *engines {
                assert_eq!(tires.len(), spec.upgrades[1] as usize + 1);
            }
        }
    }
}

/// Gold is possible and not a gift on every circuit, with every car, as it is sold and with all its
/// upgrades: two tries of the driver that made the table win it, and neither is much faster than the
/// table says it can be.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_driver_still_wins_gold_with_the_laps_of_the_table() {
    let assets = assets();
    for circuit in 0..=ARENA {
        let car = circuit % 6;
        let most = assets.menu.texts.campaign.cars[car].upgrades;
        // Each car both ways.
        let upgrades = if circuit % 4 < 2 {
            [0, 0]
        } else {
            [most[0], most[1]]
        };
        let laps = [(1.0, 0.35), (1.4, 0.7)].map(|(corners, short)| {
            let drive = Alone {
                circuit,
                car,
                upgrades,
                hand: Some(Hand {
                    corners,
                    short,
                    strips: false,
                }),
                laps: 3,
                seed: 1,
            };
            alone(&assets, &drive, |_, _, _| {})
        });
        let best = laps.iter().flatten().map(|lap| lap.time).min();
        let best = best.expect("it comes round");
        let [engine, tires] = upgrades.map(|level| level as usize);
        let fastest = u32::from(Track::of(circuit).fastest[car][engine][tires]);
        let goals = Goals::of(circuit, car, upgrades[0], upgrades[1]);
        let name = format!("circuit {circuit} car {car} {upgrades:?}: {best}, {fastest}");
        assert_eq!(goals.won([0, 0, best]), Some(Medal::Gold), "{name}");
        assert!(best * 100 > fastest * 98, "{name}");
    }
}
