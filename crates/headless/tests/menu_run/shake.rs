//! An HD game whose view is jolted by blasts and crashes, beside one whose view is not, on the same
//! keys.

use super::sharp::{game, press};
use super::switch::{colours, own_cars};
use super::*;

const WIDE: usize = 384;
/// The HD picture's pixels in one of the original's, each way.
const TIMES: usize = 4;
/// The most the view goes off its place: three of the original's pixels.
const MOST: u32 = 3 * TIMES as u32;

/// Plays `ticks` of a run in both. The race, its sound and its files are the same at every tick, and
/// so are the status bar, wherever it is all in, and the original's picture. Gives how many ticks
/// of the race were compared, and at how many of them the view was off its place.
fn check(save: &Vec<u8>, (keys, held): (&[(u64, Key)], &[Held]), ticks: u64) -> (u32, u32) {
    let mut games = [false, true].map(|shake| {
        let mut game = game(Some(save), Some(own_cars()));
        game.set_wide_race(Some(WIDE as u32));
        game.set_smooth_race(true);
        game.set_look_ahead(2);
        game.set_shake(shake);
        game
    });
    let (mut raced, mut shaken) = (0, 0);
    for done in 0..ticks {
        let states = games.each_mut().map(|game| {
            press(game, (keys, held), done);
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            let files = (game.take_saved_game(), game.take_config());
            (sound, files, game.race_trace(), game.menu_waits())
        });
        assert!(states[0] == states[1], "another race at tick {done}");
        let fraction = FRACTIONS[(done % FRACTIONS.len() as u64) as usize];
        let views = games.each_mut().map(|game| {
            game.draw_between(fraction);
            game.hd_race_view()
        });
        let [Some(still), Some(jolted)] = views else {
            continue;
        };
        raced += 1;
        let off = [still.0.abs_diff(jolted.0), still.1.abs_diff(jolted.1)];
        assert!(off.iter().all(|&off| off <= MOST), "tick {done}: {off:?}");
        let moved = off != [0, 0];
        shaken += u32::from(moved);
        if !moved && done % 31 != 0 {
            continue;
        }
        let left = games[0].track_view().map(|view| view.left);
        let shown = games.each_ref().map(|game| colours(&game.frame()));
        if !moved {
            assert!(shown[0] == shown[1], "at rest, tick {done}");
        } else if left == Some(64 * TIMES as u32) {
            let bar = |shown: &[u8]| -> Vec<u8> {
                let rows = shown.chunks(WIDE * TIMES * 4);
                rows.flat_map(|row| &row[..64 * TIMES * 4])
                    .copied()
                    .collect()
            };
            assert!(bar(&shown[0]) == bar(&shown[1]), "the bar, tick {done}");
        }
        let original = games.each_mut().map(|game| {
            game.show_original(true);
            let shown = colours(&game.frame());
            game.show_original(false);
            shown
        });
        assert!(original[0] == original[1], "the original's, tick {done}");
    }
    (raced, shaken)
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_jolted_view_is_the_same_race() {
    // The status bar away and back, the pauses and the help; a mine under the player's car; and a
    // wreck. The jolts are there, and most of the race goes by without.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let texts = &assets.menu.texts;
    let every_key = armed_save(texts, 37, [4, 1, 1]);
    let held = every_key_held();
    let (raced, shaken) = check(&every_key, (&RACE_START_KEYS, &held), 6_600);
    assert!(raced > 1_000 && shaken * 4 < raced, "{raced} {shaken}");
    let mines = armed_save(texts, 37, [3, 0, 0]);
    let (raced, shaken) = check(&mines, (&RACE_START_KEYS, &MINES_HELD), 4_000);
    assert!(shaken > 5 && shaken * 4 < raced, "{raced} {shaken}");
    let wreck = armed_save(texts, 99, [1, 0, 0]);
    let (raced, shaken) = check(&wreck, (&RESULTS_KEYS, &RESULTS_HELD), 5_000);
    assert!(shaken > 5 && shaken * 4 < raced, "{raced} {shaken}");
}
