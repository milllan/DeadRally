//! The practice of an HD game, driven round Rock Zone by a driver of a few lines.

use deadrally_gamedata::practice::{AS_SOLD, PracticeBest};
use deadrally_gamedata::save_game::SaveGame;

use super::*;

/// Rock Zone, and its page.
pub(super) const CIRCUIT: usize = 3;
pub(super) const PAGE: usize = 3;
/// Its way round, from the start.
const WAY: [(f32, f32); 39] = [
    (443.0, 489.0),
    (479.0, 446.0),
    (498.0, 394.0),
    (490.0, 339.0),
    (468.0, 286.0),
    (438.0, 239.0),
    (401.0, 196.0),
    (359.0, 158.0),
    (310.0, 130.0),
    (257.0, 112.0),
    (202.0, 113.0),
    (157.0, 146.0),
    (127.0, 193.0),
    (95.0, 239.0),
    (65.0, 286.0),
    (67.0, 342.0),
    (106.0, 384.0),
    (149.0, 418.0),
    (148.0, 474.0),
    (124.0, 525.0),
    (101.0, 576.0),
    (76.0, 625.0),
    (50.0, 675.0),
    (36.0, 729.0),
    (52.0, 783.0),
    (91.0, 823.0),
    (143.0, 844.0),
    (194.0, 821.0),
    (221.0, 773.0),
    (262.0, 734.0),
    (314.0, 750.0),
    (348.0, 794.0),
    (390.0, 831.0),
    (444.0, 817.0),
    (473.0, 770.0),
    (478.0, 715.0),
    (479.0, 659.0),
    (457.0, 608.0),
    (434.0, 557.0),
];
/// The cars' full bars.
const FULL: i32 = 102_400;
/// A lap takes less.
const LAP: u64 = 1_600;

/// What the race's trace tells of the player's car: the only one in a practice, the last on the
/// grid in a Quick Race.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Seen {
    pub(super) frame: i32,
    x: f32,
    y: f32,
    angle: f32,
    pub(super) speed: f32,
    pub(super) lap: i32,
    pub(super) damage: i32,
    turbo: i32,
    pub(super) finished: bool,
}

pub(super) fn seen(game: &Game) -> Option<Seen> {
    let trace = game.race_trace()?;
    let mut cars = trace.split(" | ");
    let race = cars.next()?;
    let cars: Vec<&str> = cars.collect();
    let car = cars.last()?;
    let find = |tag: &str| {
        let mut words = car.split(' ').filter_map(|word| word.strip_prefix(tag));
        let value =
            words.find(|rest| rest.starts_with(|c: char| c == '-' || c.is_ascii_hexdigit()));
        value.unwrap_or_else(|| panic!("no {tag} in {car}"))
    };
    let number = |tag: &str| find(tag).parse().unwrap();
    let float = |tag: &str| f32::from_bits(u32::from_str_radix(find(tag), 16).unwrap());
    if cars.len() == 1 {
        assert_eq!((number("mn"), number("ag")), (0, 0), "no mines, no guns");
    }
    Some(Seen {
        frame: race.split(' ').next()?.parse().unwrap(),
        x: float("x"),
        y: float("y"),
        angle: float(" a".trim()),
        speed: float("v"),
        lap: number("l"),
        damage: number("dm"),
        turbo: number("tb"),
        finished: number("f") != 0,
    })
}

pub(super) fn hold(game: &mut Game, key: Key, pressed: bool) {
    game.input(InputEvent::Key { key, pressed });
}

pub(super) fn press(game: &mut Game, key: Key) {
    hold(game, key, true);
    hold(game, key, false);
}

pub(super) fn run(game: &mut Game, ticks: u64) {
    for _ in 0..ticks {
        game.tick();
    }
}

/// The test game loaded, with damage, mines, spikes and a rocket, and left for the Start Racing
/// menu; `config` changes its `dr.cfg` before.
pub(super) fn game_on(config: impl FnOnce(&mut DrCfg)) -> Game {
    game_on_from(|_| {}, config)
}

/// The same from the test game with `change` made to it.
fn game_on_from(change: impl FnOnce(&mut SaveGame), config: impl FnOnce(&mut DrCfg)) -> Game {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let mut save = SaveGame::decode(&armed_save(&assets.menu.texts, 60, [3, 1, 1]));
    change(&mut save);
    let save = save.encode(77);
    let mut own = assets.menu.default_config.clone();
    config(&mut own);
    let mut game = Game::with_seed(assets, own, SEED);
    let mut slots = vec![None; 8];
    slots[0] = Some(save);
    game.set_saved_games(slots);
    game.set_wide_race(Some(384));
    game.set_hd_race(true);
    game.set_smooth_race(true);
    for done in 0..2_400 {
        for (_, key) in RACE_START_KEYS[..6].iter().filter(|(at, _)| *at == done) {
            press(&mut game, *key);
        }
        if done == 2_200 {
            press(&mut game, Key::Escape);
        }
        game.tick();
    }
    while game.take_config().is_some() {}
    game
}

/// From the row of a game loaded down to the practice's, and on to page `page`.
pub(super) fn to_the_page(game: &mut Game, page: usize) {
    for key in [Key::Down, Key::Down, Key::Enter] {
        press(game, key);
        run(game, 10);
    }
    run(game, 120);
    for _ in 0..page {
        press(game, Key::Right);
        run(game, 2);
    }
}

/// Enter on the page, up to the race's first tick after the intro.
pub(super) fn start(game: &mut Game) {
    press(game, Key::Enter);
    for _ in 0..600 {
        game.tick();
        if seen(game).is_some_and(|car| car.frame > 1) {
            let trace = game.race_trace().expect("a race");
            assert_eq!(trace.split(" | ").count(), 2, "the player alone");
            return;
        }
    }
    panic!("no race");
}

/// Drives round [`WAY`], the throttle held.
#[derive(Default)]
pub(super) struct Driver {
    next: usize,
    steering: Option<Key>,
}

impl Driver {
    pub(super) fn tick(&mut self, game: &mut Game) -> Seen {
        let car = seen(game).expect("a race");
        let to = |(x, y): (f32, f32)| (x - car.x, (y - car.y) * 1.2);
        while {
            let (x, y) = to(WAY[self.next]);
            x.hypot(y) < 60.0
        } {
            self.next = (self.next + 1) % WAY.len();
        }
        let (x, y) = to(WAY[self.next]);
        let off = (x.atan2(y).to_degrees() - 180.0 - car.angle + 900.0).rem_euclid(360.0) - 180.0;
        let steering = match off {
            6.0.. => Some(Key::Left),
            ..=-6.0 => Some(Key::Right),
            _ => None,
        };
        if steering != self.steering {
            for (key, pressed) in [(self.steering, false), (steering, true)] {
                if let Some(key) = key {
                    hold(game, key, pressed);
                }
            }
            self.steering = steering;
        }
        hold(game, Key::Up, true);
        game.tick();
        seen(game).expect("a race")
    }

    /// Up to the end of the lap, and what `each` tick shows.
    pub(super) fn lap(&mut self, game: &mut Game, mut each: impl FnMut(&Seen)) -> Seen {
        let lap = seen(game).expect("a race").lap;
        for _ in 0..LAP {
            let car = self.tick(game);
            each(&car);
            if car.lap != lap {
                return car;
            }
        }
        panic!("no lap in {LAP} ticks: {:?}", seen(game));
    }

    pub(super) fn let_go(&mut self, game: &mut Game) {
        for key in [Key::Up, Key::Left, Key::Right] {
            hold(game, key, false);
        }
        *self = Driver::default();
    }
}

/// The practice's promise: whatever happens in it, the game it was started from goes on as if
/// there had been none. Everything of the campaign is compared as it is, `rand()`, the race's
/// switches, the panel's news and `dr.cfg` with it, and nothing is saved but the lap.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_practice_leaves_the_campaign_as_it_was() {
    let mut game = game_on(|_| {});
    let before = game.campaign_trace().expect("a game is on");
    to_the_page(&mut game, PAGE);
    start(&mut game);
    let mut driver = Driver::default();
    let mut turbo = FULL;
    let first = driver.lap(&mut game, |car| {
        assert_eq!((car.damage, car.finished), (FULL, false));
        turbo = turbo.min(car.turbo);
    });
    assert_eq!(turbo, FULL, "not used yet");
    let kept = game
        .take_practice_best()
        .expect("the first lap is the best");
    let best = PracticeBest::parse(&kept).expect("a whole file");
    let lap = best.lap(CIRCUIT, 1).expect("the Dervish's lap");
    assert!(lap[0] == 0 && lap[1] > 5, "{lap:?}");
    // The switches, the turbo, the guns and a mine in the second lap.
    let pressed = [Key::Tab, Key::F2, Key::F3, Key::F4, Key::F5];
    for key in [Key::LeftShift, Key::LeftCtrl, Key::LeftAlt] {
        hold(&mut game, key, true);
    }
    for key in pressed {
        hold(&mut game, key, true);
        let car = driver.tick(&mut game);
        turbo = turbo.min(car.turbo);
        hold(&mut game, key, false);
    }
    for key in [Key::LeftShift, Key::LeftCtrl, Key::LeftAlt] {
        hold(&mut game, key, false);
    }
    let second = driver.lap(&mut game, |car| {
        assert_eq!((car.damage, car.finished), (FULL, false));
        turbo = turbo.min(car.turbo);
    });
    assert!(turbo < FULL, "the turbo was used");
    assert_eq!((first.turbo, second.turbo), (FULL, FULL), "full again");
    assert_eq!((first.lap, second.lap), (2, 3));
    hold(&mut game, Key::Backspace, true);
    run(&mut game, 100);
    hold(&mut game, Key::Backspace, false);
    driver.let_go(&mut game);
    press(&mut game, Key::Escape);
    hold(&mut game, Key::Escape, true);
    game.tick();
    assert!(seen(&game).is_none(), "Escape leaves at once");
    hold(&mut game, Key::Escape, false);
    run(&mut game, 40);
    // The page again, then the menu and its rows.
    press(&mut game, Key::Escape);
    run(&mut game, 300);
    assert!(game.campaign_trace() == Some(before), "another game");
    assert!(game.take_saved_game().is_none() && game.take_config().is_none());
}

/// Backspace gives the start again, not something like it: the car stands where it stood, with
/// the clock at the second light, and drives off as it did. How soon is what the key is for.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn backspace_puts_the_car_back_on_the_grid_at_once() {
    let mut game = game_on(|_| {});
    to_the_page(&mut game, PAGE);
    start(&mut game);
    // How the car drives off straight on, from the countdown's second light.
    let off_the_line = |game: &mut Game| -> Vec<Seen> {
        hold(game, Key::Up, true);
        let mut way = Vec::new();
        while way.len() < 180 {
            let car = seen(game).expect("a race");
            if car.frame >= 132 {
                way.push(car);
            }
            game.tick();
        }
        way
    };
    let first = off_the_line(&mut game);
    let mut driver = Driver::default();
    driver.lap(&mut game, |_| {});
    for _ in 0..200 {
        driver.tick(&mut game);
    }
    assert_eq!(seen(&game).unwrap().lap, 2);
    driver.let_go(&mut game);
    // Held down, it counts once.
    hold(&mut game, Key::Backspace, true);
    game.tick();
    let again = off_the_line(&mut game);
    assert_eq!(
        first[..59],
        again[..59],
        "on the grid, and the lap's clock at 0"
    );
    let moves = |way: &[Seen]| way.iter().position(|car| car.speed != 0.0);
    // The first of them came with the key's own tick.
    assert_eq!(
        moves(&again).map(|at| at + 1),
        Some(60),
        "ticks to drive in"
    );
    // The wheels' spin turns the car by chance; its speed is the same.
    let speeds = |way: &[Seen]| way.iter().map(|car| car.speed).collect::<Vec<_>>();
    assert_eq!(speeds(&first), speeds(&again));
    hold(&mut game, Key::Backspace, false);
}

/// A player who has put one of their controls on Backspace drives with it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn backspace_stays_the_player_s_own_control() {
    const BACKSPACE: u32 = 0x0E;
    let mut game = game_on(|config| config.set_key(0, BACKSPACE));
    to_the_page(&mut game, PAGE);
    start(&mut game);
    run(&mut game, 200);
    hold(&mut game, Key::Backspace, true);
    run(&mut game, 60);
    let car = seen(&game).unwrap();
    assert!(car.speed > 0.5 && car.frame > 250, "{car:?}");
}

/// The pause and the help are the race's own: Escape and Backspace do in them what they do in a
/// race, and the practice goes on after them.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_pause_and_the_help_still_stop_a_practice() {
    let mut game = game_on(|_| {});
    to_the_page(&mut game, PAGE);
    start(&mut game);
    let tap = |game: &mut Game, key: Key| {
        hold(game, key, true);
        run(game, 3);
        hold(game, key, false);
        run(game, 200);
        seen(game).expect("still the race").frame
    };
    run(&mut game, 300);
    let stood = tap(&mut game, Key::P);
    // The box waits for its own keys.
    assert_eq!(tap(&mut game, Key::Escape), stood);
    assert_eq!(tap(&mut game, Key::Backspace), stood);
    let on = tap(&mut game, Key::Enter);
    assert!(on > stood, "{on} after {stood}");
    // Any key turns the help's two pages, and does no more than that.
    for key in [Key::Escape, Key::Backspace] {
        let stood = tap(&mut game, Key::F1);
        assert_eq!(tap(&mut game, key), stood, "{key:?}");
        let on = tap(&mut game, key);
        assert!(on > stood, "{key:?}: {on} after {stood}");
    }
}

/// Every circuit both ways round and the Arena can be practised, and Escape leads back to the
/// page, even in the intro.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn every_circuit_and_the_arena_can_be_practised() {
    let mut game = game_on(|_| {});
    to_the_page(&mut game, 0);
    let mut grids = std::collections::BTreeSet::new();
    for _ in 0..19 {
        press(&mut game, Key::Enter);
        let mut grid = None;
        for _ in 0..60 {
            game.tick();
            grid = grid.or_else(|| seen(&game));
        }
        let grid = grid.expect("a race");
        grids.insert((grid.x.to_bits(), grid.y.to_bits(), grid.angle.to_bits()));
        hold(&mut game, Key::Escape, true);
        game.tick();
        assert!(seen(&game).is_none(), "left");
        hold(&mut game, Key::Escape, false);
        run(&mut game, 40);
        press(&mut game, Key::Right);
        run(&mut game, 2);
    }
    assert_eq!(grids.len(), 19, "each its own");
}

/// A borrowed car is the car as it is sold, whatever the player has done to theirs, and its laps
/// are its own: the player's best lap and its ghost stay, though both cars are the same model. The
/// campaign knows nothing of it, and the page has the last laps of each.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_borrowed_car_drives_as_it_is_sold_and_keeps_its_own_laps() {
    let mut game = game_on(|_| {});
    let before = game.campaign_trace();
    let page = |game: &mut Game| super::warm_up::picture(&game.frame());
    // A lap from the page with the car on it, its top speed, and the file.
    let drive = |game: &mut Game| {
        start(game);
        let mut driver = Driver::default();
        let mut speed = 0.0f32;
        driver.lap(game, |car| speed = speed.max(car.speed));
        let file = game.take_practice_best().expect("a first lap");
        driver.let_go(game);
        // Half a lap more, given up: none.
        run(game, 100);
        press(game, Key::Backspace);
        run(game, 100);
        hold(game, Key::Escape, true);
        game.tick();
        hold(game, Key::Escape, false);
        run(game, 40);
        (speed, PracticeBest::parse(&file).expect("a whole file"))
    };
    to_the_page(&mut game, PAGE);
    let (own_speed, own) = drive(&mut game);
    let lap = own.lap(CIRCUIT, 1);
    assert!(lap.is_some() && own.drive(CIRCUIT, 1).is_some());
    assert_eq!(own.lap(CIRCUIT, AS_SOLD + 1), None);
    // Down past the Vagabond to the Dervish, which the player's own is too.
    for _ in 0..2 {
        press(&mut game, Key::Down);
        run(&mut game, 20);
    }
    let without_laps = page(&mut game);
    let (sold_speed, both) = drive(&mut game);
    assert!(sold_speed < own_speed, "{sold_speed} and {own_speed}");
    assert_eq!(both.lap(CIRCUIT, 1), lap);
    assert_eq!(both.drive(CIRCUIT, 1), own.drive(CIRCUIT, 1));
    assert!(both.lap(CIRCUIT, AS_SOLD + 1).is_some());
    assert!(both.drive(CIRCUIT, AS_SOLD + 1).is_some());
    assert_ne!(page(&mut game), without_laps, "its last lap");
    press(&mut game, Key::Escape);
    run(&mut game, 300);
    assert!(game.campaign_trace() == before, "another game");
    assert!(game.take_saved_game().is_none() && game.take_config().is_none());
}

/// The medal the page shows is what the best lap of the file is worth, so a lap from before there
/// were medals counts, and the times are the page's car's: a player's upgraded Dervish has others
/// than the Dervish as it is sold.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_page_has_the_medal_of_the_best_lap_and_the_car_s_own_times() {
    let mut best = PracticeBest::default();
    best.keep_lap(CIRCUIT, 1, [0, 5, 0], None);
    let [mut with, mut without] = [best, PracticeBest::default()].map(|best| {
        let mut game = game_on(|_| {});
        game.set_practice_best(best);
        to_the_page(&mut game, PAGE);
        game
    });
    // The line under the medals' headings: the player's, and the three times.
    let line = |game: &Game, columns: std::ops::Range<usize>| -> Vec<u8> {
        let frame = game.frame();
        let rows = frame.pixels.chunks(frame.width as usize).skip(328).take(12);
        rows.flat_map(|row| row[columns.clone()].to_vec()).collect()
    };
    let (medal, times) = (40..172, 186..606);
    let (gold, none) = (line(&with, medal.clone()), line(&without, medal.clone()));
    assert!(gold != none, "the file's lap");
    let own = line(&with, times.clone());
    assert!(own == line(&without, times.clone()));
    for game in [&mut with, &mut without] {
        for _ in 0..2 {
            press(game, Key::Down);
            run(game, 20);
        }
        assert!(line(game, medal.clone()) == none, "not the borrowed car's");
        assert!(line(game, times.clone()) != own, "without the upgrades");
    }
}

/// Before a campaign and after one there is a practice too, in the six cars as sold: the lap is the
/// borrowed car's, and the game that is not on knows nothing of it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_lap_can_be_practised_without_a_game() {
    let mut game = without_a_game(None);
    let before = game.campaign_trace();
    assert!(before.is_some(), "in the menu");
    to_the_free_page(&mut game);
    start(&mut game);
    let mut driver = Driver::default();
    driver.lap(&mut game, |car| assert_eq!(car.damage, FULL));
    driver.let_go(&mut game);
    let file = game
        .take_practice_best()
        .expect("the first lap is the best");
    let best = PracticeBest::parse(&file).expect("a whole file");
    assert!(best.lap(CIRCUIT, AS_SOLD).is_some(), "the Vagabond as sold");
    assert_eq!(best.lap(CIRCUIT, 0), None, "nobody's own");
    hold(&mut game, Key::Escape, true);
    game.tick();
    hold(&mut game, Key::Escape, false);
    run(&mut game, 40);
    press(&mut game, Key::Escape);
    run(&mut game, 300);
    assert!(game.campaign_trace() == before, "another game");
    assert!(game.take_saved_game().is_none() && game.take_config().is_none());
}

/// Who plays without a game is the player the main menu could go on with: the car on the page has
/// their colour, as with that game on. Nobody known has the licence's first colour.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn without_a_game_the_car_has_the_last_player_s_colour() {
    let colours = |game: &Game| game.frame().palette[64..96].to_vec();
    let mut loaded = game_on(|_| {});
    to_the_page(&mut loaded, PAGE);
    let texts = Assets::load(&located().validation).unwrap().menu.texts;
    let mut waiting = without_a_game(Some(autosave(&texts)));
    to_the_free_page(&mut waiting);
    assert_eq!(colours(&waiting), colours(&loaded));
    let mut nobody = without_a_game(None);
    to_the_free_page(&mut nobody);
    assert_ne!(colours(&nobody), colours(&loaded));
}

/// A game ended, its player is still who drives: here one who was fourth, where another driver has
/// the last place, which is the player's again once it is over.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn after_a_game_the_car_has_its_player_s_colour() {
    let colours = |game: &Game| game.frame().palette[64..96].to_vec();
    let fourth = |save: &mut SaveGame| {
        let (upper, player) = save.drivers.split_at_mut(19 * 108);
        upper[3 * 108..4 * 108].swap_with_slice(player);
        save.driver_id = 3;
    };
    let mut on = game_on_from(fourth, |_| {});
    to_the_page(&mut on, PAGE);
    let mut ended = game_on_from(fourth, |_| {});
    ended.set_free_races(true);
    for key in [Key::Up, Key::Up, Key::Enter, Key::Enter] {
        press(&mut ended, key);
        run(&mut ended, 10);
    }
    for key in [Key::Up, Key::Up, Key::Enter] {
        press(&mut ended, key);
        run(&mut ended, 10);
    }
    run(&mut ended, 120);
    assert_eq!(colours(&ended), colours(&on));
}

/// The test game as the automatic save of an earlier start.
fn autosave(texts: &deadrally_gamedata::text::Texts) -> Vec<u8> {
    let left_out = [b"DRAS".as_slice(), &[0; 15]].concat();
    [test_save(texts), left_out].concat()
}

/// The main menu of an HD game that offers races without a campaign, none on; `autosave` the last
/// one's.
pub(super) fn without_a_game(autosave: Option<Vec<u8>>) -> Game {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let config = assets.menu.default_config.clone();
    let mut game = Game::with_seed(assets, config, SEED);
    game.set_wide_race(Some(384));
    game.set_hd_race(true);
    game.set_smooth_race(true);
    game.set_free_races(true);
    let continues = autosave.is_some();
    game.save_itself(autosave);
    game.quick_start();
    press(&mut game, Key::Escape);
    run(&mut game, 200);
    if continues {
        press(&mut game, Key::Down);
        run(&mut game, 10);
    }
    while game.take_config().is_some() {}
    game
}

/// From there to the practice's page of [`PAGE`].
fn to_the_free_page(game: &mut Game) {
    for key in [Key::Enter, Key::Up, Key::Up, Key::Enter] {
        press(game, key);
        run(game, 10);
    }
    run(game, 120);
    for _ in 0..PAGE {
        press(game, Key::Right);
        run(game, 2);
    }
}
