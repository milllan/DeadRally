//! Every circuit under every sky, drawn in 3D from the original game's data: what `race.rs` says of a
//! chip, the data and the pictures left for a look holds here too. `DEADRALLY_PAGE` and `DEADRALLY_SKY`
//! (0 day, 1 night, 2 rain, 3 storm) choose one of them, `DEADRALLY_EVERY` how many frames there are
//! from one picture to the next, and `DEADRALLY_FROM` and `DEADRALLY_FRAMES` which.

mod common;

use std::path::PathBuf;

use deadrally_core::host::Pacer;
use deadrally_core::world::{BoardsPicture, Sky};
use deadrally_core::{Game, InputEvent, Key};

use self::common::{FRAME, frame, game, is_painted, keep, press, run, view};

/// The pages of the practice: the nine circuits both ways and the Arena.
const PAGES: usize = 19;

/// The practice of the circuit on `page`, the computer at the wheel.
fn practice(page: usize) -> Game {
    let mut game = game();
    for key in [Key::Enter, Key::Up, Key::Up, Key::Enter] {
        press(&mut game, key);
        run(&mut game, 10);
    }
    run(&mut game, 120);
    for _ in 0..page {
        press(&mut game, Key::Right);
        run(&mut game, 2);
    }
    game.prepare_world(true);
    press(&mut game, Key::Enter);
    for _ in 0..600 {
        game.tick();
        if game.is_racing() {
            game.drive_player();
            break;
        }
    }
    game
}

/// N pressed until the race that moves has the `sky`th sky.
fn turn_to(game: &mut Game, sky: usize) {
    for _ in 0..sky {
        for pressed in [true, false] {
            let key = Key::N;
            game.input(InputEvent::Key { key, pressed });
            run(game, 3);
        }
    }
    let world = game.world().expect("the race shows its world").world;
    assert_eq!(world.weather.sky, Sky::ALL[sky]);
}

/// A number from the test's surroundings.
fn number(name: &str) -> Option<usize> {
    let number = std::env::var(name).ok()?;
    Some(number.parse().unwrap_or_else(|_| panic!("{name}")))
}

/// Nothing fails on any track under any sky, the car is never out of sight for half a
/// second, and no frame is too
/// dark to drive by.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA) and a graphics chip or lavapipe"]
fn every_circuit_is_drawn_under_every_sky() {
    let look = std::env::var_os("DEADRALLY_LOOK").map(PathBuf::from);
    let every = number("DEADRALLY_EVERY").unwrap_or(150);
    let from = number("DEADRALLY_FROM").unwrap_or(0);
    let frames = number("DEADRALLY_FRAMES").unwrap_or(500);
    let one = |name, all: usize| number(name).map_or(0..all, |one| one..one + 1);
    let mut view = view();
    for page in one("DEADRALLY_PAGE", PAGES) {
        for sky in one("DEADRALLY_SKY", Sky::ALL.len()) {
            let mut game = practice(page);
            let (mut pacer, mut boards) = (Pacer::new(), BoardsPicture::default());
            let (mut shown, mut waited, mut hidden) = (0, 0, 0);
            while shown < from + frames {
                assert!(waited < 2000, "page {page} is never ready");
                waited += 1;
                for _ in 0..pacer.advance(FRAME.as_nanos() as u64) {
                    game.tick();
                }
                let drawn = frame(&mut game, &mut view, &mut boards, pacer.fraction());
                let Some(drawn) = drawn else {
                    // The looks are made meanwhile, at a thread's own pace.
                    std::thread::sleep(FRAME / 4);
                    continue;
                };
                if shown == 0 {
                    println!("page {page}, sky {sky}: from frame {waited} on");
                    turn_to(&mut game, sky);
                }
                shown += 1;
                if let Some(look) = &look
                    && shown > from
                    && (shown - from) % every == 1 % every
                {
                    let name = format!("{page:02}-{}-{shown:05}", Sky::ALL[sky].name());
                    keep(&mut game, look, &name, (&drawn.picture, &boards));
                }
                assert!(drawn.light > 9, "{page}, {sky}: {}", drawn.light);
                let pixels = drawn.picture.as_chunks::<4>().0.iter().step_by(3);
                let painted = pixels
                    .filter(|&&[r, g, b, _]| is_painted([r, g, b], drawn.paint))
                    .count();
                // By night the light takes most of a paint's colour.
                hidden = if sky != 0 || painted > 300 {
                    0
                } else {
                    hidden + 1
                };
                assert!(hidden < 30, "no car on {page} before frame {shown}");
            }
        }
    }
}
