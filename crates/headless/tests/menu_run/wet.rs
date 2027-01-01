//! The wet road of a Quick Race and a Four Seasons Cup, and the sky each race of the campaign can
//! have (docs/design/2026-12-31-wet-road-design.md).

use deadrally_core::trials::{self, Drive, Pilot, Rules};
use deadrally_gamedata::{GameSettings, HdPicture, Sky};

use super::practice::{hold, press, run, seen, without_a_game};
use super::quick_race::{abandon, start, to_the_page};
use super::*;

/// S, which steps through the page's skies.
fn choose(game: &mut Game, sky: Sky) {
    for _ in Sky::ALL.iter().take_while(|&&other| other != sky) {
        press(game, Key::S);
        run(game, 5);
    }
    // When the race starts says which it is: so all wait as long.
    let steps = Sky::ALL.iter().skip_while(|&&other| other != sky).count() as u64;
    run(game, 5 * steps);
}

fn sky(game: &Game) -> Option<Sky> {
    game.track_view()?.sky
}

/// The race on the page of Rock Zone under `sky`, driven well for `ticks`; what it was at each.
/// `turn` is what the player does meanwhile.
fn raced(on: Sky, ticks: u32, mut turn: impl FnMut(&mut Game, u32)) -> Vec<Option<String>> {
    let mut game = without_a_game(None);
    game.set_smart_opponents(true);
    // Not the page's: the race goes by that.
    game.set_sky(Sky::Storm);
    to_the_page(&mut game, 3);
    choose(&mut game, on);
    start(&mut game);
    assert_eq!(sky(&game), Some(on));
    game.drive_player();
    let raced = (0..ticks).map(|tick| {
        turn(&mut game, tick);
        game.tick();
        game.race_trace()
    });
    let raced = raced.collect();
    assert_eq!(
        game.hd_picture().sky,
        Sky::Storm,
        "what is set for all stays"
    );
    raced
}

/// Without stereo the water off the others' wheels is as loud whichever way a view in 3D is turned.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn without_stereo_a_wet_race_sounds_the_same_from_every_side() {
    let heard = |stereo: bool, degrees: f64| {
        let mut sound = Vec::new();
        raced(Sky::Rain, 2_500, |game, _| {
            game.set_stereo(stereo);
            game.set_view_turned(degrees);
            game.take_audio(&mut sound);
        });
        sound
    };
    std::thread::scope(|scope| {
        let of = [(false, 0.0), (false, 90.0), (true, 0.0), (true, 90.0)];
        let of = of.map(|(stereo, degrees)| scope.spawn(move || heard(stereo, degrees)));
        let [one, one_turned, two, two_turned] = of.map(|race| race.join().expect("it races"));
        assert!(one == one_turned, "the camera is heard");
        assert!(two != two_turned);
    });
}

/// The race is wet or dry from its start to its end by what the page had. Whatever the player makes
/// of the look on the way, with N, F7 or F11, it is the same race tick by tick; were it not, who turns
/// the rain off would have a dry road.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn another_look_is_the_same_race() {
    let turned = |game: &mut Game, tick: u32| match tick {
        200 | 500 | 800 => hold(game, Key::N, true),
        203 | 503 | 803 => hold(game, Key::N, false),
        300 | 900 => game.set_slick(tick == 300),
        600 | 1_000 => game.show_original(tick == 600),
        _ => {}
    };
    let by_n = |game: &mut Game, tick: u32| {
        turned(game, tick);
        // From rain to storm, day and night.
        let now = [(400, Sky::Storm), (550, Sky::Day), (950, Sky::Night)];
        if let Some((_, now)) = now.into_iter().find(|(at, _)| *at == tick) {
            assert_eq!(sky(game), Some(now), "{tick}");
        }
    };
    std::thread::scope(|scope| {
        let wet = scope.spawn(|| raced(Sky::Rain, 2_500, |_, _| {}));
        let looked_at = scope.spawn(|| raced(Sky::Rain, 2_500, by_n));
        let storm = scope.spawn(|| raced(Sky::Storm, 2_500, |_, _| {}));
        let dry = scope.spawn(|| raced(Sky::Day, 2_500, turned));
        let night = scope.spawn(|| raced(Sky::Night, 2_500, |_, _| {}));
        let [wet, looked_at, storm, dry, night] =
            [wet, looked_at, storm, dry, night].map(|race| race.join().expect("it races"));
        assert!(wet == looked_at, "the wet road dried");
        assert!(wet == storm && dry == night);
        assert!(wet != dry);
    });
}

/// The original's picture of a race in the rain at its tick `at` and the `ticks` after it, of a player
/// who drives well or stands still; F11 is pressed again just before it, which says WET ROAD, if
/// `asked`. And the tick the player was out or home, or 0.
fn pictures(rules: u32, drives: bool, at: u32, ticks: u32, asked: bool) -> (Vec<Vec<u8>>, u32) {
    let mut game = without_a_game(None);
    game.set_smart_opponents(true);
    game.set_hd_picture(HdPicture {
        lap_times: true,
        ..game.hd_picture()
    });
    to_the_page(&mut game, 3);
    choose(&mut game, Sky::Rain);
    for _ in 0..rules {
        press(&mut game, Key::R);
        run(&mut game, 5);
    }
    start(&mut game);
    game.show_original(true);
    if drives {
        game.drive_player();
    }
    let (mut pictures, mut over) = (Vec::new(), 0);
    for tick in 0..at + ticks {
        if tick == at && asked {
            game.show_original(true);
        }
        game.tick();
        if tick >= at {
            pictures.push(game.frame().pixels.to_vec());
        }
        let car = seen(&game).expect("a race");
        if over == 0 && (car.finished || drives && car.lap > 1) {
            over = tick;
        }
    }
    (pictures, over)
}

/// WET ROAD makes way for what the race has to say, on whose lines it would be written: a lap's
/// time, that the player is last and about to be out, and that they are. After the lap's time it is
/// said still.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn wet_road_makes_way_for_the_race_s_own_words() {
    // The lap's end shows for 210 ticks; the last quarter of a lap takes longer than 60.
    for (rules, drives, before, same) in [(0, true, 0, 195), (1, false, 60, 160)] {
        let (_, over) = pictures(rules, drives, 0, 6_000, false);
        assert!(over > 500, "{over}");
        let at = over + 1 - before;
        let shown = |asked: bool| pictures(rules, drives, at, 300, asked).0;
        let (asked, not) = (shown(true), shown(false));
        for (tick, (asked, not)) in asked.iter().zip(&not).enumerate().take(same) {
            assert!(
                asked == not,
                "over the race's words at {tick}, rules {rules}"
            );
        }
        if drives {
            assert!(asked[240] != not[240], "said after the lap's time");
        }
    }
}

/// A surprise is one of the four skies, not always the same, and what it was drives as that does.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_surprise_is_another_sky_from_race_to_race() {
    let mut game = without_a_game(None);
    to_the_page(&mut game, 0);
    for _ in 0..4 {
        press(&mut game, Key::S);
        run(&mut game, 5);
    }
    let mut skies = Vec::new();
    for _ in 0..8 {
        start(&mut game);
        let sky = sky(&game).expect("a race");
        let mines = game.race_trace().expect("a race").matches(" mn2").count();
        assert_eq!(mines, if sky.is_wet() { 4 } else { 0 }, "{sky:?}");
        if !skies.contains(&sky) {
            skies.push(sky);
        }
        abandon(&mut game);
    }
    assert!(skies.len() > 1, "{skies:?}");
}

/// The Four Seasons Cup's races are by day, in rain, by night and in a storm, and the ordinary cup's
/// have the sky the player has set and a dry road under it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn each_season_has_its_race() {
    let skies = |seasons: bool| {
        let mut game = without_a_game(None);
        game.set_sky(Sky::Rain);
        to_the_page(&mut game, 0);
        for _ in 0..1 + u32::from(seasons) {
            press(&mut game, Key::C);
            run(&mut game, 20);
        }
        [(); 4].map(|()| {
            start(&mut game);
            let mines = game.race_trace().expect("a race").matches(" mn2").count();
            let now = (sky(&game).expect("a race"), mines == 4);
            abandon(&mut game);
            run(&mut game, 150);
            now
        })
    };
    std::thread::scope(|scope| {
        let ordinary = scope.spawn(|| skies(false));
        let seasons = [
            (Sky::Day, false),
            (Sky::Rain, true),
            (Sky::Night, false),
            (Sky::Storm, true),
        ];
        assert_eq!(skies(true), seasons);
        assert_eq!(ordinary.join().expect("it races"), [(Sky::Rain, false); 4]);
    });
}

/// "Changing Sky" shows the campaign's race under another sky, and that is all: the race, its books
/// and files are at every tick those of the setting off.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_changing_sky_changes_no_race_of_the_campaign() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 99, [1, 0, 0]);
    let mut games = [false, true].map(|changing_sky| {
        let mut game = sharp::game(Some(&save), None);
        game.set_hd_race(true);
        game.set_game_settings(GameSettings {
            changing_sky,
            ..GameSettings::default()
        });
        game
    });
    let mut seen = Vec::new();
    for done in 0..7_160 {
        let [off, on] = games.each_mut().map(|game| {
            sharp::press(game, (&RESULTS_KEYS, &RESULTS_HELD), done);
            game.tick();
            let files = (game.take_saved_game(), game.take_config());
            (files, game.race_trace(), game.campaign_trace())
        });
        assert!(off == on, "another race at tick {done}");
        seen.extend(games.each_ref().map(sky).map(|sky| sky.unwrap_or_default()));
    }
    let of = |which: usize| {
        let mut skies: Vec<Sky> = seen.iter().copied().skip(which).step_by(2).collect();
        skies.retain(|&sky| sky != Sky::Day);
        skies.dedup();
        skies
    };
    assert!(of(0).is_empty());
    assert_eq!(of(1).len(), 1, "one sky for the race");
}

/// On every circuit, with either kind of opponents, a wet road is slower than a dry one, everybody gets
/// round, and nobody is left standing in a puddle or a corner: 10 seconds would be a car that does
/// not come free by itself. The original's opponents do stand for longer now and then, on a dry
/// road too, so of them it is asked that the race has its winner.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn everybody_gets_round_in_the_rain() {
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let race = |circuit: usize, opponents: Pilot, wet: bool| -> Vec<Drive> {
        let pilots = (Pilot::Good, opponents);
        let car = circuit % 6;
        trials::quick(&assets, (circuit, car), pilots, 3, (Rules::Laps, wet))
    };
    let race = &race;
    let lap = |drives: &[Drive]| {
        let laps: Vec<u32> = drives.iter().flat_map(|drive| drive.laps.clone()).collect();
        f64::from(laps.iter().sum::<u32>()) / laps.len() as f64
    };
    std::thread::scope(|scope| {
        let races = [0, 1, 2, 3, 4, 5].map(|part| {
            scope.spawn(move || {
                let mut slower = Vec::new();
                for circuit in (part..18).step_by(6) {
                    let [dry, wet] = [false, true].map(|wet| race(circuit, Pilot::Smart, wet));
                    for drive in &wet {
                        assert!(drive.longest_held_up < 700, "{circuit}: {drive:?}");
                        let home = !drive.laps.is_empty() && drive.raced < 15_000;
                        assert!(drive.damage >= 100 || home, "{circuit}: {drive:?}");
                    }
                    slower.push(lap(&wet) / lap(&dry));
                    let wet = race(circuit, Pilot::Original, true);
                    assert!(
                        wet.iter()
                            .any(|drive| drive.place == 1 && !drive.laps.is_empty())
                    );
                }
                slower
            })
        });
        let slower: Vec<f64> = races
            .into_iter()
            .flat_map(|part| part.join().expect("they race"))
            .collect();
        assert!(slower.iter().all(|&slower| slower > 1.0), "{slower:?}");
    });
}
