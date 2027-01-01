//! What burns: a wreck, the nose of a car that is nearly one, and the jet of a rocket. All of it in the
//! original's shades of fire, and each throws its light.

use super::colours::{ROW_FIRE, ROW_JET, ROW_SPARK};
use super::frame::{Frame, of_car};
use super::shapes::{FIRES, GLOW, JETS, STREAK};
use super::space::{
    TICK, Vec3, add, ahead, either, length, mixed, on, part, place, smooth, speed, sub, times, unit,
};
use super::sprites::{Lies, MIRRORED, Of, Sprite};
use crate::bodies::WRECK;

/// The light of a fire and of a jet: the core's by night (`race/hd/weather/mod.rs`), as light.
pub(super) const FIRELIGHT: Vec3 = [1.0, 0.31, 0.04];
pub(super) const JETLIGHT: Vec3 = [0.95, 0.4, 0.09];

/// The flames of a wreck: where on it, ahead of its middle and aside, and how tall and wide.
const FLAMES: [([f32; 3], f32, f32); 5] = [
    ([0.9, 0.05, 0.5], 2.5, 0.95),
    ([-0.2, -0.35, 0.65], 2.0, 0.8),
    ([-1.1, 0.3, 0.5], 1.75, 0.75),
    ([1.45, -0.4, 0.35], 1.3, 0.6),
    ([0.2, 0.5, 0.45], 1.45, 0.62),
];

/// A flame is whole from so many metres from the eye on, and there is none of it nearer than the first: one
/// looks over the bonnet of one's own wreck from among them, and saw nothing else.
const FROM_EYE: [f32; 2] = [1.4, 3.0];

impl Frame<'_> {
    /// One flame up from its foot.
    pub(super) fn flame(
        &mut self,
        seed: u32,
        at: Vec3,
        (tall, wide): (f32, f32),
        lean: Vec3,
        (times_, less): (f32, f32),
    ) {
        let far = length(sub(add(at, [0.0, tall / 2.0, 0.0]), self.eye));
        let whole = smooth(FROM_EYE[0], FROM_EYE[1], far);
        if whole <= 0.0 {
            return;
        }
        let (tall, wide) = (tall * whole, wide * whole);
        let time = self.time * (0.42 + 0.14 * part(seed, 1)) + part(seed, 2) * FIRES.1 as f32;
        let picture = FIRES.0 + time as u32 % FIRES.1;
        let sprite = Sprite::new(picture, Lies::Along, Of::Heat(ROW_FIRE))
            .at(at)
            .along(unit(add([0.0, 1.0, 0.0], lean)), tall, wide)
            .heat(times_, less)
            .hides(0.7)
            .soft(0.1)
            .before(1.1)
            .with(if seed & 32 == 0 { MIRRORED } else { 0 });
        self.sprites.push(sprite);
    }

    pub(super) fn fires(&mut self) {
        let time = self.time;
        for slot in 0..self.cars.len() {
            let car = self.cars[slot];
            if !car.shows {
                continue;
            }
            // Leaning back as it still rolls.
            let goes = speed(self.ways[slot].goes(time));
            let lean = add(times(goes, -0.035), [0.12, 0.0, 0.08]);
            match car.damage {
                WRECK => {
                    let since = car.wrecked_at.map_or(1000.0, |at| time - at as f32);
                    let grown = 0.35 + 0.65 * smooth(0.0, 36.0, since);
                    for (which, (off, tall, wide)) in FLAMES.iter().enumerate() {
                        let seed = mixed(slot as i32 + 40, which as i32);
                        let breath = 0.9 + 0.2 * (time * 0.11 + part(seed, 3) * 6.0).sin();
                        let size = grown * breath;
                        let at = of_car(&car, *off);
                        self.flame(
                            seed,
                            at,
                            (tall * size, wide * (0.5 + 0.5 * size)),
                            lean,
                            (1.08, 0.0),
                        );
                    }
                    self.embers(slot, of_car(&car, [0.0, 0.0, 1.0]));
                    let flicker = 0.8 + 0.2 * part(mixed(time as i32 / 3, slot as i32), 1);
                    let at = of_car(&car, [0.0, 0.0, 1.0]);
                    self.lights.add(at, 9.5, FIRELIGHT, 1.1 * grown * flicker);
                    self.glow(
                        add(at, [0.0, 0.5, 0.0]),
                        2.6,
                        FIRELIGHT,
                        0.1 * grown * flicker,
                    );
                    self.mirrored(at, 1.3, times(FIRELIGHT, 0.3 * grown * flicker));
                }
                3 => {
                    // It flares up now and then.
                    let seed = mixed(time as i32 / 40, slot as i32 + 90);
                    let on = (time % 40.0) / 40.0;
                    let much = smooth(0.0, 0.2, on) * smooth(1.0, 0.7, on);
                    if part(seed, 1) < 0.62 {
                        let at = of_car(&car, [1.25, either(seed, 2) * 0.3, 0.62]);
                        let tall = (0.7 + 0.6 * part(seed, 3)) * much;
                        self.flame(seed, at, (tall, 0.42 * much), lean, (1.0, 0.05));
                        self.lights.add(at, 3.2, FIRELIGHT, 0.4 * much);
                    }
                }
                _ => {}
            }
        }
    }

    /// Sparks that rise out of a fire.
    fn embers(&mut self, slot: usize, at: Vec3) {
        const LASTS: f32 = 70.0;
        for which in 0..7 {
            let time = self.time / LASTS + part(mixed(which, slot as i32), 1);
            let (round, gone) = (time.floor(), time.fract());
            let seed = mixed(which + round as i32 * 16, slot as i32 + 60);
            let way = [
                0.5 + either(seed, 1) * 0.8 + (gone * 9.0 + part(seed, 2) * 6.0).sin() * 0.5,
                2.6 + 1.6 * part(seed, 3),
                0.3 + either(seed, 4) * 0.8,
            ];
            let from = add(at, [either(seed, 5) * 0.7, 0.0, either(seed, 6) * 0.9]);
            let to = on(from, way, gone * LASTS * TICK * 1.3);
            let much = smooth(0.0, 0.1, gone) * smooth(1.0, 0.4, gone);
            self.streak(to, unit(way), (0.12, 0.022), 0.9 * much);
        }
    }

    /// A thin line of light from its tail `along`, as long and so wide to each side.
    pub(super) fn streak(&mut self, tail: Vec3, along: Vec3, (long, wide): (f32, f32), much: f32) {
        let sprite = Sprite::new(STREAK, Lies::Along, Of::Heat(ROW_SPARK))
            .at(tail)
            .along(along, long, wide)
            .heat(much, 0.0)
            .hides(0.0);
        self.sprites.push(sprite);
    }

    /// Light in the air round a place.
    pub(super) fn glow(&mut self, at: Vec3, half: f32, colour: Vec3, much: f32) {
        if much > 0.003 {
            let sprite = Sprite::new(GLOW, Lies::Facing, Of::Light)
                .at(at)
                .sized(half, 0.0)
                .tint(times(colour, much), 1.0)
                .soft(half * 0.25)
                .before(half * 0.9);
            self.sprites.push(sprite);
        }
    }

    pub(super) fn jets(&mut self) {
        let tick = self.time as i32;
        for slot in 0..self.cars.len() {
            let car = self.cars[slot];
            if !(car.jet && car.shows) {
                continue;
            }
            let seed = mixed(tick, slot as i32);
            let from = of_car(&car, self.body(slot).exhaust);
            let back = times(ahead(car.angle), -1.0);
            let long = 2.1 + 0.5 * part(seed, 1);
            let picture = JETS.0 + tick as u32 % JETS.1;
            for (long, wide, heat) in [(long, 0.42, 1.0), (long * 0.55, 0.22, 1.35)] {
                let sprite = Sprite::new(picture, Lies::Along, Of::Heat(ROW_JET))
                    .at(on(from, back, -0.12))
                    .along(back, long, wide)
                    .heat(heat, 0.0)
                    .hides(0.4)
                    .before(0.25);
                self.sprites.push(sprite);
            }
            // Seen along it, a jet is a disc.
            let ball = Sprite::new(
                super::shapes::BALLS.0 + tick as u32 % 4,
                Lies::Facing,
                Of::Heat(ROW_JET),
            )
            .at(on(from, back, 0.14))
            .sized(0.27 + 0.05 * part(seed, 3), part(seed, 4) * 6.0)
            .heat(1.25, 0.0)
            .hides(0.4)
            .before(0.4);
            self.sprites.push(ball);
            let flicker = 0.85 + 0.3 * part(seed, 2);
            self.glow(on(from, back, 0.5), 1.15, JETLIGHT, 0.24 * flicker);
            let on_ground = on(place([car.x, car.y], 0.4), back, 3.0);
            self.lights.add(on_ground, 4.6, JETLIGHT, 0.75 * flicker);
            self.mirrored(from, 0.45, times(JETLIGHT, 0.3 * flicker));
        }
    }
}
