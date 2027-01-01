//! `races`: runs many races without a picture, every car driven by the game
//! ([`deadrally_core::trials`]), and tells how the opponents drive: a line for each circuit, or
//! with `--rows` one for each car of each race, to be worked out elsewhere.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

use deadrally_core::trials::{self, Cupped, Drive, Pilot, Rules, Trial};
use deadrally_gamedata::Sky;
use deadrally_gamedata::assets::Assets;

const CIRCUITS: usize = 18;
/// The races run on each circuit with each seed: the easy one from the last place, the medium one
/// from the middle and the hard one from near the top.
const FIELDS: [(usize, usize); 3] = [(20, 0), (10, 1), (3, 2)];
const SEEDS: u32 = 10;
const CARS: usize = 6;

struct Races {
    data: Option<PathBuf>,
    circuit: Option<usize>,
    seeds: u32,
    rank: Option<usize>,
    race: Option<usize>,
    difficulty: Option<usize>,
    player: Pilot,
    opponents: Pilot,
    even: bool,
    rows: bool,
    /// Whole campaigns of at most so many races in the place of single races.
    season: Option<usize>,
    /// Or the Quick Race's, with each car or with one.
    quick: bool,
    /// By which rules those are, to be told of as [`by_rules`] does.
    rules: Option<Rules>,
    /// Under which sky: in rain and storm on a wet road.
    sky: Sky,
    /// Or cups of four of them, or Four Seasons Cups.
    cup: bool,
    seasons: bool,
    car: Option<usize>,
}

fn parse(args: &[OsString]) -> Result<Races, String> {
    let mut races = Races {
        data: None,
        circuit: None,
        seeds: SEEDS,
        rank: None,
        race: None,
        difficulty: None,
        player: Pilot::Original,
        opponents: Pilot::Original,
        even: false,
        rows: false,
        season: None,
        quick: false,
        rules: None,
        sky: Sky::Day,
        cup: false,
        seasons: false,
        car: None,
    };
    let mut args = args.iter().map(|arg| arg.to_string_lossy().into_owned());
    while let Some(name) = args.next() {
        if name == "--even" {
            races.even = true;
            continue;
        }
        if name == "--rows" {
            races.rows = true;
            continue;
        }
        if name == "--quick" {
            races.quick = true;
            continue;
        }
        if name == "--cup" {
            races.cup = true;
            continue;
        }
        if name == "--seasons" {
            (races.cup, races.seasons) = (true, true);
            continue;
        }
        let value = args.next().ok_or(format!("{name} needs a value"))?;
        let within = |least: usize, most: usize| {
            let number = value.parse().ok();
            let number = number.filter(|number| (least..=most).contains(number));
            number.ok_or(format!("{name}: {least} to {most}"))
        };
        match name.as_str() {
            "--data" => races.data = Some(PathBuf::from(&value)),
            "--circuit" => races.circuit = Some(within(1, CIRCUITS)? - 1),
            "--seeds" => races.seeds = within(1, 10_000)? as u32,
            "--rank" => races.rank = Some(within(2, 20)?),
            "--race" => races.race = Some(within(1, 3)? - 1),
            "--car" => races.car = Some(within(1, CARS)? - 1),
            "--rules" => races.rules = Some(rules(&value)?),
            "--sky" => {
                let sky = Sky::named(&value);
                races.sky = sky.ok_or("--sky: day, night, rain or storm".to_owned())?;
            }
            "--season" => races.season = Some(within(1, 1000)?),
            "--difficulty" => races.difficulty = Some(within(0, 2)?),
            "--player" => races.player = pilot(&value)?,
            "--opponents" => races.opponents = pilot(&value)?,
            _ => return Err(format!("races has no option {name}")),
        }
    }
    Ok(races)
}

fn pilot(name: &str) -> Result<Pilot, String> {
    match name {
        "original" => Ok(Pilot::Original),
        "smart" => Ok(Pilot::Smart),
        "good" => Ok(Pilot::Good),
        "simple" => Ok(Pilot::Simple),
        _ => Err(format!("no driver is called {name}")),
    }
}

pub(crate) fn rules(name: &str) -> Result<Rules, String> {
    match name {
        "laps" => Ok(Rules::Laps),
        "knockout" => Ok(Rules::Knockout),
        "mines" => Ok(Rules::MineRun),
        "last" => Ok(Rules::LastStanding),
        _ => Err(format!("no rules are called {name}")),
    }
}

impl Races {
    fn trials(&self) -> Vec<Trial> {
        let circuits = self
            .circuit
            .map_or(0..CIRCUITS, |circuit| circuit..circuit + 1);
        let mut trials = Vec::new();
        for circuit in circuits {
            for seed in 1..=self.seeds {
                for (rank, race) in FIELDS {
                    let trial = Trial {
                        circuit,
                        seed,
                        difficulty: self.difficulty.unwrap_or(seed as usize % 3),
                        race: self.race.unwrap_or(race),
                        rank: self.rank.unwrap_or(rank),
                        player: self.player,
                        opponents: self.opponents,
                        even: self.even,
                        rules: Rules::Laps,
                        wet: self.sky.is_wet(),
                    };
                    if trials.last() != Some(&trial) {
                        trials.push(trial);
                    }
                }
            }
        }
        trials
    }
}

pub fn main(args: &[OsString]) -> Result<ExitCode, String> {
    let races = parse(args)?;
    let located = crate::locate_data(races.data.as_deref())?;
    let assets = Assets::load(&located.validation).map_err(|error| error.to_string())?;
    if let Some(rounds) = races.season {
        seasons(&assets, &races, rounds);
        return Ok(ExitCode::SUCCESS);
    }
    if races.quick {
        quick(&assets, &races);
        return Ok(ExitCode::SUCCESS);
    }
    if races.cup {
        cups(&assets, &races);
        return Ok(ExitCode::SUCCESS);
    }
    let trials = races.trials();
    let results = run_all(&assets, &trials);
    if races.rows {
        println!(
            "circuit,seed,difficulty,race,slot,player,rank,car,engine,place,laps,lap,best,behind,\
             raced,walls,held,cars,damage,shots,hits,mines,turbo,twitches"
        );
        for (trial, drives) in trials.iter().zip(&results) {
            for (slot, drive) in drives.iter().enumerate() {
                println!("{}", row(trial, slot, drive));
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "circuit  lap s  best s  behind s  walls %  held up %  at cars %  wrecks %  damage %  \
         shots  hits %  turbo %  twitches"
    );
    let mut all = Vec::new();
    for circuit in 0..CIRCUITS {
        let on = |trial: &Trial| trial.circuit == circuit;
        let of = trials.iter().zip(&results).filter(|(trial, _)| on(trial));
        let drives: Vec<&Drive> = of
            .flat_map(|(_, drives)| drives)
            .filter(|drive| !drive.player)
            .collect();
        if !drives.is_empty() {
            println!("{:>7}  {}", circuit + 1, summary(&drives));
            all.extend(drives);
        }
    }
    println!("    all  {}", summary(&all));
    Ok(ExitCode::SUCCESS)
}

/// Every trial's drives, in the trials' order, worked out on all processors allowed.
fn run_all(assets: &Assets, trials: &[Trial]) -> Vec<Vec<Drive>> {
    in_parallel(trials, |trial| trials::run(assets, trial, |_, _, _| {}))
}

/// Plays a campaign for each seed and tells how the player came up the ranking.
fn seasons(assets: &Assets, races: &Races, most: usize) {
    let starts: Vec<(u32, usize)> = (1..=races.seeds)
        .map(|seed| (seed, races.difficulty.unwrap_or(seed as usize % 3)))
        .collect();
    let pilots = (races.player, races.opponents);
    let played = in_parallel(&starts, |&start| {
        trials::season(assets, start, pilots, most)
    });
    for ((seed, difficulty), rounds) in starts.iter().zip(played) {
        let mut line = format!(
            "seed {seed} difficulty {difficulty}: {} races",
            rounds.len()
        );
        for rank in [15, 10, 5, 1] {
            let there = rounds.iter().position(|round| round.rank <= rank);
            let there = there.map_or("never".to_owned(), |at| format!("after {}", at + 1));
            line += &format!(", rank {rank} {there}");
        }
        let last = rounds.last().map_or(20, |round| round.rank);
        if rounds.len() < most && last > 1 {
            line += ", then broke";
        }
        println!("{line}");
        if races.rows {
            for round in rounds {
                println!("  {round:?}");
            }
        }
    }
}

/// Quick Races with each of the cars, and how often the player's driver wins: whether the rivals are
/// a fair match for it.
fn quick(assets: &Assets, races: &Races) {
    let pilots = (races.player, races.opponents);
    let circuits = races.trials().into_iter().map(|trial| trial.circuit);
    let circuits: std::collections::BTreeSet<usize> = circuits.collect();
    let wet = races.sky.is_wet();
    if let Some(rules) = races.rules {
        return by_rules(assets, races, rules, &circuits);
    }
    println!("car  races  won %  place  wrecked %  behind s  the others wrecked %  lap s  race s");
    for car in races.car.map_or(0..CARS, |car| car..car + 1) {
        let starts: Vec<(usize, u32)> = circuits
            .iter()
            .flat_map(|&circuit| (1..=races.seeds).map(move |seed| (circuit, seed)))
            .collect();
        let raced = in_parallel(&starts, |&(circuit, seed)| {
            trials::quick(assets, (circuit, car), pilots, seed, (Rules::Laps, wet))
        });
        let of = |player: bool| -> Vec<&Drive> {
            let drives = raced.iter().flatten();
            drives.filter(|drive| drive.player == player).collect()
        };
        let mean = |drives: &[&Drive], of: &dyn Fn(&Drive) -> f64| {
            drives.iter().map(|drive| of(drive)).sum::<f64>() / drives.len() as f64
        };
        let share = |drives: &[&Drive], of: &dyn Fn(&Drive) -> bool| {
            100.0 * mean(drives, &|drive| f64::from(u8::from(of(drive))))
        };
        let (mine, others) = (of(true), of(false));
        let mut home = mine.clone();
        home.retain(|drive| drive.behind.is_some());
        let time = |drive: &Drive| seconds(drive.laps.iter().sum::<u32>().into());
        println!(
            "{:>3}  {:>5}  {:>5.0}  {:>5.2}  {:>9.0}  {:>8.1}  {:>20.0}  {:>5.2}  {:>6.0}",
            car + 1,
            mine.len(),
            share(&mine, &|drive| drive.place == 1),
            mean(&mine, &|drive| drive.place.into()),
            share(&mine, &|drive| drive.damage >= 100),
            mean(&home, &|drive| seconds(drive.behind.unwrap_or(0).into())),
            share(&others, &|drive| drive.damage >= 100),
            mean(&home, &|drive| time(drive) / drive.laps.len() as f64),
            mean(&home, &time),
        );
        if races.rows {
            for ((circuit, seed), drives) in starts.iter().zip(&raced) {
                for (slot, drive) in drives.iter().enumerate() {
                    println!("  {},{seed},{slot},{}", circuit + 1, quick_row(drive));
                }
            }
        }
    }
}

/// Quick Races by `rules` with each of the cars: how often the player's driver wins and has each
/// place, how long the race takes (its mean, the shortest and the longest), and of all cars how many
/// are wrecked by others or by themselves, how many wear out, the mines dropped, the shots that hit,
/// the health in percent a car lost by others and by itself, how often the last but one was wrecked
/// by others, and the share of the time at a wall or hardly moving.
fn by_rules(
    assets: &Assets,
    races: &Races,
    rules: Rules,
    circuits: &std::collections::BTreeSet<usize>,
) {
    let (pilots, wet) = ((races.player, races.opponents), races.sky.is_wet());
    println!(
        "car  races  won %  2nd %  3rd %  4th %  wrecked %  race s  least  most  wrecks  worn  \
         by one %  mines  hits  health by others  by itself  ended by others %  walls %  held up %"
    );
    for car in races.car.map_or(0..CARS, |car| car..car + 1) {
        let starts: Vec<(usize, u32)> = circuits
            .iter()
            .flat_map(|&circuit| (1..=races.seeds).map(move |seed| (circuit, seed)))
            .collect();
        let raced = in_parallel(&starts, |&(circuit, seed)| {
            trials::quick(assets, (circuit, car), pilots, seed, (rules, wet))
        });
        let count = raced.len() as f64;
        let mine: Vec<&Drive> = raced
            .iter()
            .flatten()
            .filter(|drive| drive.player)
            .collect();
        let share = |of: &dyn Fn(&Drive) -> bool| {
            100.0 * mine.iter().filter(|drive| of(drive)).count() as f64 / count
        };
        let times = raced.iter().map(|drives| {
            let longest = drives.iter().map(|drive| drive.raced).max();
            seconds(longest.unwrap_or(0).into())
        });
        let times: Vec<f64> = times.collect();
        let all = |of: &dyn Fn(&Drive) -> f64| raced.iter().flatten().map(of).sum::<f64>() / count;
        let yes = |yes: bool| f64::from(u8::from(yes));
        // How often one of the four wins more than the others do.
        let wins = (0..4).map(|slot| {
            raced
                .iter()
                .filter(|drives| drives[slot].place == 1)
                .count()
        });
        let raced_ticks = all(&|drive| drive.raced.into());
        print!("{:>3}  {:>5}", car + 1, raced.len());
        for place in 1..=4 {
            print!("  {:>5.0}", share(&|drive| drive.place == place));
        }
        println!(
            "  {:>9.0}  {:>6.0}  {:>5.0}  {:>4.0}  {:>6.2}  {:>4.2}  {:>8.0}  {:>5.1}  {:>4.0}  {:>16.0}  {:>9.0}  {:>17.0}  {:>7.1}  {:>9.1}",
            share(&|drive| drive.damage >= 100),
            times.iter().sum::<f64>() / count,
            times.iter().copied().fold(f64::MAX, f64::min),
            times.iter().copied().fold(0.0, f64::max),
            all(&|drive| yes(drive.damage >= 100 && !drive.worn)),
            all(&|drive| yes(drive.worn)),
            100.0 * wins.max().unwrap_or(0) as f64 / count,
            all(&|drive| drive.mines.into()),
            all(&|drive| drive.hits.into()),
            all(&|drive| f64::from(drive.damage) - drive.wear) / 4.0,
            all(&|drive| drive.wear) / 4.0,
            100.0
                * raced
                    .iter()
                    .filter(|drives| ended_by_others(drives))
                    .count() as f64
                / count,
            100.0 * all(&|drive| drive.at_walls.into()) / raced_ticks,
            100.0 * all(&|drive| drive.held_up.into()) / raced_ticks,
        );
        if races.rows {
            for ((circuit, seed), drives) in starts.iter().zip(&raced) {
                for drive in drives {
                    println!(
                        "  {},{seed},{},{},{},{},{},{},{}",
                        circuit + 1,
                        u8::from(drive.player),
                        drive.place,
                        drive.raced,
                        drive.damage,
                        drive.worn,
                        drive.mines,
                        drive.hits,
                    );
                }
            }
        }
    }
}

/// A car's Quick Race: whether it is the player's, the car, the place, the laps and their mean time
/// and the best in seconds, the damage in percent, and the ticks it raced, was at a wall, hardly
/// moved, took at most to get away from a place, and had a wheel in a puddle.
fn quick_row(drive: &Drive) -> String {
    let laps = drive.laps.len();
    let lap = seconds(f64::from(drive.laps.iter().sum::<u32>()) / laps as f64);
    let best = seconds(drive.laps.iter().copied().min().unwrap_or(0).into());
    format!(
        "{},{},{},{laps},{lap:.3},{best:.3},{},{},{},{},{},{}",
        u8::from(drive.player),
        drive.car + 1,
        drive.place,
        drive.damage,
        drive.raced,
        drive.at_walls,
        drive.held_up,
        drive.longest_held_up,
        drive.in_puddles,
    )
}

/// Whether the second was wrecked by somebody or something, and did not wear out.
fn ended_by_others(drives: &[Drive]) -> bool {
    let mut second = drives.iter().filter(|drive| drive.place == 2);
    second.any(|drive| drive.damage >= 100 && !drive.worn)
}

/// Cups with each of the cars: how often the player's driver wins one, whether it is open until the
/// last race (somebody else than who leads could still win it, and the player could), and how often
/// the last race changes who wins and has to decide between equal points.
fn cups(assets: &Assets, races: &Races) {
    let pilots = (races.player, races.opponents);
    println!("car  cups  won %  open %  open to player %  turned %  equal %");
    let seeds: Vec<u32> = (1..=races.seeds).collect();
    for car in races.car.map_or(0..CARS, |car| car..car + 1) {
        let cups = in_parallel(&seeds, |&seed| {
            trials::cup(assets, (car, races.seasons), pilots, seed)
        });
        let share = |of: &dyn Fn(&Cupped) -> bool| {
            100.0 * cups.iter().filter(|cup| of(cup)).count() as f64 / cups.len() as f64
        };
        println!(
            "{:>3}  {:>4}  {:>5.0}  {:>6.0}  {:>16.0}  {:>8.0}  {:>7.0}",
            car + 1,
            cups.len(),
            share(&|cup| cup.winner == 3),
            share(&|cup| cup.open),
            share(&|cup| cup.open_to_player),
            share(&|cup| cup.winner != cup.leader),
            share(&|cup| cup.equal),
        );
        if races.rows {
            for cup in &cups {
                println!("  {:?}", cup.places);
            }
        }
    }
}

/// What `run` makes of each of `items`, in their order.
pub(crate) fn in_parallel<T: Sync, R: Send + Clone + Default>(
    items: &[T],
    run: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let threads = std::env::var("RACES_JOBS")
        .ok()
        .and_then(|n| n.parse().ok());
    let threads: usize = threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, std::num::NonZero::get))
        .max(1);
    let mut results = vec![R::default(); items.len()];
    let work = || {
        let mut done = Vec::new();
        while let Some(at) =
            Some(next.fetch_add(1, Ordering::Relaxed)).filter(|&at| at < items.len())
        {
            done.push((at, run(&items[at])));
        }
        done
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        for worker in workers {
            for (at, result) in worker.join().expect("a race does not panic") {
                results[at] = result;
            }
        }
    });
    results
}

fn seconds(ticks: f64) -> f64 {
    ticks * 0.014
}

fn row(trial: &Trial, slot: usize, drive: &Drive) -> String {
    let laps = drive.laps.len() as f64;
    let lap = seconds(f64::from(drive.laps.iter().sum::<u32>()) / laps);
    let best = seconds(f64::from(drive.laps.iter().copied().min().unwrap_or(0)));
    let behind = drive
        .behind
        .map(|behind| format!("{:.2}", seconds(behind.into())));
    format!(
        "{},{},{},{},{slot},{},{},{},{:.2},{},{laps},{lap:.3},{best:.3},{},{},{},{},{},{},{},{},{},{},{}",
        trial.circuit + 1,
        trial.seed,
        trial.difficulty,
        trial.race + 1,
        u8::from(drive.player),
        drive.rank,
        drive.car,
        drive.engine,
        drive.place,
        behind.unwrap_or_default(),
        drive.raced,
        drive.at_walls,
        drive.held_up,
        drive.at_cars,
        drive.damage,
        drive.shots,
        drive.hits,
        drive.mines,
        drive.turbo,
        drive.twitches,
    )
}

/// The means of `drives`: times over all laps, shares of the ticks raced.
fn summary(drives: &[&Drive]) -> String {
    let count = drives.len() as f64;
    let sum = |of: &dyn Fn(&Drive) -> f64| drives.iter().map(|drive| of(drive)).sum::<f64>();
    let raced = sum(&|drive| drive.raced.into());
    let share = |of: &dyn Fn(&Drive) -> f64| 100.0 * sum(of) / raced;
    let laps = sum(&|drive| drive.laps.len() as f64);
    let lap = seconds(sum(&|drive| drive.laps.iter().sum::<u32>().into()) / laps);
    let with_laps = sum(&|drive| f64::from(u8::from(!drive.laps.is_empty())));
    let best = sum(&|drive| drive.laps.iter().copied().min().unwrap_or(0).into()) / with_laps;
    let home = sum(&|drive| f64::from(u8::from(drive.behind.is_some())));
    let behind = sum(&|drive| drive.behind.unwrap_or(0).into()) / home;
    let shots = sum(&|drive| drive.shots.into());
    format!(
        "{lap:>5.2}  {:>6.2}  {:>8.2}  {:>7.2}  {:>9.2}  {:>9.2}  {:>8.1}  {:>8.1}  {:>5.0}  {:>6.1}  {:>7.1}  {:>8.1}",
        seconds(best),
        seconds(behind),
        share(&|drive| drive.at_walls.into()),
        share(&|drive| drive.held_up.into()),
        share(&|drive| drive.at_cars.into()),
        100.0 * sum(&|drive| f64::from(u8::from(drive.damage >= 100))) / count,
        sum(&|drive| drive.damage.into()) / count,
        shots / count,
        100.0 * sum(&|drive| drive.hits.into()) / shots.max(1.0),
        share(&|drive| drive.turbo.into()),
        1000.0 * sum(&|drive| drive.twitches.into()) / raced,
    )
}
