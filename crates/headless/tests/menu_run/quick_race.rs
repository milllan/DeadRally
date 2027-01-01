//! The Quick Race of an HD game (docs/design/2026-12-31-quick-race-design.md): real races in which the
//! player wins, gives up, is wrecked or goes away, and the campaign that knows nothing of them.

use deadrally_core::trials::{self, Pilot, Rules};

use super::practice::{Driver, PAGE, game_on, hold, press, run, seen, without_a_game};
use super::*;

/// From the main menu to the Quick Race's page of Rock Zone, with car `car`.
pub(super) fn to_the_page(game: &mut Game, car: usize) {
    press(game, Key::Down);
    run(game, 5);
    press(game, Key::Enter);
    run(game, 60);
    for (key, times) in [(Key::Right, PAGE), (Key::Down, car)] {
        for _ in 0..times {
            press(game, key);
            run(game, 3);
        }
    }
    run(game, 20);
}

/// Enter on the page, up to the first tick the cars may drive in; how long that took.
pub(super) fn start(game: &mut Game) -> u32 {
    press(game, Key::Enter);
    for ticks in 0..600 {
        game.tick();
        if seen(game).is_some_and(|car| car.frame > 190) {
            return ticks;
        }
    }
    panic!("no race");
}

/// The box at the race's end closed, and the page there.
pub(super) fn close_the_box(game: &mut Game) {
    tap(game, Key::Enter);
    for _ in 0..400 {
        game.tick();
        if !game.is_racing() {
            // The others' way home, and the page in.
            return run(game, 130);
        }
    }
    panic!("still the race");
}

/// A key as the race's boxes see it: held for a moment.
fn tap(game: &mut Game, key: Key) {
    hold(game, key, true);
    run(game, 3);
    hold(game, key, false);
}

/// The race driven to its end, also when the others get there first; whether the car was wrecked in
/// it. Against a wall it goes back a little.
fn to_the_finish(game: &mut Game) -> bool {
    to_the_finish_and_wait(game, 700)
}

/// The same, the box at the end looked at for so many ticks.
fn to_the_finish_and_wait(game: &mut Game, wait: u64) -> bool {
    let mut driver = Driver::default();
    let (mut slow, mut last) = (0, None);
    loop {
        let car = driver.tick(game);
        let boxed = last.as_ref() == Some(&car);
        if car.finished || car.damage <= 0 || boxed {
            driver.let_go(game);
            run(game, wait);
            close_the_box(game);
            return car.damage <= 0;
        }
        slow = if car.speed < 0.4 { slow + 1 } else { 0 };
        if slow > 100 && car.frame > 400 {
            driver.let_go(game);
            hold(game, Key::Down, true);
            run(game, 60);
            hold(game, Key::Down, false);
            slow = 0;
        }
        last = Some(car);
    }
}

/// The player gives up.
pub(super) fn abandon(game: &mut Game) {
    for key in [Key::Escape, Key::Y] {
        tap(game, key);
        run(game, 80);
    }
    run(game, 150);
    // In a cup the others drive home unseen, which takes them longer in the rain.
    for _ in 0..100 {
        if seen(game).is_some() {
            game.tick();
        }
    }
    assert!(seen(game).is_none(), "left");
}

/// The window without the focus: the race stands, and is given up when the player is back.
fn go_away(game: &mut Game) {
    run(game, 100);
    game.input(InputEvent::Away { away: true });
    run(game, 100);
    let stood = seen(game);
    run(game, 100);
    assert_eq!(seen(game), stood, "it pauses");
    game.input(InputEvent::Away { away: false });
    tap(game, Key::Enter);
    run(game, 100);
    assert_ne!(seen(game), stood, "it goes on");
    abandon(game);
}

/// The Quick Race's promise: whatever happens in it, everything of the campaign is as it was, its
/// `rand()`, money, points, deals and sign-up, `dr.cfg` with the records, and nothing is given out to
/// be kept: no saved game, no automatic one, no practice lap. Without a game, with one from its shop,
/// and with one that has been through a sign-up, a race and its results.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_quick_race_leaves_no_trace() {
    let none = || without_a_game(None);
    let from_the_shop = || {
        let mut game = game_on(|_| {});
        game.set_free_races(true);
        press(&mut game, Key::Escape);
        run(&mut game, 10);
        game
    };
    let between_races = || {
        let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
        let save = armed_save(&assets.menu.texts, 99, [1, 0, 0]);
        let mut game = sharp::game(Some(&save), None);
        game.set_hd_race(true);
        game.save_itself(None);
        for done in 0..7_160 {
            sharp::press(&mut game, (&RESULTS_KEYS, &RESULTS_HELD), done);
            game.tick();
        }
        for _ in 0..6 {
            press(&mut game, Key::Escape);
            run(&mut game, 200);
        }
        assert!(game.take_saved_game().is_some(), "the race's");
        game.set_free_races(true);
        press(&mut game, Key::Down);
        run(&mut game, 10);
        game
    };
    std::thread::scope(|scope| {
        scope.spawn(|| check_no_trace(none()));
        scope.spawn(|| check_no_trace(from_the_shop()));
        scope.spawn(|| check_no_trace(between_races()));
    });
}

fn check_no_trace(mut game: Game) {
    game.set_stereo(true);
    game.set_quick_screens(true);
    while game.take_config().is_some() || game.take_saved_game().is_some() {}
    let before = game.campaign_trace().expect("in the menu");
    let same = |game: &mut Game, after: &str| {
        assert!(game.campaign_trace().as_ref() == Some(&before), "{after}");
        assert!(game.take_saved_game().is_none(), "{after}: saved");
        assert!(game.take_config().is_none(), "{after}: kept");
        assert!(game.take_practice_best().is_none(), "{after}: a lap");
    };
    to_the_page(&mut game, 1);
    start(&mut game);
    // The race's switches, a mine nobody has, the turbo and the guns.
    for key in [Key::Tab, Key::F2, Key::F3, Key::F4, Key::F5, Key::LeftAlt] {
        tap(&mut game, key);
    }
    same(&mut game, "in the race");
    to_the_finish(&mut game);
    same(&mut game, "a race to the end");
    // The next two in the rain, on a wet road.
    for _ in 0..2 {
        press(&mut game, Key::S);
        run(&mut game, 3);
    }
    start(&mut game);
    abandon(&mut game);
    same(&mut game, "a race given up");
    start(&mut game);
    go_away(&mut game);
    same(&mut game, "the window left");
    // By day again, past the storm and the surprise.
    for _ in 0..3 {
        press(&mut game, Key::S);
        run(&mut game, 3);
    }
    // The fastest car, in which the others' guns and the walls are the end of this driver soon.
    for _ in 0..4 {
        press(&mut game, Key::Down);
        run(&mut game, 3);
    }
    let wrecked = (0..8).any(|_| {
        start(&mut game);
        to_the_finish(&mut game)
    });
    assert!(wrecked, "not once");
    same(&mut game, "a wreck");
    press(&mut game, Key::Escape);
    run(&mut game, 100);
    same(&mut game, "the menu");
}

/// What the page and a key are for: after a race one Enter races again on the same circuit in the
/// same car, though not the same race; the page has another picture than before it, the result; and
/// the choice is still there after the main menu.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn one_key_races_again_and_the_choice_is_kept() {
    let mut game = without_a_game(None);
    to_the_page(&mut game, 2);
    // Without what moves by itself, the pulsing entries and the background's.
    let page = |game: &Game| game.frame().pixels.to_vec();
    let chosen = page(&game);
    let grid = |game: &mut Game| {
        let to_the_lights = start(game);
        assert!(to_the_lights < 420, "{to_the_lights} ticks to the start");
        let trace = game.race_trace().expect("a race");
        let cars: Vec<_> = trace.split(" | ").skip(1).map(str::to_owned).collect();
        assert_eq!(cars.len(), 4);
        (seen(game), trace)
    };
    let first = grid(&mut game);
    to_the_finish(&mut game);
    assert!(page(&game) != chosen, "the result");
    let second = grid(&mut game);
    assert_eq!(first.0, second.0, "the same car on the same grid");
    assert_ne!(first.1, second.1, "another race");
    // Its random numbers are in the trace beside the campaign's, which stand still.
    let random = |trace: &str| {
        let race = trace.split(" | ").next().unwrap().to_owned();
        let of = |name| race.split(' ').find_map(|word| word.strip_prefix(name));
        [of("rs"), of("own")].map(|state| state.expect("a state").to_owned())
    };
    let [first, second] = [&first.1, &second.1].map(|trace| random(trace));
    assert_eq!(first[0], second[0]);
    assert_ne!(first[1], second[1]);
    abandon(&mut game);
    assert!(page(&game) == chosen, "no result of a race given up");
    press(&mut game, Key::Escape);
    run(&mut game, 100);
    press(&mut game, Key::Enter);
    run(&mut game, 60);
    assert!(page(&game) == chosen, "as it was left");
}

/// The others' times are the race's: the same whether the player closes the box at the end at once or
/// goes for a coffee first. In the fastest car this driver is a wreck while they still race.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_time_at_the_box_is_not_the_others() {
    let result = |wait: u64| {
        let mut game = without_a_game(None);
        to_the_page(&mut game, 5);
        for _ in 0..8 {
            start(&mut game);
            if to_the_finish_and_wait(&mut game, wait) {
                return game.frame().pixels.to_vec();
            }
        }
        panic!("not once wrecked");
    };
    let (soon, late) = std::thread::scope(|scope| {
        let late = scope.spawn(|| result(3_000));
        (result(700), late.join().expect("it races"))
    });
    assert!(soon == late);
}

/// The rivals are a match for the player with each car: over a handful of circuits a very good driver
/// wins some races and loses some, and more than a plain one does. `deadrally-headless races --quick`
/// has the real numbers.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_rivals_can_be_beaten_and_can_win() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let wins = |car: usize, player: Pilot| {
        let races = [Pilot::Original, Pilot::Smart].map(|opponents| {
            let circuits = [0, 3, 7, 12];
            circuits.map(|circuit| {
                let raced = trials::quick(
                    &assets,
                    (circuit, car),
                    (player, opponents),
                    1,
                    (Rules::Laps, false),
                );
                assert!(raced[3].player && raced.len() == 4);
                u32::from(raced[3].place == 1)
            })
        });
        races.as_flattened().iter().sum::<u32>()
    };
    std::thread::scope(|scope| {
        let cars = [0, 1, 2, 3, 4, 5]
            .map(|car| scope.spawn(move || (wins(car, Pilot::Good), wins(car, Pilot::Simple))));
        let won = cars.map(|car| car.join().expect("they race"));
        assert!(
            won.iter().all(|&(good, _)| (1..8).contains(&good)),
            "{won:?}"
        );
        let sum = |of: fn(&(u32, u32)) -> u32| won.iter().map(of).sum::<u32>();
        assert!(sum(|won| won.0) > sum(|won| won.1), "{won:?}");
    });
}
