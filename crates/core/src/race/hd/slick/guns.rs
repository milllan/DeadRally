//! The slick look's shots: the flash at the muzzle, the bullet on its way, and the sparks where it
//! hits.

use super::super::moment::Between;
use super::super::{Hd, SCALE, TIMES};
use super::effects::{any_way, on, way};
use super::noise::{mixed, part};
use super::shapes::{KINDS, MUZZLE};
use super::stamp::{Place, TALL};
use super::{Now, Slick};
use crate::layer::Glow;

/// How far the shots reach, in the original's pixels.
const REACH: f32 = 130.0;
/// The longest a bullet's trace is. Much longer, and as bright all along, it is a laser's beam.
const TRACE: f32 = 52.0;

impl Hd {
    pub(super) fn shot(
        &mut self,
        look: &Slick,
        (slot, muzzle, hit): (usize, (i32, i32), Option<(i32, i32)>),
        between: &Between,
        now: Now,
    ) {
        let moved = between.moved(slot);
        let at = self.in_picture((muzzle.0 * TIMES + moved.0, muzzle.1 * TIMES + moved.1));
        // The muzzle's place is the top left of the original's 8x8 picture.
        let at = (at.0 as f32 + 16.0, at.1 as f32 + 16.0);
        let ahead = way(between.cars[slot].angle + 180.0);
        let seed = mixed(now.tick as i32, slot as i32 + 9);
        let light = (Glow::Fire, 180.0);
        self.picture
            .shine(on(at, ahead, 16.0), 48.0, light, &look.gives_back);
        let (way, far) = match hit {
            Some(hit) => {
                // The sparks stay where the shot hit, while the muzzle goes on with its car.
                let hit = self.in_picture((hit.0 * TIMES, hit.1 * TIMES));
                let x = hit.0 as f32 + 16.0 - at.0;
                let y = (hit.1 as f32 + 16.0 - at.1) * TALL;
                let far = (x * x + y * y).sqrt();
                (if far > 1.0 { (x / far, y / far) } else { ahead }, far)
            }
            None => (ahead, REACH * SCALE as f32),
        };
        // Each tick's bullet is caught somewhere else on its way.
        let long = (far * 0.45).min(TRACE);
        let start = 24.0 + (far - long - 24.0).max(0.0) * part(seed, 3);
        let end = (start + long).min(far);
        if end > start + 8.0 {
            let (from, to) = (on(at, way, start), on(at, way, end));
            self.picture.streak(from, to, 2.6, &look.sparks);
        }
        let half = 20.0 + 6.0 * part(seed, 4);
        let place = Place {
            at: on(at, ahead, -MUZZLE * half),
            turn: ahead,
            half: (half, half),
        };
        let flash = look.shapes.flash(seed as usize % KINDS);
        self.picture.stamp(flash, &look.fire, place);
    }

    /// The sparks of a hit at this place on the track, `which` of the original's pictures: three for
    /// each kind, one after the other.
    pub(super) fn sparks(&mut self, look: &Slick, hit: (i32, i32), which: usize, now: Now) {
        let came = now.tick.wrapping_sub((which % 3) as u32);
        if self.hurts(hit, came) {
            return;
        }
        let at = self.in_picture(hit);
        let at = (at.0 as f32 + 16.0, at.1 as f32 + 16.0);
        let age = (which % 3) as f32 + now.since + 0.5;
        // The same ones for the three ticks they show.
        let seed = mixed(came as i32, mixed(hit.0, hit.1) as i32);
        let half = 15.0 - 3.0 * age;
        let place = Place {
            at,
            turn: any_way(seed, 9),
            half: (half, half),
        };
        let ball = look.shapes.ball(seed as usize % KINDS);
        self.picture
            .stamp(ball, &look.fire.at(1.5 - 0.25 * age, 0.0), place);
        let ramp = look.sparks.at(1.1 - 0.2 * age, 0.0);
        for spark in 0..5 {
            let way = any_way(seed, spark);
            let fast = 7.0 + 8.0 * part(seed, spark + 20);
            let end = 8.0 + fast * age;
            let start = (end - 7.0 - fast).max(1.0);
            self.picture
                .streak(on(at, way, start), on(at, way, end), 2.2, &ramp);
        }
    }
}
