//! An HD game switched to the original's picture and back while it runs (F11), beside a game
//! without HD and an HD one that is never switched, on the same keys; and its look ahead stepped
//! (F10); and one switched between the slick look and the usual one (F7).

use super::sharp::{game, game_on, press, test_game, with_the_word};
use super::*;

/// The ticks each picture shows before the other: a prime, so that the switches fall anywhere
/// in what comes round, and long enough for the HD picture to have to catch up.
const SHOWN: u64 = 23;
/// The ticks from one step of the look ahead to the next.
const AHEAD: u64 = 211;

/// The player's own cars, unlike the original's, in the races and in the menus.
pub(super) fn own_cars() -> CarPictures {
    let mut own = own_car_pictures();
    let sheet = vec![70; car_pictures::MENU_WIDTH * car_pictures::MENU_HEIGHT];
    for car in 0..car_pictures::MENU_SHEETS.len() {
        own.insert_menu(car, &sheet);
    }
    own
}

/// What the player sees of a frame.
pub(super) fn colours(frame: &Frame<'_>) -> Vec<u8> {
    let mut rgba = vec![0; (frame.width * frame.height * 4) as usize];
    frame.write_rgba(&mut rgba);
    rgba
}

/// Plays a run in the three games at once. Whatever shows, the switched one is the same game at
/// every tick, and what it shows is the whole frame of the game that shows nothing else. With
/// `ahead` its look ahead steps too, so that only the original's picture can be compared; with
/// `still` the opponents stay where they are. Gives how often it was switched in the menus, in a
/// race and while that wavered.
fn check(
    save: Option<&Vec<u8>>,
    (keys, held): (&[(u64, Key)], &[Held]),
    ticks: u64,
    (wide, ahead, still): (Option<u32>, bool, bool),
) -> [u32; 3] {
    let mut games = [None, Some(own_cars()), Some(own_cars())].map(|own| {
        let mut game = game_on(wide, save, own);
        game.set_smooth_race(true);
        if still {
            game.keep_opponents_still();
        }
        game
    });
    let mut switches = [0; 3];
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
            switches[2] += u32::from(is_wavering(states[0].2.as_deref()));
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
        // The game without HD has no word on the practice; in a wipe some of it is there.
        let same = shown.pixels == meant.pixels
            || original && {
                let word = with_the_word(meant.pixels);
                let either = meant.pixels.iter().zip(&word);
                let mut shown = shown.pixels.iter().zip(either);
                shown.all(|(shown, (meant, word))| shown == meant || shown == word)
            };
        assert!(same, "the pixels at tick {done}");
        assert!(shown.palette == meant.palette, "the palette at tick {done}");
        assert!(shown.layer == meant.layer, "the layer at tick {done}");
        let sides = |frame: &Frame<'_>| frame.sides.map(|sides| sides.pixels.to_vec());
        assert!(sides(&shown) == sides(&meant), "the sides at tick {done}");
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
        let switches = check(
            Some(&save),
            (&RACE_START_KEYS, &held),
            6_600,
            (wide, false, false),
        );
        assert!(switches[1] > 100, "{switches:?}");
    }
    // The effect power-up's waves; driving, the opponents push the car off its way there.
    let run = (&RACE_START_KEYS[..], &EFFECT_HELD[..]);
    let switches = check(test_game().as_ref(), run, 4_720, (Some(384), false, true));
    assert!(switches[2] > 10, "{switches:?}");
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn stepping_the_look_ahead_changes_neither_the_race_nor_the_original_s_picture() {
    // A wreck and the results after it, the opponents' guns, the buildings and fires that go by
    // the view.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 99, [1, 0, 0]);
    let run = (&RESULTS_KEYS[..], &RESULTS_HELD[..]);
    let switches = check(Some(&save), run, 7_160, (Some(424), true, false));
    assert!(switches[1] > 50, "{switches:?}");
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn switched_menus_show_the_original_s_and_the_sharp_ones_whole() {
    // The intro, the logos, the title, the main menu, the credits and the end; the shop with the
    // player's own cars, which the original's must not show. On a wide screen, and on a 4:3 one.
    let switches = check(None, (&KEYS, &[]), MAX_TICKS, (Some(384), false, false));
    assert!(switches[0] > 300, "{switches:?}");
    let shop = (&PURCHASES_KEYS[..], &[][..]);
    check(test_game().as_ref(), shop, 5_300, (None, false, false));
}

/// Whether the effect power-up lasts for the player, the trace's first car.
pub(super) fn is_wavering(trace: Option<&str>) -> bool {
    let car = trace.and_then(|trace| trace.split(" | ").nth(1));
    let left = car.and_then(|car| car.split(' ').find_map(|word| word.strip_prefix("ef")));
    left.is_some_and(|left| left != "0")
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_slick_look_comes_and_goes_without_a_trace() {
    // A race with shots, a mine, the turbo, both pauses, the help and the status bar away; one that
    // ends in a wreck; and the effect power-up's waves. Switched every so often it is the same race
    // as without the look, and each frame is that of a game that has never shown the other one,
    // whatever is on the screen as the key is pressed. The original's picture knows of neither.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let texts = &assets.menu.texts;
    let held = every_key_held();
    let saves = [(37, [4, 1, 1]), (99, [1, 0, 0])];
    let [every_key, wreck] = saves.map(|(damage, arms)| Some(armed_save(texts, damage, arms)));
    const WAVES: usize = 2;
    let runs = [
        (every_key, (&RACE_START_KEYS[..], &held[..]), 6_600),
        (wreck, (&RESULTS_KEYS[..], &RESULTS_HELD[..]), 7_160),
        (test_game(), (&RACE_START_KEYS[..], &EFFECT_HELD[..]), 4_720),
    ];
    for (which, (save, (keys, held), ticks)) in runs.into_iter().enumerate() {
        let mut games = [false, true, false].map(|slick| {
            let mut game = game(save.as_ref(), Some(own_cars()));
            game.set_wide_race(Some(384));
            game.set_smooth_race(true);
            game.set_slick(slick);
            if which == WAVES {
                // Driving, they push the car off its way to the power-up.
                game.keep_opponents_still();
            }
            game
        });
        let (mut looks, mut slick, mut wavering) = ([0, 0], false, 0);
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
            assert!(states[0] == states[2], "another race at tick {done}");
            if states[0].2.is_none() {
                continue;
            }
            let fraction = FRACTIONS[(done % FRACTIONS.len() as u64) as usize];
            for game in &mut games {
                game.draw_between(fraction);
            }
            if done % SHOWN == 0 {
                slick = !slick;
                games[2].set_slick(slick);
                let original = [0, 1].map(|game| {
                    games[game].show_original(true);
                    let frame = games[game].frame();
                    let shown = (frame.pixels.to_vec(), *frame.palette, frame.layer.is_none());
                    games[game].show_original(false);
                    shown
                });
                assert!(original[0] == original[1], "the original's at tick {done}");
            }
            let [usual, always, switched] = &games;
            let (shown, other) = (switched.frame(), usual.frame());
            let meant = if slick { always.frame() } else { other };
            assert!(shown.pixels == meant.pixels, "run {which}, tick {done}");
            assert!(shown.palette == meant.palette, "run {which}, tick {done}");
            // One that nothing is left in may still count as a layer.
            let is_same = shown.layer == meant.layer || colours(&shown) == colours(&meant);
            assert!(is_same, "run {which}, colours, tick {done}");
            looks[usize::from(slick)] += u32::from(slick == (shown.layer != other.layer));
            wavering += u32::from(is_wavering(states[0].2.as_deref()));
        }
        assert!(looks[0] > 200 && looks[1] > 200, "{looks:?}");
        assert!(which != WAVES || wavering > 200, "{wavering} ticks");
    }
}
