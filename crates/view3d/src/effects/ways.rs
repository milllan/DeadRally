//! Where the cars have been: all that the view keeps from one frame to the next. What is born the
//! race tells anew with every frame ([`deadrally_core::world::Births`]), and the rest is worked out of
//! that and the time gone by; so a pause, a lost frame or another camera changes nothing of it.

use deadrally_core::world::Car;

use super::space::{PIXELS, TALL, TICK};

/// How long the cars' ways are kept, in ticks, for the smoke they leave behind.
const WAY: f32 = 150.0;
/// The furthest a car drives in a tick, in pixels: further, it was put there.
const PUT: f32 = 40.0;
/// The state of a wreck, one more than the most damaged that still drives.
pub const WRECK: usize = 4;

/// What the effects have of a car.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarNow {
    pub x: f32,
    pub y: f32,
    /// As [`Car::angle`].
    pub angle: f32,
    pub braking: bool,
    pub lit: bool,
    pub jet: bool,
    pub shows: bool,
    /// 0 to 3, or [`WRECK`].
    pub damage: usize,
    pub wrecked_at: Option<u32>,
}

impl CarNow {
    pub fn of(car: &Car) -> CarNow {
        CarNow {
            x: car.at[0] as f32,
            y: car.at[1] as f32,
            angle: car.angle as f32,
            braking: car.braking,
            lit: car.lit,
            jet: car.jet,
            shows: car.shows,
            damage: if car.wrecked { WRECK } else { car.damage },
            wrecked_at: car.wrecked_at,
        }
    }
}

/// Where a car was at a time in ticks.
#[derive(Clone, Copy, Debug)]
pub struct Was {
    pub time: f32,
    pub car: CarNow,
}

/// Where a car has been, the last at the end.
#[derive(Clone, Debug, Default)]
pub struct Way(Vec<Was>);

impl Way {
    /// The next frame, at `time`, has it here.
    pub fn goes_on(&mut self, time: f32, car: &CarNow) {
        if let Some(last) = self.0.last() {
            let off = (last.car.x - car.x).abs().max((last.car.y - car.y).abs());
            let most = PUT * (time - last.time).max(1.0);
            if time < last.time || off > most || last.car.shows != car.shows {
                self.0.clear();
            } else if time == last.time {
                return;
            }
        }
        self.0.push(Was { time, car: *car });
        let old = self.0.partition_point(|was| was.time < time - WAY);
        self.0.drain(..old);
    }

    /// Where it was at `time`; none before it is known.
    pub fn at(&self, time: f32) -> Option<CarNow> {
        let next = self.0.partition_point(|was| was.time < time);
        let after = self.0.get(next)?;
        if after.time == time {
            return Some(after.car);
        }
        let before = self.0.get(next.checked_sub(1)?)?;
        let part = (time - before.time) / (after.time - before.time);
        let mix = |a: f32, b: f32| a + (b - a) * part;
        let turn = (after.car.angle - before.car.angle + 540.0).rem_euclid(360.0) - 180.0;
        Some(CarNow {
            x: mix(before.car.x, after.car.x),
            y: mix(before.car.y, after.car.y),
            angle: before.car.angle + turn * part,
            ..before.car
        })
    }

    /// The way it went at `time`, in pixels a tick.
    pub fn goes(&self, time: f32) -> [f32; 2] {
        match (self.at(time - 1.0), self.at(time)) {
            (Some(a), Some(b)) => [b.x - a.x, b.y - a.y],
            _ => [0.0; 2],
        }
    }
}

/// How far a car went at `goes` pixels a tick, in metres a second.
pub fn fast(goes: [f32; 2]) -> f32 {
    let (x, y) = (goes[0], goes[1] * TALL);
    (x * x + y * y).sqrt() / PIXELS / TICK
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car put elsewhere leaves no smoke between the two places.
    #[test]
    fn a_car_put_elsewhere_has_no_way_there() {
        let mut way = Way::default();
        for (time, x) in [(1.0, 0.0), (2.0, 3.0), (3.0, 300.0), (4.0, 303.0)] {
            let car = CarNow {
                x,
                shows: true,
                ..CarNow::default()
            };
            way.goes_on(time, &car);
        }
        assert!(way.at(2.5).is_none());
        assert_eq!(way.at(3.5).map(|car| car.x), Some(301.5));
    }
}
