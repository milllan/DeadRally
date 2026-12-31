//! The slick look's effects, each at the time and place of the original's: which of what the race
//! put down is painted here, and the fire of a wreck, smoke and lamps. [`super::jet`],
//! [`super::guns`] and [`super::blast`] have the others.

use super::super::moment::{At, Between, Piece};
use super::super::{Hd, Sheet, TIMES};
use super::noise::{mixed, part};
use super::shapes::KINDS;
use super::stamp::{Place, TALL};
use super::{Extra, Now, Slick};
use crate::layer::Glow;
use crate::race::driving::RADIANS;
use crate::trig::{cos, sin};

/// A place in the picture, and a way in it: (1, 0) is right, (0, 1) down.
pub(in crate::race::hd) type Point = (f32, f32);

/// How long a puff of smoke shows, in ticks: the original's.
const PUFF: f32 = 13.0;

/// The way `degrees` points, as the original counts them: 0 down, 90 right. A car's back does by
/// its angle.
pub(in crate::race::hd) fn way(degrees: f64) -> Point {
    let turn = degrees * RADIANS;
    (sin(turn) as f32, cos(turn) as f32)
}

/// `far` from `at` the way `way`.
pub(in crate::race::hd) fn on(at: Point, way: Point, far: f32) -> Point {
    (at.0 + way.0 * far, at.1 + way.1 * far / TALL)
}

/// One of the ways round `seed` has for its `which`th thing.
pub(in crate::race::hd) fn any_way(seed: u32, which: i32) -> Point {
    way(f64::from(part(seed, which)) * 360.0)
}

impl Hd {
    /// `piece` of the moment painted as the slick look has it; whether it does: the usual look
    /// paints what is left.
    pub(in crate::race::hd) fn slick_piece(
        &mut self,
        look: &Slick,
        piece: &Piece,
        between: &Between,
        now: Now,
    ) -> bool {
        match piece {
            Piece::Picture { sheet, which, at } => match (sheet, at) {
                // Their [`Extra`]s are painted.
                (Sheet::Smoke | Sheet::Blast | Sheet::Flashes(_), _) => {}
                (Sheet::Fire, At::Car(slot, _)) => self.burn(look, *slot, between, now),
                (Sheet::Flames(_), At::Car(slot, _)) => self.jet(look, *slot, between, now),
                (Sheet::Sparks, At::Track(at)) => self.sparks(look, *at, *which, now),
                _ => return false,
            },
            Piece::Light(slot, far) => {
                // The cone is three triangles; the first is its middle. In the dark the weather
                // has a light of its own.
                if self.is_day() && far[0].degrees > 180.0 && far[1].degrees < 180.0 {
                    self.lamps(look, *slot, between);
                }
            }
            Piece::Extra(Extra::Puff(at, age)) => self.puff(look, *at, *age, now),
            Piece::Extra(Extra::Blast(at, age)) => self.blast(look, *at, *age, now),
            Piece::Extra(Extra::Shot(slot, muzzle, hit)) => {
                self.shot(look, (*slot, *muzzle, *hit), between, now);
            }
            Piece::Extra(Extra::Glow(hit, age)) => self.glow(look, (hit, *age), between, now),
            Piece::Extra(Extra::Spray(hit, age)) => self.spray(look, (hit, *age), between, now),
            _ => return false,
        }
        true
    }

    /// Where the middle of a pixel of the original's track is in the picture.
    pub(in crate::race::hd) fn middle_of(&self, (x, y): (i32, i32)) -> Point {
        let (x, y) = self.in_picture((x * TIMES, y * TIMES));
        (x as f32 + 2.0, y as f32 + 2.0)
    }

    pub(in crate::race::hd) fn middle_of_car(&self, slot: usize, between: &Between) -> Point {
        let (x, y) = self.in_picture(between.cars[slot].quarters());
        (x as f32, y as f32)
    }

    /// A wreck burns: its fire, and its light on the car and the ground.
    fn burn(&mut self, look: &Slick, slot: usize, between: &Between, now: Now) {
        let at = self.middle_of_car(slot, between);
        let time = now.tick as f32 + now.since + slot as f32 * 17.0;
        let flicker = part(mixed(now.tick as i32 / 3, slot as i32), 1);
        let light = (Glow::Fire, 145.0 + 30.0 * flicker);
        self.picture.shine(at, 116.0, light, &look.gives_back);
        let place = Place {
            at: (at.0, at.1 - 12.6),
            turn: (1.0, 0.0),
            half: (36.0, 45.0),
        };
        let fire = look.shapes.fire((time.max(0.0) * 0.5) as usize);
        self.picture.stamp(fire, &look.fire, place);
    }

    /// A tire's smoke: it grows, thins and breaks up.
    fn puff(&mut self, look: &Slick, at: (i32, i32), age: i32, now: Now) {
        let seed = mixed(at.0, at.1);
        let part_gone = ((age as f32 + now.since) / PUFF).clamp(0.0, 1.0);
        let half = 15.0 + 19.0 * part_gone + 5.0 * part(seed, 1);
        let place = Place {
            at: on(self.middle_of(at), any_way(seed, 2), 5.0 * part_gone),
            turn: any_way(seed, 3),
            half: (half, half),
        };
        let left = 1.0 - part_gone;
        let ramp = look.smoke.at(0.85 * (0.45 + 0.55 * left), 0.33 * part_gone);
        let puff = look.shapes.puff(seed as usize % KINDS);
        self.picture.stamp(puff, &ramp, place);
    }

    /// The light of a car's lamps on the ground ahead of it.
    fn lamps(&mut self, look: &Slick, slot: usize, between: &Between) {
        /// Where it begins, ahead of the car's middle, and half of how far it goes from there.
        const FROM: f32 = 62.0;
        const HALF: f32 = 60.0;
        let ahead = way(between.cars[slot].angle + 180.0);
        let place = Place {
            at: on(self.middle_of_car(slot, between), ahead, FROM + HALF),
            turn: ahead,
            half: (HALF, 45.0),
        };
        let light = (Glow::Lamps, 165);
        self.picture
            .beam(look.shapes.lamps(), place, light, &look.gives_back);
    }
}
