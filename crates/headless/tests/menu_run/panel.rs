//! The panel of an HD race: the original's own pixels, those made sharp, and the one drawn anew
//! (F8), each in a game of its own beside one that steps through them.

use deadrally_gamedata::RacePanel;

use super::sharp::{game, press, test_game};
use super::switch::{colours, is_wavering, own_cars};
use super::*;

/// The race's columns, and those of the panel; how many times larger the HD picture is.
const WIDE: usize = 384;
const PANEL: usize = 64;
const TIMES: usize = 4;
/// The ticks a panel shows before the next, and from one compared tick to the next: primes, so
/// that they fall anywhere in what comes round.
const SHOWN: u64 = 23;
const COMPARED_EVERY: u64 = 3;

/// What the ticks compared were like.
#[derive(Debug, Default)]
struct Seen {
    /// Those whose panel was the original's all over, and those in which something else showed in
    /// its place, too.
    whole: u32,
    partly: u32,
    wavering: u32,
}

/// Plays `ticks` of a run, each played by `play`, in four games: one with each panel, and one that
/// steps through them. The race is the same in all; right of the panel so is the picture; the
/// original's panel is what F11 shows, to the pixel, but where something lies over it that the
/// others have there too, or under the squares of the pause's box as they fly, which F11 has on
/// whole pixels; and the game that steps shows what the one with that panel shows.
fn check(mut games: [Game; 4], ticks: u64, mut play: impl FnMut(usize, &mut Game, u64)) -> Seen {
    let mut seen = Seen::default();
    let mut panel = RacePanel::New;
    // What the race told last, and what F11 showed as it came to a stand.
    let (mut told, mut stood) = (None, None);
    for (game, panel) in games.iter_mut().zip(RacePanel::ALL) {
        game.set_panel(panel);
    }
    for done in 0..ticks {
        let mut number = 0;
        let states = games.each_mut().map(|game| {
            play(number, game, done);
            number += 1;
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            let files = (game.take_saved_game(), game.take_config());
            (sound, files, game.race_trace(), game.menu_waits())
        });
        for state in &states[1..] {
            assert!(states[0] == *state, "another race at tick {done}");
        }
        if done % SHOWN == 0 {
            panel = panel.next();
            games[3].set_panel(panel);
        }
        games[0].show_original(true);
        let meant = colours(&games[0].frame());
        games[0].show_original(false);
        if told != states[0].2 {
            (told, stood) = (states[0].2.clone(), None);
        } else if stood.is_none() {
            stood = Some(meant.clone());
        }
        if done % COMPARED_EVERY != 0 || states[0].2.is_none() {
            continue;
        }
        let fraction = [0.0, 0.3, 0.0, 0.8][(done / COMPARED_EVERY % 4) as usize];
        let shown = games.each_mut().map(|game| {
            game.draw_between(fraction);
            colours(&game.frame())
        });
        let same = RacePanel::ALL.iter().position(|of| *of == panel);
        assert!(shown[3] == shown[same.unwrap()], "stepped, tick {done}");
        let row = WIDE * TIMES * 4;
        if shown[0].len() != row * 200 * TIMES {
            // The race's last tick.
            continue;
        }
        let pixels = shown.each_ref().map(|shown| shown.as_chunks::<4>().0);
        let [original, sharp, new, _] = pixels;
        for (y, rows) in original.chunks(WIDE * TIMES).enumerate() {
            let beside = y * WIDE * TIMES + PANEL * TIMES..(y + 1) * WIDE * TIMES;
            let right = &rows[PANEL * TIMES..];
            let is_same = right == &sharp[beside.clone()] && right == &new[beside];
            assert!(is_same, "beside the panel, tick {done}, row {y}");
        }
        if fraction > 0.0 {
            continue;
        }
        let stands = stood.as_ref().unwrap_or(&meant).as_chunks::<4>().0;
        let meant = meant.as_chunks::<4>().0;
        let mut others = 0;
        for y in 0..200 * TIMES {
            for x in 0..PANEL * TIMES {
                let at = y * WIDE * TIMES + x;
                let from = y / TIMES * WIDE + x / TIMES;
                if original[at] != meant[from] {
                    let over = original[at] == sharp[at] && original[at] == new[at]
                        || original[at] == stands[from];
                    assert!(over, "the panel, tick {done}: ({x}, {y})");
                    others += 1;
                }
            }
        }
        seen.whole += u32::from(others == 0);
        seen.partly += u32::from(others > 0);
        seen.wavering += u32::from(is_wavering(states[0].2.as_deref()));
    }
    seen
}

fn check_run(save: Option<&Vec<u8>>, (keys, held): (&[(u64, Key)], &[Held]), ticks: u64) -> Seen {
    let games = [(); 4].map(|()| {
        let mut game = game(save, Some(own_cars()));
        game.set_wide_race(Some(WIDE as u32));
        game.set_smooth_race(true);
        if save == test_game().as_ref() {
            // On the way to the effect power-up the others push the car off.
            game.keep_opponents_still();
        }
        game
    });
    check(games, ticks, |_, game, done| {
        press(game, (keys, held), done);
        game.tick();
    })
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_original_s_panel_is_f11_s_whatever_shows() {
    // The intro, the pauses, the help, the status bar away and back and the race abandoned; a
    // wreck with its cross and the race's end; the effect power-up's waves; the Arena, whose empty
    // places are hatched.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let texts = &assets.menu.texts;
    let every_key = armed_save(texts, 37, [4, 1, 1]);
    let held = every_key_held();
    let seen = check_run(Some(&every_key), (&RACE_START_KEYS, &held), 6_600);
    assert!(seen.whole > 150 && seen.partly > 50, "{seen:?}");
    let wreck = armed_save(texts, 99, [1, 0, 0]);
    let seen = check_run(Some(&wreck), (&RESULTS_KEYS, &RESULTS_HELD), 7_160);
    assert!(seen.whole > 200, "{seen:?}");
    let waves = (&RACE_START_KEYS[..], &EFFECT_HELD[..]);
    let seen = check_run(test_game().as_ref(), waves, 4_720);
    assert!(seen.whole > 200 && seen.wavering > 30, "{seen:?}");
    let seen = check_run(Some(&leader_save(texts)), (&ARENA_KEYS, &ARENA_HELD), 4_000);
    assert!(seen.whole > 100, "{seen:?}");
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_practice_has_every_panel_too() {
    // Its bar has neither places nor other drivers, and the lap's time and gap stand beside it.
    let games = [(); 4].map(|()| {
        let mut game = practice::game_on(|_| {});
        practice::to_the_page(&mut game, practice::PAGE);
        practice::start(&mut game);
        game
    });
    let mut drivers = [(); 4].map(|()| practice::Driver::default());
    let seen = check(games, 1_700, |number, game, _| {
        drivers[number].tick(game);
    });
    assert!(seen.whole > 200, "{seen:?}");
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_track_shows_only_while_the_race_moves() {
    // The list of keys goes by it: over the intro's tilt, a pause, the help or the race's end it
    // would hang in the air, and over the status bar hide a driver's place.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 37, [4, 1, 1]);
    let held = every_key_held();
    for (wide, in_window) in [(Some(384), false), (None, true)] {
        let mut game = game(Some(&save), Some(own_cars()));
        game.set_wide_race(wide);
        // The race's first tick after it stood shows the frame it stood on.
        let (mut told, mut still) = (None, 0);
        let (mut moving, mut standing) = (0, 0);
        let mut lefts = std::collections::BTreeSet::new();
        for done in 0..6_600 {
            press(&mut game, (&RACE_START_KEYS, &held), done);
            game.tick();
            let now = game.race_trace();
            let view = game.track_view();
            still = if now == told { still + 1 } else { 0 };
            if still > 1 {
                assert_eq!(view, None, "tick {done}");
                standing += u32::from(now.is_some());
            }
            told = now;
            let Some(view) = view else {
                continue;
            };
            assert_eq!(view.columns, wide.unwrap_or(320) * 4);
            assert!(!view.practice && !view.retry && !view.in_window);
            game.show_original(true);
            let original = game.track_view().expect("the same moment");
            game.show_original(false);
            assert_eq!((original.left, original.in_window), (view.left, in_window));
            lefts.insert(view.left);
            moving += 1;
        }
        assert!(moving > 1_000 && standing > 500, "{moving} {standing}");
        assert!(lefts.first() == Some(&0) && lefts.last() == Some(&256) && lefts.len() > 10);
    }
    let mut game = practice::game_on(|_| {});
    practice::to_the_page(&mut game, practice::PAGE);
    practice::start(&mut game);
    let view = game.track_view().expect("a practice moves");
    assert!(view.practice && view.retry);
}
