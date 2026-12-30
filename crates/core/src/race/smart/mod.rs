//! DeadRally's own way for the opponents to drive (docs/design/2026-12-30-smart-opponents-design.md),
//! in the place of the original's (`super::ai`) when the player chose it. Like that one it only
//! decides the keys an opponent holds in a tick and how sharply it turns, never more sharply than
//! the original's may; the car, its engine, turbo, ammunition and mines are the same.
//!
//! An opponent follows a line round the track ([`line`]) as fast as its bends allow, moves aside
//! on it for what lies ahead, and fires only at what it would hit. How well it does all that is
//! its [`driver`]'s.

mod driver;
mod line;

use crate::campaign::Rand;

use self::driver::Driver;
use self::line::{Line, STEP, TALL, Vector, dot, facing, left_of, towards};
use super::ai::wobbles;
use super::driving::{ACCELERATE, BRAKE, Car, FULL_BAR, Ground, LEFT, MINE, RIGHT, TURBO};
use super::guns::GUN;

/// How far an opponent sees: no further than the player's view shows.
const SIGHT: f64 = 130.0;
/// It steers for the line this far ahead, and so much further for each pixel a tick it goes.
const AIM: f64 = 16.0;
const AIM_FASTER: f64 = 9.0;
/// The nearest point it steers for, and how much room its sides need on the way.
const NEAREST: usize = 2;
const NOSE: f64 = 24.0;
const OUT: usize = 3;
const WIDTH: [f64; 3] = [-8.0, 0.0, 8.0];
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
/// The lanes beside its line it chooses from, and how fast it changes between them.
const LANES: i32 = 4;
const LANE: f64 = 9.0;
const LANE_CHANGE: f64 = 0.9;
/// What is in the way within this much to either side: a car, a mine; and what is reached.
const CAR_WIDE: f64 = 24.0;
const MINE_WIDE: f64 = 17.0;
const PICKUP_WIDE: f64 = 9.0;
/// A car it closes in on counts this many ticks before it gets there.
const CLOSING: f64 = 70.0;
/// No faster than this share of its engine it stands; and after so many ticks of that, or a fifth
/// of them at a wall, it backs off for so many.
const STANDING: f64 = 0.06;
const HELD_UP: i32 = 10;
const BACK: i32 = 22;
/// The guns: how far they reach, how near the shot's line a car must be, and the walls looked for.
const SHOT: f64 = 125.0;
const SHOT_WIDE: f64 = 8.0;
/// A mine for a car this near behind and in line; and the ticks before the next.
const MINE_FROM: f64 = 30.0;
const MINE_TO: f64 = 90.0;
const MINE_WAIT: i32 = 250;

/// What lies on the track that the players' screens show: the mines, and the pick-ups with their
/// kinds (1 to 8).
pub(super) struct Things {
    pub(super) mines: Vec<(i32, i32)>,
    pub(super) pickups: Vec<(i32, [i32; 2])>,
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
    fn new(driver: Driver, line: &Line, car: &Car) -> Under {
        let way = driver.way(line);
        let fast = driver.speeds(line, &way, car);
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

#[derive(Clone, Debug)]
pub(super) struct Smart {
    line: Line,
    /// By place on the grid.
    opponents: Vec<Under>,
}

/// Something on the track as an opponent sees it: how far ahead of it along the road, how far to
/// the left of the road's middle, and how fast it goes along the road.
struct Seen {
    ahead: f64,
    off: f64,
    speed: f64,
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

impl Smart {
    /// The opponents of a race on `track` in their places on the grid; `None` where the guide does
    /// not lead round the track.
    pub(super) fn new(
        track: &deadrally_gamedata::race::Track,
        cars: &[Car],
        drivers: &[super::Driver],
        rand: &mut Rand,
    ) -> Option<Smart> {
        let first = cars.first()?;
        let line = Line::new(track, (first.x, first.y, first.angle))?;
        let opponents = cars.iter().zip(drivers).map(|(car, driver)| {
            let driver = Driver::new(driver, rand.next());
            Under::new(driver, &line, car)
        });
        let opponents = opponents.collect();
        Some(Smart { line, opponents })
    }

    /// The car in place `slot` is driven as well as this can, for the trials' player.
    pub(super) fn at_its_best(&mut self, slot: usize, car: &Car) {
        self.opponents[slot] = Under::new(Driver::best(), &self.line, car);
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
        (things, ground, last_lap): (&Things, &Ground, bool),
        most_steering: f32,
    ) {
        let f = f64::from;
        let n = self.line.0.len();
        let me = &mut self.opponents[slot];
        let car = &cars[slot];
        let most = f(most_steering) * f(car.handling.steering);
        let (at, going) = motion(car);
        let (near, far) = self.line.nearest(at, me.at + n - 6, 13);
        me.at = if far > LOST * LOST || me.back == BACK {
            // Off the road, or held up: perhaps it is not where it takes itself to be.
            let open = |i: &usize| {
                let (to, far) = towards(at, self.line.0[*i].at);
                clear(ground, at, to, far, &[0.0])
            };
            let far = |i: &usize| towards(at, self.line.0[*i].at).1;
            let seen = (0..n).filter(|i| far(i) < SIGHT && open(i));
            seen.min_by(|a, b| far(a).total_cmp(&far(b)))
                .unwrap_or(near)
        } else {
            near
        };
        let speed = f(car.speed);
        let engine = f(car.handling.engine);

        // The lane.
        let wanted = self.lane(cars, slot, things);
        let me = &mut self.opponents[slot];
        let change = LANE_CHANGE.min(0.3 * speed.abs());
        me.lane += (wanted.lane - me.lane).clamp(-change, change);

        // The place it steers for, nearer where a wall juts out before it, and the turn that takes
        // it there on an arc.
        let reach = AIM + AIM_FASTER * speed.max(0.0);
        let aim = |ahead: usize| {
            let i = (me.at + ahead) % n;
            let point = &self.line.0[i];
            let off = (me.way[i] + me.lane).clamp(point.right, point.left);
            towards(at, self.line.place(i, off))
        };
        let reach = (reach / STEP).round() as usize;
        let (to, far) = (NEAREST..=reach)
            .rev()
            .map(aim)
            .find(|&(to, far)| clear(ground, at, to, far, &WIDTH))
            .unwrap_or_else(|| {
                // Else out onto the road's middle.
                let i = (me.at + OUT) % n;
                let middle = (self.line.0[i].left + self.line.0[i].right) / 2.0;
                towards(at, self.line.place(i, middle))
            });
        let sine = dot(to, left_of(going));
        let astray = dot(to, going) < 0.0 || sine.abs() > ASTRAY;
        let turn = if astray {
            most.copysign(sine)
        } else {
            (speed * 2.0 * sine / far.max(1.0) * 57.3).clamp(-most, most)
        };
        me.turning = (me.turning + turn).clamp(-1.5 * most, 1.5 * most);
        let mut keys = 0;
        if me.turning.abs() >= most / 2.0 && (engine > 0.0 || speed > 0.5) {
            keys |= if me.turning > 0.0 { LEFT } else { RIGHT };
            me.turning -= most.copysign(me.turning);
        }

        // The speed: the bend's, less inside of its line, and behind who it cannot pass.
        let next = (me.at + 1 + (speed.max(0.0) / STEP) as usize) % n;
        let mistake = me.driver.mistake(car.lap, next);
        let allowed = me.fast[next].min(wanted.speed) * mistake;
        if me.back > 0 {
            me.back -= 1;
            keys |= BRAKE;
        } else if astray && speed > 0.3 * engine {
            keys |= BRAKE;
        } else if dot(to, going) < 0.0 {
            // Turned round almost where it stands.
            keys |= if speed < 0.2 * engine { ACCELERATE } else { 0 };
        } else if speed > allowed * TOO_FAST {
            keys |= BRAKE;
        } else if speed < allowed.min(me.driver.pace * USUAL * engine) {
            keys |= ACCELERATE;
        }
        // The turbo where the road ahead lets it run out.
        let straight =
            (0..(STRAIGHT / STEP) as usize).all(|k| me.fast[(next + k) % n] > 1.05 * engine);
        let kept = if last_lap { 0 } else { me.driver.kept };
        let sound = car.handling.rocket == 0 || car.handling.damage > ROCKET_HEALTH;
        if keys & BRAKE == 0
            && speed < allowed
            && !astray
            && straight
            && allowed > 1.05 * engine
            && sound
            && car.handling.turbo > if me.turbo { kept } else { kept + FULL_BAR / 10 }
        {
            keys |= ACCELERATE | TURBO;
        }
        me.turbo = keys & TURBO != 0;
        // Held up at a wall or a car: back, and round to the line again.
        let at_wall = car.stuck > 0 && !clear(ground, at, facing(car.angle), NOSE, &WIDTH);
        if me.held_up < 0 {
            // It has just been back: time to get going.
            me.held_up += i32::from(me.back == 0);
        } else if speed.abs() > STANDING * engine {
            me.held_up = 0;
        } else {
            me.held_up += if at_wall { 5 } else { 1 };
        }
        if me.held_up > HELD_UP {
            (me.held_up, me.back) = (-3 * HELD_UP, BACK);
        }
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
        } else if keys & BRAKE == 0 && followed(cars, slot) {
            keys |= MINE;
            me.mine_wait = MINE_WAIT;
        }
        let car = &mut cars[slot];
        car.turn = most as f32;
        car.keys[tick] = keys;
    }

    /// What car `other` or a thing at `at` (in the picture) is to the opponent in place `slot`,
    /// if it sees it.
    fn see(&self, slot: usize, from: Vector, (x, y): (f64, f64), speed: Vector) -> Option<Seen> {
        let at = [x, y * TALL];
        let d = [at[0] - from[0], at[1] - from[1]];
        if dot(d, d) > SIGHT * SIGHT {
            return None;
        }
        let n = self.line.0.len();
        let behind = (SIGHT / STEP) as usize / 2;
        let first = self.opponents[slot].at + n - behind;
        let (i, _) = self.line.nearest(at, first, 3 * behind);
        let point = &self.line.0[i];
        let along = left_of(point.across).map(|d| -d);
        let off = [at[0] - point.at[0], at[1] - point.at[1]];
        let points = (i + n - first % n) % n;
        Some(Seen {
            ahead: (points as f64 - behind as f64) * STEP + dot(off, along),
            off: dot(off, point.across),
            speed: dot(speed, along),
        })
    }

    /// The lane it had best drive in, and how fast it can there.
    fn lane(&self, cars: &[Car], slot: usize, things: &Things) -> Choice {
        let me = &self.opponents[slot];
        let car = &cars[slot];
        let (from, going) = motion(car);
        let speed = f64::from(car.speed);
        // Where its middle is from the point it is nearest to.
        let here = &self.line.0[me.at];
        let along = left_of(here.across).map(|d| -d);
        let own = dot([from[0] - here.at[0], from[1] - here.at[1]], along);
        let mine = speed * dot(going, along);
        // Everything in sight: how far, how wide, and how bad.
        let mut seen: Vec<(Seen, f64, f64, bool)> = Vec::new();
        for (_, car) in cars.iter().enumerate().filter(|&(other, _)| other != slot) {
            let (_, going) = motion(car);
            let speed = going.map(|d| d * f64::from(car.speed));
            let at = (f64::from(car.x), f64::from(car.y));
            if let Some(mut seen_car) = self.see(slot, from, at, speed) {
                seen_car.ahead -= own;
                let closing = mine - seen_car.speed;
                let gap = seen_car.ahead - 32.0;
                let soon = if gap <= 0.0 {
                    1.0
                } else if closing > 0.05 {
                    1.0 - gap / (closing * CLOSING)
                } else {
                    0.0
                };
                if seen_car.ahead > -30.0 && soon > 0.0 {
                    seen.push((seen_car, CAR_WIDE, 40.0 + 60.0 * soon, true));
                }
            }
        }
        for &(x, y) in &things.mines {
            if let Some(mut mine) = self.see(slot, from, (f64::from(x), f64::from(y)), [0.0; 2]) {
                mine.ahead -= own;
                if mine.ahead > 0.0 {
                    seen.push((mine, MINE_WIDE, 80.0, false));
                }
            }
        }
        for &(kind, [x, y]) in &things.pickups {
            let worth = me.driver.worth(kind, car);
            if worth != 0.0
                && let Some(mut thing) =
                    self.see(slot, from, (f64::from(x), f64::from(y)), [0.0; 2])
            {
                thing.ahead -= own;
                if thing.ahead > 0.0 {
                    let wide = if worth > 0.0 { PICKUP_WIDE } else { MINE_WIDE };
                    seen.push((thing, wide, -worth, false));
                }
            }
        }
        let mut best = Choice {
            lane: me.driver.lane,
            speed: f64::MAX,
        };
        let mut least = f64::MAX;
        for lane in -LANES..=LANES {
            let lane = f64::from(lane) * LANE + me.driver.lane;
            let mut cost = 0.25 * (lane - me.lane).abs() + 0.35 * (lane - me.driver.lane).abs();
            let mut fast = f64::MAX;
            for (seen, wide, bad, is_car) in &seen {
                let i = self.line.along(me.at, seen.ahead);
                let point = &self.line.0[i];
                let off = (me.way[i] + lane).clamp(point.right, point.left);
                let apart = (off - seen.off).abs();
                if apart < *wide {
                    cost += bad * (1.0 - 0.5 * apart / wide);
                    if *is_car && seen.ahead > 0.0 && seen.ahead < 45.0 && apart < 16.0 {
                        fast = fast.min(seen.speed.max(1.0));
                    }
                }
            }
            if cost < least {
                least = cost;
                best = Choice { lane, speed: fast };
            }
        }
        best
    }
}

struct Choice {
    lane: f64,
    speed: f64,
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

/// Whether a shot of the car in place `slot` would hit a car that still races, with no wall
/// before it.
fn fires(cars: &[Car], slot: usize, ground: &Ground) -> bool {
    let car = &cars[slot];
    let (at, _) = motion(car);
    let ahead = facing(car.angle);
    cars.iter().enumerate().any(|(other, target)| {
        if other == slot || target.finished || target.handling.damage <= 0 {
            return false;
        }
        let to = motion(target).0;
        let d = [to[0] - at[0], to[1] - at[1]];
        let far = dot(d, ahead);
        if !(15.0..SHOT).contains(&far) || dot(d, left_of(ahead)).abs() > SHOT_WIDE {
            return false;
        }
        clear(ground, at, ahead, far - STEP, &[0.0])
    })
}

/// Whether a car that still races is close behind the one in place `slot`, comes nearer and would
/// drive over what it drops.
fn followed(cars: &[Car], slot: usize) -> bool {
    let car = &cars[slot];
    let (at, _) = motion(car);
    let back = facing(car.angle).map(|d| -d);
    cars.iter().enumerate().any(|(other, behind)| {
        let (to, going) = motion(behind);
        let d = [to[0] - at[0], to[1] - at[1]];
        other != slot
            && !behind.finished
            && behind.handling.damage > 0
            && (MINE_FROM..MINE_TO).contains(&dot(d, back))
            && dot(d, left_of(back)).abs() < 12.0
            && dot(going, back) < -0.8
            && behind.speed >= car.speed
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::driving::Handling;
    use deadrally_gamedata::handling::Guns;

    const WIDTH: i32 = 400;

    /// A car at (`x`, `y`) facing up the picture.
    fn car(slot: usize, (x, y): (f32, f32)) -> Car {
        let handling = Handling {
            car: 0,
            engine: 2.5,
            engine_backup: 2.5,
            tires: 0.5,
            size: 9.0,
            steering: 2.5,
            damage: FULL_BAR,
            armour: 300,
            rocket: 0,
            weapons_bar: FULL_BAR,
            turbo: FULL_BAR,
            rocket_used: false,
            mines: 8,
            money: 0,
            weapons: true,
            guns: Guns::default(),
        };
        let mut car = Car::new((x, y, 0), slot, handling, 0);
        car.speed = 2.0;
        car
    }

    fn ground(mask: &[u8]) -> Ground<'_> {
        Ground {
            mask,
            width: WIDTH,
            height: WIDTH,
        }
    }

    /// Ammunition is for what a shot reaches: the original's opponents also fire past a car, into
    /// a wall and at wrecks.
    #[test]
    fn it_fires_only_at_what_it_would_hit() {
        let open = vec![15; (WIDTH * WIDTH) as usize];
        let fires_at = |place, mask: &[u8]| {
            let cars = [car(0, (200.0, 300.0)), car(1, place)];
            fires(&cars, 0, &ground(mask))
        };
        assert!(fires_at((202.0, 230.0), &open));
        assert!(!fires_at((220.0, 230.0), &open), "beside the shot");
        assert!(!fires_at((200.0, 180.0), &open), "out of reach");
        assert!(!fires_at((200.0, 360.0), &open), "behind");
        let mut wall = open.clone();
        wall[(260 * WIDTH) as usize..(270 * WIDTH) as usize].fill(0);
        assert!(!fires_at((202.0, 230.0), &wall), "a wall between");
        let mut cars = [car(0, (200.0, 300.0)), car(1, (202.0, 230.0))];
        cars[1].handling.damage = 0;
        assert!(!fires(&cars, 0, &ground(&open)), "a wreck");
    }

    /// A mine is for who is about to drive over it.
    #[test]
    fn a_mine_is_for_a_car_that_follows_close() {
        let followed_by = |place, speed| {
            let mut cars = [car(0, (200.0, 200.0)), car(1, place)];
            cars[1].speed = speed;
            followed(&cars, 0)
        };
        assert!(followed_by((203.0, 250.0), 2.2));
        assert!(!followed_by((203.0, 250.0), 1.0), "falling back");
        assert!(!followed_by((230.0, 250.0), 2.2), "on another line");
        assert!(!followed_by((203.0, 330.0), 2.2), "far behind");
    }
}
