//! DeadRally's own way for the opponents to drive (docs/design/2026-12-30-smart-opponents-design.md),
//! in the place of the original's (`super::ai`) when the player chose it. Like that one it only
//! decides the keys an opponent holds in a tick and how sharply it turns, never more sharply than
//! the original's may; the car, its engine, turbo, ammunition and mines are the same.
//!
//! An opponent follows a line round the track ([`line`]) as fast as its bends allow, moves aside
//! on it for what lies ahead, and fires only at what it would hit. How well it does all that is
//! its [`driver`]'s.

mod driver;
mod lane;
mod line;
mod weapons;

use crate::campaign::Rand;

use self::driver::Driver;
pub(super) use self::lane::Things;
use self::lane::{LANE_CHANGE, SIGHT};
pub(super) use self::line::Beside;
use self::line::{Line, STEP, TALL, Vector, dot, facing, left_of, towards};
use self::weapons::{MINE_WAIT, fires, followed};
use super::ai::wobbles;
use super::driving::{ACCELERATE, BRAKE, Car, FULL_BAR, Ground, LEFT, MINE, RIGHT, TURBO};
use super::guns::GUN;
use super::water::Water;

/// It steers for the line this far ahead, and so much further for each pixel a tick it goes.
const AIM: f64 = 16.0;
const AIM_FASTER: f64 = 9.0;
/// The nearest of the points ahead it steers for, the one it takes where a wall is before them all,
/// how much room its sides need on the way, and how far ahead a wall holds up its nose.
const NEAREST: usize = 2;
const OUT: usize = 3;
const WIDTH: [f64; 3] = [-8.0, 0.0, 8.0];
const NOSE: f64 = 24.0;
/// Further than this from the road's middle it looks for the road anew.
const LOST: f64 = 80.0;
/// Turned further off its way than this (the sine), it does not accelerate.
const ASTRAY: f64 = 0.7;
/// It brakes when this much faster than the bend ahead allows, and else only lets go.
const TOO_FAST: f64 = 1.03;
/// The fastest a car goes without the turbo, of its engine.
const USUAL: f64 = 0.78;
/// How far ahead a straight must go for the turbo.
const STRAIGHT: f64 = 150.0;
/// A rocket hurts the car, so it is for healthy ones.
const ROCKET_HEALTH: i32 = FULL_BAR / 2;
/// No faster than this share of its engine it stands; and after so many ticks of that, or a fifth
/// of them at a wall, it backs off for so many.
const STANDING: f64 = 0.06;
const HELD_UP: i32 = 10;
const BACK: i32 = 22;
/// Where there is no finish line to be first at, who has nobody on so much of the road ahead goes no
/// faster than this share of its engine, for the others to catch up.
const FAR: f64 = 400.0;
const WAITING: f64 = 0.55;

/// What a race's rules make an opponent do beyond driving well: to spend its turbo, on the last lap
/// or about to be knocked out; to lay a mine; and to stay with the others.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tactics {
    pub(super) all_out: bool,
    pub(super) lay_mine: bool,
    pub(super) together: bool,
}

/// An opponent under way.
#[derive(Clone, Debug)]
struct Under {
    driver: Driver,
    /// The line it drives at each of the track's points, off the road's middle, and how fast it
    /// may be there.
    way: Vec<f64>,
    fast: Vec<f64>,
    /// The point it is at, and how far beside its line it drives.
    at: usize,
    lane: f64,
    /// The turning it owes: it turns by whole ticks.
    turning: f64,
    /// Whether it had the turbo on in the last tick.
    turbo: bool,
    held_up: i32,
    back: i32,
    mine_wait: i32,
}

impl Under {
    fn new(driver: Driver, line: &Line, wet: bool, car: &Car) -> Under {
        let way = driver.way(line);
        Under::on_way(driver, way, (line, wet), car)
    }

    /// On a road that is `wet` or not.
    fn on_way(driver: Driver, way: Vec<f64>, (line, wet): (&Line, bool), car: &Car) -> Under {
        let fast = driver.speeds((line, wet), &way, car);
        let at = [f64::from(car.x), f64::from(car.y) * TALL];
        Under {
            driver,
            fast,
            at: line.nearest(at, 0, usize::MAX).0,
            lane: 0.0,
            way,
            turning: 0.0,
            turbo: false,
            held_up: 0,
            back: 0,
            mine_wait: 0,
        }
    }
}

/// How a car alone on the track is driven ([`Smart::alone`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// The share of the speed a bend allows that it is taken at.
    pub corners: f64,
    /// How far from the line with the widest bends (0) to the shortest (1) it drives.
    pub short: f64,
    /// Whether it goes over the strips that speed a car up.
    pub strips: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Smart {
    line: Line,
    /// On a wet road how far to either side of its middle it is dry, at each point.
    dry: Option<Vec<(f64, f64)>>,
    /// By place on the grid.
    opponents: Vec<Under>,
}

/// Where the car is in the cars' measure, and which way it goes: its slide taken in.
fn motion(car: &Car) -> (Vector, Vector) {
    let f = f64::from;
    let ahead = facing(car.angle);
    let right = left_of(ahead).map(|d| -d);
    let slide = f(car.slide) / 11.0;
    let speed = f(car.speed).max(0.5);
    let going = [0, 1].map(|k| ahead[k] * speed + right[k] * slide);
    ([f(car.x), f(car.y) * TALL], towards([0.0, 0.0], going).0)
}

/// The way round `track` from the `grid` (a place on it and the angle a car has there), in the
/// middle of the road: places a few pixels of the track's picture apart, the last before the first.
/// `None` where the guide does not lead round.
pub(super) fn course(
    track: &deadrally_gamedata::race::Track,
    grid: (f32, f32, f32),
) -> Option<Vec<[f64; 2]>> {
    let road = line::road(track, grid)?;
    Some(road.iter().map(|&[x, y]| [x, y / TALL]).collect())
}

impl Smart {
    /// The opponents of a race on `track` in their places on the grid; `None` where the guide does
    /// not lead round the track. They keep out of the puddles where there is `water`.
    pub(super) fn new(
        track: &deadrally_gamedata::race::Track,
        cars: &[Car],
        drivers: &[super::Driver],
        water: Option<&Water>,
        rand: &mut Rand,
    ) -> Option<Smart> {
        let first = cars.first()?;
        let line = Line::new(track, (first.x, first.y, first.angle), water)?;
        let dry: Option<Vec<_>> =
            water.map(|water| line.0.iter().map(|point| point.dry(water)).collect());
        let opponents = cars.iter().zip(drivers).map(|(car, driver)| {
            let driver = Driver::new(driver, rand.next());
            Under::new(driver, &line, water.is_some(), car)
        });
        let opponents = opponents.collect();
        Some(Smart {
            line,
            dry,
            opponents,
        })
    }

    /// The car in place `slot` is driven as well as this can, for the trials' player.
    pub(super) fn at_its_best(&mut self, slot: usize, car: &Car) {
        self.opponents[slot] = Under::new(Driver::best(), &self.line, self.dry.is_some(), car);
    }

    /// The car is alone on the track and driven for the best lap, as `hand` has it.
    pub(super) fn alone(&mut self, track: &deadrally_gamedata::race::Track, hand: Hand, car: &Car) {
        let way = self.line.alone(track, hand.short, hand.strips);
        let driver = Driver::alone(hand.corners);
        self.opponents[0] = Under::on_way(driver, way, (&self.line, false), car);
    }

    /// The keys of a simple driver, for the trials' player: along the road's middle with full
    /// steering or none, on the accelerator but in bends far too sharp for it.
    pub(super) fn plod(&mut self, car: &mut Car, slot: usize, tick: usize) {
        let me = &mut self.opponents[slot];
        let at = [f64::from(car.x), f64::from(car.y) * TALL];
        me.at = self.line.nearest(at, 0, usize::MAX).0;
        let speed = f64::from(car.speed);
        let aim = self.line.along(me.at, 22.0 + 13.0 * speed.max(0.0));
        let (to, _) = towards(at, self.line.place(aim, 0.0));
        let ahead = facing(car.angle);
        let sine = dot(to, left_of(ahead));
        let mut keys = ACCELERATE;
        if dot(to, ahead) < 0.57 && speed > 2.4 {
            keys = BRAKE;
        }
        if sine.abs() > 0.05 {
            keys |= if sine > 0.0 { LEFT } else { RIGHT };
        }
        car.turn = car.handling.steering;
        car.keys[tick] = keys;
    }

    /// The keys of the opponent in place `slot` in tick `tick` of the pass, and how sharply it
    /// turns.
    pub(super) fn steer(
        &mut self,
        cars: &mut [Car],
        slot: usize,
        tick: usize,
        (things, ground, tactics): (&Things, &Ground, Tactics),
        most_steering: f32,
    ) {
        let f = f64::from;
        let car = &cars[slot];
        let most = f(most_steering) * f(car.handling.steering);
        let speed = f(car.speed);
        let (at, going) = motion(car);
        self.opponents[slot].at = self.whereabouts(slot, at, ground);
        let wanted = self.lane(cars, slot, things);
        let waits = tactics.together && self.far_ahead(cars, slot);
        let me = &mut self.opponents[slot];
        let change = LANE_CHANGE.min(0.3 * speed.abs());
        me.lane += (wanted.lane - me.lane).clamp(-change, change);

        // The turn that takes it to where it steers for on an arc.
        let (to, far) = self.aim(slot, at, speed, ground);
        let sine = dot(to, left_of(going));
        let heading = Heading {
            astray: dot(to, going) < 0.0 || sine.abs() > ASTRAY,
            round: dot(to, going) < 0.0,
        };
        let turn = if heading.astray {
            most.copysign(sine)
        } else {
            (speed * 2.0 * sine / far.max(1.0) * 57.3).clamp(-most, most)
        };
        let me = &mut self.opponents[slot];
        me.turning = (me.turning + turn).clamp(-1.5 * most, 1.5 * most);
        let mut keys = 0;
        if me.turning.abs() >= most / 2.0 && (car.handling.engine > 0.0 || speed > 0.5) {
            keys |= if me.turning > 0.0 { LEFT } else { RIGHT };
            me.turning -= most.copysign(me.turning);
        }
        let fast = if waits {
            wanted.speed.min(WAITING * f(car.handling.engine))
        } else {
            wanted.speed
        };
        keys |= me.pedals(car, heading, fast, tactics.all_out);
        let at_wall = car.stuck > 0 && !clear(ground, at, facing(car.angle), NOSE, &WIDTH);
        me.come_free(car, at_wall);

        // The effect pick-up turns it as it does the original's.
        if wobbles(car.effect, 560, 60) {
            keys |= LEFT;
        }
        if wobbles(car.effect, 530, 30) {
            keys |= RIGHT;
        }
        if car.handling.weapons && fires(cars, slot, ground) {
            keys |= GUN;
        }
        if me.mine_wait > 0 {
            me.mine_wait -= 1;
        } else if keys & BRAKE == 0 && (tactics.lay_mine || followed(cars, slot)) {
            keys |= MINE;
            me.mine_wait = MINE_WAIT;
        }
        let car = &mut cars[slot];
        car.turn = most as f32;
        car.keys[tick] = keys;
    }

    /// Whether nobody still racing is on the next piece of the road before the opponent in place
    /// `slot`.
    fn far_ahead(&self, cars: &[Car], slot: usize) -> bool {
        let n = self.line.0.len();
        let from = self.opponents[slot].at;
        let mut others = cars
            .iter()
            .enumerate()
            .filter(|&(other, car)| other != slot && !car.finished && car.handling.damage > 0);
        others.all(|(_, car)| {
            let at = [f64::from(car.x), f64::from(car.y) * TALL];
            let there = self.line.nearest(at, 0, usize::MAX).0;
            (there + n - from) % n > (FAR / STEP) as usize
        })
    }

    /// The track's point the opponent in place `slot`, at `at`, is nearest to.
    fn whereabouts(&self, slot: usize, at: Vector, ground: &Ground) -> usize {
        let n = self.line.0.len();
        let me = &self.opponents[slot];
        let (near, far) = self.line.nearest(at, me.at + n - 6, 13);
        if far <= LOST * LOST && me.back != BACK {
            return near;
        }
        // Off the road, or held up: perhaps it is not where it takes itself to be, but on the other
        // side of a wall.
        let way = |i: &usize| towards(at, self.line.0[*i].at);
        let open = |i: &usize| {
            let (to, far) = way(i);
            far < SIGHT && clear(ground, at, to, far, &[0.0])
        };
        let seen = (0..n).filter(open);
        seen.min_by(|a, b| way(a).1.total_cmp(&way(b).1))
            .unwrap_or(near)
    }

    /// Where the opponent in place `slot`, at `at`, steers for: a place on its line ahead, the
    /// further the faster it goes, but nearer where a wall juts out before it; and how far that is.
    fn aim(&self, slot: usize, at: Vector, speed: f64, ground: &Ground) -> (Vector, f64) {
        let n = self.line.0.len();
        let me = &self.opponents[slot];
        let on_line = |ahead: usize| {
            let i = (me.at + ahead) % n;
            let point = &self.line.0[i];
            let off = (me.way[i] + me.lane).clamp(point.right, point.left);
            towards(at, self.line.place(i, off))
        };
        let reach = (AIM + AIM_FASTER * speed.max(0.0)) / STEP;
        let mut places = (NEAREST..=reach.round() as usize).rev().map(on_line);
        let open = places.find(|&(to, far)| clear(ground, at, to, far, &WIDTH));
        open.unwrap_or_else(|| {
            // Else out onto the road's middle.
            let i = (me.at + OUT) % n;
            let middle = (self.line.0[i].left + self.line.0[i].right) / 2.0;
            towards(at, self.line.place(i, middle))
        })
    }
}

/// Whether an opponent is turned too far off its way to accelerate, and whether it is turned round.
#[derive(Clone, Copy)]
struct Heading {
    astray: bool,
    round: bool,
}

impl Under {
    /// The accelerator, the brake and the turbo: as fast as the bends ahead allow, and no faster
    /// than `most` behind a car it cannot pass.
    fn pedals(&mut self, car: &Car, heading: Heading, most: f64, last_lap: bool) -> u32 {
        let n = self.fast.len();
        let speed = f64::from(car.speed);
        let engine = f64::from(car.handling.engine);
        let next = (self.at + 1 + (speed.max(0.0) / STEP) as usize) % n;
        let mistake = self.driver.mistake(car.lap, next);
        let allowed = self.fast[next].min(most) * mistake;
        let turbo = std::mem::take(&mut self.turbo);
        if self.back > 0 {
            self.back -= 1;
            return BRAKE;
        }
        if heading.astray && speed > 0.3 * engine {
            return BRAKE;
        }
        if heading.round {
            // Turned round almost where it stands.
            return if speed < 0.2 * engine { ACCELERATE } else { 0 };
        }
        if speed > allowed * TOO_FAST {
            return BRAKE;
        }
        // The turbo where the road ahead lets it run out.
        let above = |speed: f64| speed > 1.05 * engine;
        let mut ahead = (0..(STRAIGHT / STEP) as usize).map(|k| self.fast[(next + k) % n]);
        let kept = if last_lap { 0 } else { self.driver.kept };
        let kept = if turbo { kept } else { kept + FULL_BAR / 10 };
        let healthy = car.handling.rocket == 0 || car.handling.damage > ROCKET_HEALTH;
        self.turbo = speed < allowed
            && !heading.astray
            && above(allowed)
            && healthy
            && car.handling.turbo > kept
            && ahead.all(above);
        if self.turbo {
            ACCELERATE | TURBO
        } else if speed < allowed.min(self.driver.pace * USUAL * engine) {
            ACCELERATE
        } else {
            0
        }
    }

    /// Held up at a wall or a car it goes back for a while, and round to its line again.
    fn come_free(&mut self, car: &Car, at_wall: bool) {
        if self.held_up < 0 {
            // It has just been back: time to get going.
            self.held_up += i32::from(self.back == 0);
        } else if f64::from(car.speed).abs() > STANDING * f64::from(car.handling.engine) {
            self.held_up = 0;
        } else {
            self.held_up += if at_wall { 5 } else { 1 };
        }
        if self.held_up > HELD_UP {
            (self.held_up, self.back) = (-3 * HELD_UP, BACK);
        }
    }
}

/// Whether no wall is in the way from `at` as far as `far` along `to`, at each of `sides` of it.
fn clear(ground: &Ground, at: Vector, to: Vector, far: f64, sides: &[f64]) -> bool {
    let across = left_of(to);
    (1..=(far / STEP) as i32).all(|k| {
        let along = f64::from(k) * STEP;
        sides.iter().all(|side| {
            let place = [0, 1].map(|i| at[i] + to[i] * along + across[i] * side);
            ground.open(place[0], place[1] / TALL)
        })
    })
}
