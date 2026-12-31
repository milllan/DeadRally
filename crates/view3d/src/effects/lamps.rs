//! The lamps: head and tail of the cars, brakes, and the mines' that blink. What a driver has to see
//! is never thinned.

use super::frame::{Frame, of_car};
use super::lights::{Beam, pulse};
use super::shapes::{BEAM, GLOW};
use super::space::{Vec3, ahead, dot, on, place, smooth, sub, times, unit};
use super::sprites::{Lies, Of, Sprite, WET};

const HEAD: Vec3 = [1.0, 0.84, 0.56];
const RED: Vec3 = [1.0, 0.045, 0.02];
/// How far the headlights reach, the player's and the others', in metres.
const FAR: (f32, f32) = (26.0, 20.0);

impl Frame<'_> {
    pub(super) fn lamps(&mut self) {
        let dark = self.air.lamps;
        for slot in 0..self.cars.len() {
            let car = self.cars[slot];
            if !(car.shows && car.lit) {
                continue;
            }
            let body = self.body(slot);
            let front = ahead(car.angle);
            let [forward, aside, up] = body.head;
            for side in [-1.0, 1.0] {
                let at = of_car(&car, [forward, aside * side, up]);
                self.lens(at, front, (HEAD, 0.1, 0.52), 0.25 + 0.6 * dark);
                if self.air.rain > 0.0 && dark > 0.3 {
                    // Rain and spray show the light itself.
                    let way = unit([front[0], -0.045, front[2]]);
                    let beam = Sprite::new(BEAM, Lies::Along, Of::Light)
                        .at(at)
                        .along(way, 8.5, 1.5)
                        .tint(times(HEAD, 0.075 * dark), 1.0);
                    self.sprites.push(beam);
                }
            }
            let own = slot == self.player;
            let at = of_car(&car, [forward - 0.1, 0.0, up]);
            let much = 0.1 + 0.95 * dark;
            let far = if own { FAR.0 } else { FAR.1 };
            let ground = self.ground;
            let beam = Beam::new(at, front, far, times(HEAD, much), |x, z| {
                let pixels = super::space::PIXELS;
                ground.is_wall([x * pixels, z * pixels / super::space::TALL])
            });
            self.lights.beams.push(beam);
            // What comes back from the road shows the car.
            self.lights.add(at, 3.6, HEAD, 0.13 * dark);
            self.tail(slot, front);
        }
    }

    fn tail(&mut self, slot: usize, front: Vec3) {
        let car = self.cars[slot];
        let dark = self.air.lamps;
        let (strong, size) = if car.braking {
            (1.0, 0.62)
        } else {
            (0.4 * dark, 0.3)
        };
        if strong <= 0.0 {
            return;
        }
        let [back, aside, up] = self.body(slot).tail;
        let behind = times(front, -1.0);
        for side in [-1.0, 1.0] {
            let at = of_car(&car, [back, aside * side, up]);
            self.lens(at, behind, (RED, 0.12, size), strong);
        }
        let at = of_car(&car, [back - 0.9, 0.0, 0.3]);
        let far = if car.braking { 4.2 } else { 2.4 };
        self.lights.add(at, far, RED, strong * (0.1 + 0.4 * dark));
        if car.braking {
            self.mirrored(
                of_car(&car, [back, 0.0, up]),
                0.7,
                times(RED, 0.3 + 0.35 * dark),
            );
        }
    }

    /// A lamp's glass and the glow round it, as much of it as shines towards the eye.
    fn lens(&mut self, at: Vec3, way: Vec3, (colour, glass, glow): (Vec3, f32, f32), much: f32) {
        let to_eye = unit(sub(self.eye, at));
        let facing = smooth(-0.15, 0.8, dot(to_eye, way));
        if facing * much < 0.01 {
            return;
        }
        let at = on(at, to_eye, 0.12);
        let lens = Sprite::new(GLOW, Lies::Facing, Of::Light)
            .at(at)
            .sized(glass * 1.9, 0.0)
            .tint(times(colour, 1.5 * facing * much), 1.0)
            .before(0.1);
        self.sprites.push(lens);
        let pale: Vec3 = std::array::from_fn(|k| colour[k] * 0.5);
        self.glow(at, glow * (0.6 + 0.4 * facing), pale, facing * much);
    }

    /// The streak a light leaves on a wet road, from under it towards the eye.
    pub(super) fn mirrored(&mut self, at: Vec3, wide: f32, colour: Vec3) {
        if !self.wet {
            return;
        }
        let flat = [self.eye[0] - at[0], 0.0, self.eye[2] - at[2]];
        let far = dot(flat, flat).sqrt();
        // Where a mirror on the ground would show it.
        let there = far * at[1] / (at[1] + self.eye[1]);
        let way = unit(flat);
        let half = (there * 0.75).clamp(0.9, 4.5);
        let middle = on([at[0], 0.03, at[2]], way, there + half * 0.35);
        let sprite = Sprite::new(GLOW, Lies::Flat, Of::Light)
            .at(middle)
            .along(way, half, wide)
            .tint(colour, 1.0)
            .with(WET);
        self.sprites.push(sprite);
    }

    /// Every armed mine's lamp: seen by day too, and through what hangs in the air.
    pub(super) fn mines(&mut self) {
        let pulse = pulse(self.time);
        let on = 0.3 + 0.7 * smooth(0.3, 0.6, pulse);
        let dark = self.air.lamps;
        for mine in self.mines {
            let at = place(*mine, 0.24);
            let to_eye = unit(sub(self.eye, at));
            let lens = Sprite::new(GLOW, Lies::Facing, Of::Light)
                .at(super::space::on(at, to_eye, 0.3))
                .sized(0.2, 0.0)
                .tint(times([1.0, 0.16, 0.05], 0.5 + 1.1 * on), 1.0);
            self.sprites.push(lens);
            self.glow(at, 0.5 + 0.25 * on, RED, 0.55 * on);
            self.lights.add(at, 1.9, RED, on * (0.25 + 0.75 * dark));
            self.mirrored(at, 0.25, times(RED, 0.3 * on));
        }
    }
}
