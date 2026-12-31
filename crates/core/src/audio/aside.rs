//! The music gives way to a heavy blow (DeadRally's): it goes back a little, stays there for a
//! moment and comes back softly, whatever its own volume is and whatever is done to that meanwhile.
//! It takes its time by what is played, so it is always back, also in a pause or after the race.

use crate::AUDIO_SAMPLE_RATE;

const SECOND: f32 = AUDIO_SAMPLE_RATE as f32;
/// How much of it is left: 4.4 dB less, and 8 dB less as the player's car is wrecked.
const LESS: f32 = 0.6;
const LEAST: f32 = 0.4;
/// How long it is that quiet, in seconds, and how long it takes to be back.
const STAYS: f32 = 0.5;
const STAYS_LONG: f32 = 1.8;
const BACK: f32 = 1.2;
const BACK_LONG: f32 = 2.4;
/// How long it is then left alone: blow upon blow must not make it go up and down.
const ALONE: f32 = 3.0;
/// The part of the way it goes back in each frame, most of it in the twentieth part of a second;
/// and how long it takes to be itself where another music begins.
const GOES: f32 = 1.0 / (0.025 * SECOND);
const AT_ONCE: f32 = 0.1;

/// Where the music is.
#[derive(Clone, Debug)]
pub(super) struct Aside {
    /// How much of it is heard, of 1, how much is to be, and for how many frames more.
    now: f32,
    low: f32,
    stays: u32,
    /// What comes back of it in each frame, and the frames it is left alone after that.
    back: f32,
    alone: u32,
}

impl Default for Aside {
    fn default() -> Aside {
        Aside {
            now: 1.0,
            low: 1.0,
            stays: 0,
            back: 0.0,
            alone: 0,
        }
    }
}

impl Aside {
    /// Whether it is as loud as it is by itself.
    fn is_back(&self) -> bool {
        self.now == 1.0 && self.stays == 0
    }

    /// A heavy blow, not heeded before the music has been back for a while; or, when `long`, the end
    /// of the player's car, which is.
    pub(super) fn give_way(&mut self, long: bool) {
        if !long && !(self.is_back() && self.alone == 0) {
            return;
        }
        let (low, stays, back) = if long {
            (LEAST, STAYS_LONG, BACK_LONG)
        } else {
            (LESS, STAYS, BACK)
        };
        self.low = low;
        self.stays = (stays * SECOND) as u32;
        self.back = (1.0 - low) / (back * SECOND);
        self.alone = (ALONE * SECOND) as u32;
    }

    /// Another music begins, which has nothing to do with the blow.
    pub(super) fn let_go(&mut self) {
        self.stays = 0;
        self.back = 1.0 / (AT_ONCE * SECOND);
        self.alone = 0;
    }

    /// The music's `mix`, interleaved, as loud as it is to be; untouched where that is as it was.
    pub(super) fn quieten(&mut self, mix: &mut [i64]) {
        if self.is_back() {
            self.alone = self.alone.saturating_sub(mix.len() as u32 / 2);
            return;
        }
        for frame in mix.as_chunks_mut::<2>().0 {
            if self.stays > 0 {
                self.stays -= 1;
                self.now += (self.low - self.now) * GOES;
            } else {
                self.now = (self.now + self.back).min(1.0);
            }
            for sample in frame {
                *sample = (*sample as f32 * self.now) as i64;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: usize = crate::AUDIO_FRAMES_PER_TICK;
    const LOUD: i64 = 10_000;

    /// How loud a steady music is at the end of each of `ticks`, with a blow in some of them.
    fn heard(aside: &mut Aside, ticks: usize, blow: impl Fn(usize) -> bool) -> Vec<i64> {
        let ticks = (0..ticks).map(|tick| {
            if blow(tick) {
                aside.give_way(false);
            }
            let mut mix = vec![LOUD; 2 * TICK];
            aside.quieten(&mut mix);
            let steps = mix.array_windows::<3>();
            assert!(
                steps.map(|[a, _, b]| (a - b).abs()).max() <= Some(10),
                "a click"
            );
            mix[2 * TICK - 1]
        });
        ticks.collect()
    }

    /// Two cars that ram each other for ten seconds would pump the music up and down with every
    /// crash: it goes back once, is whole again, and only after a while goes back once more.
    #[test]
    fn blow_upon_blow_does_not_pump() {
        let mut aside = Aside::default();
        let heard = heard(&mut aside, 714, |tick| tick % 9 == 0);
        let lowest = *heard.iter().min().unwrap();
        assert!((5_900..6_300).contains(&lowest), "{lowest}");
        let turns = heard.array_windows::<2>();
        let goes = turns.filter(|&&[a, b]| a == LOUD && b < LOUD).count();
        // The first is at once, before there is anything to turn from.
        assert_eq!(goes, 2);
        let whole = heard.iter().filter(|&&loud| loud == LOUD).count();
        assert!(whole > 714 / 2, "{whole}");
    }

    /// The end of the car is heard also when the music has just gone back for a crash, deeper and
    /// for longer, and the music is whole again after it.
    #[test]
    fn a_wreck_is_heeded_at_any_time() {
        let mut aside = Aside::default();
        heard(&mut aside, 20, |tick| tick == 0);
        aside.give_way(true);
        let after = heard(&mut aside, 320, |_| false);
        assert!(after[100] < 4_100, "{}", after[100]);
        assert_eq!(after[319], LOUD);
    }
}
