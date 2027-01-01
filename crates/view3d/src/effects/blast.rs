//! The blast of a mine, and a smaller one of a car that is wrecked: a flash that lights everything
//! round it, a ball of fire that rises and comes apart, a breath of dust that goes out over the
//! ground, earth and sparks thrown up, and the smoke it leaves.

use super::colours::ROW_FIRE;
use super::fire::FIRELIGHT;
use super::frame::Frame;
use super::guns::FALLS;
use super::shapes::{BALLS, CLOD, PUFFS, RING};
use super::space::{TICK, Vec3, add, either, mix, mixed, on, part, place, smooth, times};
use super::sprites::{Lies, MIRRORED, Of, Sprite, THINS};

/// How long its smoke hangs, in ticks.
const BLAST: f32 = 120.0;
/// How long the fire of it lasts, in ticks: half as long again as the original's, which is seen
/// from further off.
const BURNS: f32 = 32.0;

/// Its flash's light.
const FLASH: Vec3 = [1.0, 0.66, 0.3];

impl Frame<'_> {
    pub(super) fn blasts(&mut self) {
        let births = self.births;
        for blast in &births.blasts {
            let Some(age) = self.since(blast.born, BLAST) else {
                continue;
            };
            let colour = self.dust_colour(blast.at);
            let seed = mixed(blast.at[0] as i32, blast.at[1] as i32);
            self.blast((place(blast.at, 0.25), seed), age, 1.0, colour);
        }
        for slot in 0..self.cars.len() {
            let car = self.cars[slot];
            let Some(at) = car.wrecked_at else { continue };
            let Some(age) = self.since(at, BLAST) else {
                continue;
            };
            // Where it was wrecked: the blast stays behind as it rolls on.
            let Some(was) = self.ways[slot].at(self.when(at)) else {
                continue;
            };
            let from = place([was.x, was.y], 0.9);
            let soot = self.colours.soot;
            self.blast((from, mixed(slot as i32, at as i32)), age, 0.72, soot);
        }
    }

    fn blast(&mut self, (at, seed): (Vec3, u32), age: f32, size: f32, earth: Vec3) {
        let seconds = age * TICK;
        let burnt = (age / BURNS).min(1.0);
        let left = 1.0 - burnt;
        // Fast at first, as the air stops it.
        let gone = 1.0 - left * left * left;
        self.lights
            .add(at, 15.0 * size, FIRELIGHT, 1.7 * size * left * left);
        self.lights
            .add(at, 9.0 * size, FLASH, 1.1 * size * smooth(7.0, 0.0, age));
        self.glow(
            add(at, [0.0, 0.8 * size, 0.0]),
            4.0 * size,
            FLASH,
            0.42 * smooth(6.0, 0.0, age),
        );
        self.glow(
            add(at, [0.0, 1.2 * size, 0.0]),
            3.6 * size,
            FIRELIGHT,
            0.28 * left * left,
        );
        self.mirrored(
            add(at, [0.0, size, 0.0]),
            2.2 * size,
            times(FIRELIGHT, 0.5 * left * left),
        );
        self.ring((at, seed), age, size, earth);
        self.after((at, seed), age, size, earth);
        if burnt < 1.0 {
            // One ball in the middle, and others that it throws out and up.
            for which in 0..12 {
                let own = mixed(seed as i32, which + 100);
                let turn = which as f32 * 2.4 + part(own, 1);
                let aside = if which == 0 {
                    0.0
                } else {
                    0.35 + 1.25 * part(own, 2)
                };
                let far = size * aside * gone;
                let lift = if which == 0 {
                    0.7
                } else {
                    0.1 + 1.9 * part(own, 3)
                };
                let up = size * (0.3 + lift * gone + 1.1 * burnt * burnt);
                let place = add(at, [turn.cos() * far, up, turn.sin() * far]);
                let large = if which == 0 {
                    1.5
                } else {
                    0.65 + 0.6 * part(own, 4)
                };
                let half = size * (0.35 + large * gone);
                // White for the first third, then it cools, some of it sooner.
                let cold = smooth(0.08, 0.7 + 0.35 * part(own, 5), burnt);
                let ball = Sprite::new(BALLS.0 + own % BALLS.1, Lies::Facing, Of::Heat(ROW_FIRE))
                    .at(place)
                    .sized(half, part(own, 6) * 6.0 + 0.4 * burnt)
                    .heat(1.7 - 0.6 * cold, 0.98 * cold)
                    .hides(0.42)
                    .before(0.8 * size)
                    .soft(0.25);
                self.sprites.push(ball);
            }
        }
        // What flies off.
        let sparks = smooth(46.0, 16.0, age);
        for which in 0..16 {
            let own = mixed(seed as i32, which + 200);
            let turn = part(own, 1) * std::f32::consts::TAU;
            let out = size * (3.5 + 9.0 * part(own, 2));
            let up = size * (4.0 + 8.0 * part(own, 3));
            let goes = [turn.cos() * out, up, turn.sin() * out];
            if sparks > 0.0 {
                self.piece(at, goes, seconds, (0.032, 1.3 * sparks));
            }
        }
        self.clods((at, seed), seconds, size, earth);
    }

    /// The breath of dust that goes out over the ground.
    fn ring(&mut self, (at, seed): (Vec3, u32), age: f32, size: f32, earth: Vec3) {
        const LASTS: f32 = 26.0;
        let part_gone = age / LASTS;
        if part_gone >= 1.0 {
            return;
        }
        let left = 1.0 - part_gone;
        let out = 1.0 - left * left;
        let half = size * (1.2 + 5.6 * out);
        let sprite = Sprite::new(RING, Lies::Flat, Of::Smoke)
            .at([at[0], 0.05, at[2]])
            .along([1.0, 0.0, 0.0], half, half)
            .tint(times(earth, 1.6), 0.3 * left * left);
        self.sprites.push(sprite);
        for which in 0..8 {
            let own = mixed(seed as i32, which + 400);
            let turn = (which as f32 + part(own, 1)) * std::f32::consts::TAU / 8.0;
            let far = half * 0.72;
            let puff = Sprite::new(PUFFS.0 + own % PUFFS.1, Lies::Facing, Of::Smoke)
                .at(add(
                    [at[0], 0.0, at[2]],
                    [turn.cos() * far, 0.25 + 0.3 * out, turn.sin() * far],
                ))
                .sized(size * (0.45 + 0.85 * out), either(own, 2) * 0.6)
                .tint(earth, 0.36 * left * left)
                .heat(1.0, 0.2 * part_gone)
                .soft(0.5)
                .with(THINS);
            self.sprites.push(puff);
        }
    }

    /// The smoke it leaves: lit by its fire first, then a grey cloud that goes with the wind.
    fn after(&mut self, (at, seed): (Vec3, u32), age: f32, size: f32, earth: Vec3) {
        let gone = age / BLAST;
        if !(0.1..1.0).contains(&gone) {
            return;
        }
        let left = 1.0 - gone;
        let out = 1.0 - left * left * left;
        for which in 0..9 {
            let own = mixed(seed as i32, which + 300);
            let turn = which as f32 * 2.4;
            let far = size * (0.3 + 1.7 * part(own, 1)) * out;
            let up = size * (0.5 + (0.8 + 3.0 * part(own, 2)) * out);
            let drift = age * TICK;
            let place = add(
                at,
                [
                    turn.cos() * far + 0.8 * drift,
                    up,
                    turn.sin() * far + 0.5 * drift,
                ],
            );
            let half = size * (0.6 + (1.0 + 0.7 * part(own, 3)) * out);
            let dark = self.colours.soot;
            let tint = std::array::from_fn(|k| mix(dark[k], earth[k], 0.3 + 0.4 * part(own, 4)));
            let much = 0.72 * smooth(0.1, 0.3, gone) * left.powf(1.1);
            let puff = Sprite::new(PUFFS.0 + own % PUFFS.1, Lies::Facing, Of::Smoke)
                .at(place)
                .sized(half, either(own, 5) * 0.7)
                .tint(tint, much)
                .heat(1.0, 0.3 * gone)
                .soft(half * 0.6)
                .with(THINS | if own & 64 == 0 { MIRRORED } else { 0 });
            self.sprites.push(puff);
        }
    }

    /// Earth thrown up, which falls again and is gone.
    fn clods(&mut self, (at, seed): (Vec3, u32), seconds: f32, size: f32, earth: Vec3) {
        for which in 0..12 {
            let own = mixed(seed as i32, which + 500);
            let turn = part(own, 1) * std::f32::consts::TAU;
            let out = size * (1.2 + 4.5 * part(own, 2));
            let up = size * (3.5 + 5.5 * part(own, 3));
            let goes = [turn.cos() * out, up, turn.sin() * out];
            let place = on(on(at, goes, seconds), FALLS, 0.5 * seconds * seconds);
            if place[1] < 0.0 {
                continue;
            }
            let half = size * (0.07 + 0.11 * part(own, 4));
            let clod = Sprite::new(CLOD, Lies::Facing, Of::Smoke)
                .at(place)
                .sized(half, part(own, 5) * 6.0 + seconds * 9.0 * either(own, 6))
                .tint(times(earth, 0.55), 1.0);
            self.sprites.push(clod);
        }
    }
}
