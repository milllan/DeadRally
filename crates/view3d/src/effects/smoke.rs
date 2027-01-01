//! What hangs in the air: the tires' smoke, that of a damaged car and of a wreck, dust off the ground
//! and water thrown up behind the cars. All of it thins out soon, and more so near the eye and
//! before the player's car ([`THINS`]), so that the road is never hidden for long.

use deadrally_core::world::Spray;

use super::frame::Frame;
use super::shapes::{DROPS, PUFFS};
use super::space::{
    TICK, Vec3, add, ahead, either, mix, mixed, on, part, place, right_of, smooth, speed, times,
};
use super::sprites::{Lies, MIRRORED, Of, Sprite, THINS};
use super::ways::fast;
use crate::bodies::WRECK;

/// How long the tires' smoke hangs, in ticks, and water off a wet road.
const PUFF: f32 = 52.0;
const SPRAY: f32 = 34.0;
/// Water in the air, by day's light.
const WATER: Vec3 = [0.62, 0.68, 0.78];
/// The wind over the track, in metres a second.
const WIND: Vec3 = [0.7, 0.0, 0.45];

/// The smoke of a car by its damage: the ticks from one puff to the next and how long each lasts,
/// how thick it is, how far it grows, in metres, and how black it is.
struct Kind {
    every: u32,
    lasts: f32,
    thick: f32,
    grows: f32,
    black: f32,
}

const DAMAGED: [Kind; 3] = [
    Kind {
        every: 3,
        lasts: 62.0,
        thick: 0.22,
        grows: 0.65,
        black: 0.0,
    },
    Kind {
        every: 2,
        lasts: 80.0,
        thick: 0.5,
        grows: 1.0,
        black: 0.5,
    },
    Kind {
        every: 2,
        lasts: 95.0,
        thick: 0.68,
        grows: 1.3,
        black: 0.92,
    },
];
const WRECKED: Kind = Kind {
    every: 6,
    lasts: 132.0,
    thick: 0.56,
    grows: 1.75,
    black: 0.97,
};

/// The ticks from one puff of dust to the next, and how long it lasts.
const DUST: (u32, f32) = (4, 60.0);

/// Where the wheels are, off the middle of the car (`race/marks.rs`), in the original's pixels.
const WHEELS: (f32, f32) = (11.1, 4.5);

impl Frame<'_> {
    /// One heap of smoke.
    fn heap(&mut self, seed: u32, at: Vec3, half: f32, (tint, much): (Vec3, f32), less: f32) {
        if much < 0.004 {
            return;
        }
        let picture = PUFFS.0 + seed % PUFFS.1;
        // Lit from above, so it is not turned far; every other one is the other way round.
        let turned = either(seed, 90) * 0.7;
        let sprite = Sprite::new(picture, Lies::Facing, Of::Smoke)
            .at(at)
            .sized(half, turned)
            .tint(tint, much)
            .heat(1.0, less)
            .soft(half * 0.7)
            .before(half * 0.35)
            .with(THINS | if seed & 64 == 0 { MIRRORED } else { 0 });
        self.sprites.push(sprite);
    }

    /// The tires' smoke.
    pub(super) fn tires(&mut self) {
        let births = self.births;
        for puff in &births.puffs {
            let Some(age) = self.since(puff.born, PUFF) else {
                continue;
            };
            let gone = age / PUFF;
            let seed = mixed(puff.at[0] as i32 * 7 + puff.born as i32, puff.at[1] as i32);
            let left = 1.0 - gone;
            // Fast out at first, as the air stops it.
            let out = 1.0 - left * left * left;
            let goes = speed(puff.goes);
            let mut at = place(puff.at, 0.28 + 0.75 * out);
            at = on(at, goes, 0.09 * out);
            at = on(at, WIND, age * TICK);
            at = add(
                at,
                [
                    either(seed, 1) * 0.55 * out,
                    0.0,
                    either(seed, 2) * 0.55 * out,
                ],
            );
            let half = 0.36 + (1.05 + 0.45 * part(seed, 3)) * out;
            // On earth it is the ground that flies.
            let tint = if self.ground.is_earth() && !self.wet {
                self.dust_colour(puff.at)
            } else {
                self.colours.smoke
            };
            let wet = if self.wet { 0.55 } else { 1.0 };
            let much = 0.4 * smooth(0.0, 0.06, gone) * left.powf(1.3) * wet;
            self.heap(seed, at, half, (tint, much), 0.24 * gone);
        }
    }

    /// The smoke a damaged car leaves behind it, out of its nose; and a wreck's, which stands over it.
    pub(super) fn damage(&mut self) {
        for (slot, way) in self.ways.iter().enumerate() {
            let kinds = DAMAGED.iter().zip(1..).chain([(&WRECKED, WRECK)]);
            for (kind, damage) in kinds {
                let last = (self.time / kind.every as f32) as u32;
                let count = (kind.lasts / kind.every as f32) as u32;
                for which in last.saturating_sub(count)..=last {
                    let born = (which * kind.every) as f32;
                    let Some(car) = way.at(born).filter(|car| car.shows && car.damage == damage)
                    else {
                        continue;
                    };
                    let gone = (self.time - born) / kind.lasts;
                    if !(0.0..1.0).contains(&gone) {
                        continue;
                    }
                    let seed = mixed(which as i32, slot as i32 * 5 + damage as i32);
                    self.damaged(kind, (car.x, car.y, car.angle), way.goes(born), gone, seed);
                }
            }
        }
    }

    fn damaged(
        &mut self,
        kind: &Kind,
        (x, y, angle): (f32, f32, f32),
        goes: [f32; 2],
        gone: f32,
        seed: u32,
    ) {
        let seconds = gone * kind.lasts * TICK;
        let left = 1.0 - gone;
        let nose = on(place([x, y], 0.85), ahead(angle), 1.15);
        let out = 1.0 - left * left;
        let rises = if kind.black > 0.95 { 2.6 } else { 1.5 };
        let mut at = add(
            nose,
            [
                either(seed, 4) * 0.28,
                rises * seconds * (0.8 + 0.4 * part(seed, 5)),
                either(seed, 6) * 0.28,
            ],
        );
        at = on(at, speed(goes), 0.16 * out);
        at = on(at, WIND, seconds * (1.0 + seconds));
        at = add(
            at,
            [
                either(seed, 7) * 0.5 * out,
                0.0,
                either(seed, 8) * 0.5 * out,
            ],
        );
        let half = 0.22 + kind.grows * out * (0.8 + 0.4 * part(seed, 9));
        let (grey, black) = (self.colours.smoke, self.colours.soot);
        // Black as it comes out, and greyer as it thins.
        let dark = kind.black * (0.86 - 0.3 * gone);
        let tint = std::array::from_fn(|k| mix(grey[k] * 0.8, black[k], dark));
        let much = kind.thick * smooth(0.0, 0.08, gone) * left.powf(1.2);
        self.heap(seed, at, half, (tint, much), 0.3 * gone);
    }

    /// The colour of the dust of a place: the ground's, paler.
    pub(super) fn dust_colour(&self, at: [f32; 2]) -> Vec3 {
        let ground = self.ground.colour(at);
        let bright = ground.iter().sum::<f32>() / 3.0;
        ground.map(|part| mix(part, bright, 0.25) * 1.5 + 0.035)
    }

    /// Dust from under the wheels of a car that drives on earth or beside the road.
    pub(super) fn dust(&mut self) {
        let (every, lasts) = DUST;
        let last = (self.time / every as f32) as u32;
        for (slot, way) in self.ways.iter().enumerate() {
            for which in last.saturating_sub((lasts / every as f32) as u32)..=last {
                // The cars do not all raise it in the same tick.
                let born = (which * every) as f32 - (slot % 4) as f32;
                let gone = (self.time - born) / lasts;
                let Some(car) = way.at(born).filter(|car| car.shows) else {
                    continue;
                };
                let goes = way.goes(born);
                let fast = smooth(6.0, 26.0, fast(goes));
                if fast <= 0.0 || !(0.0..1.0).contains(&gone) {
                    continue;
                }
                let wheel = if which % 2 == 0 { 1.0 } else { -1.0 };
                let (front, right) = (ahead(car.angle), right_of(ahead(car.angle)));
                let under = [
                    car.x - front[0] * WHEELS.0 + right[0] * WHEELS.1 * wheel,
                    car.y - (front[2] * WHEELS.0 - right[2] * WHEELS.1 * wheel) / 1.2,
                ];
                let much = self.ground.dust(under) * fast;
                if much <= 0.0 {
                    continue;
                }
                let seed = mixed(which as i32, slot as i32 + 300);
                let left = 1.0 - gone;
                let out = 1.0 - left * left * left;
                let mut at = place(under, 0.2 + 0.9 * out);
                at = on(at, speed(goes), 0.12 * out);
                at = on(at, right, wheel * 0.7 * out + either(seed, 1) * 0.4 * out);
                at = on(at, WIND, gone * lasts * TICK);
                let half = 0.3 + (1.0 + 0.5 * part(seed, 2)) * out;
                let tint = self.dust_colour(under);
                let much = 0.62 * much * smooth(0.0, 0.07, gone) * left.powf(1.3);
                self.heap(seed, at, half, (tint, much), 0.26 * gone);
            }
        }
    }

    /// Water behind the cars on a wet road, and up from a puddle they go through. There is none near
    /// a mine: nobody shall drive over one for it.
    pub(super) fn spray(&mut self) {
        const CLEAR: f32 = 18.0;
        let births = self.births;
        for spray in &births.spray {
            let mines = self.mines.iter();
            let near = |mine: &[f32; 2]| {
                (mine[0] - spray.at[0])
                    .abs()
                    .max((mine[1] - spray.at[1]).abs())
                    < CLEAR
            };
            if mines.clone().any(near) {
                continue;
            }
            let Some(age) = self.since(spray.born, SPRAY) else {
                continue;
            };
            let gone = age / SPRAY;
            let seed = mixed(
                spray.at[0] as i32 * 3 + spray.born as i32,
                spray.at[1] as i32,
            );
            if spray.splash {
                self.splash(spray, age, seed);
                continue;
            }
            let left = 1.0 - gone;
            let out = 1.0 - left * left * left;
            let mut at = place(spray.at, 0.22 + 0.7 * out);
            // It hangs behind the car, drawn after it for a while.
            at = on(at, speed(spray.goes), 0.13 * out);
            at = add(
                at,
                [
                    either(seed, 1) * 0.6 * out,
                    0.0,
                    either(seed, 2) * 0.6 * out,
                ],
            );
            let half = 0.26 + (0.62 + 0.4 * part(seed, 3)) * out;
            let much = spray.much * (0.3 + 0.7 * part(seed, 4));
            let much = 0.42 * much * smooth(0.0, 0.08, gone) * left * left.sqrt();
            let tint = WATER;
            self.heap(seed, at, half, (tint, much), 0.3 * gone);
        }
    }

    /// A sheet of water up to the side.
    fn splash(&mut self, spray: &Spray, age: f32, seed: u32) {
        const LASTS: f32 = 26.0;
        let gone = age / LASTS;
        if gone >= 1.0 {
            return;
        }
        let left = 1.0 - gone;
        let much = (spray.much / 2.4).min(1.0);
        let goes = speed(spray.goes);
        // Up and down again.
        let high = 4.0 * gone * left;
        let at = on(place(spray.at, 0.0), goes, 0.16 * (1.0 - left * left));
        let tall = (0.45 + 1.35 * high * (0.7 + 0.6 * part(seed, 5))) * (0.55 + 0.45 * much);
        let wide = 0.45 + 0.75 * gone + 0.25 * part(seed, 6);
        let lean = [either(seed, 7) * 0.35, 1.0, either(seed, 8) * 0.35];
        let sprite = Sprite::new(DROPS.0 + seed % DROPS.1, Lies::Along, Of::Smoke)
            .at(at)
            .along(super::space::unit(add(lean, times(goes, 0.02))), tall, wide)
            .tint(
                WATER,
                0.85 * much * smooth(0.0, 0.05, gone) * smooth(1.0, 0.35, gone),
            )
            .heat(1.15, 0.35 * gone)
            .with(THINS | if seed & 64 == 0 { MIRRORED } else { 0 });
        self.sprites.push(sprite);
        let at = add(at, [0.0, 0.3 + 0.5 * high, 0.0]);
        let much = 0.2 * much * smooth(0.0, 0.1, gone) * left;
        self.heap(seed, at, 0.4 + 0.8 * gone, (WATER, much), 0.2 * gone);
    }
}
