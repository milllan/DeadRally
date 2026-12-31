//! A wet road (DeadRally's, docs/design/2026-12-31-wet-road-design.md): the race of a Quick Race's rain
//! or storm, for every car the same. The tires grip less, the brakes take longer, and in a puddle
//! ([`super::water`]) both do so more; the water slows the car and pulls it to the side it is on.
//! Without it, as in every race of the campaign, nothing here is asked.

use super::driving::Car;
use super::water::Water;

/// How much of a dry road's grip and braking there is on a wet one, and with all wheels in a
/// puddle.
const GRIP: [f64; 2] = [0.86, 0.62];
const BRAKES: [f64; 2] = [0.86, 0.6];
/// What the water of a puddle takes off the speed a tick, with all wheels in it, at speed.
const DRAG: f64 = 0.16;
/// The degrees a tick by which each wheel in one turns the car to its side, at speed; and the speeds
/// up to which there is nothing of both and from which on all. Were a car held slower than that, its
/// turning circle would fit into a puddle, and one of the original's opponents went round in it for
/// good.
const PULL: f64 = 0.07;
const AT_SPEED: [f64; 2] = [1.2, 2.4];
/// Which way each of its wheels pulls it (`Car::place_wheels`): the left ones to the left, where the
/// angle grows.
const SIDES: [f64; 4] = [-1.0, 1.0, 1.0, -1.0];
/// The mines everybody has on a wet road, where the race's rules give none.
pub(super) const MINES: i32 = 2;
/// How the opponents drive on it: what they take of a dry bend's speed, and the original's of the
/// speed its zones ask for.
pub(super) const BENDS: f64 = 0.87;
pub(super) const ZONES: f32 = 0.95;

/// What a car has under its wheels in a tick, from 0 for a wet road to 1 for all in a puddle.
#[derive(Clone, Copy, Debug)]
pub(super) struct Footing(f64);

fn between([road, puddle]: [f64; 2], part: f64) -> f64 {
    road + (puddle - road) * part
}

/// The share of a dry road's braking on a wet one.
pub(super) fn brakes() -> f64 {
    BRAKES[0]
}

impl Footing {
    /// The slide it has where a dry road's would be `slide`: the less grip the more.
    pub(super) fn slides(self, slide: f64) -> f64 {
        slide / between(GRIP, self.0)
    }

    /// The speed after braking from `before`, where on a dry road it would be `after`.
    pub(super) fn braked(self, before: f32, after: f32) -> f32 {
        let lost = f64::from(before) - f64::from(after);
        (f64::from(before) - lost * between(BRAKES, self.0)) as f32
    }
}

impl Car {
    /// Which of its wheels are in the `water` where it is now.
    pub(super) fn step_on(&mut self, water: &Water) -> Footing {
        self.in_puddle = self.wheels.map(|[x, y]| water.is_at(x.into(), y.into()));
        Footing(self.wet_wheels() / 4.0)
    }

    fn wet_wheels(&self) -> f64 {
        self.in_puddle
            .iter()
            .map(|&wet| f64::from(u8::from(wet)))
            .sum()
    }

    /// How much water it throws up in a tick, 1 for all wheels at speed.
    pub(super) fn splashes(&self) -> f32 {
        let fast = (self.speed.abs() / 2.4).min(1.0);
        (self.wet_wheels() / 4.0).sqrt() as f32 * fast
    }

    /// What the puddle does to a car that rolls through it: slower, and round to the side with more
    /// wheels in it.
    pub(super) fn splash(&mut self) {
        let wheels = self.wet_wheels();
        if wheels == 0.0 {
            return;
        }
        let speed = f64::from(self.speed);
        let [least, most] = AT_SPEED;
        let much = ((speed.abs() - least) / (most - least)).clamp(0.0, 1.0);
        for (_, side) in self.in_puddle.iter().zip(SIDES).filter(|(wet, _)| **wet) {
            self.spin = (f64::from(self.spin) + side * PULL * much) as f32;
        }
        self.speed = (speed - speed * DRAG * much * wheels / 4.0) as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A puddle costs a car more of its speed than the wet road, which costs it nothing but on the
    /// brakes and in bends; or nobody would go round it.
    #[test]
    fn a_wet_road_slides_and_a_puddle_more() {
        let [road, half, puddle] = [0.0, 0.5, 1.0].map(Footing);
        let slides = [road, half, puddle].map(|footing| footing.slides(10.0));
        assert!(slides[0] > 10.0 && slides[1] > slides[0] && slides[2] > slides[1]);
        let left = [road, half, puddle].map(|footing| footing.braked(3.0, 2.8));
        assert!(left[0] > 2.8 && left[1] > left[0] && left[2] > left[1] && left[2] < 3.0);
    }
}
