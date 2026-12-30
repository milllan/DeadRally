//! DeadRally's quick screens over whole rounds (docs/design/2026-12-30-quick-screens-design.md): with
//! keys that cut the waits short it is the same game, and the same picture, as without them at
//! every one of the original's ticks that both come to.

use super::*;

/// How long a key that cuts something short is held: longer than SDL takes to repeat it.
const HOLD: u64 = 60;
/// What is cut short is over after so many ticks; an HD race's intro, whose picture is still being
/// made, after so many.
const A_FEW: u64 = 20;
const MAKING: u64 = 90;

/// All there is to see and to go by at a tick, but the sound: that plays on over what is cut short.
#[derive(Clone, Debug, PartialEq)]
struct Moment {
    picture: String,
    campaign: Option<String>,
    race: Option<String>,
    waits: Option<(u32, usize, i64)>,
    config: Option<Vec<u8>>,
    saved: Option<(usize, Vec<u8>)>,
}

fn moment(game: &mut Game) -> Moment {
    Moment {
        picture: warm_up::picture(&game.frame()),
        campaign: game.campaign_trace(),
        race: game.race_trace(),
        waits: game.menu_waits(),
        config: game.take_config(),
        saved: game.take_saved_game(),
    }
}

fn begin(seed: u32, save: impl Fn(&deadrally_gamedata::text::Texts) -> Vec<u8>, hd: bool) -> Game {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = save(&assets.menu.texts);
    let config = assets.menu.default_config.clone();
    let mut game = Game::with_seed(assets, config, seed);
    game.set_saved_games(vec![Some(save)]);
    game.set_hd_race(hd);
    if hd {
        assert!(game.sharpen_menus().is_some());
    }
    game
}

/// Plays `keys` for `ticks` of the original's ticks, and the same with `cuts` besides: each a key
/// pressed at a tick where the original makes the player wait, held for a while, and the tick what
/// it cuts short is over at without it, in no more than `most` ticks.
fn check(
    begin: impl Fn() -> Game,
    (keys, held): (&[(u64, Key)], &[Held]),
    cuts: &[(u64, Key, u64)],
    (ticks, most): (u64, u64),
) {
    let [mut without, mut game] = [(); 2].map(|()| {
        let mut game = begin();
        game.save_itself(None);
        game.set_quick_screens(true);
        game
    });
    let mut startup = 0;
    let expected: Vec<Moment> = (0..ticks)
        .map(|done| {
            sharp::press(&mut without, (keys, held), done);
            without.tick();
            without.take_audio(&mut Vec::new());
            if let Some(gone_by) = without.ticks_gone_by() {
                let before = done + 1 - u64::from(gone_by);
                assert!([0, before].contains(&startup), "cut short at tick {done}");
                startup = before;
            }
            moment(&mut without)
        })
        .collect();

    let (mut done, mut calls) = (0, 0);
    let mut left = cuts.iter().copied().peekable();
    let mut let_go = Vec::new();
    let mut cutting = None;
    while done < ticks {
        sharp::press(&mut game, (keys, held), done);
        if let Some((_, key, end)) = left.next_if(|&(at, ..)| at == done) {
            game.input(InputEvent::Key { key, pressed: true });
            let_go.push((calls + HOLD, key));
            cutting = Some((calls, end));
        }
        for &(_, key) in let_go.iter().filter(|(at, _)| *at == calls) {
            let pressed = false;
            game.input(InputEvent::Key { key, pressed });
        }
        game.tick();
        game.take_audio(&mut Vec::new());
        calls += 1;
        let now = game
            .ticks_gone_by()
            .map_or(calls, |gone_by| u64::from(gone_by) + startup);
        let passed = &expected[done as usize..now as usize];
        // What a tick passed over wrote is written with the one that shows.
        let expected = Moment {
            config: passed.iter().find_map(|moment| moment.config.clone()),
            saved: passed.iter().find_map(|moment| moment.saved.clone()),
            ..passed.last().expect("a tick").clone()
        };
        let seen = moment(&mut game);
        assert!(
            seen == expected,
            "tick {now}: {seen:?}\nwithout: {expected:?}"
        );
        match cutting {
            Some((since, end)) if now >= end => {
                assert!(now == end, "over at {now}, not {end}");
                assert!(calls - since <= most, "{} ticks to {end}", calls - since);
                cutting = None;
            }
            Some(_) => {}
            None => assert!(now == done + 1, "nobody cut short tick {done} to {now}"),
        }
        done = now;
    }
    assert_eq!((left.next(), cutting), (None, None));
    let saved: u64 = ticks - calls;
    println!("{saved} ticks less of {ticks}");
}

/// Where each wait of a round starts and ends in the results' run, with the race's keys later by
/// the wait after the sign-up, which that run has a key for.
const LATER: u64 = 200;

/// A whole round with weapons, from the shop to the shop, and the market after it: every wait of it
/// cut short, with each of the keys. Not the pages between, nor the countdown.
fn a_round(hd: bool) {
    let mut keys = RESULTS_KEYS[..9].to_vec();
    keys.extend([4_700, 5_000, 5_300, 5_600, 5_900, 6_200].map(|at| (at, Key::Enter)));
    let held = RESULTS_HELD.map(|(at, key, ticks)| (at + LATER, key, ticks));
    let cuts = [
        (2_170, Key::Enter, 2_264),
        (2_425, Key::Enter, 2_459),
        (2_612, Key::Space, 2_945),
        (2_950, Key::Escape, 2_988),
        (3_000, Key::Space, 3_173),
        (3_190, Key::Escape, 3_349),
        (4_390, Key::Enter, 4_489),
        (4_495, Key::Enter, 4_539),
        (5_605, Key::Enter, 5_753),
        (6_210, Key::Enter, 6_302),
    ];
    check(
        || begin(SEED, |texts| armed_save(texts, 99, [1, 0, 0]), hd),
        (&keys, &held),
        &cuts,
        (6_500, if hd { MAKING } else { A_FEW }),
    );
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_round_with_its_waits_cut_short_is_the_same_round() {
    a_round(false);
}

/// An HD game, whose race's picture is still being made when the intro is cut short.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_round_in_hd_with_its_waits_cut_short_is_the_same_round() {
    a_round(true);
}

/// The sabotage draws from the clock: its victim and the damage are the same although less time has
/// passed for the player, and its popup waits for a key of its own.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_sabotage_goes_by_the_original_s_clock() {
    let cuts = [
        (2_170, Key::Enter, 2_264),
        (2_615, Key::Enter, 2_655),
        (2_807, Key::Enter, 2_861),
    ];
    let mut keys = SABOTAGE_KEYS.to_vec();
    keys.push((3_200, Key::Enter));
    check(
        || begin(SEED, test_save, false),
        (&keys, &[]),
        &cuts,
        (3_400, A_FEW),
    );
}

/// The offer after a sign-up: a key ends the waits before its question, and answers nothing.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn an_offer_waits_for_its_answer() {
    let cuts = [(2_612, Key::Enter, 2_674), (2_676, Key::Enter, 2_744)];
    check(
        || begin(106, test_save, false),
        (&OFFER_KEYS, &[]),
        &cuts,
        (3_200, A_FEW),
    );
}

/// Out of the market with Escape and back: the shop's music comes back where the original's would,
/// although the fades before took less time.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_way_out_of_the_market_keeps_the_music_s_place() {
    let cuts = [
        (2_170, Key::Enter, 2_264),
        (3_890, Key::Enter, 3_990),
        (4_105, Key::Space, 4_203),
        (4_311, Key::Enter, 4_352),
    ];
    check(
        || begin(SEED, test_save, false),
        (&MARKET_KEYS, &[]),
        &cuts,
        (4_500, A_FEW),
    );
}

/// A round without a race: from the popup that says so to the results, and from them to the shop.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_round_signed_up_for_nothing_is_the_same_round() {
    let cuts = [(4_700, Key::Enter, 4_795), (5_627, Key::Escape, 5_776)];
    check(
        || begin(SEED, test_save, false),
        (&NO_SIGN_UP_KEYS, &[]),
        &cuts,
        (6_100, A_FEW),
    );
}

/// A new game's first race has a box to read after its intro: the Enter that cuts the intro short,
/// still held as the box comes, does not answer it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_first_race_s_welcome_waits_for_a_key_of_its_own() {
    let cuts = [(3_660, Key::Enter, 3_820)];
    check(
        || begin(SEED, test_save, false),
        (&NEW_GAME_KEYS, &[]),
        &cuts,
        (4_300, A_FEW),
    );
}
