//! The menus of an HD game beside the original's on the same keys: the same game at every tick,
//! and the same picture, only sharper, but for the word on the practice that the sign-up has in an
//! HD game alone.

use deadrally_gamedata::car_pictures::{MENU_HEIGHT, MENU_SHEETS, MENU_WIDTH};
use deadrally_gamedata::image::Image;

use std::sync::OnceLock;

use super::*;

/// One in so many ticks has its pictures compared: a prime, so that they fall anywhere in what
/// comes round.
const COMPARED_EVERY: u64 = 37;
/// The side of the squares that are compared, in the original's pixels, and how far apart their
/// mean colours may be, of 255: a letter's edges may be moved by a part of a pixel, but nothing
/// may be missing, left over, or in another colour.
const SQUARE: usize = 8;
const NEAR: i32 = 12;

/// Where the word on the practice ends and its first line, on the sign-up.
const WORD: (usize, usize) = (636, 100);

/// The original's `pixels`, 640 a row, with the word on them as an HD game's sign-up has it.
pub(super) fn with_the_word(pixels: &[u8]) -> Vec<u8> {
    static HINT: OnceLock<Image> = OnceLock::new();
    let hint = HINT.get_or_init(|| {
        let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
        assets.menu.practice_hint
    });
    let mut pixels = pixels.to_vec();
    let width = hint.width as usize;
    for (at, &pixel) in hint
        .pixels
        .iter()
        .enumerate()
        .filter(|(_, pixel)| **pixel != 0)
    {
        pixels[(WORD.1 + at / width) * 640 + WORD.0 - width + at % width] = pixel;
    }
    pixels
}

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

/// Checks that `sharp` reads as `plain`, 640x480, does, with the word on it or without.
pub(super) fn check_reads_the_same(plain: &Frame<'_>, sharp: &Frame<'_>, tick: u64) {
    assert_eq!((sharp.width, sharp.height), (1280, 960), "tick {tick}");
    assert_eq!((sharp.palette, sharp.aspect), (plain.palette, plain.aspect));
    let word = with_the_word(plain.pixels);
    let word = Frame {
        pixels: &word,
        ..*plain
    };
    let (plains, sharp) = (
        [plain, &word].map(|plain| colours(plain, 1)),
        colours(sharp, 2),
    );
    for (top, left) in (0..480 / SQUARE).flat_map(|y| (0..640 / SQUARE).map(move |x| (y, x))) {
        let off = plains.each_ref().map(|plain| {
            let mut off = [0; 3];
            for at in 0..SQUARE * SQUARE {
                let at = (top * SQUARE + at / SQUARE) * 640 + left * SQUARE + at % SQUARE;
                for (k, off) in off.iter_mut().enumerate() {
                    *off += sharp[at][k] - 4 * plain[at][k];
                }
            }
            off.map(|off| off / 4 / (SQUARE * SQUARE) as i32)
        });
        assert!(
            off.iter()
                .any(|off| off.iter().all(|off| off.abs() <= NEAR)),
            "tick {tick}: {off:?} at ({}, {})",
            left * SQUARE,
            top * SQUARE
        );
    }
}

/// Checks that a film's `sharp` frame is of the same moment as the `plain` one, 320x200, and that
/// every square of it has the same colours.
fn check_film(plain: &Frame<'_>, sharp: &Frame<'_>, tick: u64) {
    assert!(plain.pixels == sharp.pixels && plain.palette == sharp.palette);
    assert_eq!((sharp.width, sharp.height), (1280, 800), "tick {tick}");
    let mean = |frame: &Frame<'_>, (left, top): (usize, usize)| {
        let mut rgba = vec![0; (frame.width * frame.height * 4) as usize];
        frame.write_rgba(&mut rgba);
        let side = SQUARE * frame.width as usize / 320;
        let rows = rgba.chunks(frame.width as usize * 4).skip(top * side);
        let rows = rows
            .take(side)
            .map(|row| &row[left * side * 4..][..side * 4]);
        let mut sum = [0; 4];
        for pixel in rows.flat_map(|row| row.as_chunks::<4>().0) {
            for (sum, part) in sum.iter_mut().zip(pixel) {
                *sum += i32::from(*part);
            }
        }
        sum.map(|sum| sum / (side * side) as i32)
    };
    // Some squares of each frame, others in the next.
    for k in 0..12 {
        let at = (tick as usize + k * 83) % (40 * 25);
        let at = (at % 40, at / 40);
        let (plain, sharp) = (mean(plain, at), mean(sharp, at));
        let near = plain.iter().zip(&sharp).all(|(a, b)| (a - b).abs() <= NEAR);
        assert!(near, "tick {tick}: {plain:?} {sharp:?} at {at:?}");
    }
}

/// A game with the original's menus, or with the sharp ones and the player's `own` cars in them.
pub(super) fn game(save: Option<&Vec<u8>>, hd: Option<CarPictures>) -> Game {
    game_on(None, save, hd)
}

/// The same on a screen as wide as a race with so many columns, or a 4:3 one.
pub(super) fn game_on(wide: Option<u32>, save: Option<&Vec<u8>>, hd: Option<CarPictures>) -> Game {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let config = assets.menu.default_config.clone();
    let mut game = Game::with_seed(assets, config, SEED);
    let mut slots = vec![None; 8];
    slots[0] = save.cloned();
    game.set_saved_games(slots);
    game.set_wide_race(wide);
    game.set_hd_race(hd.is_some());
    if let Some(own) = hd {
        game.set_car_pictures(own);
        assert!(game.sharpen_menus().is_some());
    }
    game
}

/// Presses and lets go the keys due after `done` ticks.
pub(super) fn press(game: &mut Game, (keys, held): (&[(u64, Key)], &[Held]), done: u64) {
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
}

/// Plays both `games` on the same keys, checks that they are the same game at every tick, and
/// gives `compare` the frames of one tick in so many.
fn play(
    mut games: [Game; 2],
    (keys, held): (&[(u64, Key)], &[Held]),
    ticks: u64,
    mut compare: impl FnMut(Frame<'_>, Frame<'_>, u64),
) {
    for done in 0..ticks {
        let [one, other] = games.each_mut().map(|game| {
            press(game, (keys, held), done);
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            let files = (game.take_saved_game(), game.take_config());
            (sound, files, game.race_trace(), game.menu_waits())
        });
        assert!(one == other, "another game at tick {done}");
        if done % COMPARED_EVERY == 0 && games[0].race_trace().is_none() {
            let [one, other] = games.each_ref().map(Game::frame);
            compare(one, other, done);
        }
    }
}

/// Plays a run with the original's menus and with the sharp ones at once.
fn check(save: Option<Vec<u8>>, keys: &[(u64, Key)], held: &[Held], ticks: u64) {
    let games = [None, Some(CarPictures::default())].map(|hd| game(save.as_ref(), hd));
    check_games(games, keys, held, ticks);
}

/// Plays a run with `games`' menus, the original's and the sharp ones, at once.
pub(super) fn check_games(games: [Game; 2], keys: &[(u64, Key)], held: &[Held], ticks: u64) {
    let mut compared = 0;
    play(games, (keys, held), ticks, |plain, sharp, tick| {
        if plain.width == 640 {
            check_reads_the_same(&plain, &sharp, tick);
            compared += 1;
        } else {
            check_film(&plain, &sharp, tick);
        }
    });
    assert!(compared > 30, "the run has menus");
}

pub(super) fn test_game() -> Option<Vec<u8>> {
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
    // The volumes' knobs, the popups, the wipes there and back, the records' snapshots. As the
    // Windows version, whose Configure has no row for the HD picture.
    let games = [None, Some(CarPictures::default())].map(|hd| {
        let mut game = game(None, hd);
        game.as_the_windows_version();
        game
    });
    check_games(games, &CONFIGURE_KEYS, &[], 7_900);
    check(None, &HALL_OF_FAME_KEYS, &[], 7_600);
}

/// Configure of an HD game down to its row for the HD picture, that page with each row changed, and
/// the way back.
const PICTURE_KEYS: [(u64, Key); 22] = [
    (130, Key::Space),
    (1728, Key::Down),
    (1760, Key::Enter),
    (1810, Key::Up),
    (1840, Key::Up),
    (1880, Key::Up),
    (1920, Key::Enter),
    (2000, Key::Left),
    (2080, Key::Down),
    (2120, Key::Right),
    (2200, Key::Enter),
    (2280, Key::Down),
    (2320, Key::Left),
    (2400, Key::Down),
    (2440, Key::Enter),
    (2520, Key::Down),
    (2560, Key::Right),
    (2640, Key::Down),
    (2680, Key::Right),
    (2760, Key::Down),
    (2800, Key::Enter),
    (2880, Key::Escape),
];

/// The same with the page of the game, over Configure.
const GAME_KEYS: [(u64, Key); 16] = [
    (130, Key::Space),
    (1728, Key::Down),
    (1760, Key::Enter),
    (1840, Key::Up),
    (1880, Key::Up),
    (1920, Key::Enter),
    (2000, Key::Left),
    (2080, Key::Down),
    (2120, Key::Right),
    (2200, Key::Down),
    (2240, Key::Enter),
    (2320, Key::Down),
    (2360, Key::Left),
    (2440, Key::Down),
    (2480, Key::Right),
    (2560, Key::Escape),
];

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sharp_pages_of_configure_read_as_in_the_original_s_letters() {
    // DeadRally's own rows, pages and sentences at the foot: every letter there must be one the
    // game's fonts have, and nothing of a page may be left on the menus behind it.
    for (keys, ticks) in [(&PICTURE_KEYS[..], 3_020), (&GAME_KEYS[..], 2_720)] {
        let mut plain = game(None, None);
        plain.set_hd_race(true);
        let sharp = game(None, Some(CarPictures::default()));
        check_games([plain, sharp], keys, &[], ticks);
    }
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

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sharp_films_are_the_original_s() {
    // The Adversary's animation, which the results' way out starts, and the way back from it; and
    // the end's in the intro's place, since a whole Arena race is long.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = leader_turn_save(&assets.menu.texts);
    let keys: Vec<(u64, Key)> = RACE_START_KEYS
        .iter()
        .chain(&LEADER_TURN_KEYS)
        .copied()
        .collect();
    let held = leader_turn_held(
        "leader-turn.keys",
        include_str!("../leader-turn.keys"),
        12_823,
    );
    check(Some(save), &keys, &held, 16_830);
    let games = [false, true].map(|hd| {
        let mut assets =
            Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
        std::mem::swap(&mut assets.intro, &mut assets.end_animation);
        let config = assets.menu.default_config.clone();
        let mut game = Game::with_seed(assets, config, SEED);
        game.set_hd_race(hd);
        if hd {
            assert!(game.sharpen_menus().is_some());
        }
        game
    });
    check_games(games, &[], &[], 3_000);
}

/// The Quick Race's page with another circuit and car, and the main menu again; then the practice's
/// without a game, where N goes to the nearest gold.
const FREE_RACES_KEYS: [(u64, Key); 14] = [
    (130, Key::Space),
    (1728, Key::Down),
    (1760, Key::Enter),
    (1850, Key::Right),
    (1890, Key::Up),
    (1960, Key::Down),
    (2040, Key::Escape),
    (2140, Key::Up),
    (2160, Key::Enter),
    (2200, Key::Up),
    (2220, Key::Up),
    (2240, Key::Enter),
    (2400, Key::Left),
    (2480, Key::N),
];

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sharp_pages_of_the_races_without_a_game_read_as_in_the_original_s_letters() {
    let mut plain = game(None, None);
    plain.set_hd_race(true);
    let sharp = game(None, Some(CarPictures::default()));
    let games = [plain, sharp].map(|mut game| {
        game.set_free_races(true);
        game
    });
    check_games(games, &FREE_RACES_KEYS, &[], 2_560);
}

/// Checks that `wide` has the picture of the 4:3 screen in its middle, but for the end of the foot's
/// lines, which go on there, and that where that is background at an edge there is no seam: beside
/// it are the same colours. Gives how many places were compared.
fn check_goes_on(narrow: &Frame<'_>, wide: &Frame<'_>, tick: u64) -> usize {
    /// The first pixel of the shadow the lines go over, and the background's entries.
    const SHADOW: usize = 638 * 2;
    const BACKGROUND: std::ops::Range<u8> = 192..224;
    let sides = wide.sides.expect("a wide menu").columns as usize;
    assert_eq!((wide.width, wide.height, sides), (1536, 960, 128));
    assert_eq!(wide.aspect, (1536, 960));
    assert!(narrow.sides.is_none() && narrow.palette == wide.palette);
    let rows = narrow.pixels.chunks(1280).zip(wide.pixels.chunks(1280));
    for (y, (narrow, wide)) in rows.enumerate() {
        let same = if (372 * 2..382 * 2).contains(&y) || y >= 471 * 2 {
            SHADOW
        } else {
            1280
        };
        assert!(narrow[..same] == wide[..same], "tick {tick}, row {y}");
    }
    let colours = super::switch::colours(wide);
    let mean = |left: usize, top: usize| {
        let mut sum = [0; 3];
        for at in 0..SQUARE * SQUARE * 2 {
            let (x, y) = (left + at % SQUARE, top + at / SQUARE);
            for (sum, part) in sum.iter_mut().zip(&colours[(y * 1536 + x) * 4..]) {
                *sum += i32::from(*part);
            }
        }
        sum.map(|sum| sum / (SQUARE * SQUARE * 2) as i32)
    };
    let mut compared = 0;
    for top in (0..960 / (2 * SQUARE)).map(|row| row * 2 * SQUARE) {
        for (inside, outside) in [(0, sides - SQUARE), (1280 - SQUARE, sides + 1280)] {
            let is_background = |y: usize| {
                let row = &wide.pixels[(top + y) * 1280 + inside..][..SQUARE];
                row.iter().all(|entry| BACKGROUND.contains(entry))
            };
            if (0..2 * SQUARE).all(is_background) {
                let (inside, outside) = (mean(sides + inside, top), mean(outside, top));
                let mut off = inside.iter().zip(&outside).map(|(a, b)| (a - b).abs());
                let near = off.all(|off| off <= NEAR);
                assert!(near, "tick {tick}, row {top}: {inside:?} {outside:?}");
                compared += 1;
            }
        }
    }
    compared
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn wide_menus_go_on_past_the_4_to_3_ones_without_a_seam() {
    // The logos and the title, the menus, the credits and the end; the Hall of Fame; the shop, the
    // market's fade, the sign-up, the wipes to the preview and away, a race and the results.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let armed = armed_save(&assets.menu.texts, 99, [1, 0, 0]);
    let runs = [
        (None, (&KEYS[..], &[][..]), MAX_TICKS),
        (None, (&HALL_OF_FAME_KEYS, &[]), 7_600),
        (Some(armed), (&RESULTS_KEYS, &RESULTS_HELD), 7_160),
    ];
    for (save, keys, ticks) in runs {
        let games = [None, Some(384)]
            .map(|wide| game_on(wide, save.as_ref(), Some(CarPictures::default())));
        let mut compared = 0;
        play(games, keys, ticks, |narrow, wide, tick| {
            // The films stay as they are.
            if narrow.film.is_some() {
                assert!(wide.sides.is_none() && wide.aspect == (4, 3));
            } else if compared == 0 && wide.sides.is_none() {
                // The first logo, before any other screen, is a picture in a black frame.
                assert!(wide.pixels == narrow.pixels && wide.aspect == (4, 3));
            } else {
                compared += check_goes_on(&narrow, &wide, tick);
            }
        });
        assert!(compared > 1000, "{compared} places of background");
    }
}

/// Where the menus show cars, in the original's pixels: left, top, width, height, and there the
/// entry of the driver's colour that is 70 in a car's file. The licence's box and the shop's, the
/// driver's box, and the results' four.
const CAR_PLACES: [(usize, usize, usize, usize, u8); 7] = [
    (479, 192, 96, 64, 70),
    (16, 141, 96, 64, 70),
    (544, 141, 96, 64, 70),
    (490, 114, 100, 52, 67),
    (490, 199, 100, 52, 83),
    (490, 284, 100, 52, 227),
    (490, 369, 100, 52, 243),
];

/// The player's own cars are only pictures: the game is the same at every tick, and they show in
/// all the places of the original's cars, in the driver's colour, and nowhere else.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn own_cars_show_where_the_original_s_do_and_nowhere_else() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 99, [1, 0, 0]);
    let mut own = CarPictures::default();
    // A square of the driver's colour in the middle, and nothing round it.
    let square = |at: usize| {
        let (x, y) = (at % MENU_WIDTH % 192, at / MENU_WIDTH % 128);
        if (76..116).contains(&x) && (44..84).contains(&y) {
            70
        } else {
            0
        }
    };
    let sheet: Vec<u8> = (0..MENU_WIDTH * MENU_HEIGHT).map(square).collect();
    for car in 0..MENU_SHEETS.len() {
        own.insert_menu(car, &sheet);
    }
    let mut seen = [0; CAR_PLACES.len()];
    let mut run = |save: Option<&Vec<u8>>, keys: &[(u64, Key)], held: &[Held], ticks| {
        let games = [CarPictures::default(), own.clone()].map(|own| game(save, Some(own)));
        play(games, (keys, held), ticks, |plain, sharp, tick| {
            assert_eq!(plain.width, sharp.width);
            let mut shown = [false; CAR_PLACES.len()];
            for (at, (plain, sharp)) in plain.pixels.iter().zip(sharp.pixels).enumerate() {
                if plain == sharp {
                    continue;
                }
                let (x, y) = (at % 1280 / 2, at / 1280 / 2);
                let mut inside = false;
                for (place, shown) in CAR_PLACES.iter().zip(&mut shown) {
                    let &(left, top, width, height, colour) = place;
                    if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
                        inside = true;
                        *shown |= *sharp == colour;
                    }
                }
                assert!(inside, "tick {tick}: ({x}, {y})");
            }
            for (ticks, shown) in seen.iter_mut().zip(shown) {
                *ticks += u32::from(shown);
            }
        });
    };
    run(None, &NEW_GAME_KEYS, &[], 3_300);
    run(Some(&save), &RESULTS_KEYS, &RESULTS_HELD, 7_160);
    assert!(seen.iter().all(|&ticks| ticks > 3), "{seen:?}");
}
