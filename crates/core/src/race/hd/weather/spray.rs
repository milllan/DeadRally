//! The water that cars throw up behind them on a wet road.

use super::super::moment::{Between, Piece};
use super::super::slick::{Now, any_way, mixed, on, part, way};
use super::super::{Hd, TIMES, quarters};
use super::lamps::Lamps;

/// How long it hangs, in ticks, and how many ticks there are from one puff to the next.
const LASTS: u32 = 26;
const EACH: u32 = 2;
/// The slowest a car throws any up, and the speed at which it is most, in the original's pixels a
/// tick.
const LEAST: f64 = 0.7;
const MOST: f64 = 3.4;

/// A puff of it: where on the track, in quarters of the original's pixels, how much, and the tick
/// it came at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Puff {
    at: (i32, i32),
    much: f32,
    tick: u32,
    seed: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Spray(Vec<Puff>);

impl Hd {
    /// What the cars throw up as they get from the last tick to the next.
    pub(in crate::race::hd) fn throw_up(&mut self) {
        let tick = self.weather.tick;
        let puffs = &mut self.weather.spray.0;
        puffs.retain(|puff| tick.wrapping_sub(puff.tick) < LASTS);
        if !self.weather.sky.is_wet() || !tick.is_multiple_of(EACH) {
            return;
        }
        for (slot, (last, next)) in self.last.cars.iter().zip(&self.next.cars).enumerate() {
            let Some([dx, dy]) = last.step(next) else {
                continue;
            };
            let fast = (dx * dx + dy * dy).sqrt();
            if fast < LEAST {
                continue;
            }
            let much = ((fast - LEAST) / (MOST - LEAST)).min(1.0) as f32;
            let back = way(next.angle);
            for wheel in [-1.0f32, 1.0] {
                let seed = mixed(tick as i32, slot as i32 * 2 + wheel as i32);
                let at = on((next.x as f32, next.y as f32), back, 13.0);
                let aside = wheel * 5.0;
                let at = (at.0 - back.1 * aside, at.1 + back.0 * aside / 1.2);
                puffs.push(Puff {
                    at: (quarters(at.0.into()), quarters(at.1.into())),
                    much,
                    tick,
                    seed,
                });
            }
        }
    }

    /// The spray that hangs over the road, but where an armed mine lies: nobody shall drive over one
    /// for it.
    pub(super) fn show_spray(&self, lamps: &mut Lamps, between: &Between, now: Now) {
        /// So near a mine there is none, in quarters of the original's pixels.
        const CLEAR: i32 = 18 * TIMES;
        let mines = between.shown.pieces.iter().filter_map(|piece| match piece {
            Piece::Mine(x, y) => Some((x * TIMES, y * TIMES)),
            _ => None,
        });
        let mines: Vec<(i32, i32)> = mines.collect();
        let tick = self.weather.tick;
        for puff in &self.weather.spray.0 {
            let hides = |mine: &(i32, i32)| {
                let off = (mine.0 - puff.at.0, mine.1 - puff.at.1);
                off.0.abs().max(off.1.abs()) < CLEAR
            };
            if mines.iter().any(hides) {
                continue;
            }
            let age = tick.wrapping_sub(puff.tick) as f32 + now.part;
            let gone = (age / LASTS as f32).clamp(0.0, 1.0);
            let (x, y) = self.in_picture(puff.at);
            let far = 17.0 + (18.0 + 14.0 * puff.much) * (1.0 - (1.0 - gone) * (1.0 - gone));
            let at = on((x as f32, y as f32), any_way(puff.seed, 2), 10.0 * gone);
            // Uneven, as it is thrown up.
            let left = (1.0 - gone) * (0.3 + 0.7 * part(puff.seed, 4));
            lamps.spray(at, far, puff.much * left * 0.5);
        }
    }
}
