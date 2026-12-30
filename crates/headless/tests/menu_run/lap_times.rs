//! The lap times of an HD game's races, and what its results say of a new personal best
//! (docs/design/2026-12-30-lap-times-design.md), on the leader turn's race: the Dervish's four laps
//! of Holocaust in 2:05.58, the best of them 0:31.07.

use deadrally_gamedata::save_game::PersonalBest;

use super::sharp::{check_games, game, press};
use super::*;

/// The ticks a lap's end shows.
const SHOWN: u64 = 210;
/// The race's columns and rows, and those the lap's end keeps to, in the original's pixels.
const WIDE: usize = 384;
const COLUMNS: std::ops::Range<usize> = 180..268;
const ROWS: std::ops::Range<usize> = 6..29;
/// The statistics after the race, and where they have the race's rows: left, top, right, foot.
const STATISTICS: u64 = 14_050;
const RACE_PART: [usize; 4] = [354, 230, 624, 430];

/// The leader turn's game, the player's best lap and four laps there these.
fn save(lap: Option<[u32; 3]>, race: Option<[u32; 3]>) -> Vec<u8> {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let mut best = PersonalBest::default();
    if let Some(lap) = lap {
        best.keep_lap(7, 1, lap);
    }
    if let Some(race) = race {
        best.keep_race(7, 4, 1, race);
    }
    [leader_turn_save(&assets.menu.texts), best.to_bytes()].concat()
}

/// The race driven, its box closed, and on to the statistics.
fn held() -> Vec<Held> {
    let keys = include_str!("../leader-turn.keys");
    let mut held = leader_turn_held("leader-turn.keys", keys, 12_823);
    held.extend([13_050, 13_400, 13_750].map(|tick| (tick, Key::Enter, 7)));
    held
}

/// Where two frames of the same size differ: the first and last columns and rows.
fn difference(one: &Frame<'_>, other: &Frame<'_>) -> Option<[usize; 4]> {
    assert_eq!((one.width, one.palette), (other.width, other.palette));
    let width = one.width as usize;
    let pairs = one.pixels.iter().zip(other.pixels).enumerate();
    let places = pairs.filter(|(_, (one, other))| one != other);
    places.fold(None, |area: Option<[usize; 4]>, (at, _)| {
        let (x, y) = (at % width, at / width);
        let [left, top, right, foot] = area.unwrap_or([x, y, x, y]);
        Some([left.min(x), top.min(y), right.max(x), foot.max(y)])
    })
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn each_lap_s_end_shows_and_nothing_else_of_the_race_changes() {
    // With the lap times and without them it is the same race, tick by tick, with its sound and
    // rand(). In both pictures they show at the end of each of the four laps, the last too, for as
    // long as in a practice, and nowhere but in the middle of the view's top.
    let save = save(Some([0, 31, 45]), None);
    let held = held();
    let mut games = [true, false].map(|on| {
        let mut game = game(Some(&save), Some(CarPictures::default()));
        game.set_wide_race(Some(WIDE as u32));
        game.keep_opponents_still();
        let mut picture = game.hd_picture();
        picture.lap_times = on;
        game.set_hd_picture(picture);
        game
    });
    let mut shown = [Vec::new(), Vec::new()];
    for done in 0..12_700 {
        let [one, other] = games.each_mut().map(|game| {
            press(game, (&RACE_START_KEYS, &held), done);
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            (sound, game.race_trace())
        });
        assert!(one == other, "another race at tick {done}");
        if one.1.is_none() {
            continue;
        }
        for (original, times) in [(false, 4), (true, 1)] {
            for game in &mut games {
                game.show_original(original);
            }
            let Some([left, top, right, foot]) = difference(&games[0].frame(), &games[1].frame())
            else {
                continue;
            };
            let inside = COLUMNS.contains(&(left / times))
                && COLUMNS.contains(&(right / times))
                && ROWS.contains(&(top / times))
                && ROWS.contains(&(foot / times));
            assert!(inside, "tick {done}: {left} {top} to {right} {foot}");
            shown[usize::from(original)].push(done);
        }
    }
    assert_eq!(shown[0], shown[1], "in both pictures at once");
    let laps: Vec<_> = shown[0].chunk_by(|tick, next| tick + 1 == *next).collect();
    assert_eq!(laps.len(), 4);
    for lap in laps {
        assert!((lap.len() as u64).abs_diff(SHOWN) <= 2, "{}", lap.len());
    }
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_results_say_what_was_a_new_personal_best() {
    // The word comes for the lap, the race or both, when the player's best before was slower, and
    // only among the race's rows. Without one, with none before it, and without HD the results are
    // the original's.
    let held = held();
    let statistics = |save: &Vec<u8>, hd: bool| {
        let mut game = game(Some(save), None);
        game.set_hd_race(hd);
        game.keep_opponents_still();
        for done in 0..STATISTICS {
            press(&mut game, (&RACE_START_KEYS, &held), done);
            game.tick();
            game.take_audio(&mut Vec::new());
        }
        game
    };
    let (slow_lap, slow_race) = (Some([0, 31, 45]), Some([2, 6, 0]));
    let plain = statistics(&save(slow_lap, slow_race), false);
    let mut seen: Vec<Vec<u8>> = vec![plain.frame().pixels.to_vec()];
    for (lap, race) in [
        (None, None),
        (Some([0, 31, 7]), Some([2, 5, 0])),
        (slow_lap, Some([2, 5, 58])),
        (None, slow_race),
        (slow_lap, slow_race),
    ] {
        let game = statistics(&save(lap, race), true);
        let place = difference(&game.frame(), &plain.frame());
        if lap != slow_lap && race != slow_race {
            assert_eq!(place, None, "{lap:?} {race:?}");
            continue;
        }
        let [left, top, right, foot] = place.expect("the word");
        let [from, first, to, last] = RACE_PART;
        assert!(from < left && right < to && first < top && foot < last);
        let pixels = game.frame().pixels.to_vec();
        // The rows give way for a word, so look where the words themselves are: "NEW" and a half
        // lies between the rows' names and their values, where there is nothing else.
        let word = |rows: std::ops::Range<usize>| {
            let mut places = rows.flat_map(|y| (486..524).map(move |x| y * 640 + x));
            places.any(|at| pixels[at] != seen[0][at])
        };
        let words = (word(415..422), word(385..399));
        assert_eq!(words, (lap == slow_lap, race == slow_race), "{lap:?}");
        assert!(!seen.contains(&pixels), "{lap:?} {race:?}");
        seen.push(pixels);
    }
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sharp_results_say_it_in_the_original_s_letters() {
    // The longest there can be, too: a first race of an hour.
    let save = save(Some([12, 0, 0]), Some([59, 59, 99]));
    let mut plain = game(Some(&save), None);
    plain.set_hd_race(true);
    let sharp = game(Some(&save), Some(CarPictures::default()));
    let mut games = [plain, sharp];
    for game in &mut games {
        game.keep_opponents_still();
    }
    check_games(games, &RACE_START_KEYS, &held(), STATISTICS + 50);
}
