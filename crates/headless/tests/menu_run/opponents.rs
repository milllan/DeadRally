//! DeadRally's own opponents (docs/design/2026-12-30-smart-opponents-design.md): in races nobody
//! plays, and in a race of the campaign.

use deadrally_core::trials::{self, Drive, Pilot, Rules, Trial};

use super::sharp::{game, press};
use super::*;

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
        rules: Rules::Laps,
        wet: false,
    }
}

fn run(assets: &Assets, trial: &Trial) -> Vec<Drive> {
    trials::run(assets, trial, |_, _, _| {})
}

/// What the player chooses DeadRally's opponents for: they are faster round the track than the
/// original's in the same cars, on tracks of both kinds, and all come home that are not wrecked. And a race with them
/// is the same each time, as every race is.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_smart_opponents_are_faster_and_race_the_same_race_each_time() {
    let assets = Assets::load(&located().validation).unwrap();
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
        let home = |drive: &Drive| drive.behind.is_some() || drive.damage >= 100;
        assert!(smart.1.iter().all(home), "{circuit}: {:?}", smart.1);
        assert_eq!(run(&assets, &trial(circuit, Pilot::Smart)), smart.1);
    }
}

/// Pushed by a car that never lets go of its accelerator, against the edge of the track's picture or
/// side by side with another opponent, one is free after some seconds. In the first of these races
/// the two stood in the corner until the race was given up; now all four finish it. In the second
/// the guns make wrecks of two cars, laps after they have come free.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn an_opponent_comes_free_of_a_car_that_pushes_it() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let race = |(circuit, car, seed): (usize, usize, u32)| {
        let pilots = (Pilot::Simple, Pilot::Smart);
        let of = (circuit - 1, car - 1);
        trials::quick(&assets, of, pilots, seed, (Rules::Laps, false))
    };
    for (start, all_finish) in [((10, 2, 4), true), ((12, 5, 5), false)] {
        for drive in race(start) {
            assert!(drive.longest_held_up < 357, "{start:?}: {drive:?}");
            let finished = drive.laps.len() == 4 && drive.damage < 100;
            assert!(finished || !all_finish, "{start:?}: {drive:?}");
        }
    }
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn with_the_original_s_chosen_the_race_is_the_original_s() {
    // The menu's row changes nothing but its own letters: tick by tick, with rand(), the race is
    // the one a game without the choice has. With DeadRally's it is another, the same each time
    // and in HD too.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = test_save(&assets.menu.texts);
    let play = |smart: Option<bool>, hd: bool| {
        let mut game = game(Some(&save), hd.then(CarPictures::default));
        if let Some(smart) = smart {
            game.set_smart_opponents(smart);
        }
        let mut race = Vec::new();
        for done in 0..5_000 {
            press(&mut game, (&RACE_START_KEYS, &[]), done);
            game.tick();
            game.take_audio(&mut Vec::new());
            race.extend(game.race_trace());
        }
        assert!(race.len() > 1_500, "{} ticks raced", race.len());
        race
    };
    let original = play(None, false);
    assert!(play(Some(false), false) == original);
    let smart = play(Some(true), false);
    assert!(smart != original);
    assert!(play(Some(true), true) == smart);
}
