//! The choice of the opponents in the Start Racing menu
//! (docs/design/2026-12-30-smart-opponents-design.md).

use super::*;

/// The menu with a row more, and with two.
const WITH_IT: (usize, usize) = (START.0, START.1 - 28);
const WITH_THE_PRACTICE: (usize, usize) = (START.0, START.1 - 56);

/// The fonts of the `rows` rows of the Start Racing menu that begins at `at`.
fn rows(game: &Game, at: (usize, usize), rows: usize) -> Vec<u8> {
    let font = |row| pixel(game, (at.0 + 33, at.1 + 15 + 28 * row));
    (0..rows).map(font).collect()
}

/// How many letters its row `row` has, 32 wide each and as many as fit.
fn letters(game: &Game, at: (usize, usize), row: usize) -> usize {
    let font = |letter: usize| pixel(game, (at.0 + 33 + 32 * letter, at.1 + 15 + 28 * row));
    (0..12)
        .take_while(|&letter| [BIG_A, BIG_B].contains(&font(letter)))
        .count()
}

fn in_the_start_menu(smart: Option<bool>, windows: bool) -> Game {
    let mut game = Game::new(assets(), common::config());
    if windows {
        game.as_the_windows_version();
    }
    if let Some(smart) = smart {
        game.set_smart_opponents(smart);
    }
    run(&mut game, MENU_SHOWN);
    step(&mut game, Key::Enter);
    game
}

#[test]
fn the_row_is_there_only_when_the_host_offers_the_choice() {
    // The runs checked against the original have its menu to the pixel, and its opponents.
    let original = in_the_start_menu(None, true);
    let menu = |game: &Game| game.frame().pixels[..370 * 640].to_vec();
    for (smart, windows) in [(None, false), (Some(true), true)] {
        let game = in_the_start_menu(smart, windows);
        assert!(menu(&game) == menu(&original), "{smart:?} {windows}");
    }
    let game = in_the_start_menu(Some(false), false);
    assert_eq!(rows(&game, WITH_IT, 7)[5..], [BIG_B, BIG_B]);
}

#[test]
fn enter_left_and_right_change_the_opponents() {
    // Without HD and without a game on, and the last row still leads back.
    let mut game = in_the_start_menu(Some(false), false);
    step(&mut game, Key::Up);
    step(&mut game, Key::Up);
    assert_eq!(rows(&game, WITH_IT, 7)[5], BIG_A);
    let mut smart = false;
    for key in [Key::Enter, Key::Left, Key::Right, Key::Right] {
        step(&mut game, key);
        smart = !smart;
        assert_eq!(game.smart_opponents(), smart, "{key:?}");
        assert_eq!(rows(&game, WITH_IT, 7)[5], BIG_A, "the menu stays");
    }
    // On another row they do nothing.
    step(&mut game, Key::Down);
    step(&mut game, Key::Left);
    assert_eq!(game.smart_opponents(), smart);
    assert_eq!(rows(&game, WITH_IT, 7)[6], BIG_A);
    step(&mut game, Key::Enter);
    assert_eq!(selected(&game), 0, "the main menu");
}

#[test]
fn the_practice_and_the_opponents_have_a_row_each() {
    // A game on in HD has both: the practice's row stays the practice's.
    let mut game = Game::new(assets(), common::config());
    game.set_hd_race(true);
    game.set_smart_opponents(true);
    run(&mut game, MENU_SHOWN);
    through_a_new_game(&mut game);
    assert_eq!(rows(&game, WITH_THE_PRACTICE, 8)[5..], [BIG_B; 3]);
    assert_eq!(letters(&game, WITH_THE_PRACTICE, 5), "Practice".len());
    for _ in 0..2 {
        step(&mut game, Key::Up);
    }
    step(&mut game, Key::Enter);
    assert!(!game.smart_opponents());
    // HD off, it moves up into the practice's place.
    game.set_hd_race(false);
    step(&mut game, Key::Up);
    step(&mut game, Key::Down);
    assert_eq!(rows(&game, WITH_IT, 7)[5..], [BIG_B, BIG_A]);
}
