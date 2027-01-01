//! `drives`: whole races with the computer at the wheel and the HD picture on, a frame each time a
//! 60 Hz screen has one ([`deadrally_core::drives`]): whether each is the race it is without the
//! picture, whether every frame has something on it and the player's car in it, and how long the
//! frames take, by circuit.

mod look;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use deadrally_core::drives::{Drive, Driven};
use deadrally_core::trials::Rules;
use deadrally_gamedata::Sky;
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::car_pictures::CarPictures;
use deadrally_gamedata::dr_cfg::ARENA;

use self::look::{Look, Looks, Took};
use crate::bench::{millis, percentiles};
use crate::races::in_parallel;

const CARS: usize = 6;
/// By these rules, and last a practice.
const RACES: [Option<Rules>; 5] = [
    Some(Rules::Laps),
    Some(Rules::Knockout),
    Some(Rules::MineRun),
    Some(Rules::LastStanding),
    None,
];
/// Longer than any race takes with its pauses: one that is not over by then is a fault. And longer
/// than the keys of a practice take, which has no end.
const TICKS: u32 = 20_000;
const PRACTICE_TICKS: u32 = 5_000;

/// What is asked of the command.
struct Asked {
    data: Option<PathBuf>,
    circuit: Option<usize>,
    car: Option<usize>,
    race: Option<Option<Rules>>,
    sky: Option<Sky>,
    slick: Option<bool>,
    seeds: u32,
    /// Each drive so many times, for the least each frame takes.
    times: u32,
    ticks: Option<u32>,
    keys: bool,
    pictures: Option<PathBuf>,
    /// Where the frame that has a fault goes, and of each drive the first from this tick on.
    out: Option<PathBuf>,
    shot: Option<u32>,
    rows: bool,
}

fn parse(args: &[OsString]) -> Result<Asked, String> {
    let mut asked = Asked {
        data: None,
        circuit: None,
        car: None,
        race: None,
        sky: None,
        slick: None,
        seeds: 1,
        times: 1,
        ticks: None,
        keys: true,
        pictures: None,
        out: None,
        shot: None,
        rows: false,
    };
    let mut args = args.iter().map(|arg| arg.to_string_lossy().into_owned());
    while let Some(name) = args.next() {
        match name.as_str() {
            "--no-keys" => {
                asked.keys = false;
                continue;
            }
            "--rows" => {
                asked.rows = true;
                continue;
            }
            _ => {}
        }
        let value = args.next().ok_or(format!("{name} needs a value"))?;
        let within = |least: usize, most: usize| {
            let number = value.parse().ok();
            let number = number.filter(|number| (least..=most).contains(number));
            number.ok_or(format!("{name}: {least} to {most}"))
        };
        match name.as_str() {
            "--data" => asked.data = Some(PathBuf::from(&value)),
            "--circuit" => asked.circuit = Some(within(1, ARENA + 1)? - 1),
            "--car" => asked.car = Some(within(1, CARS)? - 1),
            "--rules" if value == "practice" => asked.race = Some(None),
            "--rules" => asked.race = Some(Some(crate::races::rules(&value)?)),
            "--sky" => {
                let sky = Sky::named(&value);
                asked.sky = Some(sky.ok_or("--sky: day, night, rain or storm")?);
            }
            "--look" => {
                asked.slick = Some(match value.as_str() {
                    "plain" => false,
                    "slick" => true,
                    _ => return Err("--look: plain or slick".to_owned()),
                });
            }
            "--seeds" => asked.seeds = within(1, 1000)? as u32,
            "--times" => asked.times = within(1, 100)? as u32,
            "--ticks" => asked.ticks = Some(within(1, 100_000)? as u32),
            "--hd-pictures" => asked.pictures = Some(PathBuf::from(&value)),
            "--shot" => asked.shot = Some(within(1, 100_000)? as u32),
            "--out" => asked.out = Some(PathBuf::from(&value)),
            _ => return Err(format!("drives has no option {name}")),
        }
    }
    if asked.shot.is_some() && asked.out.is_none() {
        return Err("--shot needs --out DIR".to_owned());
    }
    Ok(asked)
}

impl Asked {
    /// The player's own pictures of the cars.
    fn car_pictures(&self) -> CarPictures {
        let load = |dir: &PathBuf| CarPictures::load(dir).0;
        self.pictures.as_ref().map(load).unwrap_or_default()
    }

    /// Every circuit with every rule and as a practice, in both looks; the car and the sky another
    /// each time.
    fn drives(&self) -> Vec<Drive> {
        let mut drives = Vec::new();
        let circuits = self.circuit.map_or(0..ARENA + 1, |only| only..only + 1);
        for seed in 1..=self.seeds {
            for circuit in circuits.clone() {
                for (at, race) in RACES.into_iter().enumerate() {
                    if self.race.is_some_and(|only| only != race)
                        || (circuit == ARENA && race.is_some())
                    {
                        continue;
                    }
                    for slick in [false, true] {
                        if self.slick.is_some_and(|only| only != slick) {
                            continue;
                        }
                        let turn = circuit + at + 2 * usize::from(slick) + seed as usize - 1;
                        let ticks = if race.is_some() {
                            TICKS
                        } else {
                            PRACTICE_TICKS
                        };
                        drives.push(Drive {
                            circuit,
                            car: self.car.unwrap_or((turn + circuit / 6) % CARS),
                            rules: race,
                            sky: self.sky.unwrap_or(Sky::ALL[turn % Sky::ALL.len()]),
                            slick,
                            seed,
                            keys: self.keys,
                            ticks: self.ticks.unwrap_or(ticks),
                        });
                    }
                }
            }
        }
        drives
    }
}

/// `drive` in the command's own options, to be driven again.
fn told(drive: &Drive) -> String {
    let rules = match drive.rules {
        Some(Rules::Laps) => "laps",
        Some(Rules::Knockout) => "knockout",
        Some(Rules::MineRun) => "mines",
        Some(Rules::LastStanding) => "last",
        None => "practice",
    };
    format!(
        "--circuit {} --car {} --rules {rules} --sky {} --look {}",
        drive.circuit + 1,
        drive.car + 1,
        drive.sky.name(),
        if drive.slick { "slick" } else { "plain" },
    )
}

/// How a drive went, what was wrong with it, and its times.
#[derive(Clone, Default)]
struct Outcome {
    driven: Driven,
    fault: Option<String>,
    moving: Vec<Took>,
    standing: Took,
    hidden: u32,
    looks: Looks,
}

fn run(asked: &Asked, drive: &Drive, load: &(impl Fn() -> Assets + Sync)) -> Outcome {
    let course = match drive.course(load()) {
        Ok(course) => course,
        Err(fault) => {
            return Outcome {
                fault: Some(fault.to_string()),
                ..Outcome::default()
            };
        }
    };
    let name = told(drive).replace("--", "").replace(' ', "-");
    let png = |end: &str| {
        let out = asked.out.as_ref();
        out.map(|out| out.join(format!("{name}-seed-{}{end}.png", drive.seed)))
    };
    let mut outcome = Outcome::default();
    for time in 0..asked.times {
        let ramp = if drive.rules.is_some() { 45 } else { 15 };
        let mut look = Look::new(asked.car_pictures(), ramp, asked.shot.zip(png("")));
        let driven = drive.show(load(), &course, &mut look);
        if let (Err(_), Some(path)) = (&driven, png("-fault")) {
            look.save(&path);
        }
        if time > 0 {
            // The same frames: what else the computer did meanwhile is not theirs.
            for (least, now) in look.moving.iter_mut().zip(&outcome.moving) {
                least.or(now);
            }
            look.standing.or(&outcome.standing);
        }
        outcome = Outcome {
            driven: driven.clone().unwrap_or_default(),
            fault: driven.err().map(|fault| fault.to_string()),
            moving: look.moving,
            standing: look.standing,
            hidden: look.hidden.1,
            looks: look.looks,
        };
        let cut = drive.rules.is_some() && !outcome.driven.whole;
        if cut && asked.ticks.is_none() && outcome.fault.is_none() {
            outcome.fault = Some(format!("not over after {} ticks", drive.ticks));
        }
        if outcome.fault.is_some() {
            break;
        }
    }
    outcome
}

pub fn main(args: &[OsString]) -> Result<ExitCode, String> {
    let asked = parse(args)?;
    let located = crate::locate_data(asked.data.as_deref())?;
    let load = || Assets::load(&located.validation).map_err(|error| error.to_string());
    load()?;
    if let Some(out) = &asked.out {
        std::fs::create_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))?;
    }
    let drives = asked.drives();
    let load = || load().expect("loaded before");
    let outcomes = in_parallel(&drives, |drive| run(&asked, drive, &load));
    let mut faults = 0;
    for (drive, outcome) in drives.iter().zip(&outcomes) {
        if let Some(fault) = &outcome.fault {
            faults += 1;
            println!("FAULT {} --seeds {}: {fault}", told(drive), drive.seed);
        } else if asked.rows {
            println!(
                "{} {:?} hidden {}",
                told(drive),
                outcome.driven,
                outcome.hidden
            );
        }
    }
    println!(
        "circuit  drives  frames  p50 ms    p95    p99  worst  of it ticks  picture  colours  at tick  standing"
    );
    for circuit in 0..=ARENA {
        let of = drives.iter().zip(&outcomes);
        let of: Vec<_> = of.filter(|(drive, _)| drive.circuit == circuit).collect();
        if !of.is_empty() {
            println!("{:>7}  {}", circuit + 1, times(&of));
        }
    }
    println!(
        "    all  {}",
        times(&drives.iter().zip(&outcomes).collect::<Vec<_>>())
    );
    println!("{}", told_of(&drives, &outcomes));
    println!("{faults} of {} drives with a fault", drives.len());
    Ok(ExitCode::from(u8::from(faults > 0)))
}

/// How many of the drives went to the end, and how closely their frames were looked at.
fn told_of(drives: &[Drive], outcomes: &[Outcome]) -> String {
    let of = || drives.iter().zip(outcomes);
    let races = of().filter(|(drive, _)| drive.rules.is_some());
    let whole = races.clone().filter(|(_, outcome)| outcome.driven.whole);
    let (races, whole) = (races.count(), whole.count());
    let sum = |part: fn(&Looks) -> u32| -> u64 {
        outcomes
            .iter()
            .map(|outcome| u64::from(part(&outcome.looks)))
            .sum()
    };
    let (car, original, still) = (
        sum(|looks| looks.car),
        sum(|looks| looks.original),
        sum(|looks| looks.still),
    );
    format!(
        "{whole} of {races} races driven to their end, {} practices for their ticks\n\
         {} frames: in {car} the player's car was looked for; {} had only their size and something \
         on them checked, {original} of the original's picture and {still} while the race stood",
        drives.len() - races,
        car + original + still,
        original + still,
    )
}

/// The times of the frames of these drives while the race moves, the longest of them in its parts,
/// and the longest of those while it stands.
fn times(of: &[(&Drive, &Outcome)]) -> String {
    let frames = of.iter().flat_map(|(_, outcome)| &outcome.moving);
    let mut all: Vec<Duration> = frames.clone().map(Took::all).collect();
    let worst = frames
        .max_by_key(|took| took.all())
        .copied()
        .unwrap_or_default();
    let [p50, p95, p99, most] = percentiles(&mut all).map(millis);
    let standing = of.iter().map(|(_, outcome)| outcome.standing.all()).max();
    format!(
        "{:>6}  {:>6}  {p50:>6.2}  {p95:>5.2}  {p99:>5.2}  {most:>5.1}  {:>11.1}  {:>7.1}  {:>7.1}  {:>7}  {:>8.1}",
        of.len(),
        all.len(),
        millis(worst.ticks),
        millis(worst.picture),
        millis(worst.colours),
        worst.at,
        millis(standing.unwrap_or_default()),
    )
}
