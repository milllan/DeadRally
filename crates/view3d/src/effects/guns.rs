//! A gun's flash, its bullets' traces, and what they do where they hit: the glow and the hot metal off a
//! car, the sparks off a wall. A gun fires on every tick; flash after flash is a steady light, so
//! each looks different, and only every other bullet has a trace.

use deadrally_core::world::Shot;

use super::colours::ROW_FIRE;
use super::fire::FIRELIGHT;
use super::frame::Frame;
use super::shapes::{BALLS, FLASHES};
use super::space::{
    TICK, Vec3, add, ahead, dot, either, length, mixed, on, part, place, right_of, smooth, speed,
    sub, times, unit,
};
use super::sprites::{Lies, MIRRORED, Of, Sprite};
use super::ways::CarNow;

/// How long what flies off a car is seen, and off a wall, in ticks.
const HIT: f32 = 26.0;
const SPARK: f32 = 30.0;
/// How long a flash shows, in ticks, after the half of one before its own: over one in all, or some frames
/// would have none.
const FLASHES_FOR: f32 = 0.85;
/// From nearer than so many metres it is drawn smaller.
const CLOSE: f32 = 6.0;
/// Every trace has got to its end after so many.
const SHOT: f32 = 6.0;
/// How fast a bullet's trace goes, in metres a tick, and how long it is at most.
const FAST: f32 = 5.6;
const TRACE: f32 = 3.4;
/// How far a shot reaches (`race/guns.rs`), in the original's pixels.
const REACH: f32 = 130.0;
/// What falls, in metres and seconds.
pub(super) const FALLS: Vec3 = [0.0, -13.0, 0.0];

impl Frame<'_> {
    pub(super) fn shots(&mut self) {
        let births = self.births;
        for shot in &births.shots {
            let Some(car) = self.cars.get(shot.slot).copied() else {
                continue;
            };
            let Some(age) = self.since(shot.born, SHOT) else {
                continue;
            };
            let seed = mixed(shot.born as i32, shot.slot as i32 + 9);
            let way = ahead(shot.angle);
            // The flash goes along with its car; the bullet has left it.
            if age < FLASHES_FOR {
                self.flash(self.muzzle(shot, &car), way, seed);
            }
            if shot.born % 2 == 0 {
                let Some(was) = self.ways[shot.slot].at(self.when(shot.born)) else {
                    continue;
                };
                let from = self.muzzle(shot, &was);
                let far = shot.far.unwrap_or(REACH) / super::space::PIXELS;
                let head = (0.8 + age * FAST).min(far);
                let tail = (0.8 + age * FAST - TRACE).max(0.6);
                if head > tail + 0.2 {
                    // It drops a little on its way, to where it hits a car or the road's side.
                    let along = unit(add(way, [0.0, -0.012, 0.0]));
                    self.streak(on(from, along, tail), along, (head - tail, 0.024), 1.0);
                }
            }
        }
    }

    /// Where a shot leaves its car, which is there now: the race has it as far out as the longest car's
    /// front, so it is brought back to this one's.
    fn muzzle(&self, shot: &Shot, car: &CarNow) -> Vec3 {
        let body = self.body(shot.slot);
        let high = body.gun_high;
        let at = place([car.x + shot.muzzle[0], car.y + shot.muzzle[1]], high);
        let way = ahead(car.angle);
        let out = dot(sub(at, place([car.x, car.y], high)), way);
        on(at, way, (body.head[0] + 0.1 - out).min(0.0))
    }

    fn flash(&mut self, at: Vec3, way: Vec3, seed: u32) {
        // From the seat of its own car one is so near that it would hide what is shot at.
        let near = (length(sub(at, self.eye)) / CLOSE).clamp(0.4, 1.0);
        let long = (1.1 + 0.6 * part(seed, 4)) * near;
        let picture = FLASHES.0 + seed % FLASHES.1;
        let sprite = Sprite::new(picture, Lies::Along, Of::Heat(ROW_FIRE))
            .at(on(at, way, -0.16))
            .along(way, long, (0.36 + 0.12 * part(seed, 5)) * near)
            .heat(1.15, 0.0)
            .hides(0.5)
            .with(if seed & 32 == 0 { MIRRORED } else { 0 });
        self.sprites.push(sprite);
        // Seen from behind or ahead it is a star.
        let star = Sprite::new(BALLS.0 + seed % BALLS.1, Lies::Facing, Of::Heat(ROW_FIRE))
            .at(on(at, way, 0.1))
            .sized((0.22 + 0.1 * part(seed, 6)) * near, part(seed, 7) * 6.0)
            .heat(1.5, 0.05)
            .hides(0.4);
        self.sprites.push(star);
        self.glow(on(at, way, 0.3), 0.85, FIRELIGHT, 0.2);
        self.lights.add(on(at, way, 1.2), 3.4, FIRELIGHT, 0.24);
    }

    /// Hot metal: it flies off with this speed, falls, and is out as it gets to the ground.
    pub(super) fn piece(&mut self, from: Vec3, goes: Vec3, seconds: f32, (wide, much): (f32, f32)) {
        let at = on(on(from, goes, seconds), FALLS, 0.5 * seconds * seconds);
        let now = on(goes, FALLS, seconds);
        let long = (length(now) * 0.02)
            .clamp(0.06, 0.6)
            .min(length(sub(at, from)) + 0.05);
        let along = unit(now);
        let tail = on(at, along, -long);
        if at[1] > 0.0 && tail[1] > -0.1 {
            self.streak(tail, along, (long, wide), much);
        }
    }

    /// The glow of a shot where it hits, for three ticks as the original's.
    fn struck(&mut self, at: Vec3, age: f32, seed: u32) {
        if age < 4.0 {
            let ball = Sprite::new(BALLS.0 + seed % BALLS.1, Lies::Facing, Of::Heat(ROW_FIRE))
                .at(at)
                .sized(0.34 - 0.05 * age, part(seed, 9) * 6.0)
                .heat(1.55 - 0.2 * age, 0.05 * age)
                .hides(0.5)
                .before(0.35);
            self.sprites.push(ball);
        }
    }

    /// The shots that hurt a car: the player's own and those on the player's car more than the others'.
    pub(super) fn hits(&mut self) {
        let births = self.births;
        for hit in &births.hits {
            let Some(car) = self.cars.get(hit.target).copied().filter(|car| car.shows) else {
                continue;
            };
            let Some(age) = self.since(hit.born, HIT) else {
                continue;
            };
            let seed = mixed(
                hit.born as i32,
                hit.target as i32 * 4 + i32::from(hit.players),
            );
            // On the body's side that the shot came from, a little out of the paint.
            let way = ahead(hit.angle);
            let at = place(
                [car.x + hit.off[0], car.y + hit.off[1]],
                0.55 + 0.35 * part(seed, 1),
            );
            self.struck(on(at, way, -0.25), age, seed);
            if !hit.sprays {
                continue;
            }
            let (lasts, pieces, fast, wide, light) = if hit.players {
                (HIT, 11, 8.5, 0.024, 0.75)
            } else {
                (HIT * 0.6, 5, 5.5, 0.018, 0.0)
            };
            let gone = age / lasts;
            if gone >= 1.0 {
                continue;
            }
            self.lights
                .add(at, 3.4, FIRELIGHT, light * (1.0 - age / 5.0).max(0.0));
            let when = self.when(hit.born);
            let Some(was) = self.ways[hit.target].at(when) else {
                continue;
            };
            let from = place([was.x + hit.off[0], was.y + hit.off[1]], at[1]);
            // What flies off keeps most of the car's own speed.
            let carried = times(speed(self.ways[hit.target].goes(when)), 0.85);
            for piece in 0..pieces {
                let side = if piece % 2 == 0 { 1.0 } else { -1.0 };
                let mut goes = times(way, -1.5 + 3.5 * part(seed, piece + 10));
                goes = on(
                    goes,
                    right_of(way),
                    side * fast * (0.25 + 0.75 * part(seed, piece + 30)),
                );
                goes = add(
                    goes,
                    [0.0, fast * (0.15 + 0.5 * part(seed, piece + 50)), 0.0],
                );
                let much = smooth(1.0, 0.35, gone * (0.8 + 0.4 * part(seed, piece + 70)));
                self.piece(from, add(goes, carried), age * TICK, (wide, 1.1 * much));
            }
        }
    }

    /// A shot into a wall.
    pub(super) fn sparks(&mut self) {
        let births = self.births;
        for spark in &births.sparks {
            let Some(age) = self.since(spark.born, SPARK) else {
                continue;
            };
            let seed = mixed(
                spark.born as i32,
                mixed(spark.at[0] as i32, spark.at[1] as i32) as i32,
            );
            let at = place(spark.at, 0.5 + 0.5 * part(seed, 1));
            self.struck(at, age, seed);
            // A gun held on a wall is no fountain: a few pieces of every other shot.
            if spark.born % 3 != 0 {
                continue;
            }
            self.lights
                .add(at, 2.4, FIRELIGHT, 0.35 * (1.0 - age / 4.0).max(0.0));
            for piece in 0..5 {
                let goes = [
                    either(seed, piece + 10) * 6.0,
                    1.0 + 4.0 * part(seed, piece + 30),
                    either(seed, piece + 50) * 6.0,
                ];
                let much = smooth(1.0, 0.4, age / SPARK * 1.3);
                self.piece(at, goes, age * TICK, (0.02, 0.9 * much));
            }
        }
    }
}
