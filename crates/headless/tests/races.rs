//! How the opponents drive (docs/design/2026-12-30-smart-opponents-design.md), in races nobody plays.

mod common;

use deadrally_core::trials::{self, Drive, Pilot, Trial};
use deadrally_gamedata::assets::Assets;

fn trial(circuit: usize, pilot: Pilot) -> Trial {
    Trial {
        circuit,
        seed: 1,
        difficulty: 1,
        race: 2,
        rank: 3,
        player: pilot,
        opponents: pilot,
        even: true,
    }
}

fn run(assets: &Assets, trial: &Trial) -> Vec<Drive> {
    trials::run(assets, trial, |_, _, _| {})
}

/// What the player chooses DeadRally's opponents for: they are faster round the track than the
/// original's in the same cars, on tracks of both kinds, and all come home. And a race with them
/// is the same each time, as every race is.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_smart_opponents_are_faster_and_race_the_same_race_each_time() {
    let assets = Assets::load(&common::located().validation).unwrap();
    // The original's lap, for each: the desert's bends, the quarry's walls, the other way round.
    for circuit in [4, 3, 12] {
        let [original, smart] = [Pilot::Original, Pilot::Smart].map(|pilot| {
            let drives = run(&assets, &trial(circuit, pilot));
            let laps = drives.iter().flat_map(|drive| &drive.laps);
            (laps.clone().sum::<u32>() / laps.count() as u32, drives)
        });
        assert!(
            smart.0 < original.0,
            "{circuit}: {} {}",
            smart.0,
            original.0
        );
        assert!(smart.1.iter().all(|drive| !drive.laps.is_empty()));
        assert_eq!(run(&assets, &trial(circuit, Pilot::Smart)), smart.1);
    }
}
