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
/// by its speed nothing holds it up. After so many ticks it goes back until it is clear of the other,
/// but for no more than so many.
const NEAR: f64 = 36.0;
const LEANING: i32 = 130;
const UNTIL_CLEAR: i32 = 90;

/// How an opponent is held up now.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Free {
    /// The ticks it has stood, or below 0 those it still has to get going after it has been back.
    held_up: i32,
    /// The ticks it has faced the wrong way against another car, and from [`LEANING`] on those it
    /// has been going back from it.
    leaning: i32,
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

    /// After a tick: held up, `at_wall` or by a car, or `astray` where it `leans` on another, it goes
    /// back for a while, and round to its line again.
    pub(super) fn pass(&mut self, car: &Car, at_wall: bool, (astray, leans): (bool, bool)) {
        if self.held_up < 0 {
            // It has just been back: time to get going.
            self.held_up += i32::from(self.back == 0);
        } else if f64::from(car.speed).abs() > STANDING * f64::from(car.handling.engine) {
            self.held_up = 0;
        } else {
            self.held_up += if at_wall { 5 } else { 1 };
        }
        let goes_clear = self.leaning > LEANING;
        self.leaning = match (goes_clear, leans) {
            (true, true) if self.leaning < LEANING + UNTIL_CLEAR => self.leaning + 1,
            (true, _) => 0,
            (false, true) if astray => self.leaning + 1,
            (false, _) => (self.leaning - 1).max(0),
        };
        if self.held_up > HELD_UP || (goes_clear && self.leaning > 0) {
            (self.held_up, self.back) = (-3 * HELD_UP, BACK);
        }
    }
}

impl Smart {
    /// Whether the car in place `slot`, at `at`, leans on another one, but not if that is
    /// already going back: did both, neither would get away.
    pub(super) fn leans(&self, cars: &[Car], slot: usize, at: Vector) -> bool {
        cars.iter().enumerate().any(|(other, car)| {
            let there = [f64::from(car.x), f64::from(car.y) * TALL];
            let races = car.handling.damage > 0 && !car.finished;
            let gives_way = races && self.opponents[other].free.back > 0;
            other != slot && car.out == 0 && !gives_way && towards(at, there).1 < NEAR
        })
    }
}
