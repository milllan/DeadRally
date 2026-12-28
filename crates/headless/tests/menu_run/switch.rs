//! An HD game switched to the original's picture and back while it runs (F11), beside a game
//! without HD and an HD one that is never switched, on the same keys; and its look ahead stepped
//! (F10).

use super::sharp::{game, press, test_game};
use super::*;

/// The ticks each picture shows before the other: a prime, so that the switches fall anywhere
/// in what comes round, and long enough for the HD picture to have to catch up.
const SHOWN: u64 = 23;
/// The ticks from one step of the look ahead to the next.
const AHEAD: u64 = 211;

/// The player's own cars, unlike the original's, in the races and in the menus.
fn own_cars() -> CarPictures {
    let mut own = own_car_pictures();
    let sheet = vec![70; car_pictures::MENU_WIDTH * car_pictures::MENU_HEIGHT];
    for car in 0..car_pictures::MENU_SHEETS.len() {
        own.insert_menu(car, &sheet);
    }
    own
}

/// Plays a run in the three games at once. Whatever shows, the switched one is the same game at
/// every tick, and what it shows is the whole frame of the game that shows nothing else. With
/// `ahead` its look ahead steps too, so that only the original's picture can be compared. Gives
/// how often it was switched in the menus and in a race.
fn check(
    save: Option<&Vec<u8>>,
    (keys, held): (&[(u64, Key)], &[Held]),
    ticks: u64,
    (wide, ahead): (Option<u32>, bool),
) -> [u32; 2] {
    let mut games = [None, Some(own_cars()), Some(own_cars())].map(|own| {
        let mut game = game(save, own);
        game.set_wide_race(wide);
        game.set_smooth_race(true);
        game
    });
    let mut switches = [0; 2];
    for done in 0..ticks {
        let original = done / SHOWN % 2 == 1;
        let states = games.each_mut().map(|game| {
            press(game, (keys, held), done);
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            let files = (game.take_saved_game(), game.take_config());
            (sound, files, game.race_trace(), game.menu_waits())
        });
        assert!(states[0] == states[2], "another game at tick {done}");
        let [plain, hd, switched] = &mut games;
        if done % SHOWN == 0 {
            switched.show_original(original);
            switches[usize::from(states[0].2.is_some())] += 1;
        }
        if ahead && done % AHEAD == 0 {
            switched.set_look_ahead((done / AHEAD % 4) as u8);
        }
        let fraction = FRACTIONS[(done % FRACTIONS.len() as u64) as usize];
        for game in [&mut *hd, &mut *switched] {
            game.draw_between(fraction);
        }
        let (shown, meant) = match (original, ahead) {
            (true, _) => (switched.frame(), plain.frame()),
            (false, false) => (switched.frame(), hd.frame()),
            (false, true) => continue,
        };
        let shape = |frame: &Frame<'_>| (frame.width, frame.height, frame.aspect);
        assert_eq!(shape(&shown), shape(&meant), "tick {done}");
        assert!(shown.pixels == meant.pixels, "the pixels at tick {done}");
        assert!(shown.palette == meant.palette, "the palette at tick {done}");
        assert!(shown.layer == meant.layer, "the layer at tick {done}");
    }
    switches
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_switched_race_shows_the_original_s_and_the_hd_picture_whole() {
    // Through the intro, the pauses, the help, the status bar away and back, and the race
    // abandoned, each switched into and out of: a picture that needed what it did not paint
    // meanwhile would show holes, and the original's must not know of the HD one.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 37, [4, 1, 1]);
    let held = every_key_held();
    for wide in [Some(424), None] {
        let switches = check(Some(&save), (&RACE_START_KEYS, &held), 6_600, (wide, false));
        assert!(switches[1] > 100, "{switches:?}");
    }
    // The effect power-up's waves.
    let run = (&RACE_START_KEYS[..], &EFFECT_HELD[..]);
    let switches = check(test_game().as_ref(), run, 4_720, (Some(384), false));
    assert!(switches[1] > 50, "{switches:?}");
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn stepping_the_look_ahead_changes_neither_the_race_nor_the_original_s_picture() {
    // A wreck and the results after it, the opponents' guns, the buildings and fires that go by
    // the view.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 99, [1, 0, 0]);
    let run = (&RESULTS_KEYS[..], &RESULTS_HELD[..]);
    let switches = check(Some(&save), run, 7_160, (Some(424), true));
    assert!(switches[1] > 50, "{switches:?}");
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn switched_menus_show_the_original_s_and_the_sharp_ones_whole() {
    // The intro, the logos, the title, the main menu, the credits and the end; the shop with the
    // player's own cars, which the original's must not show.
    let switches = check(None, (&KEYS, &[]), MAX_TICKS, (None, false));
    assert!(switches[0] > 300, "{switches:?}");
    let shop = (&PURCHASES_KEYS[..], &[][..]);
    check(test_game().as_ref(), shop, 5_300, (None, false));
}
