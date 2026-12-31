//! Where beside its line a smart opponent drives: round the cars and mines ahead of it, and over a
//! pick-up it can use.

use super::line::{STEP, TALL, Vector, dot, left_of};
use super::{Smart, Under, motion};
use crate::race::driving::Car;

/// How far an opponent sees: no further than the player's view shows.
pub(super) const SIGHT: f64 = 120.0;
/// The lanes beside its line it chooses from, and how fast it changes between them.
const LANES: i32 = 4;
const LANE: f64 = 9.0;
pub(super) const LANE_CHANGE: f64 = 0.9;
/// How far to either side a car is in the way, and a mine; and a pick-up is reached.
const CAR_WIDE: f64 = 24.0;
const MINE_WIDE: f64 = 17.0;
const PICKUP_WIDE: f64 = 9.0;
/// How bad it is to have a wheel in a puddle on all of the points ahead that are looked at, and how
/// many those are.
const PUDDLES: f64 = 35.0;
const LOOKS: usize = 11;
/// A car it closes in on counts this many ticks before it gets there.
const CLOSING: f64 = 70.0;

/// What lies on the track that the players' screens show: the mines, and the pick-ups with their
/// kinds (1 to 8).
pub(in crate::race) struct Things {
    pub(in crate::race) mines: Vec<(i32, i32)>,
    pub(in crate::race) pickups: Vec<(i32, [i32; 2])>,
}

/// Something on the track as an opponent sees it: how far ahead of it along the road, how far to
/// the left of the road's middle, and how fast it goes along the road.
struct Seen {
    ahead: f64,
    off: f64,
    speed: f64,
}

/// What a lane had better miss, or meet: how far to either side of its middle that counts, how bad
/// it is (below 0 good), and whether it is a car, to be followed when there is no way round.
struct Thing {
    seen: Seen,
    wide: f64,
    bad: f64,
    car: bool,
}

/// The lane it had best drive in, and how fast it can there.
pub(super) struct Choice {
    pub(super) lane: f64,
    pub(super) speed: f64,
}

impl Smart {
    /// What a thing at (`x`, `y`) of the picture that goes at `speed` is to the opponent in place
    /// `slot`, if that one, at `from`, sees it.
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

    /// The share of the next piece of the road on which `me` would have a wheel in a puddle in this
    /// `lane`: none on a dry one.
    fn wet_share(&self, me: &Under, lane: f64) -> f64 {
        let Some(dry) = &self.dry else {
            return 0.0;
        };
        let n = self.line.0.len();
        let is_wet = |ahead: &usize| {
            let i = (me.at + ahead) % n;
            let point = &self.line.0[i];
            let off = (me.way[i] + lane).clamp(point.right, point.left);
            off > dry[i].0 || off < dry[i].1
        };
        (1..=LOOKS).filter(is_wet).count() as f64 / LOOKS as f64
    }

    /// The lane it had best drive in, and how fast it can there.
    pub(super) fn lane(&self, cars: &[Car], slot: usize, things: &Things) -> Choice {
        let me = &self.opponents[slot];
        let car = &cars[slot];
        let (from, going) = motion(car);
        let speed = f64::from(car.speed);
        // Where its middle is from the point it is nearest to.
        let here = &self.line.0[me.at];
        let along = left_of(here.across).map(|d| -d);
        let own = dot([from[0] - here.at[0], from[1] - here.at[1]], along);
        let mine = speed * dot(going, along);
        let mut around: Vec<Thing> = Vec::new();
        let others = cars.iter().enumerate();
        for (_, car) in others.filter(|&(other, car)| other != slot && car.out == 0) {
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
                    around.push(Thing {
                        seen: seen_car,
                        wide: CAR_WIDE,
                        bad: 40.0 + 60.0 * soon,
                        car: true,
                    });
                }
            }
        }
        let mines = things.mines.iter().map(|&at| (at, MINE_WIDE, 80.0));
        let pickups = things.pickups.iter().map(|&(kind, [x, y])| {
            let worth = me.driver.worth(kind, car);
            let wide = if worth > 0.0 { PICKUP_WIDE } else { MINE_WIDE };
            ((x, y), wide, -worth)
        });
        for ((x, y), wide, bad) in mines.chain(pickups).filter(|&(.., bad)| bad != 0.0) {
            let at = (f64::from(x), f64::from(y));
            if let Some(mut seen) = self.see(slot, from, at, [0.0; 2]) {
                seen.ahead -= own;
                if seen.ahead > 0.0 {
                    around.push(Thing {
                        seen,
                        wide,
                        bad,
                        car: false,
                    });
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
            cost += PUDDLES * self.wet_share(me, lane);
            let mut fast = f64::MAX;
            for thing in &around {
                let seen = &thing.seen;
                let i = self.line.along(me.at, seen.ahead);
                let point = &self.line.0[i];
                let off = (me.way[i] + lane).clamp(point.right, point.left);
                let apart = (off - seen.off).abs();
                if apart < thing.wide {
                    cost += thing.bad * (1.0 - 0.5 * apart / thing.wide);
                    if thing.car && seen.ahead > 0.0 && seen.ahead < 45.0 && apart < 16.0 {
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
