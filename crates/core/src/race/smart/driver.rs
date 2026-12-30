//! What tells one smart opponent from another: how well it drives, by its place in the ranking and
//! the game's difficulty, and its character, by its name: the same in every race.

use super::line::{Line, STEP, Vector, dot, left_of, towards};
use crate::race::driving::{Car, FULL_BAR};

/// The share of a bend's speed that the last and the first of the ranking take.
const CORNERS: [f64; 2] = [0.62, 0.95];
/// The share of the way from the road's middle to the best line.
const LINE: [f64; 2] = [0.35, 1.0];
/// How often in 100 stretches of a lap one makes a mistake, how long those are (in points), and
/// how much too fast it is then.
const MISTAKES: [f64; 2] = [12.0, 1.0];
const STRETCH: usize = 16;
const MISTAKE: f64 = 1.18;
/// What the game's difficulty adds to the skill.
const DIFFICULTY: [f64; 3] = [-0.15, 0.0, 0.1];
/// The share of the turbo's bar they keep back until the last lap.
const KEPT: [f64; 2] = [0.8, 0.2];
/// How far beside the line a driver likes to keep, at most, and how much bolder one is.
const HABIT: f64 = 5.0;
const BOLD: f64 = 0.03;
/// What braking takes off a car a tick: of its speed, and of its engine (`Car::handle`).
const DRAG: f64 = 0.034;
const BRAKES: f64 = 0.011;
/// The fastest a car goes with the turbo, of its engine.
pub(super) const FASTEST: f64 = 1.3;

#[derive(Clone, Debug)]
pub(super) struct Driver {
    /// 0 the last of the ranking's, 1 the first's.
    skill: f64,
    /// Its character: the lane it likes, how bold it is in bends.
    pub(super) lane: f64,
    bold: f64,
    /// The turbo's bar it keeps back.
    pub(super) kept: i32,
    /// Where this race's mistakes are.
    luck: u32,
}

fn between([least, most]: [f64; 2], share: f64) -> f64 {
    least + (most - least) * share
}

fn share_of_bar(share: f64) -> i32 {
    (f64::from(FULL_BAR) * share) as i32
}

/// A number that looks like chance from `a` and `b`.
fn mixed(a: u32, b: u32) -> u32 {
    let mut n = a ^ b.wrapping_mul(0x9E37_79B9);
    n = (n ^ (n >> 16)).wrapping_mul(0x45D9_F3B5);
    n = (n ^ (n >> 16)).wrapping_mul(0x45D9_F3B5);
    n ^ (n >> 16)
}

impl Driver {
    pub(super) fn new(driver: &super::super::Driver, luck: i32) -> Driver {
        let name = driver.name.iter().fold(0, |n, &c| mixed(n, u32::from(c)));
        let trait_ = |which: u32| f64::from(mixed(name, which) % 2001) / 1000.0 - 1.0;
        let ranked = f64::from(20 - driver.rank.clamp(1, 20)) / 19.0;
        let skill = ranked * ranked + DIFFICULTY[driver.level.min(2)];
        let skill = skill.clamp(0.0, 1.0);
        Driver {
            skill,
            lane: HABIT * trait_(1),
            bold: BOLD * trait_(2),
            kept: share_of_bar(between(KEPT, skill) + 0.1 * trait_(3)),
            luck: luck as u32,
        }
    }

    /// The best there is, without a character of its own.
    pub(super) fn best() -> Driver {
        Driver {
            skill: 1.0,
            lane: 0.0,
            bold: 0.0,
            kept: share_of_bar(KEPT[1]),
            luck: 0,
        }
    }

    /// Its line, off the road's middle at each point.
    pub(super) fn way(&self, line: &Line) -> Vec<f64> {
        let share = between(LINE, self.skill);
        line.0.iter().map(|point| point.line * share).collect()
    }

    /// How fast it takes each point of `way`: what its steering allows in the bend there, and
    /// what lets it brake in time for those after it.
    pub(super) fn speeds(&self, line: &Line, way: &[f64], car: &Car) -> Vec<f64> {
        let n = way.len();
        let engine = f64::from(car.handling.engine_backup);
        let corners = between(CORNERS, self.skill) + self.bold;
        let turn = f64::from(car.handling.steering) / 57.3;
        let place = |i: usize| -> Vector { line.place(i % n, way[i % n]) };
        let mut fast: Vec<f64> = (0..n)
            .map(|i| {
                let ((a, near), (b, far)) = (
                    towards(place(i + n - 3), place(i)),
                    towards(place(i), place(i + 3)),
                );
                let bend = dot(left_of(a), b).abs() / ((near + far) / 2.0);
                (corners * turn / bend.max(0.0001)).min(FASTEST * engine)
            })
            .collect();
        for i in (0..2 * n).rev() {
            let next = fast[(i + 1) % n];
            let slower = (DRAG * next + BRAKES * engine) * STEP / next.max(0.5);
            fast[i % n] = fast[i % n].min(next + slower);
        }
        fast
    }

    /// How much too fast it takes point `at` in lap `lap`: 1 but for a mistake.
    pub(super) fn mistake(&self, lap: i32, at: usize) -> f64 {
        let stretch = (at / STRETCH) as u32;
        let chance = mixed(self.luck ^ (lap as u32) << 16, stretch) % 1000;
        if f64::from(chance) < 10.0 * between(MISTAKES, self.skill) {
            MISTAKE
        } else {
            1.0
        }
    }

    /// What a pick-up of `kind` is worth to `car`: below 0 what it had better leave alone.
    pub(super) fn worth(&self, kind: i32, car: &Car) -> f64 {
        let lacks = |bar: i32| 1.0 - f64::from(bar) / f64::from(FULL_BAR);
        let h = &car.handling;
        match kind {
            1 if lacks(h.weapons_bar) > 0.5 => 12.0,
            2 if lacks(h.turbo) > 0.5 => 10.0,
            5 if lacks(h.damage) > 0.3 => 8.0,
            8 if lacks(h.damage) > 0.2 => 25.0,
            4 => -30.0,
            _ => 0.0,
        }
    }
}
