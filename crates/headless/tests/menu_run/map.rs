//! An HD game that shows the map of the circuit in its races, beside one that does not, on the same
//! keys; and the key that turns it.

use super::practice::{PAGE, game_on, hold, press, run, start, to_the_page};
use super::sharp;
use super::switch::{colours, own_cars};
use super::*;

const WIDE: usize = 384;
const TIMES: usize = 4;
/// The most of the picture's columns at its right and rows at its foot the map may touch.
const CORNER: (usize, usize) = (290, 250);

/// Plays `ticks` of a run in both. The race, its sound and its files are the same at every tick, and
/// so are the original's picture and all of the HD one but the corner. Gives how many ticks were
/// compared.
fn check(save: &Vec<u8>, (keys, held): (&[(u64, Key)], &[Held]), slick: bool, ticks: u64) -> u32 {
    let mut games = [false, true].map(|map| {
        let mut game = sharp::game(Some(save), Some(own_cars()));
        game.set_wide_race(Some(WIDE as u32));
        game.set_smooth_race(true);
        game.set_slick(slick);
        game.set_map(map);
        game
    });
    let mut compared = 0;
    for done in 0..ticks {
        let states = games.each_mut().map(|game| {
            sharp::press(game, (keys, held), done);
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            let files = (game.take_saved_game(), game.take_config());
            (sound, files, game.race_trace(), game.menu_waits())
        });
        assert!(states[0] == states[1], "another race at tick {done}");
        if games[0].hd_race_view().is_none() || done % 23 != 0 {
            continue;
        }
        compared += 1;
        let fraction = FRACTIONS[(done % FRACTIONS.len() as u64) as usize];
        let shown = games.each_mut().map(|game| {
            game.draw_between(fraction);
            colours(&game.frame())
        });
        assert!(shown[0] != shown[1], "no map at tick {done}");
        let width = WIDE * TIMES;
        let rows = shown[0].chunks(width * 4).zip(shown[1].chunks(width * 4));
        for (y, (without, with)) in rows.enumerate() {
            let same = if y < 200 * TIMES - CORNER.1 {
                width
            } else {
                width - CORNER.0
            };
            assert!(without[..same * 4] == with[..same * 4], "{done}, row {y}");
        }
        let original = games.each_mut().map(|game| {
            game.show_original(true);
            let shown = colours(&game.frame());
            game.show_original(false);
            shown
        });
        assert!(original[0] == original[1], "the original's, tick {done}");
    }
    compared
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_map_only_shows_in_its_corner() {
    // The status bar away and back, the pauses and the help; and a wreck to the race's end.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let texts = &assets.menu.texts;
    let every_key = armed_save(texts, 37, [4, 1, 1]);
    let held = every_key_held();
    assert!(check(&every_key, (&RACE_START_KEYS, &held), true, 6_600) > 40);
    let wreck = armed_save(texts, 99, [1, 0, 0]);
    assert!(check(&wreck, (&RESULTS_KEYS, &RESULTS_HELD), false, 5_000) > 20);
}

/// M turns the map once a press, and what it leaves is what a host keeps and the next race has. A
/// player who drives with M drives with it, and the map stays as it is set.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn m_turns_the_map_unless_it_drives() {
    const M: u32 = 0x32;
    for drives in [false, true] {
        let mut game = game_on(|config| {
            if drives {
                config.set_key(0, M);
            }
        });
        game.set_map(true);
        to_the_page(&mut game, PAGE);
        start(&mut game);
        run(&mut game, 200);
        let shown = |game: &Game| (game.hd_picture().map, game.track_view().unwrap().map);
        let listed = |on: bool| (on, (!drives).then_some(on));
        assert_eq!(shown(&game), listed(true));
        hold(&mut game, Key::M, true);
        run(&mut game, 60);
        hold(&mut game, Key::M, false);
        assert_eq!(shown(&game), listed(drives));
        let speed = super::practice::seen(&game).unwrap().speed;
        assert_eq!(speed > 0.5, drives, "{speed}");
        press(&mut game, Key::Escape);
        hold(&mut game, Key::Escape, true);
        run(&mut game, 3);
        hold(&mut game, Key::Escape, false);
        run(&mut game, 200);
        start(&mut game);
        assert_eq!(shown(&game), listed(drives), "the next race");
    }
}

/// The way round is found on every circuit, both ways, and in the Arena: a race without it has no map.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn every_circuit_and_the_arena_have_a_map() {
    let mut game = game_on(|_| {});
    game.set_map(true);
    to_the_page(&mut game, 0);
    for page in 0..19 {
        start(&mut game);
        let map = game.track_view().and_then(|view| view.map);
        assert_eq!(map, Some(true), "page {page}");
        press(&mut game, Key::Escape);
        hold(&mut game, Key::Escape, true);
        run(&mut game, 3);
        hold(&mut game, Key::Escape, false);
        run(&mut game, 200);
        press(&mut game, Key::Right);
        run(&mut game, 2);
    }
}
