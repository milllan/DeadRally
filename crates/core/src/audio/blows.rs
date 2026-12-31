//! What DeadRally lets be heard of a fight beside the original's sounds
//! (docs/design/2026-12-31-heard-hits-design.md): metal as a shot hurts a car, and a crunch as a car
//! gets to a worse state. They are made here once, from tones that die away and from noise: no
//! sample is behind them. The music gives way to the worst of it ([`Aside`]).

use std::f64::consts::TAU;
use std::sync::Arc;

use super::aside::Aside;
use super::effects::{FULL, to_side};
use super::mixer::{Loop, UNITY, Voice};
use super::weather::{Low, Noise};
use crate::AUDIO_SAMPLE_RATE;
use crate::trig::{cos, sin};

const RATE: f32 = AUDIO_SAMPLE_RATE as f32;
/// The peak each sound is made with, of 16 bits.
const PEAK: f32 = 30_000.0;

/// What there is to hear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Blow {
    /// A shot of the player's has hurt a car.
    Dealt,
    /// A shot has hurt the player's.
    Taken,
    /// A car has got to a worse state, and it is a wreck.
    Crunch,
    Wreck,
}

/// How a sound is made: how long it is in seconds; its tones, each with its pitch in Hz, the
/// seconds it takes to die away to a third, and how loud it is beside the others; and its noise:
/// how loud, how much of it gets through (the less the deeper), the seconds it dies away in, and
/// one in how many frames something gives way with a new burst of it (0 for one at the start).
struct Recipe {
    lasts: f32,
    tones: &'static [(f32, f32, f32)],
    noise: (f32, f32, f32, u32),
    /// How loud it is to each ear at full volume, of 1: the original's effects have 0.25.
    loud: f32,
}

/// Thin sheet metal, bright and over at once. Most of it is above 2.5 kHz, where the guns and the
/// engines leave room, so that it can be quiet.
const DEALT: Recipe = Recipe {
    lasts: 0.09,
    tones: &[
        (1_870.0, 0.016, 0.7),
        (2_790.0, 0.020, 1.0),
        (4_130.0, 0.013, 0.7),
        (5_480.0, 0.008, 0.4),
    ],
    noise: (0.9, 0.6, 0.003, 0),
    loud: 0.13,
};
/// From inside the car: a knock on it, with little that rings.
const TAKEN: Recipe = Recipe {
    lasts: 0.12,
    tones: &[
        (420.0, 0.022, 0.6),
        (905.0, 0.018, 1.0),
        (1_480.0, 0.012, 0.8),
        (2_150.0, 0.008, 0.4),
    ],
    noise: (0.8, 0.18, 0.004, 0),
    loud: 0.18,
};
/// A body that is pushed in: deep, and giving way in several places.
const CRUNCH: Recipe = Recipe {
    lasts: 0.45,
    tones: &[
        (118.0, 0.07, 1.0),
        (196.0, 0.06, 0.8),
        (337.0, 0.05, 0.5),
        (612.0, 0.03, 0.25),
    ],
    noise: (2.2, 0.16, 0.018, 1_300),
    loud: 0.15,
};

impl Recipe {
    fn make(&self) -> Arc<[i16]> {
        let frames = (self.lasts * RATE) as usize;
        let mut made = vec![0.0f32; frames];
        for &(hz, dies, loud) in self.tones {
            let turn = f64::from(hz) * TAU / f64::from(AUDIO_SAMPLE_RATE);
            let (cos, sin) = (cos(turn) as f32, sin(turn) as f32);
            let stays = 1.0 - 1.0 / (dies * RATE);
            let (mut x, mut y) = (loud, 0.0);
            for made in &mut made {
                *made += y;
                (x, y) = ((x * cos - y * sin) * stays, (x * sin + y * cos) * stays);
            }
        }
        let (loud, through, dies, every) = self.noise;
        let stays = 1.0 - 1.0 / (dies * RATE);
        let (mut noise, mut low, mut burst) = (Noise(0x6C07_8965), Low::default(), loud);
        for (frame, made) in made.iter_mut().enumerate() {
            let left = 1.0 - frame as f32 / frames as f32;
            if every > 0 && noise.next().is_multiple_of(every) {
                burst = loud * left * (0.4 + 0.6 * noise.sample().abs());
            }
            burst *= stays;
            *made += low.pass(noise.sample(), through) * burst;
            // Nothing is left at its end.
            *made *= (4.0 * left).min(1.0);
        }
        let most = made.iter().fold(0.0f32, |most, made| most.max(made.abs()));
        made.iter()
            .map(|made| (made / most * PEAK) as i16)
            .collect()
    }
}

/// The sounds, and those that are heard now.
#[derive(Clone, Debug)]
pub(super) struct Blows {
    dealt: Arc<[i16]>,
    taken: Arc<[i16]>,
    crunch: Arc<[i16]>,
    heard: Vec<Voice>,
    /// What makes no two alike.
    noise: Noise,
    pub(super) music: Aside,
}

impl Blows {
    pub(super) fn new() -> Blows {
        Blows {
            dealt: DEALT.make(),
            taken: TAKEN.make(),
            crunch: CRUNCH.make(),
            heard: Vec::new(),
            noise: Noise(0x9E37_79B9),
            music: Aside::default(),
        }
    }

    /// `blow` begins, from `side` as the effects have it, at `volume` of [`FULL`].
    pub(super) fn begin(&mut self, blow: Blow, side: i64, volume: u32) {
        let (made, loud, pitch) = match blow {
            Blow::Dealt => (&self.dealt, DEALT.loud, 1.0),
            Blow::Taken => (&self.taken, TAKEN.loud, 1.0),
            Blow::Crunch => (&self.crunch, CRUNCH.loud, 1.0),
            Blow::Wreck => (&self.crunch, CRUNCH.loud * 1.25, 0.72),
        };
        let mut voice = Voice::new(Arc::clone(made), Loop::None, 0);
        let pitch = pitch * (1.0 + 0.09 * self.noise.sample());
        voice.set_frequency((RATE * pitch) as u32);
        let gain = loud * (0.85 + 0.15 * self.noise.sample());
        let gain = (gain * UNITY as f32) as i64 * i64::from(volume.min(FULL)) / i64::from(FULL);
        let (left, right) = to_side((gain, gain), side);
        voice.set_volume(left, right);
        self.heard.push(voice);
    }

    /// Adds them to `out`, interleaved.
    pub(super) fn mix_into(&mut self, out: &mut [i64]) {
        for voice in &mut self.heard {
            voice.mix_into(out);
        }
        self.heard.retain(|voice| !voice.finished());
    }
}
