//! Where the player's car is and is going, as every view needs it: steadier than the car, which
//! spins, is knocked about and is shaken loose from walls.

use std::f32::consts::{PI, TAU};

use super::road::{Road, heading};
use super::{Car, Circuit, ROOF, eased, facing, level, turned};

/// A car further from where it was going to be than this, or than it could be at so many metres a
/// second more, has been knocked or shaken there; the camera makes up for it in so many seconds.
const SLIP: f32 = 0.3;
const SLIP_FAST: f32 = 12.0;
const SLIP_EASE: f32 = 0.12;
/// Slower than this, in metres a second, a car's way says little about where it is going; from the
/// second on it says all.
const SLOW: [f32; 2] = [2.0, 7.0];
/// So long it must go the other way round for the camera to believe it.
const BELIEVE: f32 = 0.6;
/// Slower than the first of these, in metres a second, for the first of so many seconds, a car is no
/// longer on its way along the road: whoever drives it has to see where its nose points, to get it out of
/// where it is. By the second of the seconds no view is further off the nose than so much; and back on
/// the road from the second speed on.
const STANDS: [f32; 2] = [6.0, 12.0];
const SOON: [f32; 2] = [0.9, 2.1];
const NOSE: f32 = PI / 4.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Going {
    /// Where it is, and how far beside that the camera still has it after a knock.
    pub(super) at: [f32; 2],
    slip: [f32; 2],
    /// Metres a second, over the last tenth, and how fast over the last half.
    way: [f32; 2],
    pub(super) speed: f32,
    /// The first as it has been seen to go: none as it is put somewhere, whatever speed it has in that frame.
    pub(super) gone: [f32; 2],
    pub(super) heading: f32,
    /// Where on the road it is, how much it is on it, which way round it goes, and for how long it
    /// has been going the other way.
    pub(super) along: Option<f32>,
    pub(super) on: f32,
    pub(super) round: f32,
    against: f32,
    /// For how long it has been slow.
    slow: f32,
}

impl Going {
    pub(super) fn new(car: &Car, road: &Road) -> Going {
        let mut going = Going {
            at: car.at,
            slip: [0.0; 2],
            way: facing(car.heading).map(|f| f * car.speed),
            speed: car.speed.abs(),
            gone: [0.0; 2],
            heading: car.heading,
            along: None,
            on: 0.0,
            round: 1.0,
            against: 0.0,
            slow: 0.0,
        };
        going.find(road, None);
        if let Some(along) = going.along
            && turned(road.heading(along), car.heading).abs() > PI / 2.0
        {
            going.round = -1.0;
        }
        going
    }

    /// Where the camera has it.
    pub(super) fn place(&self) -> [f32; 2] {
        [0, 1].map(|k| self.at[k] + self.slip[k])
    }

    /// Where it will be `soon` seconds on.
    pub(super) fn place_in(&self, soon: f32) -> [f32; 2] {
        let place = self.place();
        [0, 1].map(|k| place[k] + self.way[k] * soon)
    }

    fn find(&mut self, road: &Road, last: Option<f32>) {
        if !road.is_empty() {
            let (along, on) = road.nearest(self.at, last);
            (self.along, self.on) = (Some(along), on);
        }
    }

    pub(super) fn follow(&mut self, car: &Car, circuit: &Circuit, time: f32) {
        // The race stands.
        if time <= 0.0 {
            return;
        }
        let road = &circuit.road;
        let step = [0, 1].map(|k| car.at[k] - self.at[k]);
        let odd = [0, 1].map(|k| step[k] - self.way[k] * time);
        let far = odd[0].hypot(odd[1]);
        let usual = SLIP.max(SLIP_FAST * time);
        let part = ((far - usual) / far.max(1e-6)).clamp(0.0, 1.0);
        let left = (-time / SLIP_EASE).exp();
        self.slip = [0, 1].map(|k| (self.slip[k] - odd[k] * part) * left);
        let went = [0, 1].map(|k| (step[k] - odd[k] * part) / time.max(1e-4));
        let near = eased(time, 0.1);
        self.way = [0, 1].map(|k| self.way[k] + (went[k] - self.way[k]) * near);
        self.gone = [0, 1].map(|k| self.gone[k] + (went[k] - self.gone[k]) * near);
        self.speed += (car.speed.abs() - self.speed) * eased(time, 0.4);
        (self.at, self.heading) = (car.at, car.heading);
        // Knocked round a corner: not from behind that.
        let high = |[x, y]: [f32; 2]| [x, y, ROOF];
        if self.slip != [0.0; 2] && !circuit.solid.is_clear(high(self.at), high(self.place())) {
            self.slip = [0.0; 2];
        }
        self.find(road, self.along);
        // The view of one that nobody drives any more stays as it is.
        if !car.is_out {
            self.turn_round(car, road, time);
            let more = if self.speed < STANDS[0] { time } else { -time };
            self.slow = (self.slow + more).clamp(0.0, SOON[1]);
        }
    }

    /// Whether it goes the other way round now.
    fn turn_round(&mut self, car: &Car, road: &Road, time: f32) {
        let Some(along) = self.along else { return };
        let goes = if self.goes() > 0.5 && car.speed >= 0.0 {
            heading(self.way)
        } else {
            car.heading
        };
        let off = turned(road.heading(along), goes).cos() * self.round;
        self.against = if off < -0.3 { self.against + time } else { 0.0 };
        if self.against > BELIEVE {
            (self.round, self.against) = (-self.round, 0.0);
        }
    }

    /// How much its way says about where it goes: nothing while it stands or drives backwards.
    fn goes(&self) -> f32 {
        let fast = self.way[0].hypot(self.way[1]);
        let part = ((fast - SLOW[0]) / (SLOW[1] - SLOW[0])).clamp(0.0, 1.0);
        let back = turned(self.heading, heading(self.way)).abs() > 2.6 && fast < 12.0;
        if back { 0.0 } else { part }
    }

    /// Where a camera that looks to `yaw` turns to, to look where the road is `lead` metres on.
    pub(super) fn aim(&self, road: &Road, lead: f32, yaw: f32) -> f32 {
        // All as turns from where it looks, so that what lies between two is on the short way.
        let by_car = turned(yaw, self.heading);
        let by_way = turned(yaw, heading(self.way));
        let own = by_car + turned(by_car, by_way) * self.goes();
        let Some(along) = self.along.filter(|_| self.on > 0.0) else {
            return yaw + own;
        };
        let to = road.at(along + self.round * lead / road.step);
        let by_road = turned(yaw, heading([to[0] - self.at[0], to[1] - self.at[1]]));
        yaw + own + turned(own, by_road) * self.on
    }

    /// What a camera that is to look to `aim` looks to, so that it sees the nose of a car that is stuck;
    /// `nose` is what it had in the last frame.
    pub(super) fn with_nose(&self, aim: f32, nose: &mut Nose) -> f32 {
        let slow = level((self.slow - SOON[0]) / (SOON[1] - SOON[0]));
        let stuck = slow * level((STANDS[1] - self.speed) / (STANDS[1] - STANDS[0]));
        let short = turned(aim, self.heading);
        let off = nose.off + turned(nose.off, short);
        // From there on the nose is as near the other way round.
        let goes_on = stuck > 0.0 && nose.round == self.round && off.abs() < TAU - NOSE;
        *nose = Nose {
            off: if goes_on { off } else { short },
            round: self.round,
        };
        aim + (nose.off - nose.off.clamp(-NOSE, NOSE)) * stuck
    }
}

/// How far the nose of a car is off the way a camera is to look: on beyond half a turn for one that turns
/// on the spot, or the view would be sent to its other side there; and which way round the road that is.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Nose {
    off: f32,
    round: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car turns on the spot while its view is half on its way round to the nose: the view goes on the same
    /// way where the nose is half a turn off the road, and is not sent over the road to the car's other side.
    #[test]
    fn a_nose_that_passes_half_a_turn_is_followed_on() {
        for way in [1.0, -1.0] {
            let car = Car {
                at: [0.0; 2],
                heading: 0.0,
                speed: 0.0,
                put: false,
                is_out: false,
            };
            let mut going = Going::new(&car, &Road::new(Vec::new()));
            going.slow = (SOON[0] + SOON[1]) / 2.0;
            let mut nose = Nose::default();
            let mut last = going.with_nose(0.0, &mut nose);
            for degrees in 1..=270 {
                going.heading = way * (degrees as f32).to_radians();
                let now = going.with_nose(0.0, &mut nose);
                let by = (turned(last, now) * way).to_degrees();
                assert!((-0.01..1.01).contains(&by), "{way} {degrees}: {by}");
                last = now;
            }
            assert!((last.abs().to_degrees() - 112.5).abs() < 0.1, "{last}");
        }
    }
}
