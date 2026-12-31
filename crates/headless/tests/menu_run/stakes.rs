//! What is at stake in an HD game (docs/design/2026-12-31-stakes-design.md): it changes nothing but
//! the picture, there only its own places, and says what the game then does.

use deadrally_gamedata::image::Image;
use deadrally_gamedata::save_game::SaveGame;

use super::sharp::press;
use super::*;

/// The run whose sign-up brings the hitman, and the ticks its sign-up and its shop are in at.
const HIT_SEED: u32 = 106;
const SIGN_UP: u64 = 2_560;
/// A driver's numbers in a saved game, by their place there.
const RACES: usize = 17;
const POINTS: usize = 14;
const PLAYER: usize = 19;

/// The test game with these of the player's numbers.
fn save(numbers: &[(usize, i32)]) -> Vec<u8> {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let mut save = SaveGame::decode(&test_save(&assets.menu.texts));
    for &(which, number) in numbers {
        let at = PLAYER * 108 + 12 + 4 * which;
        save.drivers[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }
    save.encode(77)
}

/// An HD game with `save`, what is at stake shown or not, and `won` campaigns in the Hall of Fame:
/// the name, the races and the difficulty.
fn game(save: &[u8], on: bool, won: &[(&[u8], i32, u32)]) -> Game {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let mut config = assets.menu.default_config.clone();
    for &(name, races, difficulty) in won {
        config.add_to_hall_of_fame(name, races, difficulty);
    }
    let mut game = Game::with_seed(assets, config, HIT_SEED);
    game.set_saved_games(vec![Some(save.to_vec())]);
    game.set_hd_race(true);
    game.set_stakes(on);
    game
}

/// Plays `ticks` ticks on these keys.
fn play(game: &mut Game, keys: &[(u64, Key)], ticks: u64) {
    for done in 0..ticks {
        press(game, (keys, &[]), done);
        game.tick();
        game.take_audio(&mut Vec::new());
    }
}

/// Draws `text` at `(x, y)` of a screen in the letters of `font`, advancing as the original does.
fn draw(pixels: &mut [u8], (font, advances): (&[Image], &[u8]), text: &str, at: (usize, usize)) {
    let mut left = at.0;
    for index in text.bytes().map(|letter| usize::from(letter - 32)) {
        let glyph = &font[index];
        let width = glyph.width as usize;
        for (k, &pixel) in glyph.pixels.iter().enumerate().filter(|(_, p)| **p != 0) {
            pixels[(at.1 + k / width) * 640 + left + k % width] = pixel;
        }
        left += usize::from(advances[index]);
    }
}

/// The same in the menus' small letters, white from "[" to "{", as the original's own texts are.
fn write(pixels: &mut [u8], text: &str, (x, y): (usize, usize)) {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let advances = &assets.menu.texts.small.advances;
    let (mut left, mut font) = (x, &assets.menu.small_b);
    for part in text.split_inclusive(['[', '{']) {
        let words = part.trim_end_matches(['[', '{']);
        draw(pixels, (font, advances), words, (left, y));
        let wide = words
            .bytes()
            .map(|letter| usize::from(advances[usize::from(letter - 32)]));
        left += wide.sum::<usize>();
        font = if part.ends_with('[') {
            &assets.menu.small_a
        } else {
            &assets.menu.small_b
        };
    }
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sign_up_says_what_each_race_brings_and_where_the_campaign_stands() {
    // The leader has 100 points. Only a campaign won under the player's name at this difficulty is
    // one to compare with, the shortest of them, and there may be none.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let medium = (
        &assets.menu.medium[..],
        &assets.menu.texts.medium.advances[..],
    );
    let won: [(&[u8], i32, u32); 4] = [
        (b"Tester", 47, 1),
        (b"Tester", 41, 1),
        (b"Tester", 30, 2),
        (b"Other", 20, 1),
    ];
    for (points, races, won, line) in [
        (41, 0, &won[2..], "Race [1{. [59{ points to the leader."),
        (
            99,
            112,
            &won,
            "Race [113{. [1{ point to the leader. Best campaign: [41{ races.",
        ),
        (
            100,
            12,
            &won[..1],
            "Race [13{. Level with the leader. Best campaign: [47{ races.",
        ),
    ] {
        let save = save(&[(POINTS, points), (RACES, races)]);
        let [plain, shown] = [false, true].map(|on| {
            let mut game = game(&save, on, won);
            play(&mut game, &OFFER_KEYS, SIGN_UP);
            game.frame().pixels.to_vec()
        });
        let mut meant = plain;
        for (text, x) in [("+3 +2 +1", 59), ("+5 +3 +1", 219), ("+10 +7 +4", 374)] {
            draw(&mut meant, medium, text, (x, 258));
        }
        write(&mut meant, line, (12, 378));
        assert!(shown == meant, "{line}");
    }
}
