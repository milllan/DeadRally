//! `monkey`: a real HD game with all of DeadRally's settings on, played by a machine that presses
//! keys from a seed, faster than real time (docs/design/2026-12-31-monkey-design.md). The same seed
//! gives the same run. What panics or breaks a rule ([`rules`]) is told with its seed, its tick and
//! the shortest list of acts that still does it, which `--keys` plays again.

mod act;
mod campaigns;
mod eye;
mod hand;
mod host;
mod picture;
mod rules;

use std::backtrace::Backtrace;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::car_pictures::CarPictures;

use self::act::{Act, Timed};
pub use self::eye::{Eye, Look, Opens};
use self::hand::Hand;
pub use self::host::Tally;
use self::host::{Host, Way, World};
use self::picture::Picture;

/// How long each run is by itself: a quarter of an hour of the game's time.
const TICKS: u32 = 60_000;
/// Every so many runs one is played again with its races without HD, and another one with nobody
/// helping with the pictures.
const AGAIN_EVERY: u32 = 4;
/// So long a list is made shorter at most, and so many of one fault.
const SHORTENING: Duration = Duration::from_secs(600);
const SHORTENED: u32 = 1;
/// So many of the last screens are told with a fault.
const SCREENS: usize = 40;
/// A tick takes no longer, however busy the machine is: a run that stands so long hangs.
const HANGS: Duration = Duration::from_secs(240);

/// Whether the run of `seed` is one of those without HD.
fn is_without_hd(seed: u32) -> bool {
    seed.is_multiple_of(AGAIN_EVERY)
}

/// Or of those alone.
fn is_alone(seed: u32) -> bool {
    seed % AGAIN_EVERY == AGAIN_EVERY / 2
}

/// Whether its hand is a calm one, as in every third run.
fn is_calm(seed: u32) -> bool {
    seed.is_multiple_of(3)
}

/// The monkey's random numbers (SplitMix64), which are no part of the game's.
struct Chance(u64);

impl Chance {
    fn new(seed: u64) -> Chance {
        Chance(seed)
    }

    /// One of 0 to `count` - 1.
    fn below(&mut self, count: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % u64::from(count.max(1))) as u32
    }
}

/// A rule broken, or the place of a panic, by which two are the same fault; and what it said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    rule: String,
    told: String,
}

impl Fault {
    pub fn new(rule: impl Into<String>, told: &str) -> Fault {
        Fault {
            rule: rule.into(),
            told: told.to_owned(),
        }
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.rule, self.told)
    }
}

thread_local! {
    /// Where and with what words this thread has just panicked.
    static PANIC: RefCell<Option<Fault>> = const { RefCell::new(None) };
}

/// Panics are kept for the report and not printed.
fn catch_panics() {
    std::panic::set_hook(Box::new(|info| {
        let at = info.location().map(ToString::to_string).unwrap_or_default();
        let words = info.payload();
        let words = words
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| words.downcast_ref::<&str>().copied());
        let place = at.rsplit_once(':').map_or(at.as_str(), |(line, _)| line);
        // In the standard library: the game's function that called it.
        let place = if place.starts_with("/rustc") {
            let trace = Backtrace::force_capture().to_string();
            let mut lines = trace.lines().map(str::trim);
            lines
                .find(|line| line.contains(": deadrally_core::"))
                .map_or(place, |line| line)
                .to_owned()
        } else {
            place.to_owned()
        };
        let fault = Fault::new(format!("panic at {place}"), words.unwrap_or_default());
        PANIC.with_borrow_mut(|panic| *panic = Some(fault));
    }));
}

/// A run from its start to its last tick, or to its fault and the tick of that.
#[derive(Default)]
struct Run {
    acts: Vec<Timed>,
    fault: Option<(u32, Fault)>,
    began: Vec<u32>,
    trail: Vec<u64>,
    pictures: Vec<Picture>,
    /// The race and the campaign after its last tick.
    last: [String; 2],
    screens: Vec<(u32, String)>,
    tally: Tally,
}

/// Plays `ticks` ticks of `seed`: these acts, or without any what its hand does. `beats` counts the
/// ticks, for who waits for them.
fn play(
    world: &World,
    seed: u32,
    acts: Option<&[Timed]>,
    (ticks, way): (u32, Way),
    beats: &AtomicU64,
) -> Run {
    let done = Cell::new(0);
    let mut played = Vec::new();
    let kept = &mut played;
    let run = catch_unwind(AssertUnwindSafe(|| {
        let mut host = Host::new(world, seed, way);
        let mut hand = Hand::new(seed, world.eyes.is_some());
        let mut next = acts.unwrap_or_default().iter().peekable();
        let mut fault = None;
        while fault.is_none() && host.tick < ticks {
            let tick = host.tick;
            done.set(tick);
            beats.fetch_add(1, Ordering::Relaxed);
            let mut now: Vec<Act> = Vec::new();
            if acts.is_none() {
                now = hand.acts(&host);
            }
            while let Some(timed) = next.next_if(|timed| timed.tick <= tick) {
                now.push(timed.act);
            }
            kept.extend(now.iter().map(|&act| Timed { tick, act }));
            let mut result = Ok(());
            for act in now {
                result = result.and_then(|()| host.apply(act));
            }
            fault = result.and_then(|()| host.tick()).err();
        }
        host.keep_tally();
        Run {
            fault: fault.map(|fault| (host.tick, fault)),
            last: [host.game.race_trace(), host.game.campaign_trace()]
                .map(Option::unwrap_or_default),
            screens: host.screens,
            began: host.began,
            trail: host.trail,
            pictures: host.pictures,
            tally: host.tally,
            ..Run::default()
        }
    }));
    let mut run = run.unwrap_or_else(|_| Run {
        fault: PANIC.take().map(|fault| (done.get(), fault)),
        ..Run::default()
    });
    run.acts = played;
    run
}

/// The first tick in which the run is another with its races without HD, or its pictures are others
/// without help, if it is one of those played again and there is one.
fn another_way(world: &World, seed: u32, run: &Run, beats: &AtomicU64) -> Option<(u32, Fault)> {
    let rough = run.pictures.iter().filter(|one| one.is_rough());
    let rough = rough.map(|one| one.frame).collect();
    let (way, rule) = if is_without_hd(seed) {
        (Way::WithoutHd(run.began.clone()), "another race without HD")
    } else if is_alone(seed) {
        (Way::Alone(rough), "another picture without help")
    } else if world.eyes.is_some() {
        (Way::FromAbove(rough), "another game without the 3D view")
    } else {
        return None;
    };
    let run_to = |ticks: u32, way: Way| play(world, seed, Some(&run.acts), (ticks, way), beats);
    let ticks = run.trail.len();
    let other = run_to(ticks as u32, way.clone());
    // The other has one in every frame, this one not in those in 3D.
    let mut others = other.pictures.iter();
    // Without HD all of them are others.
    let compared = if matches!(way, Way::WithoutHd(_)) {
        &[][..]
    } else {
        &run.pictures
    };
    let another = compared.iter().find(|one| {
        let other = others.find(|other| other.frame == one.frame);
        !other.is_some_and(|other| one.is_like(other))
    });
    if let Some(one) = another {
        let rule = format!("{rule}: its picture from above");
        return Some((one.tick, Fault::new(rule, "")));
    }
    let mut both = run.trail.iter().zip(&other.trail);
    let parts = both.position(|(one, other)| one != other);
    let ends = Some(other.trail.len()).filter(|&at| at < ticks);
    // One in the frames after its last tick leaves the trails alike.
    let breaks = || other.fault.as_ref().map(|&(at, _)| at);
    let tick = parts.or(ends).map(|at| at as u32).or_else(breaks)?;
    let told = if let Some((_, fault)) = &other.fault {
        format!("{fault:?}")
    } else {
        let (one, other) = (run_to(tick + 1, Way::AsTheApp), run_to(tick + 1, way));
        let both = one.last.iter().zip(&other.last);
        let both = both.filter(|(one, other)| one != other);
        both.map(|(one, other)| rules::difference(one, other))
            .collect::<Vec<_>>()
            .join("\n")
    };
    Some((tick, Fault::new(rule, &told)))
}

/// What comes of `acts`, played the other way too where the seed is one of those.
fn fault_of(
    world: &World,
    seed: u32,
    (acts, ticks): (&[Timed], u32),
    beats: &AtomicU64,
) -> Option<(u32, Fault)> {
    let run = play(world, seed, Some(acts), (ticks, Way::AsTheApp), beats);
    if run.fault.is_none() {
        return another_way(world, seed, &run, beats);
    }
    run.fault
}

/// The shortest list found that still has the same `fault`, and its tick there: some acts left out,
/// then less time between the others.
fn shorten(
    world: &World,
    seed: u32,
    (mut acts, mut tick, fault): (Vec<Timed>, u32, &Fault),
    beats: &AtomicU64,
) -> (Vec<Timed>, u32) {
    let start = Instant::now();
    let mut keep = |acts: &mut Vec<Timed>, fewer: Vec<Timed>| {
        let found = fault_of(world, seed, (&fewer, tick + 2), beats);
        let same = found.filter(|(_, found)| found.rule == fault.rule);
        same.map(|(at, _)| (*acts, tick) = (fewer, at)).is_some()
    };
    let kinds: [fn(&Act) -> bool; 5] = [
        |act| matches!(act, Act::Frame(_)),
        |act| matches!(act, Act::Pad { .. } | Act::Away(_)),
        |act| matches!(act, Act::Window(..) | Act::Day(_)),
        |act| matches!(act, Act::Start { .. }),
        |act| matches!(act, Act::Home),
    ];
    for kind in kinds {
        let mut fewer = acts.clone();
        fewer.retain(|timed| !kind(&timed.act));
        if fewer.len() < acts.len() {
            keep(&mut acts, fewer);
        }
    }
    let mut part = acts.len().div_ceil(2);
    while part > 0 && start.elapsed() < SHORTENING {
        let (mut from, mut shorter) = (0, false);
        while from < acts.len() && start.elapsed() < SHORTENING {
            let mut fewer = acts.clone();
            fewer.drain(from..(from + part).min(acts.len()));
            if keep(&mut acts, fewer) {
                shorter = true;
            } else {
                from += part;
            }
        }
        if !(shorter && part == 1) {
            part /= 2;
        }
    }
    for at in 0..acts.len() {
        let before = at.checked_sub(1).map_or(0, |before| acts[before].tick);
        let mut gap = (acts[at].tick - before) / 2;
        while gap > 8 && start.elapsed() < 2 * SHORTENING {
            let mut sooner = acts.clone();
            for timed in &mut sooner[at..] {
                timed.tick -= gap;
            }
            if !keep(&mut acts, sooner) {
                gap /= 2;
            }
            gap = gap.min(acts[at].tick - before);
        }
    }
    (acts, tick)
}

struct Monkey {
    data: Option<PathBuf>,
    pictures: Option<PathBuf>,
    seed: u32,
    seeds: u32,
    ticks: u32,
    minutes: Option<u64>,
    jobs: usize,
    keys: Option<PathBuf>,
    out: PathBuf,
}

fn parse(args: &[OsString]) -> Result<Monkey, String> {
    let mut monkey = Monkey {
        data: None,
        pictures: None,
        seed: 1,
        seeds: 1,
        ticks: TICKS,
        minutes: None,
        jobs: 1,
        keys: None,
        out: PathBuf::from("captures/monkey"),
    };
    let mut args = args.iter();
    while let Some(name) = args.next() {
        let name = name.to_string_lossy();
        let value = args.next().ok_or(format!("{name} needs a value"))?;
        let text = value.to_string_lossy();
        let number = || {
            let number = text.parse::<u32>().ok().filter(|&number| number > 0);
            number.ok_or(format!("{name}: not a number: {text}"))
        };
        match &*name {
            "--data" => monkey.data = Some(value.into()),
            "--hd-pictures" => monkey.pictures = Some(value.into()),
            "--seed" => monkey.seed = number()?,
            "--seeds" => monkey.seeds = number()?,
            "--ticks" => monkey.ticks = number()?,
            "--minutes" => monkey.minutes = Some(number()?.into()),
            "--jobs" => monkey.jobs = number()? as usize,
            "--keys" => monkey.keys = Some(value.into()),
            "--out" => monkey.out = value.into(),
            _ => return Err(format!("monkey has no option {name}")),
        }
    }
    Ok(monkey)
}

/// `acts` as a file for `--keys`, the fault and the last `screens` before it above them.
fn list(
    seed: u32,
    (tick, fault): (u32, &Fault),
    acts: &[Timed],
    screens: &[(u32, String)],
) -> String {
    let mut text = format!("# seed {seed}, tick {tick}: {}\n", fault.rule);
    for line in fault.told.lines() {
        text += &format!("# {line}\n");
    }
    for (since, screen) in &screens[screens.len().saturating_sub(SCREENS)..] {
        text += &format!("# {since} {screen}\n");
    }
    for timed in acts {
        text += &format!("{timed}\n");
    }
    text
}

fn read_list(path: &Path) -> Result<Vec<Timed>, String> {
    let text = std::fs::read_to_string(path);
    let text = text.map_err(|error| format!("{}: {error}", path.display()))?;
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    lines.map(str::parse).collect()
}

/// What all workers share.
struct Work<'a> {
    world: &'a World,
    monkey: &'a Monkey,
    start: Instant,
    next: AtomicU32,
    /// Each fault by its rule: how often it came, and its seeds.
    faults: Mutex<BTreeMap<String, Vec<u32>>>,
    tally: Mutex<Tally>,
}

impl Work<'_> {
    /// The next seed, while there are some and there is time.
    fn seed(&self) -> Option<u32> {
        let at = self.next.fetch_add(1, Ordering::Relaxed);
        let goes_on = match self.monkey.minutes {
            Some(minutes) => self.start.elapsed() < Duration::from_secs(60 * minutes),
            None => at < self.monkey.seeds,
        };
        goes_on.then(|| self.monkey.seed.wrapping_add(at))
    }

    fn run(&self, seed: u32, beats: &AtomicU64) -> Result<(), String> {
        let whole = (self.monkey.ticks, Way::AsTheApp);
        let mut run = play(self.world, seed, None, whole, beats);
        let again = run.fault.is_none();
        if again {
            run.fault = another_way(self.world, seed, &run, beats);
        }
        {
            let mut tally = self.tally.lock().expect("no worker panics");
            for (what, count) in std::mem::take(&mut run.tally) {
                let all = tally.entry(what.clone()).or_default();
                *all = if what.starts_with("longest") {
                    count.max(*all)
                } else {
                    *all + count
                };
            }
            *tally.entry("runs".into()).or_default() += 1;
            *tally.entry("ticks".into()).or_default() += run.trail.len() as u64;
            *tally.entry("runs without HD too".into()).or_default() +=
                u64::from(again && is_without_hd(seed));
            *tally.entry("runs without help too".into()).or_default() +=
                u64::from(again && is_alone(seed));
        }
        let Some((tick, fault)) = run.fault else {
            return Ok(());
        };
        let count = {
            let mut faults = self.faults.lock().expect("no worker panics");
            let seeds = faults.entry(fault.rule.clone()).or_default();
            seeds.push(seed);
            seeds.len() as u32
        };
        println!("seed {seed}, tick {tick}: {}: {}", fault.rule, fault.told);
        if count > SHORTENED {
            return Ok(());
        }
        let all = run.acts.len();
        let found = (run.acts, tick, &fault);
        let (acts, tick) = shorten(self.world, seed, found, beats);
        println!("seed {seed}: {} of {all} acts still do it", acts.len());
        let path = self.monkey.out.join(format!("seed-{seed}.keys"));
        let before = play(self.world, seed, Some(&acts), (tick, Way::AsTheApp), beats);
        let text = list(seed, (tick, &fault), &acts, &before.screens);
        std::fs::create_dir_all(&self.monkey.out)
            .and_then(|()| std::fs::write(&path, text))
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Waits until all are `done`; a worker whose ticks stand still will never be.
    fn watch(&self, beats: &[(AtomicU32, AtomicU64)], done: &AtomicBool) {
        let mut last = vec![(0, Instant::now()); beats.len()];
        while !done.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(200));
            for ((seed, beats), (before, since)) in beats.iter().zip(&mut last) {
                let (seed, now) = (seed.load(Ordering::Relaxed), beats.load(Ordering::Relaxed));
                if now != *before || seed == 0 {
                    (*before, *since) = (now, Instant::now());
                } else if since.elapsed() > HANGS {
                    println!("seed {seed} hangs");
                    std::process::exit(1);
                }
            }
        }
    }
}

/// The command. With `eyes` the races are shown by those too, and V steps through their views.
///
/// # Errors
///
/// What is wrong with `args`, or with the game's data.
pub fn main(args: &[OsString], eyes: Option<Opens>) -> Result<ExitCode, String> {
    let monkey = parse(args)?;
    let validation = crate::locate_data(monkey.data.as_deref())?.validation;
    Assets::load(&validation).map_err(|error| error.to_string())?;
    let pictures = monkey.pictures.as_deref().map(CarPictures::load);
    let (pictures, warnings) = pictures.unwrap_or_default();
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
    let world = World {
        validation,
        pictures,
        eyes,
    };
    catch_panics();
    if let Some(path) = &monkey.keys {
        let acts = read_list(path)?;
        let ticks = monkey.ticks;
        let beats = AtomicU64::new(0);
        let fault = fault_of(&world, monkey.seed, (&acts, ticks), &beats);
        let Some((tick, fault)) = fault else {
            println!("no fault in {ticks} ticks");
            return Ok(ExitCode::SUCCESS);
        };
        println!("tick {tick}: {}: {}", fault.rule, fault.told);
        return Ok(ExitCode::FAILURE);
    }
    let work = Work {
        world: &world,
        monkey: &monkey,
        start: Instant::now(),
        next: AtomicU32::new(0),
        faults: Mutex::default(),
        tally: Mutex::default(),
    };
    let beats: Vec<_> = (0..monkey.jobs).map(|_| Default::default()).collect();
    let done = AtomicBool::new(false);
    let worked = std::thread::scope(|scope| {
        let workers: Vec<_> = beats
            .iter()
            .map(|(now, beats): &(AtomicU32, AtomicU64)| {
                let work = &work;
                scope.spawn(move || {
                    let mut result = Ok(());
                    while let Some(seed) = work.seed().filter(|_| result.is_ok()) {
                        now.store(seed, Ordering::Relaxed);
                        result = work.run(seed, beats);
                    }
                    now.store(0, Ordering::Relaxed);
                    result
                })
            })
            .collect();
        scope.spawn(|| work.watch(&beats, &done));
        let results = workers.into_iter().map(|worker| {
            let result = worker.join();
            result.unwrap_or_else(|_| Err("the monkey itself has a fault".into()))
        });
        let results: Vec<_> = results.collect();
        done.store(true, Ordering::Relaxed);
        results.into_iter().collect::<Result<(), String>>()
    });
    worked?;
    for (what, count) in work.tally.lock().expect("no worker panics").iter() {
        println!("{count:>12}  {what}");
    }
    let faults = work.faults.lock().expect("no worker panics");
    for (rule, seeds) in faults.iter() {
        println!("{:>12}  {rule}: seeds {seeds:?}", seeds.len());
    }
    Ok(if faults.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
