//! The line at the foot of an HD game's menus, which says what a row does
//! (docs/design/2026-12-31-menu-help-design.md), in the original's letters.

use std::collections::BTreeSet;

use deadrally_gamedata::save_game::SaveGame;

use super::practice;
use super::sharp::game;
use super::*;

/// The line's rows of the screen, and the pen of its first letter.
const ROWS: std::ops::Range<usize> = 453..469;
const LEFT: usize = 12;

/// Presses `key` and lets the menu show what it did.
fn step(game: &mut Game, key: Key) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
    for _ in 0..6 {
        game.tick();
    }
}

/// The line's letters on `background`: where they begin and end, and their pixels.
fn line(game: &Game, background: &[u8]) -> (usize, usize, Vec<bool>) {
    let shown = &game.frame().pixels[ROWS.start * 640..ROWS.end * 640];
    let behind = &background[ROWS.start * 640..ROWS.end * 640];
    let ink: Vec<bool> = shown.iter().zip(behind).map(|(a, b)| a != b).collect();
    let columns = || (0..ink.len()).filter(|&at| ink[at]).map(|at| at % 640);
    let ends = (columns().min().unwrap(), columns().max().unwrap());
    (ends.0, ends.1, ink)
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn every_sentence_at_the_foot_fits_the_original_s_place() {
    // One longer than the original's word on the keys would run into the frame's end or go on at
    // the left of the next line; and one that is not told apart from another value's would not say
    // what is set now.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let background = &assets.menu.background.pixels;
    let mut game = game(Some(&test_save(&assets.menu.texts)), None);
    game.set_hd_race(true);
    game.set_smart_opponents(false);
    game.quick_start();
    step(&mut game, Key::Escape);
    for _ in 0..200 {
        game.tick();
    }
    let original = line(&game, background);
    let mut said = BTreeSet::new();
    let mut say = |game: &Game, what: &str| {
        let (left, right, ink) = line(game, background);
        assert!(
            left >= LEFT && right <= original.1,
            "{what}: {left} to {right}"
        );
        assert!(ink != original.2, "{what}: nothing said");
        assert!(said.insert(ink), "{what}: said before");
    };
    // The Quick Race, in the main menu.
    game.set_free_races(true);
    step(&mut game, Key::Down);
    say(&game, "the quick race");
    step(&mut game, Key::Up);
    game.set_free_races(false);
    // The opponents, with no game on.
    for key in [Key::Enter, Key::Up, Key::Up] {
        step(&mut game, key);
    }
    say(&game, "opponents");
    step(&mut game, Key::Right);
    say(&game, "smart opponents");
    for key in [Key::Escape, Key::Down, Key::Enter, Key::Up, Key::Up] {
        step(&mut game, key);
    }
    say(&game, "the game");
    step(&mut game, Key::Enter);
    for (row, values) in [2, 2, 2, 2, 2, 5, 2].into_iter().enumerate() {
        for _ in 0..values {
            say(&game, &format!("the game's row {row}"));
            step(&mut game, Key::Right);
        }
        step(&mut game, Key::Down);
    }
    for key in [Key::Escape, Key::Up] {
        step(&mut game, key);
    }
    say(&game, "the HD picture");
    step(&mut game, Key::Enter);
    for (row, values) in [2, 3, 4, 2, 2, 2, 2, 2].into_iter().enumerate() {
        for value in 0..values {
            say(&game, &format!("the picture's row {row}, value {value}"));
            step(&mut game, Key::Right);
        }
        step(&mut game, Key::Down);
    }
    // The practice, once a game is on: the one in the first slot, its shop and out of that.
    for key in [Key::Escape, Key::Escape, Key::Up, Key::Enter, Key::Up] {
        step(&mut game, key);
    }
    for key in [Key::Enter, Key::Enter, Key::Enter, Key::Escape] {
        step(&mut game, key);
        for _ in 0..100 {
            game.tick();
        }
    }
    for key in [Key::Down, Key::Down] {
        step(&mut game, key);
    }
    say(&game, "the practice");
    // And the original's own again.
    step(&mut game, Key::Up);
    assert!(line(&game, background).2 == original.2);
}

/// A game whose main menu says what "Continue" goes on with, at the top of that menu.
fn with_an_autosave(assets: &Assets) -> Game {
    let mut save = SaveGame::decode(&test_save(&assets.menu.texts));
    // The car, the points, the rank and the wins; and the leader's points.
    for (at, number) in [(28, 5), (68, 100), (72, 20), (76, 100)] {
        let at = 19 * 108 + at;
        save.drivers[at..at + 4].copy_from_slice(&i32::to_le_bytes(number));
    }
    save.drivers[68..72].copy_from_slice(&200i32.to_le_bytes());
    let mut file = save.encode(77);
    file.extend(b"DRAS");
    file.extend([0; 15]);
    let mut game = game(None, None);
    game.save_itself(Some(file));
    game.set_hd_race(true);
    game.set_stakes(true);
    game.quick_start();
    step(&mut game, Key::Escape);
    for _ in 0..200 {
        game.tick();
    }
    game
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_line_on_the_game_continue_goes_on_with_fits_there_too() {
    // Its numbers grow with the campaign; the longest car's name with the last rank and three
    // figures each has the same place as any sentence.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let background = &assets.menu.background.pixels;
    let mut game = with_an_autosave(&assets);
    let said = line(&game, background);
    step(&mut game, Key::Down);
    let original = line(&game, background);
    assert!(said.2 != original.2, "nothing said");
    assert!(said.0 >= LEFT && said.1 <= original.1, "to {}", said.1);
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn configure_tells_of_the_view_in_3d_where_its_key_is_free() {
    // No row sets it, so who looks for it there learns its key; but not one who drives with that.
    const V: u32 = 0x2F;
    let foot = |v_drives: bool| {
        let mut game = practice::game_on(|config| {
            if v_drives {
                config.set_key(7, V);
            }
        });
        use Key::{Down, Enter, Escape, Up};
        for key in [Escape, Down, Enter, Up, Up, Up] {
            step(&mut game, key);
        }
        game.frame().pixels[ROWS.start * 640..ROWS.end * 640].to_vec()
    };
    assert!(foot(false) != foot(true));
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn continue_leaves_its_line_in_the_main_menu() {
    // The shop and the sign-up never write there, so the last race's rank and points would stand
    // at their foot for the whole game.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let foot = |game: &Game| game.frame().pixels[ROWS.start * 640..ROWS.end * 640].to_vec();
    let mut game = with_an_autosave(&assets);
    let said = foot(&game);
    step(&mut game, Key::Down);
    let original = foot(&game);
    step(&mut game, Key::Up);
    assert!(foot(&game) == said && said != original);
    step(&mut game, Key::Enter);
    for _ in 0..100 {
        game.tick();
    }
    assert!(foot(&game) == original);
}
