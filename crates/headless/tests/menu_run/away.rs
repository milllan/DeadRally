//! A player who leaves the window in the middle of things (`InputEvent::Away`), beside runs on the
//! same keys in which they stay.

use std::ops::Range;

use super::sharp::{game, press, test_game};
use super::*;

/// What a tick shows, sounds like and comes to.
type Tick = (Vec<u8>, Vec<i16>, Option<String>);

/// Never away.
const STAYS: Range<u64> = 0..0;

/// Plays the saved race with `held`, away from the window for these ticks.
fn played_away(held: &[Held], away: Range<u64>, ticks: u64) -> Vec<Tick> {
    let mut game = game(test_game().as_ref(), None);
    let mut seen = Vec::new();
    for done in 0..ticks {
        game.input(InputEvent::Away {
            away: away.contains(&done),
        });
        press(&mut game, (&RACE_START_KEYS, held), done);
        game.tick();
        let mut sound = Vec::new();
        game.take_audio(&mut sound);
        if done > 2_900 {
            let frame = Sha256::digest(game.frame().pixels).to_vec();
            seen.push((frame, sound, game.race_trace()));
        }
    }
    seen
}

fn check_same(one: &[Tick], other: &[Tick], what: &str) {
    let differs = one.iter().zip(other).position(|(one, other)| one != other);
    assert_eq!(differs, None, "{what}");
}

/// The box and all that follows it are P's: its picture, its sound, its `rand()`, and Enter goes
/// on with the race. It opens once, however long the player is away.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_race_left_alone_pauses_as_with_p() {
    let drive = (3_359, Key::Up, 300);
    let enter = (4_100, Key::Enter, 7);
    let with_p = played_away(&[drive, (3_500, Key::P, 7), enter], STAYS, 4_500);
    let left = played_away(&[drive, enter], 3_500..4_050, 4_500);
    check_same(&left, &with_p, "left as with P");
    let stayed = played_away(&[drive], STAYS, 4_500);
    assert!(stayed[1_000] != left[1_000], "the race stands");
}

/// The intro runs to its end and only then the race waits, not driving off with nobody there; who
/// is back by then misses nothing. A box that is open already stays the only one.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_intro_and_an_open_box_are_left_as_they_are() {
    let stayed = played_away(&[], STAYS, 3_600);
    let back = played_away(&[], 2_950..3_100, 3_600);
    check_same(&back, &stayed, "back before the intro's end");
    let left = played_away(&[], 2_950..9_999, 3_600);
    let frame = |tick: &Tick| -> Option<i32> {
        let trace = tick.2.as_ref()?;
        trace.split(' ').next()?.parse().ok()
    };
    assert!(frame(&stayed[stayed.len() - 1]) > Some(100));
    let last = &left[left.len() - 1];
    assert!(frame(last).expect("the race is on") < 5, "{:?}", last.2);

    for (key, answer) in [
        (Key::Escape, Key::N),
        (Key::P, Key::Enter),
        (Key::F1, Key::Space),
    ] {
        let held = [(3_500, key, 7), (4_000, answer, 7)];
        let stayed = played_away(&held, STAYS, 4_200);
        let left = played_away(&held, 3_600..3_950, 4_200);
        check_same(&left, &stayed, &format!("{key:?}'s box"));
    }
}
