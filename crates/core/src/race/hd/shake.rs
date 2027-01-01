//! A jolt of the view (DeadRally's, off unless asked for): as a mine goes off near the player's car,
//! as the car runs hard into a wall or another, and as it is wrecked. The view goes a little away
//! from the blow, swings back and is still again after [`LASTS`] ticks. It is of the picture alone:
//! the race says what happened to the car and asks for nothing.

use std::f64::consts::PI;

use super::Hd;
use crate::trig::sin;

/// How long a jolt lasts, in ticks: 154 ms.
const LASTS: f64 = 11.0;
/// How far the view goes, in the original's pixels: at the least there is to feel, and at the most,
/// however much happens at once.
const LEAST: f64 = 1.0;
const MOST: f64 = 3.0;
/// How far from the player's car, in the original's pixels, a mine is felt.
pub(in crate::race) const NEAR: f64 = 120.0;
/// How hard a car is pushed back by a crash that is felt, and by one as hard as they get, in the
/// original's pixels a tick. The square of that hurts it: the first takes a hundredth and a half of
/// its bar, the other six. Grazing a wall is far below.
pub(in crate::race) const HARD: f64 = 1.6;
const HARDEST: f64 = 3.2;
/// Cars that ram each other crash every few ticks. The first of those is felt, and after it only
/// one that is so much harder, until there has been none for so many ticks.
const HARDER: f64 = 0.5;
const QUIET: u32 = 36;
/// The original's pixels are higher than wide.
const PIXEL: f64 = 5.0 / 6.0;

/// One jolt: the tick it starts at, which way it goes, and how far.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Jolt {
    at: u32,
    way: [f64; 2],
    far: f64,
}

/// The jolts of the race so far that are not over.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shake {
    on: bool,
    jolts: Vec<Jolt>,
    /// The tick of the last hard crash, and the hardest since the one felt first.
    rammed: Option<(u32, f64)>,
    /// Whether the player's car was driving at the last tick.
    drove: bool,
}

/// What makes a jolt's first swing go all the way.
const WHOLE: f64 = 1.42;

/// How far a jolt has gone `since` its start in ticks, of 1: away at once, then back past the
/// middle and a little away again, without a corner anywhere.
fn swing(since: f64) -> f64 {
    let part = since / LASTS;
    if !(0.0..1.0).contains(&part) {
        return 0.0;
    }
    let left = 1.0 - part;
    WHOLE * sin(part * 3.0 * PI) * left * left
}

/// The most of it that is still to come then.
fn left(since: f64) -> f64 {
    let left = 1.0 - (since / LASTS).min(1.0);
    (WHOLE * left * left).min(1.0)
}

impl Shake {
    /// The view stands where it is.
    pub(super) fn stop(&mut self) {
        self.jolts.clear();
        self.rammed = None;
    }

    /// A jolt `far` along `way`, in the original's pixels, from tick `at` on; less far when others
    /// are not over, so that all together go no further than [`MOST`].
    fn jolt(&mut self, at: u32, [x, y]: [f64; 2], far: f64) {
        if !self.on {
            return;
        }
        let since = |jolt: &Jolt| f64::from(at.wrapping_sub(jolt.at));
        self.jolts.retain(|jolt| since(jolt) < LASTS);
        let others = self.jolts.iter().map(|jolt| jolt.far * left(since(jolt)));
        let far = far.min(MOST - others.sum::<f64>());
        if far <= 0.0 {
            return;
        }
        let length = (x * x + y * y).sqrt();
        // Right over the blow it goes up.
        let way = if length < 0.01 {
            [0.0, -1.0]
        } else {
            [x / length, y / length]
        };
        self.jolts.push(Jolt { at, way, far });
    }

    /// How far the view is off its place `since` tick `at`, in the original's pixels.
    pub(super) fn off(&self, at: u32, since: f64) -> [f64; 2] {
        self.jolts.iter().fold([0.0; 2], |[x, y], jolt| {
            // Before its start it is ahead of the tick.
            let ticks = f64::from(at.wrapping_sub(jolt.at) as i32) + since;
            let far = jolt.far * swing(ticks);
            [x + jolt.way[0] * far, y + jolt.way[1] * far * PIXEL]
        })
    }
}

impl Hd {
    /// The view is jolted from now on when `on`, or stands at once.
    pub(in crate::race) fn set_shake(&mut self, on: bool) {
        self.shake.on = on;
        if !on {
            self.shake.stop();
        }
    }

    /// A mine has gone off at `mine` of the track, the player's car at `car`.
    pub(in crate::race) fn mine_gone_off(&mut self, mine: (i32, i32), car: (f32, f32)) {
        self.blast_born(mine);
        let way = [
            f64::from(car.0) - f64::from(mine.0),
            f64::from(car.1) - f64::from(mine.1),
        ];
        let away = (way[0] * way[0] + way[1] * way[1]).sqrt();
        if away < NEAR {
            let far = MOST - (MOST - LEAST) * away / NEAR;
            self.shake.jolt(self.ticks.wrapping_add(1), way, far);
        }
    }

    /// The player's car has been hurt as it was pushed back so far.
    pub(in crate::race) fn crash(&mut self, push: [f32; 2]) {
        let way = push.map(f64::from);
        let hard = (way[0] * way[0] + way[1] * way[1]).sqrt();
        if hard < HARD {
            return;
        }
        let now = self.ticks.wrapping_add(1);
        let before = self.shake.rammed;
        let before = before.filter(|(at, _)| now.wrapping_sub(*at) <= QUIET);
        let hardest = before.map_or(0.0, |(_, hardest)| hardest);
        let felt = before.is_none() || hard > hardest + HARDER;
        // What is not felt does not make the next one less so.
        self.shake.rammed = Some((now, if felt { hard } else { hardest }));
        if felt {
            let part = ((hard - HARD) / (HARDEST - HARD)).min(1.0);
            self.shake.jolt(now, way, LEAST + (MOST - LEAST) * part);
        }
    }

    /// Whether the player's car still drives after this tick, pushed back so far: as it is wrecked
    /// it is jolted the most.
    pub(in crate::race) fn drives(&mut self, drives: bool, push: [f32; 2]) {
        if std::mem::replace(&mut self.shake.drove, drives) && !drives {
            let now = self.ticks.wrapping_add(1);
            self.shake.jolt(now, push.map(f64::from), MOST);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::intro::HUD;
    use super::super::tests::{all_of, car, find, frame, places, smooth_or_not};
    use super::super::{SCALE, TIMES};
    use super::*;

    /// How far off its place the view is at each quarter of a tick after `blow`, in the picture's
    /// pixels, the car at `at`.
    fn after(at: (f32, f32), blow: impl FnOnce(&mut Hd)) -> Vec<(i32, i32)> {
        let mut hd = smooth_or_not(320, true);
        hd.set_shake(true);
        frame(&mut hd, car(at, 0.0), |_| {});
        hd.show(None);
        blow(&mut hd);
        let mut off = Vec::new();
        for _ in 0..16 {
            frame(&mut hd, car(at, 0.0), |_| {});
            for quarter in 0..4 {
                hd.draw_between(f64::from(quarter) / 4.0);
                off.push(hd.jolted);
            }
            hd.show(None);
        }
        off
    }

    fn furthest(off: &[(i32, i32)]) -> i32 {
        off.iter().map(|(x, y)| x.abs().max(y.abs())).max().unwrap()
    }

    /// The view goes away from the blast, by three of the original's pixels at the most and less
    /// from further away, never jumps, and is where it was within the sixth part of a second.
    #[test]
    fn a_blast_jolts_the_view_away_from_it_and_no_longer() {
        let at = (200.0, 150.0);
        let mut before = i32::MAX;
        for (away, most, least) in [(10, 12, 10), (60, 9, 7), (115, 5, 3), (130, 0, 0)] {
            let off = after(at, |hd| hd.mine_gone_off((200 - away, 150), at));
            let far = furthest(&off);
            assert!(
                (least..=most).contains(&far) && far < before,
                "{away}: {far}"
            );
            before = far;
            // The blast is there from the next tick on.
            assert!(off[..5].iter().all(|off| *off == (0, 0)));
            let first = off.iter().find(|off| **off != (0, 0));
            assert!(first.is_none_or(|(x, y)| *x > 0 && *y == 0), "to the right");
            assert!(off[4 * 12..].iter().all(|off| *off == (0, 0)));
            let steps = off.array_windows::<2>();
            assert!(steps.map(|[a, b]| (a.0 - b.0).abs()).max().unwrap() <= 4);
        }
    }

    /// Several at once do not add up to more, nor to a jump.
    #[test]
    fn many_blasts_are_no_more_than_one() {
        let at = (200.0, 150.0);
        let off = after(at, |hd| {
            for _ in 0..5 {
                hd.mine_gone_off((195, 150), at);
            }
            hd.drives(true, [0.0; 2]);
            hd.drives(false, [2.0, 0.0]);
        });
        assert!((10..=12).contains(&furthest(&off)), "{off:?}");
        let steps = off.array_windows::<2>();
        assert!(steps.map(|[a, b]| (a.0 - b.0).abs()).max().unwrap() <= 4);
    }

    /// Cars pushing each other all the way must not shake the picture all the way: one jolt, a
    /// second for a much harder crash, and another once they have been apart. Grazing is none.
    #[test]
    fn ramming_is_felt_once() {
        let mut hd = smooth_or_not(320, true);
        hd.set_shake(true);
        let mut felt = |crashes: &[(u32, f32)]| {
            hd.ticks += 1000;
            let start = hd.ticks;
            let felt = crashes.iter().filter(|&&(at, push)| {
                hd.ticks = start + at;
                hd.shake.jolts.clear();
                hd.crash([0.0, push]);
                !hd.shake.jolts.is_empty()
            });
            felt.map(|(at, _)| *at).collect::<Vec<_>>()
        };
        assert_eq!(felt(&[(0, 0.3), (5, 1.0), (9, 1.5)]), []);
        let ramming = [
            (0, 1.7),
            (6, 1.8),
            (30, 1.7),
            (60, 2.1),
            (90, 2.4),
            (99, 2.4),
        ];
        assert_eq!(felt(&ramming), [0, 90]);
        assert_eq!(felt(&[(0, 1.7), (6, 1.9), (50, 1.7)]), [0, 50]);
    }

    /// At the track's edge there is nothing past it to show, and turned off nothing moves.
    #[test]
    fn the_view_stays_on_the_track_and_can_stand_still() {
        let at = (3.0, 2.0);
        let off = after(at, |hd| hd.mine_gone_off((20, 20), at));
        assert!(off.iter().all(|(x, y)| *x >= 0 && *y >= 0) && furthest(&off) > 0);
        let at = (200.0, 150.0);
        let off = after(at, |hd| {
            hd.mine_gone_off((195, 150), at);
            hd.set_shake(false);
            hd.mine_gone_off((195, 150), at);
        });
        assert_eq!(furthest(&off), 0);
    }

    /// The car and the track go together, and what the player reads stands still: the status bar
    /// and what a power-up gave.
    #[test]
    fn what_is_read_stands_still_in_a_jolt() {
        let at = (200.0, 150.0);
        let mut hd = smooth_or_not(320, true);
        hd.set_shake(true);
        all_of(&mut hd, 1);
        let mut seen = Vec::new();
        for tick in 0..6 {
            frame(&mut hd, car(at, 0.0), |hd| {
                hd.note(b"$20".to_vec(), (150 * TIMES, 120 * TIMES), 100)
            });
            if tick == 1 {
                hd.mine_gone_off((195, 150), at);
            }
            if tick == 0 {
                hd.show(None);
                continue;
            }
            hd.draw_between(0.5);
            // White is the note's alone.
            let note: Vec<usize> = places(&hd, 14).collect();
            let width = hd.width;
            let bar = hd
                .picture
                .pixels
                .chunks(width)
                .flat_map(|row| &row[..HUD * SCALE]);
            seen.push((find(&hd, 9), note, bar.copied().collect::<Vec<u8>>()));
            hd.show(None);
        }
        let (first, rest) = seen.split_first().unwrap();
        assert!(!first.1.is_empty());
        assert!(rest.iter().any(|now| now.0 != first.0), "the car");
        assert!(rest.iter().all(|now| now.1 == first.1 && now.2 == first.2));
    }
}
