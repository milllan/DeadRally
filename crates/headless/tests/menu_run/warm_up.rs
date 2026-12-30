//! The practice from the sign-up: P there, some driving, Escape, and the sign-up goes on as if
//! nobody had pressed anything.

use super::practice::{hold, run, seen};
use super::sharp::{game, press};
use super::*;

/// The practice's way out: Escape's tick, then the sign-up's colours in.
const BACK: u64 = 25;

/// All there is to see, to hear and to go by at a tick: the sharp picture and the original's, the
/// sound, the whole campaign with its `rand()`, and what moves on its own in the menus' palette.
#[derive(Debug, PartialEq)]
struct Moment {
    pictures: [String; 2],
    sound: String,
    campaign: Option<String>,
    race: Option<String>,
    waits: Option<(u32, usize, i64)>,
}

/// A frame as the player sees it, in a word.
pub(super) fn picture(frame: &Frame<'_>) -> String {
    let mut rgba = vec![0; (frame.width * frame.height * 4) as usize];
    frame.write_rgba(&mut rgba);
    hex(Sha256::new_with_prefix(&rgba))
}

fn moment(game: &mut Game) -> Moment {
    let mut sound = Vec::new();
    game.take_audio(&mut sound);
    let pictures = [false, true].map(|original| {
        game.show_original(original);
        picture(&game.frame())
    });
    game.show_original(false);
    let sound: Vec<u8> = sound.iter().flat_map(|part| part.to_le_bytes()).collect();
    Moment {
        pictures,
        sound: hex(Sha256::new_with_prefix(&sound)),
        campaign: game.campaign_trace(),
        race: game.race_trace(),
        waits: game.menu_waits(),
    }
}

/// A practice from the sign-up where `at` presses P in a run with `keys`: beside the run without
/// it, every tick after it is the same as if it had taken none. The tick P is read at.
fn practise_and_compare(keys: &[(u64, Key)], at: u64, ticks: u64) -> u64 {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = test_save(&assets.menu.texts);
    let mut games = [(); 2].map(|()| game(Some(&save), Some(CarPictures::default())));
    for done in 0..at {
        for game in &mut games {
            press(game, (keys, &[]), done);
            game.tick();
            game.take_audio(&mut Vec::new());
        }
    }
    let [mut waiting, mut practising] = games;
    let without: Vec<Moment> = (at..ticks)
        .map(|done| {
            press(&mut waiting, (keys, &[]), done);
            waiting.tick();
            moment(&mut waiting)
        })
        .collect();
    let expected = |done: u64| &without[(done - at) as usize];

    // The sign-up stands from the tick on that reads P: its palette no longer moves.
    for pressed in [true, false] {
        hold(&mut practising, Key::P, pressed);
    }
    let mut read = None;
    for done in at..ticks {
        press(&mut practising, (keys, &[]), done);
        practising.tick();
        let seen = moment(&mut practising);
        if seen.waits != expected(done).waits {
            read = Some(done - 1);
            break;
        }
    }
    let read = read.expect("a practice");

    for _ in 0..200 {
        if seen(&practising).is_some() {
            break;
        }
        practising.tick();
    }
    hold(&mut practising, Key::Up, true);
    run(&mut practising, 500);
    let car = seen(&practising).expect("a race alone");
    assert!(car.speed > 0.5, "{car:?}");
    for key in [Key::Tab, Key::F2, Key::T, Key::Backspace] {
        hold(&mut practising, key, true);
        run(&mut practising, 40);
        hold(&mut practising, key, false);
    }
    // Keys on the way out are the practice's, and one that is still held is nobody's, the Escape
    // that left it above all: the sign-up would read it as its own.
    hold(&mut practising, Key::Escape, true);
    practising.tick();
    assert_eq!(seen(&practising), None, "left at once");
    run(&mut practising, BACK - 1);
    hold(&mut practising, Key::Up, false);
    practising.take_audio(&mut Vec::new());
    practising.tick();
    for done in read..ticks {
        if done == read + 100 {
            hold(&mut practising, Key::Escape, false);
        }
        if done > read {
            press(&mut practising, (keys, &[]), done);
            practising.tick();
        }
        let seen = moment(&mut practising);
        assert!(seen == *expected(done), "tick {done}, P read at {read}");
    }
    assert!(practising.take_saved_game().is_none());
    read
}

/// The player looks round the races, practises one and comes back while drivers sign up; then the
/// sabotage they bought damages whom it would have, by as much: that is by the clock.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_practice_while_drivers_sign_up_takes_no_time() {
    let mut keys = SABOTAGE_KEYS.to_vec();
    keys.insert(11, (2_795, Key::Right));
    keys[12] = (2_960, Key::Enter);
    let read = practise_and_compare(&keys, 2_810, 3_300);
    assert!((2_810..2_813).contains(&read), "{read}");
}

/// The player is in, and the other places fill: P waits for that, then the race's circuit can be
/// practised, and the screen stands for as long as it would have before the race itself, which is
/// the same race.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_practice_after_signing_up_leads_to_the_same_race() {
    let mut keys = RACE_START_KEYS[..9].to_vec();
    keys.push((2_850, Key::Space));
    let read = practise_and_compare(&keys, 2_620, 3_700);
    assert!((2_625..2_840).contains(&read), "{read}");
}

/// Where there is no practice the sign-up is the original's: no word on it, and P is no key.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn without_hd_and_as_the_windows_version_p_does_nothing() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = test_save(&assets.menu.texts);
    let mut games = [(false, false), (false, true), (true, false), (true, true)].map(|(hd, p)| {
        let mut game = game(Some(&save), None);
        if hd {
            game.set_hd_race(true);
            game.as_the_windows_version();
        }
        (game, p)
    });
    for done in 0..2_900 {
        let moments = games.each_mut().map(|(game, p)| {
            press(game, (&RACE_START_KEYS[..8], &[]), done);
            if *p && done == 2_600 {
                press(game, (&[(done, Key::P)], &[]), done);
            }
            game.tick();
            (done > 2_500).then(|| moment(game))
        });
        assert!(moments[0] == moments[1], "tick {done}, without HD");
        assert!(moments[2] == moments[3], "tick {done}, the Windows version");
    }
}
