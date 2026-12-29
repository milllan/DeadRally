//! The slick look's jet out of the back of a car whose turbo is on.

use deadrally_gamedata::car_pictures::SHADOW;

use super::super::moment::Between;
use super::super::{CAR, FRAMES, Hd, Sheet};
use super::effects::{Point, on, way};
use super::noise::{mixed, part};
use super::shapes::KINDS;
use super::stamp::{Place, TALL};
use super::{Now, Slick};
use crate::layer::Glow;

/// The last of the palette's black entries: the outlines of a car, and the shadow of an enlarged
/// original one.
const BLACK: u8 = 4;

/// How far from the middle of a car's `picture` its body ends the way `back` points. Every car is as
/// long as its picture shows it, and the original's own place for the flame leaves a gap behind
/// some.
fn tail(picture: &[u8], back: Point) -> f32 {
    let middle = CAR as f32 / 2.0;
    let is_body = |far: &u8| {
        let (x, y) = on((middle, middle), back, f32::from(*far));
        let (x, y) = (x as usize, y as usize);
        let pixel = if x < CAR {
            picture.get(y * CAR + x)
        } else {
            None
        };
        pixel.is_some_and(|&pixel| pixel > BLACK && pixel != SHADOW)
    };
    (0..(middle * TALL) as u8)
        .rfind(is_body)
        .map_or(0.0, f32::from)
}

impl Hd {
    pub(super) fn jet(&mut self, look: &Slick, slot: usize, between: &Between, now: Now) {
        /// How far into the car it begins, where it is not hot yet.
        const INSIDE: f32 = 7.0;
        let car = &between.cars[slot];
        let back = way(car.angle);
        let picture = &self.sheets[Sheet::Cars.index()][slot * FRAMES + car.picture()];
        let far = tail(picture, back) - INSIDE;
        let from = on(self.middle_of_car(slot, between), back, far);
        let seed = mixed(now.tick as i32, slot as i32);
        let half = 34.0 + 6.0 * part(seed, 1);
        let light = (Glow::Fire, 115.0 + 35.0 * part(seed, 2));
        self.picture
            .shine(on(from, back, 20.0), 60.0, light, &look.gives_back);
        let place = Place {
            at: on(from, back, half),
            turn: back,
            half: (half, 14.5),
        };
        let jet = look.shapes.jet(now.tick as usize % KINDS);
        self.picture.stamp(jet, &look.fire, place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A jet that begins behind its car's tail floats after it, and one that begins under the car
    /// is cut: the tail is found whichever way the car faces, past its shadow and its outline.
    #[test]
    fn a_car_s_tail_is_where_its_body_ends() {
        for degrees in 0..360 {
            let back = way(f64::from(degrees));
            // 40 long to each end and 15 wide, on a shadow a little off it.
            let body = |x: f32, y: f32| {
                let along = x * back.0 + y * back.1;
                along.abs() <= 40.0 && (x * back.1 - y * back.0).abs() <= 15.0
            };
            let pixel = |at: usize| {
                let x = (at % CAR) as f32 + 0.5 - 80.0;
                let y = ((at / CAR) as f32 + 0.5 - 80.0) * TALL;
                match (body(x, y), body(x + 9.0, y - 9.0)) {
                    (true, _) => 20,
                    (_, true) if at.is_multiple_of(2) => SHADOW,
                    (_, true) => BLACK,
                    _ => 0,
                }
            };
            let picture: Vec<u8> = (0..CAR * CAR).map(pixel).collect();
            let far = tail(&picture, back);
            assert!((38.0..=41.5).contains(&far), "{degrees}: {far}");
        }
        assert_eq!(tail(&[0; CAR * CAR], (0.0, 1.0)), 0.0);
    }
}
