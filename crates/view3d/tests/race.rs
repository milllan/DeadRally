//! A practice drawn in 3D from the original game's data. Needs a graphics chip, or a program that
//! pretends to be one (Mesa's lavapipe, which CONTRIBUTING.md says how to choose), and fails without
//! either. With `DEADRALLY_LOOK=DIR` it leaves pictures in that folder, for a look at them: they have
//! the original's art, so they are nobody else's to see.

mod common;

use std::path::PathBuf;

use deadrally_core::host::Pacer;
use deadrally_core::world::BoardsPicture;
use deadrally_core::{Game, Key};

use self::common::{FRAME, frame, game, is_painted, keep, press, run, view};

/// The practice of the circuit on page `page`, the first being Suburbia, from its first tick, with the
/// game's own look, the computer at the wheel.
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
            return game;
        }
    }
    panic!("no race");
}

/// Two laps of a circuit at the game's own pace: nothing fails, no frame is black or empty, and the
/// player's car is in the picture, in its paint, in every one of them.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA) and a graphics chip or lavapipe"]
fn suburbia_is_drawn_from_start_to_finish() {
    let look = std::env::var_os("DEADRALLY_LOOK").map(PathBuf::from);
    let every = std::env::var("DEADRALLY_EVERY").map_or(75, |every| every.parse().expect("frames"));
    let page = std::env::var("DEADRALLY_PAGE").map_or(0, |page| page.parse().expect("a page"));
    let (mut view, mut game) = (view(), practice(page));
    let (mut pacer, mut boards) = (Pacer::new(), BoardsPicture::default());
    let (mut frames, mut shown) = (0u32, 0u32);
    let seconds = if look.is_some() { 26 } else { 45 };
    while frames < 60 * seconds {
        frames += 1;
        for _ in 0..pacer.advance(FRAME.as_nanos() as u64) {
            game.tick();
        }
        let Some(drawn) = frame(&mut game, &mut view, &mut boards, pacer.fraction()) else {
            continue;
        };
        shown += 1;
        if let Some(look) = &look
            && shown % every == 1
        {
            let name = format!("{page}-{shown:05}");
            keep(&mut game, look, &name, (&drawn.picture, &boards));
        }
        assert!(drawn.light > 15, "frame {frames} is dark: {}", drawn.light);
        let pixels = drawn.picture.as_chunks::<4>().0.iter().step_by(3);
        let painted = pixels
            .filter(|&&[r, g, b, _]| is_painted([r, g, b], drawn.paint))
            .count();
        // As a lap begins the ghost is in the same place and takes a part of the paint.
        assert!(painted > 150, "no car in frame {frames}: {painted}");
    }
    assert!(shown > 60 * (seconds - 15), "{shown} of {frames}");
}
