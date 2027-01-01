//! Whole races of four cars that shoot at each other, drawn in 3D from the original game's data; what
//! it needs is as in `race.rs`. With `DEADRALLY_LOOK=DIR` it leaves a picture of each kind of thing
//! that a fight has, as it is near the player, with the same moment from above beside it; and with
//! `DEADRALLY_EVERY=N` one of every so many frames too.

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use deadrally_core::host::Pacer;
use deadrally_core::world::{BoardsPicture, World};
use deadrally_core::{Game, Key};
use deadrally_gamedata::{HdPicture, Sky};

use self::common::{FRAME, frame, game, keep, press, run, view};

fn chosen(name: &str, usual: usize) -> usize {
    std::env::var(name).map_or(usual, |given| given.parse().expect("a number"))
}

/// A Quick Race on the circuit `page` pages on, in car `car`, by the rules that come after so many
/// presses of R; the computer at the wheel.
fn quick_race(page: usize, car: usize, rules: usize) -> Game {
    let mut game = game();
    game.set_smart_opponents(true);
    press(&mut game, Key::Down);
    run(&mut game, 5);
    press(&mut game, Key::Enter);
    run(&mut game, 60);
    for (key, times) in [(Key::Right, page), (Key::Down, car), (Key::R, rules)] {
        for _ in 0..times {
            press(&mut game, key);
            run(&mut game, 3);
        }
    }
    run(&mut game, 20);
    begin(&mut game);
    game
}

fn begin(game: &mut Game) {
    game.prepare_world(true);
    press(game, Key::Enter);
    for _ in 0..900 {
        game.tick();
        if game.is_racing() {
            game.drive_player();
            return;
        }
    }
    panic!("no race");
}

/// What there is to see near the player, by its name.
fn to_be_seen(world: &World) -> Vec<&'static str> {
    let car = &world.cars[world.view.player];
    let ahead = car.angle.to_radians();
    let near = |at: [f64; 2]| {
        let off = [at[0] - car.at[0], at[1] - car.at[1]];
        let on = -ahead.sin() * off[0] - ahead.cos() * off[1];
        let aside = ahead.cos() * off[0] - ahead.sin() * off[1];
        (-20.0..130.0).contains(&on) && aside.abs() < 70.0
    };
    let near32 = |at: [f32; 2]| near(at.map(f64::from));
    let age = |born: u32| world.ticks - f64::from(born);
    let births = &world.births;
    let others = || {
        world
            .cars
            .iter()
            .filter(|other| other.shows && near(other.at))
    };
    let all = [
        (
            "person",
            world.people.iter().any(|of| !of.lies && near32(of.at)),
        ),
        (
            "fallen",
            world.people.iter().any(|of| of.lies && near32(of.at)),
        ),
        ("pickup", world.pickups.iter().any(|of| near32(of.at))),
        ("mine", world.mines.iter().any(|&at| near32(at))),
        ("word", world.words.iter().any(|of| near32(of.at))),
        ("sway", world.sways),
        ("wreck", others().any(|other| other.wrecked)),
        (
            "wrecked",
            others().any(|other| {
                other
                    .wrecked_at
                    .is_some_and(|at| (4.0..12.0).contains(&age(at)))
            }),
        ),
        (
            "damaged",
            others().any(|other| other.damage > 1 && !other.wrecked),
        ),
        ("jet", others().any(|other| other.jet)),
        ("brakes", others().any(|other| other.braking)),
        (
            "blast",
            births
                .blasts
                .iter()
                .any(|of| near32(of.at) && (3.0..14.0).contains(&age(of.born))),
        ),
        (
            "smoke",
            births.puffs.iter().filter(|of| near32(of.at)).count() > 12,
        ),
        (
            "shots",
            births
                .shots
                .iter()
                .any(|of| near(world.cars[of.slot].at) && age(of.born) < 1.0),
        ),
        (
            "hit",
            births
                .hits
                .iter()
                .any(|of| of.sprays && of.players && age(of.born) < 5.0),
        ),
        (
            "sparks",
            births
                .sparks
                .iter()
                .any(|of| near32(of.at) && age(of.born) < 4.0),
        ),
    ];
    let seen = all.into_iter().filter(|(_, there)| *there);
    seen.map(|(name, _)| name).collect()
}

/// A fight to its end, at the game's own pace: nothing fails, no frame is dark, and the race has all
/// there is to a fight in it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA) and a graphics chip or lavapipe"]
fn a_fight_is_drawn_from_start_to_finish() {
    let look = std::env::var_os("DEADRALLY_LOOK").map(PathBuf::from);
    let (page, car) = (chosen("DEADRALLY_PAGE", 0), chosen("DEADRALLY_CAR", 3));
    let rules = chosen("DEADRALLY_RULES", 0);
    let seconds = chosen("DEADRALLY_SECONDS", 90) as u32;
    let each = chosen("DEADRALLY_EACH", 2);
    let every = chosen("DEADRALLY_EVERY", usize::MAX);
    let mut view = view();
    let mut game = quick_race(page, car, rules);
    let skies = [Sky::Day, Sky::Night, Sky::Rain, Sky::Storm];
    let sky = skies[chosen("DEADRALLY_SKY", 0)];
    let picture = game.hd_picture();
    game.set_hd_picture(HdPicture { sky, ..picture });
    let (mut pacer, mut boards) = (Pacer::new(), BoardsPicture::default());
    let mut kept: BTreeMap<&str, (usize, f64)> = BTreeMap::new();
    let mut shown = 0;
    for number in 0..60 * seconds {
        for _ in 0..pacer.advance(FRAME.as_nanos() as u64) {
            game.tick();
        }
        // Between those that are looked at the chip need not draw, but the view has to see them.
        let Some(drawn) = frame(&mut game, &mut view, &mut boards, pacer.fraction()) else {
            continue;
        };
        shown += 1;
        let least = if sky == Sky::Day { 15 } else { 3 };
        assert!(
            drawn.light > least,
            "frame {number} is dark: {}",
            drawn.light
        );
        let (seen, ticks) = {
            let now = game.world().expect("it was drawn");
            (to_be_seen(now.world), now.world.ticks)
        };
        if let Some(look) = look.as_ref().filter(|_| shown % every == 0) {
            let name = format!("{page}-frame-{shown:05}");
            keep(&mut game, look, &name, (&drawn.picture, &boards));
        }
        for name in seen {
            let (count, last) = kept.entry(name).or_insert((0, -1000.0));
            // Not the same one again.
            if *count == each || ticks - *last < 200.0 {
                continue;
            }
            (*count, *last) = (*count + 1, ticks);
            if let Some(look) = &look {
                let name = format!("{page}-{name}-{count}");
                keep(&mut game, look, &name, (&drawn.picture, &boards));
            }
        }
    }
    println!("{shown} frames; seen: {kept:?}");
    assert!(shown > 60 * 20, "{shown}");
    // Nobody shoots in the race of the mines, the second after the usual.
    let of_it: &[&str] = match rules {
        2 => &["mine", "blast", "smoke"],
        _ => &["shots", "hit", "smoke"],
    };
    for name in of_it {
        assert!(kept.contains_key(name), "no {name}");
    }
}
