//! HD races in which hits are heard and the music gives way to a crash (`Game::set_hit_sounds`,
//! docs/design/2026-12-31-heard-hits-design.md), beside the same without.

use super::practice::{game_on, hold, run, start, to_the_page};
use super::sharp::press;
use super::*;

/// How long a wreck has the music back, and the longest sound lasts, in ticks: under five seconds.
const OVER: usize = 350;

/// The page of a circuit whose first bend has a wall straight ahead of the grid.
const WALL: usize = 1;

struct Heard {
    /// Each tick's sound, and the race's state after it.
    sound: Vec<Vec<i16>>,
    states: Vec<Option<String>>,
    campaign: Option<String>,
}

/// Plays `ticks` of a run from `save`; `with` sets the game up.
fn heard(
    save: &[u8],
    keys: (&[(u64, Key)], &[Held]),
    ticks: u64,
    with: impl Fn(&mut Game),
) -> Heard {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let config = assets.menu.default_config.clone();
    let mut game = Game::with_seed(assets, config, SEED);
    let mut slots = vec![None; 8];
    slots[0] = Some(save.to_vec());
    game.set_saved_games(slots);
    game.set_wide_race(Some(384));
    with(&mut game);
    let (mut sound, mut states) = (Vec::new(), Vec::new());
    for done in 0..ticks {
        press(&mut game, keys, done);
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
    }
}

/// The same race with it and without, in ticks where the sound is another.
fn others(plain: &Heard, with: &Heard) -> Vec<usize> {
    assert!(plain.states == with.states, "another race");
    assert!(plain.campaign == with.campaign, "another game");
    let both = plain.sound.iter().zip(&with.sound);
    let other = both.enumerate().filter(|(_, (plain, with))| plain != with);
    other.map(|(tick, _)| tick).collect()
}

/// The others come round and shoot at a player who stays on the grid: that is heard, the same in
/// the slick look, which shows the sparks, as in the other; and without HD nothing is.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn hits_are_heard_in_any_look_and_the_race_is_the_same() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 1, [1, 0, 0]);
    let play = |hd: bool, hits: bool, slick: bool| {
        heard(&save, (&RACE_START_KEYS, &[]), 9_000, |game| {
            game.set_hd_race(hd);
            game.set_slick(slick);
            game.set_hit_sounds(hits);
        })
    };
    let plain = play(true, false, false);
    let hits = play(true, true, false);
    let ticks = others(&plain, &hits);
    assert!(ticks.len() > 100, "{}", ticks.len());
    assert!(hits.sound == play(true, true, true).sound, "another look");
    assert!(others(&play(false, false, false), &play(false, true, false)).is_empty());
}

/// Wrecked, with the game paused, the help open or the race given up while the music is still low, or
/// left to its end: soon every sample is again what it is without. The menus' music is, too.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_music_is_itself_again_however_the_race_goes_on() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 99, [1, 0, 0]);
    let after = |held: &[Held]| {
        let play = |hits: bool| {
            let mut all = RESULTS_HELD.to_vec();
            all.extend(held);
            heard(&save, (&RESULTS_KEYS, &all), 7_160, |game| {
                game.set_hd_race(true);
                game.set_hit_sounds(hits);
            })
        };
        let (plain, hits) = (play(false), play(true));
        let ticks = others(&plain, &hits);
        // The player's car, all but a wreck already, is rammed soon after the start.
        let (first, last) = (ticks[0], *ticks.last().expect("a wreck"));
        assert!((3_400..3_500).contains(&first), "{first}");
        assert!(last > first + 200 && last < first + OVER, "{first} {last}");
    };
    after(&[]);
    after(&[(3_520, Key::P, 7), (3_640, Key::Enter, 7)]);
    after(&[(3_520, Key::F1, 7), (3_640, Key::Space, 7)]);
    after(&[(3_520, Key::F2, 7), (3_550, Key::F2, 7)]);
    after(&[(3_520, Key::Escape, 7), (3_610, Key::Y, 7)]);
}

/// A practice begun again with the car just run into a wall: its music plays on and comes back. Left
/// then, the page's own music is as it is without.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_practice_begun_again_in_a_crash_has_its_music_back() {
    for key in [Key::Backspace, Key::Escape] {
        let mut games = [false, true].map(|hits| {
            let mut game = game_on(|_| {});
            game.set_hit_sounds(hits);
            to_the_page(&mut game, WALL);
            start(&mut game);
            game.take_audio(&mut Vec::new());
            hold(&mut game, Key::Up, true);
            hold(&mut game, Key::LeftShift, true);
            game
        });
        let same = |games: &mut [Game; 2]| {
            let [plain, hits] = games.each_mut().map(|game| {
                game.tick();
                let mut sound = Vec::new();
                game.take_audio(&mut sound);
                sound
            });
            plain == hits
        };
        let crash = (0..2_000).find(|_| !same(&mut games));
        assert!(crash.is_some(), "no wall");
        for game in &mut games {
            hold(game, Key::Up, false);
            hold(game, Key::LeftShift, false);
            hold(game, key, true);
            run(game, 3);
            hold(game, key, false);
            game.take_audio(&mut Vec::new());
        }
        let heard: Vec<bool> = (0..600).map(|_| same(&mut games)).collect();
        // Leaving, it ends with the race.
        assert_eq!(heard[0], key == Key::Escape, "still low");
        assert!(heard[150..].iter().all(|same| *same), "{key:?}");
    }
}
