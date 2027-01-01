//! A race against armed opponents whose sounds come from where they are (`Game::set_stereo`),
//! beside the same with the original's sound.

use super::sharp::press;
use super::*;

/// The run's length: the player stays on the grid while the others come round and shoot.
const TICKS: u64 = 9_000;
/// How long the others must have been on one side for what is heard to be theirs of there: longer
/// than their sounds last.
const SETTLED: usize = 100;

struct Heard {
    /// Each tick's sound.
    sound: Vec<Vec<i16>>,
    /// The race's state after each tick, and the campaign at the end.
    states: Vec<Option<String>>,
    campaign: Option<String>,
    /// Whether it is in stereo at the end.
    stereo: bool,
}

/// Plays it with the music off, the stereo on or off if the host says so, and these keys `held`.
fn heard(stereo: Option<bool>, held: &[Held], config: impl FnOnce(&mut DrCfg)) -> Heard {
    heard_as(|_| {}, stereo, held, config)
}

/// The same as `seen` has it shown before each tick.
fn heard_as(
    seen: impl Fn(&mut Game),
    stereo: Option<bool>,
    held: &[Held],
    config: impl FnOnce(&mut DrCfg),
) -> Heard {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let mut slots = vec![None; 8];
    slots[0] = Some(armed_save(&assets.menu.texts, 1, [1, 0, 0]));
    let mut own = assets.menu.default_config.clone();
    own.set_music_volume(0);
    config(&mut own);
    let mut game = Game::with_seed(assets, own, SEED);
    game.set_saved_games(slots);
    if let Some(on) = stereo {
        game.set_stereo(on);
    }
    let (mut sound, mut states) = (Vec::new(), Vec::new());
    for done in 0..TICKS {
        press(&mut game, (&RACE_START_KEYS, held), done);
        seen(&mut game);
        game.tick();
        let mut samples = Vec::new();
        game.take_audio(&mut samples);
        sound.push(samples);
        states.push(game.race_trace());
    }
    Heard {
        sound,
        states,
        campaign: game.campaign_trace(),
        stereo: game.stereo(),
    }
}

/// The cars' places across the track, and what is left of each.
fn cars(state: &str) -> Vec<(f64, i32)> {
    let find = |car: &str, tag: &str| {
        let word = car.split(' ').find_map(|word| word.strip_prefix(tag));
        let word = word.unwrap_or_else(|| panic!("no {tag} in {car}"));
        word.to_owned()
    };
    let cars = state.split(" | ").skip(1).map(|car| {
        let x = f32::from_bits(u32::from_str_radix(&find(car, "x"), 16).unwrap());
        (f64::from(x), find(car, "dm").parse().unwrap())
    });
    cars.collect()
}

/// Which side all cars but the `player`'s are on, -1 or 1, if they are on one.
fn side(cars: &[(f64, i32)], player: usize) -> Option<f64> {
    let others = cars.iter().enumerate().filter(|&(slot, _)| slot != player);
    let mut sides = others.map(|(_, &(x, _))| (x - cars[player].0).signum());
    let first = sides.next()?;
    sides.all(|side| side == first).then_some(first)
}

/// The energy at the left ear and at the right one.
fn energy(samples: &[i16]) -> [f64; 2] {
    let mut energy = [0.0; 2];
    for frame in samples.as_chunks::<2>().0 {
        for (energy, &sample) in energy.iter_mut().zip(frame) {
            *energy += f64::from(sample).powi(2);
        }
    }
    energy
}

/// The race and all after it stay the same; the others' sounds come from their side, never from
/// the other one; and the race is as loud as before.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_others_are_heard_from_their_side_and_the_race_is_the_same() {
    let original = heard(None, &[], |_| {});
    from_their_side(&original, &heard(Some(true), &[], |_| {}), 1.0);
    // As a view in 3D has it that goes down the track's picture.
    let turned = heard_as(|game| game.set_view_turned(180.0), Some(true), &[], |_| {});
    from_their_side(&original, &turned, -1.0);
}

/// F11 in a view in 3D: what begins in the tick after it is heard from where the original's picture has it,
/// though no frame of that has been shown yet.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_original_s_picture_is_not_turned() {
    let back = |game: &mut Game| {
        game.set_view_turned(180.0);
        game.show_original(true);
    };
    let [above, back] = [
        heard(Some(true), &[], |_| {}),
        heard_as(back, Some(true), &[], |_| {}),
    ];
    assert!(above.sound == back.sound);
}

/// Whether the race in `stereo` is so against the `original`; `facing` is 1 where the track's right side
/// is the view's, and -1 in one that is turned half round.
fn from_their_side(original: &Heard, stereo: &Heard, facing: f64) {
    assert!(original.states == stereo.states, "another race");
    assert!(original.campaign == stereo.campaign, "another game");

    let grid = cars(original.states.iter().flatten().next().expect("a race"));
    // Theirs are whole.
    let player = (0..grid.len()).min_by_key(|&slot| grid[slot].1).unwrap();
    let (mut before, mut after) = (0.0, 0.0);
    let (mut settled, mut last) = (0, None);
    let mut heard = [0; 2];
    for (tick, state) in stereo.states.iter().enumerate() {
        let Some(state) = state else { continue };
        let (plain, placed) = (&original.sound[tick], &stereo.sound[tick]);
        let [left, right] = energy(plain);
        assert_eq!(left, right, "the original's is in the middle, tick {tick}");
        before += left + right;
        after += energy(placed).iter().sum::<f64>();
        let now = side(&cars(state), player);
        settled = if now == last { settled + 1 } else { 0 };
        last = now;
        // Without what stays in the middle, the player's engine above all, there is what each ear
        // has lost or gained; and the far one loses more than the near one gains.
        let moved = placed
            .iter()
            .zip(plain)
            .map(|(placed, plain)| placed - plain);
        let [left, right] = energy(&moved.collect::<Vec<_>>());
        if let Some(side) = now.filter(|_| settled > SETTLED && left != right) {
            let on_right = side * facing > 0.0;
            assert_eq!(left > right, on_right, "tick {tick}: {left} and {right}");
            heard[usize::from(side > 0.0)] += 1;
        }
    }
    assert!(heard.iter().all(|&ticks| ticks > 300), "{heard:?}");
    let change = 10.0 * f64::log10(after / before);
    assert!(change.abs() < 0.01, "{change} dB");
}

/// Off, it is the original's sample for sample. T turns it in a race and says so to the host, but
/// is a key like any other where nobody has offered it, as in the runs checked against the
/// original, or where the player drives with it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn off_is_the_original_s_sound_and_t_turns_it() {
    let original = heard(None, &[], |_| {});
    let t: Held = (3_400, Key::T, 7);
    let drives_with_t = |config: &mut DrCfg| config.set_key(7, 0x14);
    for (what, run) in [
        ("off", heard(Some(false), &[], |_| {})),
        ("T not offered", heard(None, &[t], |_| {})),
        ("turned off", heard(Some(true), &[t], |_| {})),
    ] {
        assert!(run.sound == original.sound, "{what}");
        assert!(!run.stereo, "{what}");
    }
    let on = heard(Some(false), &[t], |_| {});
    assert!(on.stereo && on.sound != original.sound, "turned on");
    assert!(
        heard(Some(true), &[t], drives_with_t).stereo,
        "a control of the player's"
    );
}
