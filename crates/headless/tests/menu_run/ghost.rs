//! The ghost of a practice's best lap, driven round Rock Zone from the menu.

use deadrally_gamedata::practice::PracticeBest;

use super::practice::{CIRCUIT, Driver, PAGE, game_on, hold, run, seen, start, to_the_page};
use super::*;

/// The frame shown, as the player sees it.
fn picture(game: &mut Game, between: f64) -> Vec<u8> {
    game.draw_between(between);
    let frame = game.frame();
    let mut rgba = vec![0; (frame.width * frame.height * 4) as usize];
    frame.write_rgba(&mut rgba);
    rgba
}

/// The ghost is a picture and nothing else: a lap driven beside it is the lap driven without it,
/// at every tick, to the last sound and random number. G alone tells two games apart, one with the
/// ghost and one without; the pictures differ, in the original's look too.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_ghost_changes_nothing_but_the_picture() {
    let mut games = [game_on(|_| {}), game_on(|_| {})];
    for game in &mut games {
        to_the_page(game, PAGE);
        start(game);
    }
    run(&mut games[0], 2);
    press_g(&mut games[1]);
    let mut drivers = [Driver::default(), Driver::default()];
    let (mut ticks, mut differ) = (0, [0, 0]);
    while seen(&games[0]).is_some_and(|car| car.lap < 4) {
        let mut sounds = [Vec::new(), Vec::new()];
        for ((game, driver), sound) in games.iter_mut().zip(&mut drivers).zip(&mut sounds) {
            driver.tick(game);
            game.take_audio(sound);
        }
        ticks += 1;
        assert!(ticks < 6_000, "three laps");
        assert_eq!(games[0].race_trace(), games[1].race_trace(), "tick {ticks}");
        assert!(sounds[0] == sounds[1], "tick {ticks}");
        if ticks % 50 == 0 {
            for (differ, original) in differ.iter_mut().zip([false, true]) {
                let [one, other] = games.each_mut().map(|game| {
                    game.show_original(original);
                    picture(game, 0.4)
                });
                *differ += usize::from(one != other);
            }
        }
    }
    assert!(differ.iter().all(|&differ| differ > 5), "{differ:?}");
}

fn press_g(game: &mut Game) {
    hold(game, Key::G, true);
    run(game, 2);
    hold(game, Key::G, false);
}

/// What a player drove yesterday drives beside them today: the file has the best lap's drive, and
/// a game that starts with it shows the ghost in the first lap. Hidden, it stays so in the next
/// practice, and comes back with the key.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_ghost_is_kept_for_the_next_start_and_the_key_for_the_next_practice() {
    let mut game = game_on(|_| {});
    to_the_page(&mut game, PAGE);
    start(&mut game);
    Driver::default().lap(&mut game, |_| {});
    let file = game.take_practice_best().expect("the first lap is kept");
    let best = PracticeBest::parse(&file).expect("a whole file");
    let drive = best.drive(CIRCUIT, 1).expect("the Dervish's drive");
    let marks = drive.marks().map(usize::from);
    assert!(0 < marks[0] && marks.is_sorted() && marks[2] < drive.places().len());

    // The next start, once with the file and once with its time alone.
    let mut alone = PracticeBest::default();
    alone.keep_lap(CIRCUIT, 1, best.lap(CIRCUIT, 1).unwrap(), None);
    let mut games = [best, alone].map(|best| {
        let mut game = game_on(|_| {});
        game.set_practice_best(best);
        to_the_page(&mut game, PAGE);
        game
    });
    // Whether the two show the same a second after the green light, the player still standing.
    let mut same = |change: fn(&mut Game)| {
        let [one, other] = games.each_mut().map(|game| {
            start(game);
            while seen(game).is_some_and(|car| car.frame < 200) {
                game.tick();
            }
            change(game);
            run(game, 60);
            let picture = picture(game, 0.0);
            hold(game, Key::Escape, true);
            game.tick();
            hold(game, Key::Escape, false);
            run(game, 40);
            assert!(seen(game).is_none(), "back on the page");
            picture
        });
        one == other
    };
    assert!(!same(|_| {}), "the ghost drives off");
    assert!(same(press_g), "hidden");
    assert!(same(|_| {}), "and still hidden");
    assert!(!same(press_g), "back");
}

/// A player who steers with G steers with it, and the ghost stays.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn g_stays_the_player_s_own_control() {
    const G: u32 = 0x22;
    let mut game = game_on(|config| config.set_key(0, G));
    to_the_page(&mut game, PAGE);
    start(&mut game);
    run(&mut game, 200);
    hold(&mut game, Key::G, true);
    run(&mut game, 60);
    let car = seen(&game).unwrap();
    assert!(car.speed > 0.5 && car.frame > 250, "{car:?}");
}
