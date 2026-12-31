//! `--bench3d`: how long the frames of a race take from above and in 3D, in the game's own loop, on
//! this computer as it is now. The practice on the first circuit by day, the computer at the wheel; a
//! while to warm up, then two laps from above, two in 3D by the `camera` of the config file
//! (tilted if that is from above), and so on in turns, since what else the computer does changes by the
//! minute. Nothing is kept in the config file. Then the numbers go to
//! stdout and the game ends. `--bench3d=race` does it in a Quick Race with DeadRally's own opponents, for
//! the numbers with four cars: the only one that shows in 3D so far, and without what is shot there.
//! With `-novsync` as well it is said how long presenting takes by itself.

use std::fmt::Write as _;
use std::time::Instant;

use deadrally_core::{Game, InputEvent, Key};
use deadrally_gamedata::{Camera, Sky};

use crate::race3d::Took;

/// So many ticks before it begins: the window has its size then, which the race's shape is by.
const SETTLED: u32 = 72;
/// So many ticks to warm up, and turns of each view after it, of so many laps.
const WARM_UP: u32 = 720;
const PRACTICE: (usize, i32) = (6, 2);
/// The same in a race of four cars, which has only so many laps.
const RACE: (usize, i32) = (4, 1);
/// It is over as well once the race has stood for so many ticks.
const BOX: u32 = 360;
/// After a change of view the first frames are left out: they are the change's.
const LEFT_OUT: u32 = 30;
/// A frame this long after the last one, in milliseconds, is late on a screen of 60 Hz.
const LATE: f64 = 17.5;

/// A frame's parts, in seconds; all but the last are the work.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub ticks: f64,
    /// The picture from above painted, or the world and the boards.
    pub painted: f64,
    /// Handing the scene to the chip; from above, turning the picture into colours.
    pub drawn: f64,
    /// The boards' colours, and to SDL.
    pub boards: f64,
    /// Waiting for the chip.
    pub waited: f64,
    /// The frame to SDL, in 3D back from the chip first.
    pub back: f64,
    pub laid: f64,
    /// With vsync mostly the wait for the screen.
    pub presented: f64,
}

const PARTS: [&str; 10] = [
    "ticks",
    "paint",
    "draw",
    "boards",
    "wait",
    "read+upload",
    "lay",
    "WORK",
    "present",
    "interval",
];

impl Frame {
    pub fn drew(&mut self, took: Took) {
        (self.drawn, self.boards) = (took.draw, took.boards);
        (self.waited, self.back) = (took.waited, took.back);
    }

    fn work(&self) -> f64 {
        self.ticks + self.painted + self.drawn + self.boards + self.waited + self.back + self.laid
    }
}

/// One of the two views' numbers, in milliseconds, by [`PARTS`].
type Numbers = [Vec<f64>; PARTS.len()];

pub struct Bench {
    /// Whether it is a race, and its turns and their laps.
    race: bool,
    /// The view in 3D.
    camera: Camera,
    plan: (usize, i32),
    /// Warming up, or in which turn, and the lap it began in.
    turn: Option<(usize, i32)>,
    racing: bool,
    ticks: u32,
    stood: u32,
    since_change: u32,
    numbers: [Numbers; 2],
    presented: Option<Instant>,
    /// Each turn's median and 95th percentile of the work, and what the computer was like.
    turns: Vec<String>,
    of_turn: Vec<f64>,
    computer: Vec<(f64, f64)>,
    looked: Instant,
}

fn press(game: &mut Game, key: Key) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
}

/// Goes from the game's start to the race, faster than it is played.
fn enter(game: &mut Game, race: bool) {
    let run = |game: &mut Game, ticks: u32| {
        let mut unheard = Vec::new();
        for _ in 0..ticks {
            game.tick();
            unheard.clear();
            game.take_audio(&mut unheard);
        }
    };
    press(game, Key::Escape);
    run(game, 200);
    let way: &[Key] = if race {
        game.set_smart_opponents(true);
        &[Key::Down, Key::Enter]
    } else {
        // The start menu's row above the opponents'.
        &[Key::Enter, Key::Up, Key::Up, Key::Up, Key::Enter]
    };
    for &key in way {
        press(game, key);
        run(game, 10);
    }
    run(game, 120);
    press(game, Key::Enter);
    for _ in 0..600 {
        run(game, 1);
        if game.is_racing() {
            break;
        }
    }
    game.drive_player();
}

/// The lap the player's car is in, by the race's trace.
fn lap(game: &Game) -> Option<i32> {
    let trace = game.race_trace()?;
    let car = trace.split(" | ").last()?;
    let mut words = car.split(' ').filter_map(|word| word.strip_prefix('l'));
    words.find_map(|lap| lap.parse().ok())
}

impl Bench {
    /// In the practice, or in a `race`, for this `camera`.
    pub fn new(race: bool, camera: Camera) -> Bench {
        Bench {
            race,
            camera: if camera.is_3d() {
                camera
            } else {
                Camera::Tilted
            },
            plan: if race { RACE } else { PRACTICE },
            turn: None,
            racing: false,
            ticks: 0,
            stood: 0,
            since_change: 0,
            numbers: Default::default(),
            presented: None,
            turns: Vec::new(),
            of_turn: Vec::new(),
            computer: Vec::new(),
            looked: Instant::now(),
        }
    }

    fn view(turn: usize) -> usize {
        turn % 2
    }

    /// `ticks` have gone by: which view is wanted now, and none once it is over.
    pub fn pass(&mut self, game: &mut Game, ticks: u32) -> Option<Camera> {
        self.ticks += ticks;
        if !self.racing {
            if self.ticks >= SETTLED {
                enter(game, self.race);
                (self.racing, self.ticks) = (true, 0);
            }
            return Some(self.camera);
        }
        if self.ticks < WARM_UP {
            // The chip gets ready meanwhile.
            return Some(self.camera);
        }
        let now = lap(game)?;
        // The box at a race's end stands for good.
        self.stood = if game.track_view().is_some() {
            0
        } else {
            self.stood + ticks
        };
        if self.stood > BOX {
            return None;
        }
        match self.turn {
            None => self.turn = Some((0, now)),
            Some((turn, began)) if now >= began + self.plan.1 => {
                self.end_turn(turn);
                if turn + 1 == self.plan.0 {
                    return None;
                }
                self.turn = Some((turn + 1, now));
            }
            Some(_) => {}
        }
        let mut picture = game.hd_picture();
        if picture.sky != Sky::Day {
            picture.sky = Sky::Day;
            game.set_hd_picture(picture);
        }
        let (turn, _) = self.turn?;
        Some([Camera::Above, self.camera][Self::view(turn)])
    }

    fn end_turn(&mut self, turn: usize) {
        let mut line = format!(
            "turn {} {:7}",
            turn + 1,
            ["above", self.camera.name()][Self::view(turn)]
        );
        let work = &mut self.of_turn;
        work.sort_by(f64::total_cmp);
        let _ = write!(
            line,
            " work p50 {:5.2} p95 {:5.2}",
            part(work, 0.5),
            part(work, 0.95)
        );
        let count = self.computer.len().max(1) as f64;
        let sum = |of: fn(&(f64, f64)) -> f64| self.computer.iter().map(of).sum::<f64>() / count;
        let _ = write!(
            line,
            "  load {:4.1}  {:4.0} MHz",
            sum(|c| c.0),
            sum(|c| c.1)
        );
        self.turns.push(line);
        self.of_turn.clear();
        self.computer.clear();
        self.since_change = 0;
        self.presented = None;
    }

    /// A frame has been presented, in 3D or not.
    pub fn add(&mut self, frame: Frame, in_3d: bool) {
        let now = Instant::now();
        let since = self.presented.replace(now).map(|before| now - before);
        self.since_change += 1;
        let Some((turn, _)) = self.turn else {
            return;
        };
        let view = Self::view(turn);
        if self.since_change < LEFT_OUT || in_3d != (view == 1) {
            return;
        }
        let parts = [
            frame.ticks,
            frame.painted,
            frame.drawn,
            frame.boards,
            frame.waited,
            frame.back,
            frame.laid,
            frame.work(),
            frame.presented,
        ];
        for (numbers, part) in self.numbers[view].iter_mut().zip(parts) {
            numbers.push(part * 1e3);
        }
        self.of_turn.push(frame.work() * 1e3);
        if let (Some(since), Some(numbers)) = (since, self.numbers[view].last_mut()) {
            numbers.push(since.as_secs_f64() * 1e3);
        }
        if self.looked.elapsed().as_secs() >= 1 {
            self.looked = now;
            self.computer.push(computer());
            // Reading that took its time.
            self.presented = None;
        }
    }

    pub fn report(&mut self) -> String {
        let mut report = String::new();
        for (name, numbers) in ["from above", self.camera.name()]
            .iter()
            .zip(&mut self.numbers)
        {
            let frames = numbers[0].len();
            let _ = writeln!(report, "\n{name}: {frames} frames, in ms");
            let _ = writeln!(report, "{:12}    p50    p95    p99    longest", "");
            for (part_name, numbers) in PARTS.iter().zip(numbers.iter_mut()) {
                numbers.sort_by(f64::total_cmp);
                let [p50, p95, p99, most] = [0.5, 0.95, 0.99, 1.0].map(|at| part(numbers, at));
                let _ = writeln!(
                    report,
                    "{part_name:12} {p50:6.2} {p95:6.2} {p99:6.2} {most:6.2}"
                );
            }
            let intervals = &numbers[PARTS.len() - 1];
            let late = intervals.iter().filter(|&&since| since > LATE).count();
            let share = 100.0 * late as f64 / intervals.len().max(1) as f64;
            let _ = writeln!(report, "later than {LATE} ms after the last: {share:.1} %");
        }
        let _ = writeln!(report, "\n{}", self.turns.join("\n"));
        report
    }
}

/// The number so far along the `sorted` ones, from 0 to 1.
fn part(sorted: &[f64], at: f64) -> f64 {
    let last = sorted.len().saturating_sub(1);
    let place = (last as f64 * at).round() as usize;
    sorted.get(place).copied().unwrap_or(0.0)
}

/// How much the computer has to do, and how fast its processors run, on Linux.
fn computer() -> (f64, f64) {
    let read = |path| std::fs::read_to_string(path).unwrap_or_default();
    let load = read("/proc/loadavg");
    let load = load.split(' ').next().and_then(|load| load.parse().ok());
    let cpus = read("/proc/cpuinfo");
    let speeds = cpus.lines().filter(|line| line.starts_with("cpu MHz"));
    let speeds = speeds.filter_map(|line| line.rsplit(' ').next()?.parse::<f64>().ok());
    // Those that sleep say nothing of how fast the game runs.
    let mut speeds: Vec<f64> = speeds.collect();
    speeds.sort_by(f64::total_cmp);
    (load.unwrap_or(0.0), part(&speeds, 0.75))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate stands on these: one rank off, and the longest frame would be the 99th percentile.
    #[test]
    fn the_percentiles_are_those_of_the_numbers() {
        let numbers: Vec<f64> = (0..=100).map(f64::from).collect();
        let parts = [0.0, 0.5, 0.95, 0.99, 1.0].map(|at| part(&numbers, at));
        assert_eq!(parts, [0.0, 50.0, 95.0, 99.0, 100.0]);
        assert_eq!(part(&[], 0.5), 0.0);
    }
}
