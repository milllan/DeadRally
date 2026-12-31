//! What of a fight is heard beside the original's sounds in an HD race (DeadRally's,
//! docs/design/2026-12-31-heard-hits-design.md): which of the shots that hurt a car, when a car gets
//! to a worse state, and which blows are so heavy that the music gives way. The race says what has
//! happened and asks for nothing.

use crate::audio::{Blow, Sound};

use super::driving::Car;
use super::{Race, guns, hd};

/// The least ticks from one hit that is heard to the next, so many in a second as there are knocks
/// on a door: every second of the sparks' sprays that a gun makes which hits all the time.
const EVERY: i32 = 12;
/// After so many ticks without a hit the next is the first of a burst again, which is heard best.
const PAUSE: i32 = 36;
/// How loud the first is and those after it, before [`guns::loudness`].
const FIRST: i32 = 0x1_0000;
const NEXT: i32 = 0xA000;
/// How loud a car's crunch is.
const CRUNCH: i32 = 0x1_0000;
/// The state of a wreck: one more than the last that [`hd::damage_step`] has.
const WRECK: usize = 4;

/// The hits one way, the player's or those on the player's car.
#[derive(Clone, Copy, Debug, Default)]
struct Burst {
    /// The race's frame of the last, and of the last that was heard.
    last: Option<i32>,
    heard: Option<i32>,
}

impl Burst {
    /// How loud a hit in `frame` is, if it is one to be heard.
    fn hit(&mut self, frame: i32) -> Option<i32> {
        let since = |at: Option<i32>| at.map_or(i32::MAX, |at| frame - at);
        let first = since(self.last) >= PAUSE;
        self.last = Some(frame);
        if since(self.heard) < EVERY {
            return None;
        }
        self.heard = Some(frame);
        Some(if first { FIRST } else { NEXT })
    }
}

#[derive(Clone, Debug)]
pub(super) struct Blows {
    dealt: Burst,
    taken: Burst,
    /// The shots of this tick that have hurt a car: whose they are and whom they hit, by their
    /// places on the grid.
    pub(super) hits: Vec<(usize, usize)>,
    /// Each car's state after the last tick.
    states: Vec<usize>,
    /// Whether the player's car has had a heavy blow in this tick.
    heavy: bool,
}

fn state(car: &Car) -> usize {
    match car.handling.damage {
        ..=0 => WRECK,
        left => hd::damage_step(left),
    }
}

impl Blows {
    pub(super) fn new(cars: &[Car]) -> Blows {
        Blows {
            dealt: Burst::default(),
            taken: Burst::default(),
            hits: Vec::new(),
            states: cars.iter().map(state).collect(),
            heavy: false,
        }
    }

    /// The player's car has been hurt as it was pushed back so far: heavy where the view is jolted.
    pub(super) fn crash(&mut self, push: [f32; 2]) {
        let [x, y] = push.map(f64::from);
        self.heavy |= (x * x + y * y).sqrt() >= hd::HARD;
    }

    /// A mine has gone off under a car so far from the player's.
    pub(super) fn blast(&mut self, away: i32) {
        self.heavy |= f64::from(away) < hd::NEAR;
    }
}

impl Race {
    /// A shot of the car in place `shooter` has hurt the one in place `target`. Those of the others
    /// among themselves are not heard.
    fn hear_hit(&mut self, shooter: usize, target: usize, sound: &mut Sound) {
        let frame = self.clock.frame;
        // One on the player's car is heard from where it came.
        let (burst, blow, from) = if shooter == self.player {
            (&mut self.blows.dealt, Blow::Dealt, target)
        } else if target == self.player {
            (&mut self.blows.taken, Blow::Taken, shooter)
        } else {
            return;
        };
        if let Some(loudest) = burst.hit(frame)
            && let Some(volume) = guns::loudness(&self.cars, from, self.player, loudest)
        {
            sound.blow(blow, self.side_of(from), volume);
        }
    }

    /// After a tick: its hits, the cars that are worse off than before, and the music.
    pub(super) fn hear_blows(&mut self, sound: &mut Sound) {
        let hits = std::mem::take(&mut self.blows.hits);
        let heavy = std::mem::take(&mut self.blows.heavy);
        let before = std::mem::replace(
            &mut self.blows.states,
            self.cars.iter().map(state).collect(),
        );
        if self.buffer.hd.is_none() {
            return;
        }
        for (shooter, target) in hits {
            self.hear_hit(shooter, target, sound);
        }
        let worse = |slot: usize| self.blows.states[slot] > before[slot];
        for slot in (0..self.cars.len()).filter(|&slot| worse(slot)) {
            let blow = if self.blows.states[slot] == WRECK {
                Blow::Wreck
            } else {
                Blow::Crunch
            };
            if let Some(volume) = guns::loudness(&self.cars, slot, self.player, CRUNCH) {
                sound.blow(blow, self.side_of(slot), volume);
            }
        }
        let wrecked = worse(self.player) && self.blows.states[self.player] == WRECK;
        if heavy || wrecked {
            sound.music_gives_way(wrecked);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frames of `hits` that are heard, and how loud.
    fn heard(hits: impl Iterator<Item = i32>) -> Vec<(i32, i32)> {
        let mut burst = Burst::default();
        hits.filter_map(|frame| Some((frame, burst.hit(frame)?)))
            .collect()
    }

    /// Guns that hit at every tick for minutes would tire with a sound for each: there are six a
    /// second, the first the loudest, and after a pause the next is loud again.
    #[test]
    fn a_long_burst_is_heard_softly_and_seldom() {
        let burst = heard((0..60).chain(100..101));
        let frames: Vec<i32> = burst.iter().map(|(frame, _)| *frame).collect();
        assert_eq!(frames, [0, 12, 24, 36, 48, 100]);
        let loud: Vec<bool> = burst.iter().map(|(_, loud)| *loud == FIRST).collect();
        assert_eq!(loud, [true, false, false, false, false, true]);
        // One that hits now and then is not silent for long.
        assert_eq!(heard((0..60).step_by(9)).len(), 4);
    }
}
