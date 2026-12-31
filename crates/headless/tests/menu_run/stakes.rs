//! What is at stake in an HD game (docs/design/2026-12-31-stakes-design.md): it changes nothing but
//! the picture, there only its own places, and says what the game then does.

use deadrally_gamedata::RacePanel;
use deadrally_gamedata::image::Image;
use deadrally_gamedata::save_game::SaveGame;

use super::sharp::press;
use super::switch::colours;
use super::*;

/// The tick a sign-up is in at.
const SIGN_UP: u64 = 2_560;
/// A driver's numbers in a saved game, by their place there.
const DAMAGE: usize = 0;
const ENGINE: usize = 1;
const TIRES: usize = 2;
const CAR: usize = 4;
const MONEY: usize = 9;
const CAR_PRICE: usize = 12;
const POINTS: usize = 14;
const RACES: usize = 17;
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
fn game(save: &[u8], seed: u32, on: bool, won: &[(&[u8], i32, u32)]) -> Game {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let mut config = assets.menu.default_config.clone();
    for &(name, races, difficulty) in won {
        config.add_to_hall_of_fame(name, races, difficulty);
    }
    let mut game = Game::with_seed(assets, config, seed);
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

/// The same in the menus' small letters, white from "[" to "{", as the original's own texts are, and
/// with spaces `closer` than its.
fn write(pixels: &mut [u8], text: &str, (x, y): (usize, usize), closer: u8) {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let mut advances = assets.menu.texts.small.advances.clone();
    advances[0] -= closer;
    let (mut left, mut font) = (x, &assets.menu.small_b);
    for part in text.split_inclusive(['[', '{']) {
        let words = part.trim_end_matches(['[', '{']);
        draw(pixels, (font, &advances), words, (left, y));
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
            let mut game = game(&save, SEED, on, won);
            play(&mut game, &OFFER_KEYS, SIGN_UP);
            game.frame().pixels.to_vec()
        });
        let mut meant = plain;
        for (text, x) in [("+3 +2 +1", 59), ("+5 +3 +1", 219), ("+10 +7 +4", 374)] {
            draw(&mut meant, medium, text, (x, 258));
        }
        write(&mut meant, line, (12, 378), 0);
        assert!(shown == meant, "{line}");
    }
}

/// The game with the player's record at `place` among the drivers, as after races that sorted them.
fn ranked(file: &[u8], place: usize) -> Vec<u8> {
    let mut save = SaveGame::decode(file);
    for byte in 0..108 {
        save.drivers.swap(PLAYER * 108 + byte, place * 108 + byte);
    }
    save.driver_id = place as u8;
    save.encode(77)
}

/// The way to a race with the hitman's deal taken, or not.
fn to_the_race(taken: bool) -> Vec<(u64, Key)> {
    let (&(at, _), before) = RACE_START_KEYS.split_last().expect("keys");
    let no: &[_] = &[(at - 20, Key::Right)];
    [before, if taken { &[] } else { no }, &[(at, Key::Enter)]].concat()
}

/// The damage bars of a race's cars, by their places on the grid.
fn bars(trace: &str) -> Vec<i32> {
    let bars = trace.split(" dm").skip(1);
    let bars = bars.map(|bar| bar.split(' ').next().and_then(|bar| bar.parse().ok()));
    bars.map(|bar| bar.expect("a damage bar")).collect()
}

/// The middle of the mark on a board, and as far as it goes, in the original's pixels: made sharp,
/// those round it have something of it.
const MIDDLE: (usize, usize) = (57, 24);
const REACH: (usize, usize) = (8, 7);

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_driver_under_contract_is_marked_and_crossed_out_as_a_wreck() {
    // The best car's guns on standing cars: the victim on each of the three boards wrecked, then
    // another car wrecked instead, and the player in the middle of the grid, whose board is first
    // all the same. The race is the one without the mark at every tick, on every panel nothing else
    // of the picture differs, and what F11 shows does not at all.
    let best_car = save(&[
        (CAR, 5),
        (CAR_PRICE, 45_000),
        (DAMAGE, 0),
        (ENGINE, 0),
        (TIRES, 0),
    ]);
    let sorted = ranked(&best_car, 14);
    // The seed, how long the car turns before it shoots, the victim's board and place on the grid,
    // and whether the shots are for them.
    let runs = [
        (&best_car, (106, 85, 2, 2, true)),
        (&best_car, (198, 55, 1, 1, true)),
        (&best_car, (420, 75, 3, 3, true)),
        (&best_car, (106, 95, 2, 2, false)),
        (&sorted, (198, 0, 2, 1, false)),
    ];
    std::thread::scope(|scope| {
        for (file, run) in runs {
            scope.spawn(move || check_the_mark(file, run));
        }
    });
}

fn check_the_mark(file: &[u8], (seed, turn, board, slot, hit): (u32, u64, usize, usize, bool)) {
    let mut games = [true, true, true, false].map(|on| {
        let mut game = game(file, seed, on, &[]);
        game.keep_opponents_still();
        game
    });
    for (game, panel) in games.iter_mut().zip(RacePanel::ALL) {
        game.set_panel(panel);
    }
    let held = [(3_360, Key::Left, turn), (3_625, Key::LeftCtrl, 600)];
    let keys = to_the_race(true);
    let (mut whole, mut crossed, mut wreck) = (0, 0, false);
    for done in 0..4_030 {
        let states = games.each_mut().map(|game| {
            press(game, (&keys, &held), done);
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            (sound, game.race_trace(), game.campaign_trace())
        });
        for state in &states[1..] {
            assert!(states[0] == *state, "another game at tick {done}");
        }
        let Some(race) = &states[0].1 else {
            continue;
        };
        // A tick's boards are drawn before its shots hit.
        let wrecked = std::mem::replace(&mut wreck, bars(race)[slot] <= 0);
        // The status bar is in, and one tick in so many compared.
        if done < 3_330 || done % 23 != 0 {
            continue;
        }
        let [marked @ .., plain] = &mut games;
        for (game, panel) in marked.iter_mut().zip(RacePanel::ALL) {
            plain.set_panel(panel);
            let width = game.frame().width as usize;
            let [one, other] = [&*game, &*plain].map(|game| colours(&game.frame()));
            let (one, other) = (one.as_chunks::<4>().0, other.as_chunks::<4>().0);
            let middle = (MIDDLE.0, 72 + 32 * board + MIDDLE.1);
            let mut count = 0;
            for at in (0..one.len()).filter(|&at| one[at] != other[at]) {
                let (x, y) = (at % width / 4, at / width / 4);
                let near = x.abs_diff(middle.0) <= REACH.0 && y.abs_diff(middle.1) <= REACH.1;
                assert!(near, "{panel:?}, tick {done}: ({x}, {y})");
                count += 1;
            }
            assert!(count > 200, "{panel:?}, tick {done}: no mark");
            let dot = one[(middle.1 * 4 + 2) * width + middle.0 * 4 + 2];
            let is_white = dot[1] > 100;
            assert!(
                dot[0] > 100 && is_white == wrecked,
                "{panel:?}, tick {done}: {dot:?}"
            );
        }
        for game in &mut games {
            game.show_original(true);
        }
        let plain = games[3].frame().pixels.to_vec();
        assert!(games[..3].iter().all(|game| game.frame().pixels == plain));
        for game in &mut games {
            game.show_original(false);
        }
        whole += u32::from(!wrecked);
        crossed += u32::from(wrecked);
    }
    assert!(
        whole > 5 && (crossed > 1) == hit,
        "{seed}: {whole} {crossed}"
    );
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_deal_turned_down_marks_nobody() {
    let keys = to_the_race(false);
    let [shown, plain] = [true, false].map(|on| {
        let mut game = game(&save(&[]), 106, on, &[]);
        play(&mut game, &keys, 3_500);
        assert!(game.race_trace().is_some());
        game.frame().pixels.to_vec()
    });
    assert!(shown == plain);
}

/// From the shop's way on to the car's box, and to the cars after the one it shows.
fn to_the_car(steps: usize) -> Vec<(u64, Key)> {
    let ways = [Key::Left, Key::Left, Key::Left, Key::Left, Key::Up];
    let ways = ways
        .into_iter()
        .chain(std::iter::repeat_n(Key::Right, steps));
    let keys = RACE_START_KEYS[..6].iter().copied();
    keys.chain((0..).map(|step| IN_THE_SHOP + 20 * step).zip(ways))
        .collect()
}

/// The shop is in, and the car chosen there shows.
const IN_THE_SHOP: u64 = 2_170;
const CHOSEN: u64 = 2_400;
/// The last line of the shop's text, and where a word on missing money ends.
const DEAL: (usize, usize) = (170, 204);
const DEAL_END: usize = 517;

/// The player's money as the game has it.
fn money(game: &Game) -> i64 {
    let trace = game.campaign_trace().expect("a game");
    let player = trace.split("Driver {").nth(PLAYER + 1).expect("the player");
    let money = player
        .split(" money: ")
        .nth(1)
        .and_then(|money| money.split(',').next());
    money
        .and_then(|money| money.parse().ok())
        .expect("a number")
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_shop_says_beforehand_what_each_car_does_to_the_money() {
    // Each car is bought, or not to be had: what the line has said is what the money then is. The
    // Dervish has 37 % damage and an odd worth, so the trade-in is rounded twice.
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let cars = &assets.menu.texts.campaign.cars;
    let file = save(&[(CAR_PRICE, 9_333)]);
    let mut kinds = [0; 3];
    let mut refund = None;
    // From the Vagabond, the box's sixth, on: the first tells the refund for all.
    for (steps, car) in [(5, 0), (0, 1), (1, 2), (2, 3), (3, 4), (4, 5)] {
        let mut games = [true, false].map(|on| {
            let mut game = game(&file, SEED, on, &[]);
            play(&mut game, &to_the_car(steps), CHOSEN);
            game
        });
        let before = money(&games[0]);
        let meant = games[1].frame().pixels.to_vec();
        let shown = games[0].frame().pixels.to_vec();
        for game in &mut games {
            // The offer, "yes" and the paint; or the word on missing money.
            play(
                game,
                &[(0, Key::Enter), (40, Key::Enter), (80, Key::Enter)],
                120,
            );
        }
        let after = money(&games[0]);
        assert_eq!(after, money(&games[1]));
        let price = i64::from(cars[car].price);
        let refund = *refund.get_or_insert(after - before + price);
        let due = price - refund;
        let (kind, line) = if due > before {
            assert_eq!(after, before, "car {car} not bought");
            let missing = due - before;
            (0, format!("pay [${due}{{, short [${missing}"))
        } else {
            assert_eq!(after, before - due, "car {car}");
            let deal = if due < 0 {
                format!("[${}{{ back", -due)
            } else {
                format!("pay [${due}{{")
            };
            (
                if due < 0 { 1 } else { 2 },
                format!("{deal}, left [${after}"),
            )
        };
        let line = format!("Refund [${refund}{{, {line}");
        // As far apart as the original's words, or closer if the line would be too long.
        let same = (0..6).any(|closer| {
            let mut meant = meant.clone();
            write(&mut meant, &line, DEAL, closer);
            shown == meant
        });
        assert!(same, "car {car}: {line}");
        assert!(
            games[0].frame().pixels == games[1].frame().pixels,
            "car {car}, then"
        );
        kinds[kind] += 1;
    }
    assert!(kinds.iter().all(|&count| count > 0), "{kinds:?}");
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_longest_deal_stays_in_its_box_and_follows_the_money() {
    // The most money there can be and the dearest car to give for it, and what a cheat word typed
    // on the car's box makes of it: the old sum would be wrong.
    let file = save(&[
        (CAR, 5),
        (CAR_PRICE, 99_000),
        (DAMAGE, 0),
        (MONEY, 9_900_000),
    ]);
    let word = [Key::D, Key::R, Key::O, Key::O, Key::L];
    let typed: Vec<_> = (0..).step_by(6).zip(word).collect();
    for steps in [0, 5] {
        let mut games = [true, false].map(|on| {
            let mut game = game(&file, SEED, on, &[]);
            play(&mut game, &to_the_car(steps), CHOSEN);
            game
        });
        let line = |games: &[Game; 2]| {
            let frames = games.each_ref().map(|game| game.frame().pixels.to_vec());
            let differ = (0..frames[0].len()).filter(|&at| frames[0][at] != frames[1][at]);
            let line: Vec<_> = differ
                .map(|at| (at % 640, at / 640, frames[0][at]))
                .collect();
            assert!(line.len() > 500);
            for &(x, y, _) in &line {
                let inside = (DEAL.0..DEAL_END).contains(&x) && (DEAL.1..DEAL.1 + 16).contains(&y);
                assert!(inside, "({x}, {y})");
            }
            line
        };
        let rich = line(&games);
        for game in &mut games {
            play(game, &typed, 40);
        }
        assert_eq!(money(&games[0]), 500_000);
        assert!(line(&games) != rich);
    }
}
