//! DeadRally's page of the game in Configure, and the line at the foot that says what a row does
//! (docs/design/2026-12-31-menu-help-design.md).

use deadrally_gamedata::{GameSettings, Sky};

use super::picture::{configure_of, letters_at};
use super::*;

const PAGE: (usize, usize) = (95, 118);
const ALL_ON: GameSettings = GameSettings {
    quick_screens: true,
    stakes: true,
    autosave: true,
    stereo: true,
    pause_unfocused: true,
    changing_sky: true,
    quick_start: true,
};

/// An HD game with all of it on and `file` as its automatic save, on the page.
fn on_the_page(file: Option<Vec<u8>>) -> Game {
    let mut game = Game::new(assets(), common::config());
    game.save_itself(file);
    game.set_game_settings(ALL_ON);
    game.set_hd_race(true);
    run(&mut game, MENU_SHOWN);
    to_the_page(&mut game);
    game
}

/// From the main menu's "Start Racing" or the row above it to the page.
fn to_the_page(game: &mut Game) {
    let configure = (MAIN.0 + 33, MAIN.1 + 15 + 2 * 28);
    while pixel(game, configure) != BIG_A {
        step(game, Key::Down);
    }
    for key in [Key::Enter, Key::Up, Key::Up, Key::Enter] {
        step(game, key);
    }
}

/// How many letters the line at the foot has, 16 wide each and as many as the screen has room for;
/// the original's word on the keys has one here.
pub(super) fn foot(game: &Game) -> usize {
    (0..39)
        .take_while(|letter| pixel(game, (12 + 16 * letter, 455)) == SMALL[1])
        .count()
}

#[test]
fn the_foot_explains_deadrallys_rows_and_no_others() {
    // A sentence left standing on another row or menu would say what that does not do.
    let mut game = configure_of(true, false);
    let mut feet = Vec::new();
    for _ in 0..8 {
        feet.push(foot(&game) > 1);
        step(&mut game, Key::Down);
    }
    let pages_rows = [5, 6];
    assert_eq!(
        feet,
        [0, 1, 2, 3, 4, 5, 6, 7].map(|row| pages_rows.contains(&row))
    );
    step(&mut game, Key::Up);
    step(&mut game, Key::Up);
    assert!(foot(&game) > 1);
    step(&mut game, Key::Enter);
    let mut feet = Vec::new();
    for _ in 0..8 {
        feet.push(foot(&game) > 1);
        step(&mut game, Key::Down);
    }
    assert_eq!(feet, [0, 1, 2, 3, 4, 5, 6, 7].map(|row| row < 7));
    step(&mut game, Key::Escape);
    assert!(foot(&game) > 1, "Configure's row for the page");
    step(&mut game, Key::Escape);
    assert_eq!(foot(&game), 1, "the main menu");
}

#[test]
fn the_foot_explains_the_opponents_and_the_practice_in_hd_alone() {
    // The row for the opponents is there without HD too, where the panel stays the original's. And
    // the practice's sentence is back with the menu that its page has left.
    for hd in [false, true] {
        let mut game = Game::new(assets(), common::config());
        game.set_hd_race(hd);
        game.set_smart_opponents(false);
        run(&mut game, MENU_SHOWN);
        step(&mut game, Key::Enter);
        step(&mut game, Key::Up);
        assert_eq!(foot(&game), 1);
        step(&mut game, Key::Up);
        assert_eq!(foot(&game) > 1, hd);
    }
    let mut game = Game::new(assets(), common::config());
    game.set_hd_race(true);
    run(&mut game, MENU_SHOWN);
    through_a_new_game(&mut game);
    step(&mut game, Key::Up);
    step(&mut game, Key::Up);
    assert!(foot(&game) > 1);
    step(&mut game, Key::Enter);
    run(&mut game, 120);
    step(&mut game, Key::Escape);
    run(&mut game, 120);
    assert!(foot(&game) > 1);
    step(&mut game, Key::Down);
    assert_eq!(foot(&game), 1);
}

#[test]
fn each_row_turns_its_own_setting_at_once() {
    let mut game = on_the_page(None);
    let mut now = ALL_ON;
    let turns: [fn(&mut GameSettings); 7] = [
        |now| now.quick_screens = false,
        |now| now.stakes = false,
        |now| now.autosave = false,
        |now| now.stereo = false,
        |now| now.pause_unfocused = false,
        |now| now.changing_sky = false,
        |now| now.quick_start = false,
    ];
    assert_eq!(letters_at(&game, PAGE, 0), "Skip Waits: On".len());
    for (row, turn) in turns.into_iter().enumerate() {
        let before = now;
        turn(&mut now);
        for (key, settings, sound) in [
            (Key::Left, now, MOVE),
            (Key::Right, before, MOVE),
            (Key::Enter, now, CHOOSE),
        ] {
            assert_eq!(sound_after(&mut game, key), sound, "row {row}");
            assert_eq!(game.game_settings(), settings, "row {row}, {key:?}");
        }
        step(&mut game, Key::Down);
    }
    assert_eq!(letters_at(&game, PAGE, 0), "Skip Waits: Off".len());
    // The last row has nothing to turn. T in a race sets the stereo the page shows.
    assert_eq!(sound_after(&mut game, Key::Right), SILENT);
    assert_eq!(letters_at(&game, PAGE, 3), "Stereo: Off".len());
    game.set_stereo(true);
    run(&mut game, 3);
    assert_eq!(letters_at(&game, PAGE, 3), "Stereo: On".len());
}

#[test]
fn the_sky_goes_round_with_the_changing_one_among_them() {
    // The sky N turns in a race and the campaign's changing one are one choice here, so that no two
    // rows can say different things of it.
    let mut game = on_the_page(None);
    for _ in 0..5 {
        step(&mut game, Key::Down);
    }
    let set = |game: &Game| (game.hd_picture().sky, game.game_settings().changing_sky);
    for (key, sky, changing) in [
        (Key::Right, Sky::Day, false),
        (Key::Right, Sky::Night, false),
        (Key::Enter, Sky::Rain, false),
        (Key::Right, Sky::Storm, false),
        (Key::Right, Sky::Storm, true),
        (Key::Left, Sky::Storm, false),
        (Key::Left, Sky::Rain, false),
        (Key::Left, Sky::Night, false),
        (Key::Left, Sky::Day, false),
        (Key::Left, Sky::Day, true),
        (Key::Left, Sky::Storm, false),
    ] {
        step(&mut game, key);
        assert_eq!(set(&game), (sky, changing));
    }
    assert_eq!(letters_at(&game, PAGE, 5), "Sky: Storm".len());
}

#[test]
fn the_autosave_turned_off_saves_nothing_and_takes_its_rows_away() {
    // As at a start without it, but at once; and turned on again the last save is still there.
    let played = |on: bool| {
        let mut game = on_the_page(None);
        step(&mut game, Key::Down);
        step(&mut game, Key::Down);
        if !on {
            step(&mut game, Key::Enter);
        }
        for key in [Key::Escape, Key::Escape, Key::Up] {
            step(&mut game, key);
        }
        through_a_new_game(&mut game);
        game.take_saved_game()
    };
    assert!(played(false).is_none());
    let (_, file) = played(true).expect("it saved itself");

    // Beside a game that never had one.
    let [mut game, off] = [Some(file), None].map(|file| {
        let mut game = on_the_page(file);
        step(&mut game, Key::Down);
        step(&mut game, Key::Down);
        step(&mut game, Key::Enter);
        game
    });
    let menus = |game: &Game| {
        let mut pixels = game.frame().pixels.to_vec();
        // The highlight's cursor turns.
        pixels
            .iter_mut()
            .filter(|pixel| (CURSOR..CURSOR + 50).contains(pixel))
            .for_each(|pixel| *pixel = CURSOR);
        pixels
    };
    assert!(menus(&game) == menus(&off), "nothing of the row is left");
    for _ in 0..2 {
        step(&mut game, Key::Escape);
    }
    assert_eq!(selected(&game), 2, "still on Configure");
    let above = (MAIN.0 + 33, MAIN.1 + 15 - 28);
    assert_eq!(pixel(&game, above), BACKGROUND);
    // The highlights are where they were left: Configure, its row for the page, the autosave.
    for key in [Key::Enter; 3].into_iter().chain([Key::Escape; 2]) {
        step(&mut game, key);
    }
    assert_eq!(pixel(&game, above), BIG_B, "\"Continue\" is back");
    assert_eq!(selected(&game), 2);
}
