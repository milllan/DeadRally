//! `--bench3d`: how long the frames of a race take from above and in 3D, in the game's own loop, on
//! this computer as it is now. The practice on the first circuit by day, or, with `--bench3d-on 2 rain`, on
//! the circuit of its page 2 under that sky, the computer at the wheel; a
//! while to warm up, then two laps from above, two in 3D by the `camera` of the config file (tilted if
//! that is from above), and so on in turns, since what else the computer does changes by the minute. `--bench3d=race` measures a Quick Race against three armed
//! opponents instead, race after race, in turns of so many ticks. Nothing is kept in the config file. Then the numbers go to
//! stdout and the game ends. With `-novsync` as well it is said how long presenting takes by itself.

use std::fmt::Write as _;
use std::time::Instant;

use deadrally_core::{Game, InputEvent, Key};
use deadrally_gamedata::{Camera, Sky};

use crate::race3d::Took;

/// So many ticks before it begins: the window has its size then, which the race's shape is by.
const SETTLED: u32 = 72;
/// So many ticks to warm up, and turns of each view after it, of so many laps.
const WARM_UP: u32 = 720;
const TURNS: usize = 6;
const LAPS: i32 = 2;
/// A turn of a fight, in ticks, how many there are, and how long after its start a race is a fight.
const FIGHT: u32 = 860;
const FIGHTS: usize = 12;
const BEGUN: u32 = 500;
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

    /// All of it but what the screen takes.
    pub fn work(&self) -> f64 {
        self.ticks + self.painted + self.drawn + self.boards + self.waited + self.back + self.laid
    }
}

/// One of the two views' numbers, in milliseconds, by [`PARTS`].
type Numbers = [Vec<f64>; PARTS.len()];

pub struct Bench {
    /// The practice's page, from 1 up, and the sky over it.
    page: usize,
    sky: Sky,
    /// The view in 3D.
    camera: Camera,
    /// Warming up, or in which turn, and the lap it began in.
    turn: Option<(usize, i32)>,
    racing: bool,
    /// Whether it is a fight, and from which tick on the race under way counts.
    fight: bool,
    counts_from: u32,
    ticks: u32,
    since_change: u32,
    numbers: [Numbers; 2],
    presented: Option<Instant>,
    /// Each turn's median and 95th percentile of the work, and what the computer was like.
    turns: Vec<String>,
    of_turn: Vec<f64>,
    computer: Vec<(f64, f64)>,
    /// The rows of the last frame in 3D.
    rows: Option<u32>,
    looked: Instant,
}

fn press(game: &mut Game, key: Key) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
}

fn run(game: &mut Game, ticks: u32) {
    let mut unheard = Vec::new();
    for _ in 0..ticks {
        game.tick();
        unheard.clear();
        game.take_audio(&mut unheard);
    }
}

/// Goes from the game's start to a Quick Race, faster than it is played.
fn enter_fight(game: &mut Game) {
    press(game, Key::Escape);
    run(game, 200);
    game.set_smart_opponents(true);
    for (key, ticks) in [(Key::Down, 5), (Key::Enter, 60)] {
        press(game, key);
        run(game, ticks);
    }
    for _ in 0..3 {
        // A car with guns that is not the slowest.
        press(game, Key::Down);
        run(game, 3);
    }
    next_fight(game);
}

/// From the race's end or the page before it into the next one.
fn next_fight(game: &mut Game) {
    let mut left = game.is_racing();
    for _ in 0..200 {
        for pressed in [true, false] {
            let key = Key::Enter;
            game.input(InputEvent::Key { key, pressed });
            run(game, 4);
        }
        run(game, 60);
        left &= game.is_racing();
        if !left && game.is_racing() {
            return game.drive_player();
        }
    }
}

/// Whether the player's car is still in the race.
fn drives(game: &Game) -> bool {
    let trace = game.race_trace().unwrap_or_default();
    let of = |tag: &str| -> Option<i32> {
        let car = trace.split(" | ").last()?;
        let mut words = car.split(' ').filter_map(|word| word.strip_prefix(tag));
        words.find_map(|value| value.parse().ok())
    };
    of("dm").is_some_and(|left| left > 0) && of("f") == Some(0)
}

/// Goes from the game's start to the race, faster than it is played.
fn enter(game: &mut Game, page: usize) {
    press(game, Key::Escape);
    run(game, 200);
    // The start menu's row above the opponents'.
    for key in [Key::Enter, Key::Up, Key::Up, Key::Up, Key::Enter] {
        press(game, key);
        run(game, 10);
    }
    run(game, 120);
    for _ in 1..page {
        press(game, Key::Right);
        run(game, 2);
    }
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
    pub fn new(fight: bool, (page, sky): (usize, Sky), camera: Camera) -> Bench {
        Bench {
            page,
            sky,
            camera: if camera.is_3d() {
                camera
            } else {
                Camera::Tilted
            },
            turn: None,
            racing: false,
            fight,
            counts_from: 0,
            ticks: 0,
            since_change: 0,
            numbers: Default::default(),
            presented: None,
            turns: Vec::new(),
            of_turn: Vec::new(),
            computer: Vec::new(),
            rows: None,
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
                if self.fight {
                    enter_fight(game);
                    self.counts_from = BEGUN;
                } else {
                    enter(game, self.page);
                }
                (self.racing, self.ticks) = (true, 0);
            }
            return Some(self.camera);
        }
        if self.ticks < WARM_UP {
            // The chip gets ready meanwhile.
            return Some(self.camera);
        }
        if self.fight && !drives(game) {
            next_fight(game);
            self.counts_from = self.ticks + BEGUN;
            self.since_change = 0;
            self.presented = None;
        }
        // Of a fight the ticks count, of which there are always more.
        let (now, lasts, turns) = if self.fight {
            (self.ticks as i32, FIGHT as i32, FIGHTS)
        } else {
            (lap(game)?, LAPS, TURNS)
        };
        match self.turn {
            None => self.turn = Some((0, now)),
            Some((turn, began)) if now >= began + lasts => {
                self.end_turn(turn);
                if turn + 1 == turns {
                    return None;
                }
                self.turn = Some((turn + 1, now));
            }
            Some(_) => {}
        }
        let mut picture = game.hd_picture();
        if picture.sky != self.sky {
            picture.sky = self.sky;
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
        if let Some(rows) = self.rows.take() {
            let _ = write!(line, "  {rows} rows");
        }
        self.turns.push(line);
        self.of_turn.clear();
        self.computer.clear();
        self.since_change = 0;
        self.presented = None;
    }

    /// A frame has been presented, in 3D with so many rows or not.
    pub fn add(&mut self, frame: Frame, in_3d: Option<u32>) {
        let now = Instant::now();
        let since = self.presented.replace(now).map(|before| now - before);
        self.since_change += 1;
        let Some((turn, _)) = self.turn else {
            return;
        };
        let view = Self::view(turn);
        if self.ticks < self.counts_from
            || self.since_change < LEFT_OUT
            || in_3d.is_some() != (view == 1)
        {
            return;
        }
        self.rows = in_3d;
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
