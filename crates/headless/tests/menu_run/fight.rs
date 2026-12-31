//! What an HD race gives of a fight for a view in 3D ([`deadrally_core::world::Births`]), in real
//! races: that asking for it changes nothing, and that nothing is left out or told twice, however
//! seldom somebody looks.

use deadrally_core::world::{Births, Hit, Spark, World};

use super::cup::{give_up, to_the_cup};
use super::practice::{hold, run, without_a_game};
use super::quick_race::{abandon, start};
use super::rules::to_the_rules;
use super::*;

/// The game's clock as far as the test has it: the world of the moment `fraction` of the way to the
/// next tick.
fn look(game: &mut Game, fraction: f64) -> Option<World> {
    game.prepare_world(true);
    game.show_world(true);
    game.draw_between(fraction);
    Some(game.world()?.world.clone())
}

/// All births seen so far, by family, in the order they came; one that is told again is the same.
#[derive(Debug, Default, PartialEq)]
struct Seen(Births);

fn add<T: PartialEq + Copy + std::fmt::Debug>(all: &mut Vec<T>, now: &[T], born: fn(&T) -> u32) {
    for (at, of) in now.iter().enumerate() {
        assert!(!now[..at].contains(of), "twice in a world: {of:?}");
        // Those that were there before stand at the end.
        let known = all
            .iter()
            .rev()
            .take_while(|old| born(old) + 200 > born(of));
        if !known.into_iter().any(|old| old == of) {
            all.push(*of);
        }
    }
}

impl Seen {
    fn add(&mut self, now: &Births) {
        add(&mut self.0.puffs, &now.puffs, |of| of.born);
        add(&mut self.0.shots, &now.shots, |of| of.born);
        add(&mut self.0.hits, &now.hits, |of| of.born);
        add(&mut self.0.sparks, &now.sparks, |of| of.born);
        add(&mut self.0.blasts, &now.blasts, |of| of.born);
    }
}

/// A game on the page of a Quick Race by the `rules` that come after so many presses of R.
fn on_the_page(rules: usize) -> Game {
    let mut game = without_a_game(None);
    game.set_smart_opponents(true);
    to_the_rules(&mut game, 3, rules);
    game
}

/// The same race four times: nobody asks for its world; somebody does at each tick; somebody whose
/// computer lets up to nine ticks go by between two frames; and somebody who only begins in the
/// middle of it. All four are the same race, tick by tick and heard, and those who look see the
/// same births: each once in a world, and a hit without a wall's spark beside it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn whoever_looks_has_the_same_race_and_misses_nothing() {
    // With laps, and the one in which everybody drops mines.
    let births = std::thread::scope(|scope| {
        let races = [0, 2].map(|rules| scope.spawn(move || race_seen_by_four(rules)));
        races.map(|race| race.join().expect("a race"))
    });
    for births in &births {
        let hit = |spark: &Spark| {
            let of_it = |hit: &&Hit| hit.born == spark.born;
            births.hits.iter().filter(of_it).count()
        };
        // Four guns at most, each with one shot a tick that hits one thing.
        for spark in &births.sparks {
            let beside = births.sparks.iter().filter(|of| of.born == spark.born);
            assert!(hit(spark) + beside.count() <= 4, "{spark:?}");
        }
        let ended = births
            .shots
            .iter()
            .filter(|shot| shot.far.is_some())
            .count();
        assert_eq!(ended, births.hits.len() + births.sparks.len());
    }
    let sum = |of: fn(&Births) -> usize| births.iter().map(of).sum::<usize>();
    let counts = [
        sum(|of| of.puffs.len()),
        sum(|of| of.shots.len()),
        sum(|of| of.hits.len()),
        sum(|of| of.sparks.len()),
        sum(|of| of.blasts.len()),
    ];
    println!("puffs, shots, hits, sparks, blasts: {counts:?}");
    assert!(counts.iter().all(|&count| count > 0), "{counts:?}");
}

fn race_seen_by_four(rules: usize) -> Births {
    const TICKS: u32 = 6_000;
    const LATE: u32 = 2_000;
    let mut games: Vec<Game> = (0..4).map(|_| on_the_page(rules)).collect();
    for game in &mut games {
        start(game);
        game.drive_player();
    }
    let mut seen: [Seen; 3] = Default::default();
    let (mut waits, mut begun) = (0, 0.0);
    for tick in 0..=TICKS {
        let states = games.iter_mut().map(|game| {
            game.tick();
            let mut sound = Vec::new();
            game.take_audio(&mut sound);
            (game.race_trace(), sound)
        });
        let states: Vec<_> = states.collect();
        for (which, state) in states.iter().enumerate() {
            assert!(*state == states[0], "race {which} at tick {tick}");
        }
        let last = tick == TICKS;
        waits = if waits == 0 { tick * 7 % 10 } else { waits - 1 };
        let fraction = f64::from(tick % 3) / 2.0;
        let looks = [
            Some(1.0),
            (waits == 0).then_some(fraction),
            (tick >= LATE).then_some(1.0),
        ];
        for ((game, seen), fraction) in games[1..].iter_mut().zip(&mut seen).zip(looks) {
            let fraction = if last { Some(1.0) } else { fraction };
            let Some(world) = fraction.and_then(|fraction| look(game, fraction)) else {
                continue;
            };
            seen.add(&world.births);
            if tick == LATE {
                begun = world.ticks;
            }
        }
    }
    let [each, slow, late] = seen;
    assert!(each == slow, "with fewer frames");
    let young = |born: u32| f64::from(born) > begun;
    let mut from_then = Births::default();
    from_then
        .puffs
        .extend(each.0.puffs.iter().filter(|of| young(of.born)));
    from_then
        .shots
        .extend(each.0.shots.iter().filter(|of| young(of.born)));
    from_then
        .hits
        .extend(each.0.hits.iter().filter(|of| young(of.born)));
    from_then
        .sparks
        .extend(each.0.sparks.iter().filter(|of| young(of.born)));
    from_then
        .blasts
        .extend(each.0.blasts.iter().filter(|of| young(of.born)));
    assert!(from_then == late.0, "from the middle on");
    each.0
}

/// A wreck burns wherever it is, and every mine and power-up is told, in the view from above or not:
/// the race's own numbers say how many there are. A car is wrecked in the tick its damage says so,
/// and one that the rules have put out no longer shows.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn what_is_out_of_the_view_from_above_is_told_too() {
    let of = |car: &str, name: &str| -> i32 {
        let field = car
            .split(' ')
            .find_map(|field| field.strip_prefix(name)?.parse().ok());
        field.expect("a number of the trace")
    };
    let (mut far, mut wrecks, mut mines) = (0, 0, 0);
    for rules in [2, 3] {
        let mut game = on_the_page(rules);
        start(&mut game);
        game.drive_player();
        while look(&mut game, 1.0).is_none() {
            game.tick();
        }
        let mut wrecked = [None; 4];
        for _ in 0..9_000 {
            game.tick();
            let trace = game.race_trace().expect("a race");
            let Some(world) = look(&mut game, 1.0) else {
                // Tilted away at its end.
                break;
            };
            let player = world.cars[world.view.player].at;
            for (slot, (car, trace)) in world
                .cars
                .iter()
                .zip(trace.split(" | ").skip(1))
                .enumerate()
            {
                assert_eq!(car.wrecked, of(trace, "dm") <= 0);
                if car.wrecked && wrecked[slot].is_none() {
                    wrecked[slot] = Some(world.ticks as u32);
                    wrecks += 1;
                }
                assert_eq!(car.wrecked_at, wrecked[slot]);
                assert!(!(car.wrecked && car.lit));
                let away = (car.at[0] - player[0])
                    .abs()
                    .max((car.at[1] - player[1]).abs());
                far += usize::from(car.wrecked && car.shows && away > 400.0);
            }
            mines = mines.max(world.mines.len());
        }
    }
    println!("{wrecks} wrecks, {mines} mines at once");
    assert!(far > 0 && wrecks > 1 && mines > 3, "{far} {wrecks} {mines}");
}

fn tap(game: &mut Game, key: Key) {
    hold(game, key, true);
    run(game, 3);
    hold(game, key, false);
}

/// Whether the race gives its world within so many ticks, looked for as the game does.
fn shows_within(game: &mut Game, ticks: usize) -> bool {
    (0..ticks).any(|_| {
        game.tick();
        look(game, 0.5).is_some()
    })
}

/// A race that has just begun, by day: its world shows all through it, stands in a pause with the
/// pause's box over it, gives way to the help's pages and comes back after them.
fn check_race(game: &mut Game, which: &str) {
    assert!(shows_within(game, 40), "{which}");
    let shows = |game: &mut Game| look(game, 0.5).is_some();
    let moves = |game: &mut Game| {
        let before = look(game, 0.0).map(|world| world.ticks);
        run(game, 20);
        look(game, 0.0).map(|world| world.ticks) != before
    };
    for pauses in [Key::P, Key::Escape] {
        tap(game, pauses);
        run(game, 120);
        assert!(shows(game) && !moves(game), "{which}: a pause");
        tap(game, Key::N);
        run(game, 120);
        assert!(shows(game) && moves(game), "{which}: after it");
    }
    tap(game, Key::F1);
    run(game, 100);
    assert!(!shows(game), "{which}: the help");
    for _ in 0..12 {
        tap(game, Key::Space);
        run(game, 100);
    }
    assert!(shows(game) && moves(game), "{which}: after the help");
}

/// V is offered in every race by day: by all rules, in a cup and its next race, and in the campaign;
/// from the race's first moment if the one before was seen so.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn every_race_by_day_has_its_world() {
    for rules in 0..4 {
        let mut game = on_the_page(rules);
        start(&mut game);
        check_race(&mut game, &format!("rules {rules}"));
        abandon(&mut game);
        assert!(game.world().is_none(), "the menu");
        start(&mut game);
        assert!(shows_within(&mut game, 2), "the next race, at once");
    }
    let mut cup = without_a_game(None);
    cup.set_smart_opponents(true);
    to_the_cup(&mut cup);
    for race in 0..2 {
        start(&mut cup);
        check_race(&mut cup, &format!("race {race} of a cup"));
        give_up(&mut cup);
    }
    let assets = Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"));
    let save = armed_save(&assets.menu.texts, 60, [3, 1, 1]);
    let mut campaign = sharp::game(Some(&save), None);
    campaign.set_hd_race(true);
    campaign.set_smooth_race(true);
    campaign.prepare_world(true);
    for done in 0..3_300 {
        sharp::press(&mut campaign, (&RACE_START_KEYS, &[]), done);
        campaign.tick();
    }
    check_race(&mut campaign, "the campaign");
    // By night there is none so far, and by day there is again.
    tap(&mut campaign, Key::N);
    run(&mut campaign, 30);
    assert!(look(&mut campaign, 0.5).is_none());
    let mut skies = 0;
    while look(&mut campaign, 0.5).is_none() {
        tap(&mut campaign, Key::N);
        run(&mut campaign, 30);
        skies += 1;
        assert!(skies < 5);
    }
}
