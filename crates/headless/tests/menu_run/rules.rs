//! The Quick Race's other rules (docs/design/2026-12-31-race-rules-design.md): whole races by each,
//! and what they come to.

use deadrally_core::trials::{self, Drive, Pilot, Rules};

use super::practice::{press, run, seen, without_a_game};
use super::quick_race::{close_the_box, start, to_the_page};
use super::*;

/// What a test asks of a car: its lap, its place, whether it still races, and its mines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stands {
    lap: i32,
    place: i32,
    races: bool,
    mines: i32,
}

fn stand(game: &Game) -> Vec<Stands> {
    let trace = game.race_trace().expect("a race");
    let cars = trace.split(" | ").skip(1).map(|car| {
        let of = |name: &str| -> i32 {
            let field = car
                .split(' ')
                .find_map(|field| field.strip_prefix(name)?.parse().ok());
            field.expect("a number of the trace")
        };
        Stands {
            lap: of("l"),
            place: of("p"),
            races: of("f") == 0 && of("dm") > 0,
            mines: of("mn"),
        }
    });
    cars.collect()
}

/// From the main menu to the page with car `car`, and R pressed so often.
pub(super) fn to_the_rules(game: &mut Game, car: usize, times: usize) {
    to_the_page(game, car);
    for _ in 0..times {
        press(game, Key::R);
        run(game, 3);
    }
}

/// The knockout's promise, in races somebody drives well: nobody is out for the first lap, then one
/// each lap, the last of those still in it, whose place stays theirs; and the last one left wins.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_last_car_is_out_each_lap_from_the_second_on() {
    let mut game = without_a_game(None);
    game.set_smart_opponents(true);
    to_the_rules(&mut game, 2, 1);
    let mut whole = 0;
    for _ in 0..3 {
        start(&mut game);
        game.drive_player();
        let mut before = stand(&game);
        let mut out: Vec<usize> = Vec::new();
        for _ in 0..15_000 {
            game.tick();
            let now = stand(&game);
            let new: Vec<usize> = (0..4)
                .filter(|&slot| before[slot].races && !now[slot].races)
                .collect();
            for slot in new {
                let left = now.iter().filter(|car| car.races).count() as i32;
                assert!(now.iter().all(|car| !car.races || car.place <= left));
                if left > 0 || now[slot].place > 1 {
                    out.push(slot);
                }
            }
            for (at, &slot) in out.iter().enumerate() {
                assert_eq!(now[slot].place, 4 - at as i32, "{now:?}");
            }
            let lap = now.iter().map(|car| car.lap).max().expect("cars");
            assert!(lap <= 4 && out.len() as i32 >= lap - 2, "{now:?}");
            before = now;
            // Without the player the race soon stops for its box.
            if out.len() == 3 || out.contains(&3) {
                break;
            }
        }
        assert!(out.len() == 3 || out.contains(&3), "it ends");
        whole += u32::from(out.len() == 3);
        run(&mut game, 700);
        close_the_box(&mut game);
    }
    assert!(whole > 0, "none to the last car");
}

/// Who is out has their place at once: the box comes some two seconds later, not when the others
/// are home, and the page then has the whole race.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn who_is_out_does_not_wait_for_the_others() {
    let mut game = without_a_game(None);
    game.set_smart_opponents(true);
    to_the_rules(&mut game, 1, 1);
    let page = game.frame().pixels.to_vec();
    start(&mut game);
    // The player stays on the grid.
    while !seen(&game).expect("a race").finished {
        game.tick();
    }
    assert_eq!(stand(&game)[3].place, 4);
    assert_eq!(stand(&game).iter().filter(|car| car.races).count(), 3);
    run(&mut game, 300);
    let stood = stand(&game);
    run(&mut game, 50);
    assert_eq!(stand(&game), stood, "the box stops the race");
    close_the_box(&mut game);
    assert!(game.frame().pixels != page, "the result");
}

/// Nobody wins the last car standing by hiding: a player who stays on the grid is out first, long
/// before the clock would have it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn who_hides_is_not_the_last_car_standing() {
    for smart in [false, true] {
        let mut game = without_a_game(None);
        game.set_smart_opponents(smart);
        to_the_rules(&mut game, 0, 3);
        start(&mut game);
        let mut ticks = 0;
        while stand(&game)[3].races {
            game.tick();
            ticks += 1;
        }
        assert!(ticks < 60 * 70, "{ticks}");
        assert_eq!(stand(&game)[3].place, 4, "smart: {smart}");
    }
}

/// Each rule makes a race that ends, with one winner, and is what it says: a mine run is won over
/// the line and its mines are laid, the last car standing by who is healthiest longest. A cup turned
/// to from any of them is one of ordinary races. All of it on a wet road too.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn each_of_them_makes_a_race_that_ends() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let race = |rules: Rules, opponents: Pilot, circuit: usize, wet: bool| -> Vec<Drive> {
        trials::quick(
            &assets,
            (circuit, 3),
            (Pilot::Good, opponents),
            1,
            (rules, wet),
        )
    };
    std::thread::scope(|scope| {
        for (rules, opponents) in [Rules::Knockout, Rules::MineRun, Rules::LastStanding]
            .into_iter()
            .flat_map(|rules| [Pilot::Original, Pilot::Smart].map(|pilot| (rules, pilot)))
        {
            scope.spawn(move || {
                for (circuit, wet) in [(1, false), (6, true), (6, false), (14, true)] {
                    let mut drives = race(rules, opponents, circuit, wet);
                    drives.sort_by_key(|drive| drive.place);
                    let places: Vec<i32> = drives.iter().map(|drive| drive.place).collect();
                    assert_eq!(places, [1, 2, 3, 4], "{rules:?}");
                    let raced: Vec<u32> = drives.iter().map(|drive| drive.raced).collect();
                    let mines: i32 = drives.iter().map(|drive| drive.mines).sum();
                    match rules {
                        Rules::MineRun => {
                            assert!(drives[0].laps.len() == 5 && mines > 10, "{mines}");
                            assert!(drives.iter().all(|drive| drive.shots == 0));
                        }
                        // Who came further lasted longer.
                        _ => assert!(raced.is_sorted_by(|a, b| a >= b), "{raced:?}"),
                    }
                    if rules == Rules::LastStanding {
                        let wrecks = drives.iter().filter(|drive| drive.damage >= 100);
                        assert_eq!(wrecks.count(), 3);
                    }
                }
            });
        }
    });
    let mut game = without_a_game(None);
    to_the_rules(&mut game, 0, 2);
    start(&mut game);
    assert!(stand(&game).iter().all(|car| car.mines == 6));
    super::quick_race::abandon(&mut game);
    press(&mut game, Key::C);
    run(&mut game, 20);
    start(&mut game);
    assert!(
        stand(&game).iter().all(|car| car.mines == 0),
        "a cup's race"
    );
}
