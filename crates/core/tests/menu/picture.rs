//! DeadRally's page of the HD picture in Configure (docs/design/2026-12-30-hd-settings-design.md).

use deadrally_gamedata::{HdPicture, RacePanel};

use super::*;

const PAGE: (usize, usize) = (95, 90);
/// Configure with its two rows for the pages.
const WITH_PAGES: (usize, usize) = (95, 118);
const START_PICTURE: HdPicture = HdPicture {
    slick: true,
    panel: RacePanel::Sharp,
    look_ahead: 2,
    smooth_motion: true,
    keys: true,
    lap_times: true,
    shake: true,
    map: true,
    sky: deadrally_gamedata::Sky::Day,
    camera: deadrally_gamedata::Camera::Above,
};

/// A game in Configure, HD or not, as DeadRally or as the Windows version.
pub(super) fn configure_of(hd: bool, windows: bool) -> Game {
    let mut game = Game::new(assets(), common::config());
    if windows {
        game.as_the_windows_version();
    }
    game.set_hd_race(hd);
    game.set_hd_picture(START_PICTURE);
    run(&mut game, MENU_SHOWN);
    game.take_config();
    step(&mut game, Key::Down);
    step(&mut game, Key::Enter);
    game
}

/// An HD game on the page.
fn on_the_page() -> Game {
    let mut game = configure_of(true, false);
    for key in [Key::Up, Key::Up, Key::Up, Key::Enter] {
        step(&mut game, key);
    }
    game
}

/// How many letters row `row` of the page that begins at `page` has, a letter being 32 wide.
pub(super) fn letters_at(game: &Game, page: (usize, usize), row: usize) -> usize {
    let font = |letter: usize| pixel(game, (page.0 + 33 + 32 * letter, page.1 + 15 + 28 * row));
    (0..15)
        .take_while(|&letter| [BIG_A, BIG_B].contains(&font(letter)))
        .count()
}

fn letters(game: &Game, row: usize) -> usize {
    letters_at(game, PAGE, row)
}

#[test]
fn only_an_hd_game_has_the_rows_for_the_pages() {
    // Without HD, and in the runs checked against the original, Configure is the original's to
    // the pixel, wherever the highlight goes.
    for (hd, windows) in [(false, false), (true, true)] {
        let mut original = configure_of(false, true);
        let mut game = configure_of(hd, windows);
        for _ in 0..7 {
            // But for the panel's first lines, which name the version.
            let menu = |game: &Game| {
                let pixels = game.frame().pixels;
                [&pixels[..370 * 640], &pixels[450 * 640..]].concat()
            };
            assert!(menu(&game) == menu(&original));
            step(&mut game, Key::Down);
            step(&mut original, Key::Down);
        }
    }
    // With HD they stand above the last, and the last still leaves.
    let mut game = configure_of(true, false);
    let fonts = |game: &Game| {
        let font = |row: usize| pixel(game, (WITH_PAGES.0 + 33, WITH_PAGES.1 + 15 + 28 * row));
        [5, 6, 7].map(font)
    };
    assert_eq!(fonts(&game), [BIG_B; 3]);
    assert_eq!(letters_at(&game, WITH_PAGES, 5), "HD Picture".len());
    assert_eq!(letters_at(&game, WITH_PAGES, 6), "Game".len());
    step(&mut game, Key::Up);
    assert_eq!(fonts(&game), [BIG_B, BIG_B, BIG_A]);
    step(&mut game, Key::Enter);
    assert_eq!(selected(&game), 2, "back in the main menu");
}

#[test]
fn each_row_steps_its_own_setting_both_ways() {
    // A player who goes one too far comes back with the other arrow; Enter goes on as Right does.
    let mut game = on_the_page();
    let mut now = START_PICTURE;
    let set = |game: &mut Game, key, picture: HdPicture| {
        assert_eq!(sound_after(game, key), MOVE);
        assert_eq!(game.hd_picture(), picture);
    };
    now.slick = false;
    set(&mut game, Key::Left, now);
    now.slick = true;
    set(&mut game, Key::Right, now);
    step(&mut game, Key::Down);
    for (key, panel) in [
        (Key::Right, RacePanel::New),
        (Key::Right, RacePanel::Original),
        (Key::Left, RacePanel::New),
        (Key::Left, RacePanel::Sharp),
        (Key::Left, RacePanel::Original),
    ] {
        now.panel = panel;
        set(&mut game, key, now);
    }
    step(&mut game, Key::Down);
    for (key, look_ahead) in [(Key::Right, 3), (Key::Right, 0), (Key::Left, 3)] {
        now.look_ahead = look_ahead;
        set(&mut game, key, now);
    }
    assert_eq!(sound_after(&mut game, Key::Enter), CHOOSE);
    now.look_ahead = 0;
    assert_eq!(game.hd_picture(), now);
    step(&mut game, Key::Down);
    now.smooth_motion = false;
    set(&mut game, Key::Left, now);
    step(&mut game, Key::Down);
    now.keys = false;
    set(&mut game, Key::Right, now);
    step(&mut game, Key::Down);
    now.lap_times = false;
    set(&mut game, Key::Left, now);
    step(&mut game, Key::Down);
    now.shake = false;
    set(&mut game, Key::Right, now);
    step(&mut game, Key::Down);
    now.map = false;
    set(&mut game, Key::Left, now);
    // The last row has nothing to set, and leads back.
    step(&mut game, Key::Down);
    assert_eq!(sound_after(&mut game, Key::Right), SILENT);
    assert_eq!(game.hd_picture(), now);
    step(&mut game, Key::Enter);
    assert_eq!(row_fonts(&game, WITH_PAGES)[5], BIG_A, "back in Configure");
}

#[test]
fn the_page_shows_what_a_key_of_the_host_changes() {
    // F7 works on the page too: a row that still said "On" would lie.
    let mut game = on_the_page();
    assert_eq!(letters(&game, 0), "Slick Look: On".len());
    game.set_hd_picture(HdPicture {
        slick: false,
        ..START_PICTURE
    });
    run(&mut game, 3);
    assert_eq!(letters(&game, 0), "Slick Look: Off".len());
    // And one changed elsewhere, the next time the page opens.
    step(&mut game, Key::Escape);
    game.set_hd_picture(START_PICTURE);
    step(&mut game, Key::Enter);
    assert_eq!(letters(&game, 0), "Slick Look: On".len());
}

#[test]
fn the_game_and_its_files_know_nothing_of_the_page() {
    // Its drivers and races must not depend on whether a player has looked at the page.
    let mut game = configure_of(true, false);
    let before = game.campaign_trace();
    for key in [
        Key::Up,
        Key::Up,
        Key::Up,
        Key::Enter,
        Key::Right,
        Key::Enter,
    ] {
        step(&mut game, key);
    }
    step(&mut game, Key::Escape);
    assert_eq!(game.campaign_trace(), before);
    assert!(game.take_config().is_none());
}
