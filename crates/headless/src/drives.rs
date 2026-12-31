//! `drives`: whole races with the computer at the wheel and the HD picture on, a frame each time a
//! 60 Hz screen has one ([`deadrally_core::drives`]): whether each is the race it is without the
//! picture, whether every frame has something on it and the player's car in it, and how long the
//! frames take, by circuit.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use deadrally_core::Game;
use deadrally_core::drives::{Drive, Driven, Moment, Shown, Viewer};
use deadrally_core::trials::Rules;
use deadrally_gamedata::Sky;
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::car_pictures::CarPictures;
use deadrally_gamedata::dr_cfg::ARENA;

use crate::bench::{millis, percentiles};
use crate::races::in_parallel;
use crate::rgb::Rgb;

const CARS: usize = 6;
/// By these rules, and last a practice.
const RACES: [Option<Rules>; 5] = [
    Some(Rules::Laps),
    Some(Rules::Knockout),
    Some(Rules::MineRun),
    Some(Rules::LastStanding),
    None,
];
/// Longer than a race of six laps, and than the keys of a practice take.
const TICKS: u32 = 9_000;
const PRACTICE_TICKS: u32 = 5_000;
/// The HD picture's size, and that of the original's beside it, for a 16:10 screen.
const HD: (u32, u32) = (1536, 800);
const ORIGINAL: (u32, u32) = (384, 200);
/// A car's picture is 40 of the original's pixels across, 160 of the HD picture's: with its middle
/// no nearer to an edge than this most of it shows.
const EDGE: f64 = 20.0;
/// And within so much of its middle its own colours are to be seen, but for so many frames on end at
/// most: the longest that a bridge or a roof hides it is 71 of them.
const NEAR: f64 = 80.0;
const HIDDEN: u32 = 150;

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

/// How long the parts of a frame took.
#[derive(Clone, Copy, Debug, Default)]
struct Took {
    ticks: Duration,
    picture: Duration,
    colours: Duration,
    at: u32,
}

impl Took {
    fn all(&self) -> Duration {
        self.ticks + self.picture + self.colours
    }

    /// `other`, if it was shorter.
    fn or(&mut self, other: &Took) {
        if other.all() < self.all() {
            *self = *other;
        }
    }
}

/// Shows a drive as the app does and looks at each frame.
#[derive(Default)]
struct Look {
    pictures: CarPictures,
    rgba: Vec<u8>,
    size: (u32, u32),
    ticks: Duration,
    /// The frames while the race moves, and the longest of the others.
    moving: Vec<Took>,
    standing: Took,
    /// The first of the player's car's own ten colours, and for how many frames on end now and at
    /// most none of them was to be seen where it is: in a tunnel, or under a bridge.
    ramp: u8,
    hidden: (u32, u32),
    /// The tick whose frame is kept, and where.
    shot: Option<(u32, PathBuf)>,
}

impl Look {
    /// The frame shown last into the file `path`.
    fn save(&self, path: &Path) {
        let pixels = self.rgba.as_chunks::<4>().0.iter();
        let picture = Rgb {
            width: self.size.0,
            height: self.size.1,
            pixels: pixels.flat_map(|&[r, g, b, _]| [r, g, b]).collect(),
        };
        if let Err(error) = picture.write_png(path) {
            eprintln!("warning: {error}");
        }
    }

    /// Whether the player's car, its middle at `x`, `y`, is in the picture `game` has painted.
    fn see_car(&mut self, game: &Game, [x, y]: [f64; 2], wrecked: bool) -> Result<(), String> {
        let left = game.track_view().map_or(0.0, |view| f64::from(view.left));
        let (right, bottom) = (f64::from(HD.0), f64::from(HD.1));
        let across = (left + EDGE..=right - EDGE).contains(&x);
        if !across || !(EDGE..=bottom - EDGE).contains(&y) {
            return Err(format!("the player's car is at {x:.0}, {y:.0}"));
        }
        let pixels = game.frame().pixels;
        let ramp = self.ramp..self.ramp + 10;
        let near = |at: f64, end: f64| (at - NEAR).max(0.0) as usize..(at + NEAR).min(end) as usize;
        let shows = near(y, bottom).any(|y| {
            let row = &pixels[y * HD.0 as usize..][near(x, right)];
            row.iter().any(|pixel| ramp.contains(pixel))
        });
        // A wreck is black.
        self.hidden.0 = if shows || wrecked {
            0
        } else {
            self.hidden.0 + 1
        };
        self.hidden.1 = self.hidden.1.max(self.hidden.0);
        if self.hidden.0 > HIDDEN {
            return Err(format!("nothing of the player's car for {HIDDEN} frames"));
        }
        Ok(())
    }
}

impl Viewer for Look {
    fn prepare(&mut self, game: &mut Game) {
        game.set_car_pictures(self.pictures.clone());
    }

    fn tick(&mut self, game: &mut Game) {
        let start = Instant::now();
        game.tick();
        self.ticks += start.elapsed();
    }

    fn show(&mut self, game: &mut Game, moment: &Moment) -> Result<Shown<'_>, String> {
        let start = Instant::now();
        game.draw_between(moment.fraction);
        let picture = start.elapsed();
        let frame = game.frame();
        self.size = (frame.width, frame.height);
        self.rgba
            .resize(self.size.0 as usize * self.size.1 as usize * 4, 0);
        let start = Instant::now();
        frame.write_rgba(&mut self.rgba);
        let took = Took {
            ticks: std::mem::take(&mut self.ticks),
            picture,
            colours: start.elapsed(),
            at: moment.tick,
        };
        if moment.moves {
            self.moving.push(took);
        } else if took.all() > self.standing.all() {
            self.standing = took;
        }
        if let Some((_, path)) = self.shot.take_if(|(tick, _)| *tick <= moment.tick) {
            self.save(&path);
        }
        let wanted = if moment.original { ORIGINAL } else { HD };
        if self.size != wanted {
            return Err(format!("a frame of {:?}, not {wanted:?}", self.size));
        }
        if let Some(car) = moment.car_in_hd(game) {
            self.see_car(game, car, moment.wrecked)?;
        }
        Ok(Shown {
            size: self.size,
            rgba: &self.rgba,
        })
    }
}

/// How a drive went, what was wrong with it, and its times.
#[derive(Clone, Default)]
struct Outcome {
    driven: Driven,
    fault: Option<String>,
    moving: Vec<Took>,
    standing: Took,
    hidden: u32,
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
        let mut look = Look {
            pictures: asked.car_pictures(),
            // The place on the grid is the first in a practice, and the last in a Quick Race.
            ramp: if drive.rules.is_some() { 45 } else { 15 },
            shot: asked.shot.zip(png("")),
            ..Look::default()
        };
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
        };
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
    println!("{faults} of {} drives with a fault", drives.len());
    Ok(ExitCode::from(u8::from(faults > 0)))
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
