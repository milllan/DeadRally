//! An HD game by night, in the rain and in a storm, beside one by day, on the same keys.

use super::sharp::{game, press};
use super::switch::{colours, own_cars};
use super::*;
use deadrally_gamedata::Sky;

const WIDE: usize = 384;
/// The status bar's columns in the HD picture.
const BAR: usize = 64 * 4;

/// N, which steps through the skies in a race.
const SKY: Key = Key::N;

/// Plays `ticks` of a run under each sky at once. At every tick the race and its files are the
/// same, and by night the sound; the panel, where it is all in, and the original's picture are to
/// the pixel those of the day. Gives how many ticks of the race's picture were compared.
fn check(save: &Vec<u8>, (keys, held): (&[(u64, Key)], &[Held]), ticks: u64) -> u32 {
    let mut games = Sky::ALL.map(|sky| {
        let mut game = game(Some(save), Some(own_cars()));
        game.set_wide_race(Some(WIDE as u32));
        game.set_smooth_race(true);
        game.set_slick(true);
        game.set_sky(sky);
        game
    });
    let mut raced = 0;
    for done in 0..ticks {
        let states = games.each_mut().map(|game| {
            press(game, (keys, held), done);
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            let files = (game.take_saved_game(), game.take_config());
            (files, game.race_trace(), game.menu_waits(), sound)
        });
        let [day, others @ ..] = &states;
        for (other, sky) in others.iter().zip(&Sky::ALL[1..]) {
            let same = (&day.0, &day.1, &day.2) == (&other.0, &other.1, &other.2);
            assert!(same, "another race at tick {done}: {sky:?}");
        }
        assert!(day.3 == states[1].3, "the night's sound at tick {done}");
        let fraction = FRACTIONS[(done % FRACTIONS.len() as u64) as usize];
        for game in &mut games {
            game.draw_between(fraction);
        }
        let Some(view) = games[0].track_view().filter(|_| done % 7 == 0) else {
            continue;
        };
        raced += 1;
        let shown = games.each_ref().map(|game| colours(&game.frame()));
        let original = games.each_mut().map(|game| {
            game.show_original(true);
            let shown = colours(&game.frame());
            game.show_original(false);
            shown
        });
        for (at, sky) in Sky::ALL.iter().enumerate().skip(1) {
            assert!(
                original[0] == original[at],
                "the original's, {done} {sky:?}"
            );
            if view.left as usize != BAR {
                continue;
            }
            let rows = shown[0].chunks(WIDE * 16).zip(shown[at].chunks(WIDE * 16));
            let mut others = 0;
            for (day, other) in rows {
                assert!(
                    day[..BAR * 4] == other[..BAR * 4],
                    "the bar, {done} {sky:?}"
                );
                others += usize::from(day[BAR * 4..] != other[BAR * 4..]);
            }
            assert!(others > 700, "{sky:?} looks like the day at tick {done}");
        }
    }
    raced
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn every_sky_has_the_same_race() {
    // The status bar away and back, the pauses and the help; mines; and a wreck and the race's end.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let texts = &assets.menu.texts;
    let every_key = armed_save(texts, 37, [4, 1, 1]);
    let held = every_key_held();
    assert!(check(&every_key, (&RACE_START_KEYS, &held), 6_600) > 150);
    let mines = armed_save(texts, 37, [3, 0, 0]);
    assert!(check(&mines, (&RACE_START_KEYS, &MINES_HELD), 4_000) > 50);
    let wreck = armed_save(texts, 99, [1, 0, 0]);
    assert!(check(&wreck, (&RESULTS_KEYS, &RESULTS_HELD), 5_000) > 50);
}

/// The key steps through the skies while the race runs and what it leaves is every race's; through
/// all of them it is day again, to the bit as it would have been but for the marks the rain has
/// washed out, and as quiet.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_key_steps_through_the_skies() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 37, [3, 0, 0]);
    let mut games = [false, true].map(|_| {
        let mut game = game(Some(&save), Some(own_cars()));
        game.set_wide_race(Some(WIDE as u32));
        game
    });
    let steps = [(3_450, Sky::Night), (3_470, Sky::Rain), (3_500, Sky::Storm)];
    for done in 0..4_500 {
        let sounds = games.each_mut().map(|game| {
            press(game, (&RACE_START_KEYS, &[]), done);
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            sound
        });
        let [day, stepped] = &mut games;
        let pressed = steps.iter().map(|step| step.0).chain([3_600]);
        for at in pressed {
            let held = at..at + 5;
            if done == held.start || done == held.end {
                let pressed = done == held.start;
                stepped.input(InputEvent::Key { key: SKY, pressed });
            }
        }
        let after = steps.iter().rfind(|step| step.0 + 4 <= done);
        let sky = after.map_or(Sky::Day, |step| step.1);
        if (3_600..3_610).contains(&done) || steps.iter().any(|step| done.abs_diff(step.0) < 6) {
            continue;
        }
        let sky = if done > 3_600 { Sky::Day } else { sky };
        assert_eq!(stepped.hd_picture().sky, sky, "tick {done}");
        if sky == Sky::Day && !(3_440..=4_400).contains(&done) {
            assert!(sounds[0] == sounds[1], "the sound at tick {done}");
            assert_eq!(day.race_trace(), stepped.race_trace());
            if done % 50 == 0 {
                let shown = [day, stepped].map(|game| colours(&game.frame()));
                let differ = shown[0].iter().zip(&shown[1]).filter(|(a, b)| a != b);
                assert!(differ.count() < 20_000, "tick {done}");
            }
        }
    }
}
