//! The menus of an HD game beside the original's on the same keys: the same game at every tick,
//! and the same picture, only sharper.

use super::*;

/// One in so many ticks has its pictures compared: a prime, so that they fall anywhere in what
/// comes round.
const COMPARED_EVERY: u64 = 37;
/// The side of the squares that are compared, in the original's pixels, and how far apart their
/// mean colours may be, of 255: a letter's edges may be moved by a part of a pixel, but nothing
/// may be missing, left over, or in another colour.
const SQUARE: usize = 8;
const NEAR: i32 = 12;

/// A frame's colours in red, green and blue, each the sum of `times` times `times` pixels.
fn colours(frame: &Frame<'_>, times: usize) -> Vec<[i32; 3]> {
    let width = frame.width as usize;
    let mut colours = vec![[0; 3]; frame.pixels.len() / times / times];
    for (at, &entry) in frame.pixels.iter().enumerate() {
        let (x, y) = (at % width / times, at / width / times);
        let colour = &mut colours[y * (width / times) + x];
        for (sum, part) in colour.iter_mut().zip(frame.palette[usize::from(entry)]) {
            *sum += i32::from(part) * 4;
        }
    }
    colours
}

/// Checks that `sharp` reads as `plain`, 640x480, does.
fn check_reads_the_same(plain: &Frame<'_>, sharp: &Frame<'_>, tick: u64) {
    assert_eq!((sharp.width, sharp.height), (1280, 960), "tick {tick}");
    assert_eq!((sharp.palette, sharp.aspect), (plain.palette, plain.aspect));
    let (plain, sharp) = (colours(plain, 1), colours(sharp, 2));
    for (top, left) in (0..480 / SQUARE).flat_map(|y| (0..640 / SQUARE).map(move |x| (y, x))) {
        let mut off = [0; 3];
        for at in 0..SQUARE * SQUARE {
            let at = (top * SQUARE + at / SQUARE) * 640 + left * SQUARE + at % SQUARE;
            for (k, off) in off.iter_mut().enumerate() {
                *off += sharp[at][k] - 4 * plain[at][k];
            }
        }
        let off = off.map(|off| off / 4 / (SQUARE * SQUARE) as i32);
        assert!(
            off.iter().all(|off| off.abs() <= NEAR),
            "tick {tick}: {off:?} at ({}, {})",
            left * SQUARE,
            top * SQUARE
        );
    }
}

/// Plays a run with the original's menus and with the sharp ones at once.
fn check(save: Option<Vec<u8>>, keys: &[(u64, Key)], held: &[Held], ticks: u64) {
    let game = |hd: bool| {
        let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
        let config = assets.menu.default_config.clone();
        let mut game = Game::with_seed(assets, config, SEED);
        let mut slots = vec![None; 8];
        slots[0].clone_from(&save);
        game.set_saved_games(slots);
        game.set_hd_race(hd);
        if hd {
            assert!(game.sharpen_menus().is_some());
        }
        game
    };
    let mut games = [game(false), game(true)];
    let mut compared = 0;
    for done in 0..ticks {
        let [plain, sharp] = games.each_mut().map(|game| {
            for &(at, key, ticks) in held {
                if at == done || at + ticks == done {
                    let pressed = at == done;
                    game.input(InputEvent::Key { key, pressed });
                }
            }
            for &(_, key) in keys.iter().filter(|(at, _)| *at == done) {
                for pressed in [true, false] {
                    game.input(InputEvent::Key { key, pressed });
                }
            }
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            let files = (game.take_saved_game(), game.take_config());
            (sound, files, game.race_trace(), game.menu_waits())
        });
        assert!(plain == sharp, "another game at tick {done}");
        let [plain, sharp] = games.each_ref().map(Game::frame);
        if done % COMPARED_EVERY != 0 || games[0].race_trace().is_some() {
            continue;
        }
        if plain.width == 640 {
            check_reads_the_same(&plain, &sharp, done);
            compared += 1;
        } else {
            assert!(plain.pixels == sharp.pixels, "an animation at tick {done}");
        }
    }
    assert!(compared > 30, "the run has menus");
}

fn test_game() -> Option<Vec<u8>> {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    Some(test_save(&assets.menu.texts))
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sharp_main_menu_is_the_original_s() {
    // The logos and the title, the menus and the exit question, the credits and the end screen,
    // with their fades.
    check(None, &KEYS, &[], MAX_TICKS);
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sharp_configure_and_hall_of_fame_are_the_original_s() {
    // The volumes' knobs, the popups, the wipes there and back, the records' snapshots.
    check(None, &CONFIGURE_KEYS, &[], 7_900);
    check(None, &HALL_OF_FAME_KEYS, &[], 7_600);
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sharp_licence_shop_and_market_are_the_original_s() {
    // The faces, the colour slider, the turning car, the item boxes and what is written over
    // them, the market's fade that leaves the title as it is, the sign-up and its offers.
    check(None, &NEW_GAME_KEYS, &[], 3_300);
    check(test_game(), &PURCHASES_KEYS, &[], 5_300);
    check(test_game(), &MARKET_KEYS, &[], 4_600);
    check(test_game(), &OFFER_KEYS, &[], 3_100);
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sharp_preview_and_results_are_the_original_s() {
    // Into a race and out of it: what the race left on the original's screen must not show, nor
    // the preview, which the sharp one still has.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 99, [1, 0, 0]);
    check(Some(save), &RESULTS_KEYS, &RESULTS_HELD, 7_160);
}
