//! DeadRally's automatic save after whole races (docs/design/2026-12-30-autosave-design.md):
//! when it comes, that it changes nothing, and that the game loaded from it is the one that went
//! on.

use std::collections::BTreeMap;

use deadrally_gamedata::save_game::{AUTOSAVE_SLOT, PersonalBest, QUICKSAVE_SLOT, SaveGame};

use super::sharp::check_reads_the_same;
use super::*;

/// From a race's end on, Enter is pressed so often: past the results' pages, their way out, the
/// Adversary's animation, the market's fade and the shop's popups.
const ENTER_EVERY: u64 = 97;
/// The way from a race's end to the shop takes less.
const BACK: u64 = 3_000;
/// The shop's fade in, which ends before the save when no popup is due.
const SHOP_FADE: u64 = 50;

/// The keys that load the last row of "Load Game", the automatic save's or without one the
/// quicksave's, and close "game loaded".
const LOAD_KEYS: [(u64, Key); 7] = [
    (130, Key::Space),
    (1728, Key::Enter),
    (1806, Key::Down),
    (1870, Key::Enter),
    (1949, Key::Up),
    (2033, Key::Enter),
    (2161, Key::Space),
];
/// With an automatic save the main menu's highlight starts on the row for it: this comes first.
const DOWN_FROM_IT: (u64, Key) = (1000, Key::Down);
/// The slots shown with the last row chosen, and the shop after it.
const SLOTS_SHOWN: u64 = 2_000;
const LOADED: u64 = 2_400;

fn begin(slot: usize, file: Option<Vec<u8>>, hd: bool) -> Game {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let config = assets.menu.default_config.clone();
    let mut game = Game::with_seed(assets, config, SEED);
    game.set_hd_race(hd);
    if hd {
        assert!(game.sharpen_menus().is_some());
    }
    if slot == AUTOSAVE_SLOT {
        game.save_itself(file);
    } else {
        let mut slots = vec![None; 8];
        slots[slot] = file;
        game.set_saved_games(slots);
    }
    game
}

/// Everything a tick of the game gives out but the saved games, and everything of the campaign.
fn tick(game: &mut Game, (keys, held): (&[(u64, Key)], &[Held]), done: u64) -> impl PartialEq {
    sharp::press(game, (keys, held), done);
    game.tick();
    let mut sound = Vec::new();
    game.take_audio(&mut sound);
    let frame = game.frame();
    let picture = (frame.pixels.to_vec(), *frame.palette);
    let state = (game.race_trace(), game.menu_waits(), game.campaign_trace());
    (sound, picture, game.take_config(), state)
}

/// The fields of the campaign, but `rand()` and the clock, which are another start's, and but
/// what the next race or sign-up sets afresh, the race's switches (TAB, F2 to F5) and the runs'
/// own.
fn campaign(game: &Game) -> BTreeMap<String, String> {
    let trace = game.campaign_trace().expect("a game is on");
    let campaign = trace.lines().next().unwrap();
    let inside = campaign.strip_prefix("Campaign { ").unwrap();
    let mut fields = vec![String::new()];
    let mut depth = 0;
    for c in inside.strip_suffix(" }").unwrap().chars() {
        depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
        if c == ',' && depth == 0 {
            fields.push(String::new());
        } else {
            fields.last_mut().unwrap().push(c);
        }
    }
    let left_out = [
        "rand",
        "clock",
        "sign_up",
        "entered_race",
        "racers",
        "place",
        "hit_victim",
        "hit_victim_name",
        "race_session",
        "still_opponents",
    ];
    let fields = fields.iter().map(|field| field.split_once(": ").unwrap());
    fields
        .map(|(name, value)| (name.trim().to_owned(), value.to_owned()))
        .filter(|(name, _)| !left_out.contains(&name.as_str()))
        .collect()
}

/// Plays `save` through the race of these keys, which is over by `end`, back to the shop: with the
/// automatic save, without it, and as the Windows version. Checks that the first two are the same
/// game at every tick, that only the first saves itself, once and as the shop is back, and that a
/// new start goes on from there with the same game. With `still` the opponents stay where they are.
/// Gives the file.
fn check(save: Vec<u8>, (keys, held): (&[(u64, Key)], &[Held]), end: u64, still: bool) -> Vec<u8> {
    let mut games = [false, false, true].map(|windows| {
        let mut game = begin(0, Some(save.clone()), false);
        if windows {
            game.as_the_windows_version();
        }
        if still {
            game.keep_opponents_still();
        }
        game
    });
    games[0].save_itself(None);
    games[2].save_itself(None);
    let mut keys = keys.to_vec();
    keys.extend(
        (end..end + BACK)
            .step_by(ENTER_EVERY as usize)
            .map(|at| (at, Key::Enter)),
    );
    let mut raced = None;
    let mut saved = None;
    for done in 0..end + BACK {
        let [saving, plain, windows] = &mut games;
        assert!(
            tick(saving, (&keys, held), done) == tick(plain, (&keys, held), done),
            "another game at tick {done}"
        );
        if saving.race_trace().is_some() {
            raced = Some(done);
        }
        if let Some((slot, file)) = saving.take_saved_game() {
            assert_eq!(slot, AUTOSAVE_SLOT);
            saved = Some((done, file));
            break;
        }
        tick(windows, (&keys, held), done);
        assert!(windows.take_saved_game().is_none() && plain.take_saved_game().is_none());
    }
    let (at, file) = saved.expect("the game saved itself");
    let raced = raced.unwrap_or(end);
    assert!(at > raced + SHOP_FADE, "saved at {at}, raced until {raced}");
    let [saving, ..] = &mut games;
    // The first tick of the shop's loop: a save by hand now is the same game.
    saving.input(InputEvent::Key {
        key: Key::F2,
        pressed: true,
    });
    let mine = campaign(saving);
    let (slot, by_hand) = loop {
        saving.tick();
        if let Some(saved) = saving.take_saved_game() {
            break saved;
        }
    };
    assert_eq!(slot, QUICKSAVE_SLOT);
    let [auto, by_hand] = [&file, &by_hand].map(|file| {
        let game = SaveGame::decode(file);
        let settings = (game.driver_id, game.use_weapons, game.difficulty);
        (settings, game.drivers, PersonalBest::read(file))
    });
    assert!(auto == by_hand, "not what a save by hand holds");

    let mut again = begin(AUTOSAVE_SLOT, Some(file.clone()), false);
    let load = [&[DOWN_FROM_IT][..], &LOAD_KEYS].concat();
    for done in 0..LOADED {
        tick(&mut again, (&load, &[]), done);
    }
    let again = campaign(&again);
    assert!(again.keys().eq(mine.keys()));
    for (name, value) in &mine {
        assert!(again[name] == *value, "{name}: {} for {value}", again[name]);
    }
    file
}

/// A number of the player's record in `file`.
fn of_the_player(file: &[u8], offset: usize) -> i32 {
    let game = SaveGame::decode(file);
    let at = usize::from(game.driver_id) * 108 + offset;
    i32::from_le_bytes(game.drivers[at..at + 4].try_into().unwrap())
}

const MONEY: usize = 48;
const POINTS: usize = 68;
const WINS: usize = 76;
const RACES: usize = 80;

fn texts() -> deadrally_gamedata::text::Texts {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    assets.menu.texts
}

/// A race won, which makes the player the leader, with the Adversary's animation on the way: the
/// prize, the points and the win are in the file, and the next start is again a leader's, who has
/// seen it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_race_won_is_kept_with_its_prize_and_points() {
    let save = leader_turn_save(&texts());
    let held = leader_turn_held(
        "leader-turn.keys",
        include_str!("../leader-turn.keys"),
        12_823,
    );
    // The opponents keep still, as in the run the keys come from.
    let file = check(save.clone(), (&RACE_START_KEYS, &held), 13_000, true);
    assert_eq!(of_the_player(&file, POINTS), 85 + 3);
    assert_eq!(
        (of_the_player(&file, WINS), of_the_player(&file, RACES)),
        (1, 1)
    );
    assert!(of_the_player(&file, MONEY) > of_the_player(&save, MONEY));
}

/// A race abandoned, one that ends in a wreck, with weapons and through the market, and a round
/// the player signed up for none of: each settles the others' points and the player's count.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_race_abandoned_a_wreck_and_a_round_without_a_race_are_kept() {
    let texts = texts();
    let file = check(
        test_save(&texts),
        (&RACE_START_KEYS, &ABORT_HELD),
        3_800,
        false,
    );
    assert_eq!(of_the_player(&file, RACES), 1);
    let wreck = armed_save(&texts, 99, [1, 0, 0]);
    let file = check(wreck, (&RESULTS_KEYS[..10], &RESULTS_HELD), 4_400, false);
    assert_eq!(
        (of_the_player(&file, 12), of_the_player(&file, RACES)),
        (100, 1)
    );
    let file = check(
        test_save(&texts),
        (&NO_SIGN_UP_KEYS[..9], &[]),
        4_900,
        false,
    );
    assert_eq!(of_the_player(&file, RACES), 0);
    let points = |file: &[u8]| -> i32 {
        let drivers = SaveGame::decode(file).drivers;
        let points = drivers
            .chunks(108)
            .map(|driver| &driver[POINTS..POINTS + 4]);
        points
            .map(|bytes| i32::from_le_bytes(bytes.try_into().unwrap()))
            .sum()
    };
    let (before, others) = (points(&test_save(&texts)), points(&file));
    assert_eq!(others - before, 6 + 9 + 21, "the three races' points");
}

/// The ninth row is DeadRally's: the menu with it must read the same with sharp menus, and leave
/// nothing on the screens after it. The same file as the quicksave's, the last of the original's
/// rows, takes the same keys to the same shop.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_ninth_row_shows_with_hd_too_and_leaves_nothing_behind() {
    let run = (&RACE_START_KEYS[..], &ABORT_HELD[..]);
    let file = check(test_save(&texts()), run, 3_800, false);
    let mut games = [
        (AUTOSAVE_SLOT, false),
        (QUICKSAVE_SLOT, false),
        (AUTOSAVE_SLOT, true),
        (QUICKSAVE_SLOT, true),
    ]
    .map(|(slot, hd)| begin(slot, Some(file.clone()), hd));
    // Back once with Escape, then in again and loaded.
    let mut keys = LOAD_KEYS[..5].to_vec();
    keys.push((2_010, Key::Escape));
    keys.extend(LOAD_KEYS[3..].iter().map(|&(at, key)| (at + 300, key)));
    keys.retain(|&(at, _)| at != LOAD_KEYS[4].0 + 300);
    let gone = |done: u64| (2_020..2_170).contains(&done) || done > LOADED + 300;
    for done in 0..LOADED + 400 {
        for (game, first) in games.iter_mut().zip([true, false, true, false]) {
            let first: &[(u64, Key)] = if first { &[DOWN_FROM_IT] } else { &[] };
            sharp::press(game, (first, &[]), done);
            sharp::press(game, (&keys, &[]), done);
            game.tick();
        }
        let [plain, eight, hd, hd_eight] = games.each_ref().map(Game::frame);
        if done == SLOTS_SHOWN {
            assert!(plain.pixels != eight.pixels, "a ninth row");
        }
        if done == SLOTS_SHOWN || done == SLOTS_SHOWN + 300 || gone(done) {
            check_reads_the_same(&plain, &hd, done);
        }
        if gone(done) {
            let row = (done <= LOADED + 300).then_some(THE_ROW);
            check_the_same_but(row, &plain, &eight, done);
            check_the_same_but(row, &hd, &hd_eight, done);
        }
    }
}

/// Where the main menu's row for the automatic save is, down to the row under it: left, right, top
/// and bottom.
const THE_ROW: [usize; 4] = [145, 494, 96, 146];

/// Checks that two frames are the same picture, but in `place` if one is given.
fn check_the_same_but(place: Option<[usize; 4]>, one: &Frame<'_>, other: &Frame<'_>, tick: u64) {
    assert_eq!(one.width, other.width, "tick {tick}");
    let width = one.width as usize;
    let times = width / 640;
    let [left, right, top, bottom] = place.unwrap_or_default().map(|edge| edge * times);
    for (at, (one, other)) in one.pixels.iter().zip(other.pixels).enumerate() {
        let (x, y) = (at % width, at / width);
        let inside = (left..right).contains(&x) && (top..bottom).contains(&y);
        assert!(inside || one == other, "tick {tick}: ({x}, {y}) of {width}");
    }
}

/// Every screen the main menu leads to without a game on, and back: Configure and Define Keyboard,
/// the Hall of Fame and the records, the credits, the slots, a new game's licence and sign-up.
const TOUR: [(u64, Key); 29] = [
    (130, Key::Space),
    (1100, Key::Down),
    (1140, Key::Enter),
    (1200, Key::Down),
    (1240, Key::Down),
    (1280, Key::Enter),
    (1340, Key::Escape),
    (1400, Key::Escape),
    (1460, Key::Down),
    (1500, Key::Enter),
    (1650, Key::Space),
    (1800, Key::Escape),
    (1940, Key::Down),
    (1980, Key::Enter),
    (2120, Key::Space),
    (2240, Key::Space),
    (2400, Key::Up),
    (2430, Key::Up),
    (2460, Key::Up),
    (2500, Key::Enter),
    (2560, Key::Down),
    (2600, Key::Enter),
    (2660, Key::Escape),
    (2740, Key::Up),
    (2780, Key::Enter),
    (2840, Key::A),
    (2880, Key::Enter),
    (2940, Key::Enter),
    (3000, Key::Enter),
];
/// When the menu is not to be seen: the best ten, the records, the two credits, the licence, the
/// sign-up.
const WITHOUT_THE_MENU: [std::ops::Range<u64>; 6] = [
    1_550..1_640,
    1_750..1_790,
    2_070..2_110,
    2_180..2_230,
    2_790..2_940,
    3_100..3_200,
];
/// The slots, whose menu has a row more.
const SLOTS: std::ops::Range<u64> = 2_600..2_670;

/// The main menu with the row that goes on with the automatic save reaches a row higher than the
/// original's: all it leads to must be as without it, and nothing of it be left there, in the
/// original's letters and in the sharp ones.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_row_that_goes_on_leaves_nothing_behind() {
    let run = (&RACE_START_KEYS[..], &ABORT_HELD[..]);
    let file = check(test_save(&texts()), run, 3_800, false);
    let mut games = [(true, false), (false, false), (true, true), (false, true)]
        .map(|(save, hd)| begin(AUTOSAVE_SLOT, save.then(|| file.clone()), hd));
    for game in &mut games[..2] {
        // Configure's row for the HD picture, in the original's letters.
        game.set_hd_race(true);
    }
    for done in 0..3_200 {
        for (game, save) in games.iter_mut().zip([true, false, true, false]) {
            let first: &[(u64, Key)] = if save { &[DOWN_FROM_IT] } else { &[] };
            sharp::press(game, (first, &[]), done);
            sharp::press(game, (&TOUR, &[]), done);
            game.tick();
        }
        // From the first menu drawn afresh on: a row the highlight has left is not quite as sharp.
        if done < 1_150 || done % 13 != 0 {
            continue;
        }
        let [plain, without, hd, hd_without] = games.each_ref().map(Game::frame);
        check_reads_the_same(&plain, &hd, done);
        if SLOTS.contains(&done) {
            continue;
        }
        let gone = WITHOUT_THE_MENU.iter().any(|ticks| ticks.contains(&done));
        let row = (!gone).then_some(THE_ROW);
        check_the_same_but(row, &plain, &without, done);
        check_the_same_but(row, &hd, &hd_without, done);
    }
    let [plain, without, ..] = games.each_ref().map(Game::campaign_trace);
    assert!(plain == without, "another game");
}

/// Enter on that row, and the same save from "Load Game": the same shop, plain and sharp.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn going_on_at_once_shows_the_shop_of_the_game_loaded() {
    let run = (&RACE_START_KEYS[..], &ABORT_HELD[..]);
    let file = check(test_save(&texts()), run, 3_800, false);
    let load = [&[DOWN_FROM_IT][..], &LOAD_KEYS].concat();
    let at_once = [(130, Key::Space), (LOAD_KEYS[6].0, Key::Enter)];
    for hd in [false, true] {
        let mut games = [(); 2].map(|()| begin(AUTOSAVE_SLOT, Some(file.clone()), hd));
        for done in 0..LOADED {
            for (game, keys) in games.iter_mut().zip([&load[..], &at_once]) {
                sharp::press(game, (keys, &[]), done);
                game.tick();
            }
        }
        let [loaded, at_once] = games.each_ref().map(Game::frame);
        check_the_same_but(None, &loaded, &at_once, LOADED);
        let [loaded, at_once] = games.each_ref().map(campaign);
        assert_eq!(loaded, at_once);
    }
}
