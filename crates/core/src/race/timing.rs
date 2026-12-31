//! Every car's times in a race (DeadRally's, docs/design/2026-12-31-quick-race-design.md): its best
//! lap and when it came home, by the clock the player's times are taken with, which here goes on
//! once the player is home. The original keeps only the player's. Nothing of the race looks at them.

use crate::audio::Sound;
use crate::campaign::Rand;

use super::Race;
use super::driving::Car;
use super::laps::{self, Time, time};
use super::rules::Rules;

/// How a car's race ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// Over the line after all laps, or with so many still to go, once another car had won.
    Home(Time),
    LapsDown(i32),
    Wrecked,
    /// Knocked out in this lap, by DeadRally's rules ([`super::rules`]).
    Out(i32),
    /// Left before the end, in DeadRally's cup, which goes on ([`crate::cup`]).
    GaveUp,
    /// It was still driving.
    Driving,
}

/// Its place, how it ended and its best lap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Standing {
    pub(crate) place: i32,
    pub(crate) end: End,
    pub(crate) best: Option<Time>,
}

#[derive(Clone, Debug)]
struct Timed {
    /// The lap under way and the clock at its start.
    lap: i32,
    from: i32,
    best: Option<i32>,
    home: Option<i32>,
}

#[derive(Clone, Debug)]
pub(super) struct Timing {
    /// The ticks since the start.
    clock: i32,
    cars: Vec<Timed>,
}

impl Timing {
    pub(super) fn new(cars: &[Car]) -> Timing {
        let timed = cars.iter().map(|car| Timed {
            lap: car.lap,
            from: 0,
            best: None,
            home: None,
        });
        Timing {
            clock: 0,
            cars: timed.collect(),
        }
    }

    pub(super) fn go_on(&mut self, ticks: i32) {
        self.clock += ticks;
    }

    /// The race is over for the car in place `slot` now, wherever it is: its lap under way is none.
    pub(super) fn over(&mut self, slot: usize) {
        self.cars[slot].home.get_or_insert(self.clock);
    }

    /// After the zones' check of a tick.
    pub(super) fn check(&mut self, cars: &[Car]) {
        for (car, timed) in cars.iter().zip(&mut self.cars) {
            if timed.home.is_some() || (car.lap == timed.lap && !car.finished) {
                continue;
            }
            let lap = self.clock - timed.from;
            timed.best = Some(timed.best.map_or(lap, |best| best.min(lap)));
            (timed.lap, timed.from) = (car.lap, self.clock);
            timed.home = car.finished.then_some(self.clock);
        }
    }
}

impl Race {
    /// How each car's race ended, or stands, in their places on the grid.
    pub(crate) fn standings(&self) -> Vec<Standing> {
        let cars = self.cars.iter().zip(&self.timing.cars);
        cars.map(|(car, timed)| {
            let end = match timed.home {
                _ if car.out > 0 => End::Out(car.lap),
                // It is how long they lasted that counts there.
                Some(home) if self.rules.rules == Rules::LastStanding => End::Home(time(home)),
                _ if car.handling.damage <= 0 => End::Wrecked,
                Some(_) if car.lap < self.laps => End::LapsDown(self.laps - car.lap),
                Some(home) => End::Home(time(home)),
                None => End::Driving,
            };
            Standing {
                place: car.place,
                end,
                best: timed.best.map(time),
            }
        })
        .collect()
    }

    /// The race that is over for the player goes on for the others, unseen and unheard, for at most
    /// so many ticks; whether each of them is home or wrecked then. The player lets go of the keys.
    pub(crate) fn run_on(&mut self, ticks: u32, rand: &mut Rand) -> bool {
        self.buffer.hd = None;
        self.samples = [0; 16];
        let mut nobody_hears = Sound::default();
        // The ticks the box and the way out took, however long the player looked, are no race time.
        self.clock.seen = self.clock.ticks;
        // A wreck the player leaves changes places with the others' (`laps::abandon`), as only the
        // order they were wrecked in may.
        laps::place_wrecks(&mut self.cars, &mut self.wrecks);
        for _ in 0..ticks {
            let mut others = self.cars.iter().enumerate();
            if others
                .all(|(slot, car)| slot == self.player || car.finished || car.handling.damage <= 0)
            {
                return true;
            }
            self.clock.waiting = 1;
            self.clock.ticks += 1;
            self.frame(&mut nobody_hears, rand);
            self.mines.clear_blown();
            // What the frame's drawing does with the clocks.
            self.clock.between = self.clock.ticks - self.clock.seen;
            self.clock.seen = self.clock.ticks;
            self.timing.go_on(self.clock.between);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::hd::tests::car;
    use super::*;

    /// Three cars of a race of two laps: each one's best lap is its own, the winner's last lap
    /// counts although the count of laps stays, and a car a lap behind is home without a time.
    #[test]
    fn each_car_has_its_own_laps_and_its_own_end() {
        let mut cars = [0; 3].map(|_| car((5.0, 5.0), 0.0));
        cars.iter_mut().for_each(|car| car.lap = 1);
        let mut timing = Timing::new(&cars);
        let mut over = |cars: &mut [Car; 3], at: i32, which: usize, finished: bool| {
            timing.go_on(at - timing.clock);
            if finished {
                cars[which].finished = true;
            } else {
                cars[which].lap += 1;
            }
            timing.check(cars);
            timing.check(cars);
            let timed = &timing.cars[which];
            (timed.best, timed.home)
        };
        assert_eq!(over(&mut cars, 700, 0, false), (Some(700), None));
        assert_eq!(over(&mut cars, 800, 1, false), (Some(800), None));
        assert_eq!(over(&mut cars, 1300, 0, true), (Some(600), Some(1300)));
        assert_eq!(over(&mut cars, 1400, 2, true), (Some(1400), Some(1400)));
        assert_eq!(over(&mut cars, 1650, 1, true), (Some(800), Some(1650)));
    }
}
