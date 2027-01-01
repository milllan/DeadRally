//! Where the race is seen from. The camera knows the player's car and the time that has gone by, and
//! nothing of how things are drawn.

use deadrally_core::world::World;

use crate::maths::{Mat4, Vec3};

/// The tilted camera: how far behind the car it is and how high over the ground, how far ahead of the
/// car it looks, and how wide it sees, across the whole of the picture.
const BEHIND: f32 = 13.0;
const HIGH: f32 = 15.0;
const AHEAD: f32 = 5.0;
const WIDE: f32 = 62.0;
/// How long it takes to turn most of the way after the car, in seconds.
const TURNS: f32 = 0.25;
/// A car further off its last place than this, in metres, has been put there: it goes at most 12 in a
/// tenth of a second, the longest a frame counts for.
const PUT: f32 = 15.0;
const LONGEST: f32 = 0.1;
/// What is nearer or further is not seen.
const NEAR: f32 = 0.5;
const FAR: f32 = 700.0;

/// What the player's car is taken to be high, for what is in the way of seeing it.
const CAR: f32 = 0.7;

#[derive(Debug, Default)]
pub struct Tilted {
    /// The car's place in the last frame, and the way the camera looked, in degrees as the race's, and
    /// how fast that turned.
    last: Option<(Vec3, f32, f32)>,
}

/// A frame as the camera has it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub projection: Mat4,
    pub eye: Vec3,
    /// The middle of the player's car.
    pub car: Vec3,
}

/// `by` as the shorter way round a circle.
fn short(by: f32) -> f32 {
    (by + 540.0).rem_euclid(360.0) - 180.0
}

impl Tilted {
    /// The race `elapsed` seconds after the last frame, on a picture `across` times as wide as high,
    /// of which the part from `left` on, from 0 to 1, is free: its middle is the view's.
    pub fn follow(&mut self, world: &World, elapsed: f32, across: f32, left: f32) -> Option<Seen> {
        let car = world.cars.get(world.view.player)?;
        let at = Vec3::on_track(car.at);
        let angle = car.angle as f32;
        let drove = |last: &(Vec3, f32, f32)| (at - last.0).length() < PUT;
        let (turned, speed) = match self.last.take_if(|last| drove(last)) {
            Some((_, was, speed)) => turn((was, speed), angle, elapsed.clamp(0.0, LONGEST)),
            None => (angle, 0.0),
        };
        self.last = Some((at, turned, speed));

        let ahead = Vec3::ahead(turned.into());
        // The original's picture is jolted, so this one is as far.
        let shake = Vec3::on_track(world.view.shake);
        let eye = at - ahead * BEHIND + Vec3::UP * HIGH + shake;
        let to = at + ahead * AHEAD + shake;
        let wide = 1.0 / (WIDE / 2.0).to_radians().tan();
        let free = (1.0 - left).max(0.1);
        let projection = Mat4::project([wide / free, wide * across], NEAR, FAR);
        Some(Seen {
            projection: projection * Mat4::look(eye, to),
            eye,
            car: at + Vec3::UP * CAR,
        })
    }
}

/// A spring without a swing: from `was`, turning at `speed`, towards `to` after `elapsed` seconds. The
/// same for one long step as for several short ones, so that it does not depend on the frames.
fn turn((was, speed): (f32, f32), to: f32, elapsed: f32) -> (f32, f32) {
    let stiff = 2.0 / TURNS;
    let off = -short(to - was);
    let push = speed + stiff * off;
    let left = (-stiff * elapsed).exp();
    let now = (off + push * elapsed) * left;
    let speed = (speed - stiff * push * elapsed) * left;
    ((to + now).rem_euclid(360.0), speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The camera turns after the car the short way round, without swinging past it, and gets there
    /// whatever the frames' length: past 0 degrees, or with a frame dropped, it would jerk.
    #[test]
    fn it_turns_after_the_car_evenly() {
        for (from, to) in [(350.0, 20.0), (20.0, 350.0), (100.0, 190.0)] {
            let mut now = (from, 0.0);
            let mut off = short(to - from).abs();
            for _ in 0..60 {
                now = turn(now, to, 1.0 / 60.0);
                let next = short(to - now.0).abs();
                assert!(next <= off + 1e-3, "{from} to {to}");
                off = next;
            }
            assert!(off < 0.5, "{off}");
            let half = turn(turn((from, 0.0), to, 0.05), to, 0.05);
            let once = turn((from, 0.0), to, 0.1);
            assert!(short(half.0 - once.0).abs() < 0.01);
        }
        let still = turn((350.0, 40.0), 20.0, 0.0);
        assert!(
            short(still.0 - 350.0).abs() < 1e-3,
            "no time, no turn: {still:?}"
        );
        let quarter = short(turn((0.0, 0.0), 90.0, TURNS).0).abs();
        assert!((50.0..60.0).contains(&quarter), "most of it: {quarter}");
    }
}
