//! How an opponent comes free again where a wall or another car holds it up.

use super::Smart;
use super::line::{TALL, Vector, towards};
use crate::race::driving::Car;

/// No faster than this share of its engine it stands; and after so many ticks of that, or a fifth
/// of them at a wall, it backs off for so many.
const STANDING: f64 = 0.06;
const HELD_UP: i32 = 10;
const BACK: i32 = 22;
/// Cars whose middles are nearer than this lean on each other. As long as they touch neither can
/// steer ([`Car::drive`]), so one that faces the wrong way stays there with its wheels turning, and
/// by its speed nothing holds it up. After so many ticks in which they kept touching, or twice as
/// many of a wreck, which it mostly gets past by itself, it goes back until it is clear of the other,
/// or for so many ticks; and then [`BACK`] more, for the room to turn.
const NEAR: f64 = 36.0;
const LEANING: i32 = 130;
const UNTIL_CLEAR: i32 = 90;
/// They do not touch in each tick, but again within so many.
const TOUCHED: i32 = 45;

/// How an opponent is held up now.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Free {
    /// The ticks it has stood, or below 0 those it still has to get going after it has been back.
    held_up: i32,
    /// The ticks it has faced the wrong way against another car, each twice, or a wreck, each once;
    /// and those it may still go back to be clear of it.
    leaning: i32,
    until_clear: i32,
    /// The ticks that a touch still counts.
    touched: i32,
    /// The ticks it still goes back.
    back: i32,
}

impl Free {
    /// A tick of its pedals: whether it goes back.
    pub(super) fn goes_back(&mut self) -> bool {
        let back = self.back > 0;
        self.back -= i32::from(back);
        back
    }

    /// Whether it has just begun to.
    pub(super) fn turns_back(&self) -> bool {
        self.back == BACK
    }

    /// After a tick: held up, `at_wall` or by a car, or `astray` where it leans on another as much as
    /// [`Smart::leans`] has it, it goes back for a while, and round to its line again.
    pub(super) fn pass(&mut self, car: &Car, at_wall: bool, (astray, leans): (bool, i32)) {
        if car.finished || car.handling.damage <= 0 {
            *self = Free::default();
            return;
        }
        if self.held_up < 0 {
            // It has just been back: time to get going.
            self.held_up += i32::from(self.back == 0);
        } else if f64::from(car.speed).abs() > STANDING * f64::from(car.handling.engine) {
            self.held_up = 0;
        } else {
            self.held_up += if at_wall { 5 } else { 1 };
        }
        self.touched = if car.knocks == [0, 0] {
            (self.touched - 1).max(0)
        } else {
            TOUCHED
        };
        if self.until_clear > 0 {
            self.until_clear = if leans > 0 { self.until_clear - 1 } else { 0 };
        } else if astray && leans > 0 && self.touched > 0 {
            self.leaning += leans;
            if self.leaning > 2 * LEANING {
                (self.leaning, self.until_clear) = (0, UNTIL_CLEAR);
            }
        } else {
            self.leaning = (self.leaning - 2).max(0);
        }
        if self.held_up > HELD_UP || self.until_clear > 0 {
            (self.held_up, self.back) = (-3 * HELD_UP, BACK);
        }
    }
}

impl Smart {
    /// How much the car in place `slot`, at `at`, leans on another: 2, or 1 on a wreck, which does not
    /// push; 0 if it leans on none. One that is already going back is left to it: did both, neither
    /// would get away.
    pub(super) fn leans(&self, cars: &[Car], slot: usize, at: Vector) -> i32 {
        let others = cars.iter().enumerate().filter(|&(other, car)| {
            let there = [f64::from(car.x), f64::from(car.y) * TALL];
            other != slot && car.out == 0 && towards(at, there).1 < NEAR
        });
        let much = others.map(|(other, car)| {
            let runs = car.handling.damage > 0 && !car.finished;
            match (runs, self.opponents[other].free.back) {
                (true, 0) => 2,
                (true, _) => 0,
                (false, _) => 1,
            }
        });
        much.max().unwrap_or(0)
    }
}
