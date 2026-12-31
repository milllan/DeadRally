//! The rain and the thunder of an HD race, and the water of its puddles, made here from noise: no sample is behind them. Whoever
//! wants them heard says so for each tick, and without that they fade out, so nothing has to
//! stop them. Sums and products of 32-bit floats are the same on every system.

use crate::AUDIO_SAMPLE_RATE;

const RATE: f32 = AUDIO_SAMPLE_RATE as f32;
/// How loud the rain is, of a full 16 bits: well under an engine.
const RAIN: f32 = 3_100.0;
/// How loud a drop close by is, and one in how many frames there is.
const DROP: f32 = 1_800.0;
const DROPS: u32 = 150;
/// What is louder than so much makes the rain quieter, twice as much as much as it can.
const QUIET: f32 = 9_000.0;
/// Water thrown up by all wheels of a fast car.
const SPLASH: f32 = 11_000.0;
/// The nearest thunder.
const THUNDER: f32 = 24_000.0;
/// How long thunder rolls, in seconds.
const ROLLS: f32 = 4.2;

/// Numbers that sound like nothing.
#[derive(Clone, Copy, Debug)]
pub(super) struct Noise(pub(super) u32);

impl Noise {
    pub(super) fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// One of -1 to 1.
    pub(super) fn sample(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 8_388_608.0 - 1.0
    }
}

/// What lets the slow through: `part` of the way to each new number.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Low(f32);

impl Low {
    #[inline]
    pub(super) fn pass(&mut self, sample: f32, part: f32) -> f32 {
        self.0 += (sample - self.0) * part;
        self.0
    }
}

/// The rain at one ear.
#[derive(Clone, Copy, Debug, Default)]
struct Ear {
    high: [Low; 2],
    low: Low,
    drop: f32,
    drop_low: Low,
}

/// Water thrown up, at one ear: how much there is to be in this tick and how much there is.
#[derive(Clone, Copy, Debug, Default)]
struct Splash {
    much: f32,
    now: f32,
    high: [Low; 2],
    low: Low,
    lumps: Low,
}

/// Thunder as it rolls.
#[derive(Clone, Copy, Debug)]
struct Roll {
    /// How near it is, 0 to 1, and the frames since it began.
    near: f32,
    frame: u32,
    low: [Low; 2],
    crack: Low,
    hills: [Low; 2],
}

/// The weather's sounds.
#[derive(Clone, Debug)]
pub(super) struct Weather {
    noise: Noise,
    /// How hard it is to rain in this tick, and how hard it does.
    rain: f32,
    now: f32,
    ears: [Ear; 2],
    /// How much quieter it is for what else is heard, 0 to 1.
    under: f32,
    /// The gusts that make it swell.
    gusts: Low,
    thunder: Option<Roll>,
    splash: [Splash; 2],
}

impl Default for Weather {
    fn default() -> Weather {
        Weather {
            noise: Noise(0x2545_F491),
            rain: 0.0,
            now: 0.0,
            ears: [Ear::default(); 2],
            under: 0.0,
            gusts: Low::default(),
            thunder: None,
            splash: [Splash::default(); 2],
        }
    }
}

impl Weather {
    /// It rains so hard in this tick, 1 as usual, and thunder begins, so near (0 to 1).
    pub(super) fn is(&mut self, rain: f32, thunder: Option<f32>) {
        self.rain = rain;
        if let Some(near) = thunder {
            self.thunder = Some(Roll {
                near,
                frame: 0,
                low: [Low::default(); 2],
                crack: Low::default(),
                hills: [Low::default(); 2],
            });
        }
    }

    /// So much water is thrown up in this tick, heard at either ear.
    pub(super) fn splashes(&mut self, ears: [f32; 2]) {
        for (splash, much) in self.splash.iter_mut().zip(ears) {
            splash.much = much;
        }
    }

    /// Adds the tick's to `out`, interleaved; the same at both ears unless in `stereo`. What was
    /// asked for holds for it alone.
    pub(super) fn mix_into(&mut self, out: &mut [i64], stereo: bool) {
        let splashes = |splash: &Splash| splash.much > 0.0 || splash.now > 0.001;
        if self.splash.iter().any(splashes) {
            for frame in out.as_chunks_mut::<2>().0 {
                let mut ears = self.water_flies();
                if !stereo {
                    ears = [(ears[0] + ears[1]) * 0.5; 2];
                }
                for (sum, ear) in frame.iter_mut().zip(ears) {
                    *sum += ear as i64;
                }
            }
            self.splash.iter_mut().for_each(|splash| splash.much = 0.0);
        }
        let rain = std::mem::take(&mut self.rain);
        if rain == 0.0 && self.now < 0.001 && self.thunder.is_none() {
            self.now = 0.0;
            return;
        }
        // Shots, crashes and calls are louder than an engine alone.
        let most = out.iter().fold(0, |most, sample| most.max(sample.abs()));
        let under = ((most as f32 - QUIET) / QUIET).clamp(0.0, 1.0);
        for frame in out.as_chunks_mut::<2>().0 {
            let quick = if under > self.under { 0.004 } else { 0.000_08 };
            self.under += (under - self.under) * quick;
            // Half there in a third of a second; gone sooner, as the race is or its picture.
            self.now += (rain - self.now) * if rain == 0.0 { 0.0003 } else { 0.00005 };
            let mut ears = self.rain_falls();
            // A thunder nobody hears any more goes with the rain.
            let there = if rain == 0.0 { self.now.min(1.0) } else { 1.0 };
            let thunder = self.thunder_rolls();
            for (ear, thunder) in ears.iter_mut().zip(thunder) {
                *ear += thunder * there;
            }
            if !stereo {
                ears = [(ears[0] + ears[1]) * 0.6; 2];
            }
            for (sum, ear) in frame.iter_mut().zip(ears) {
                *sum += ear as i64;
            }
        }
    }

    fn water_flies(&mut self) -> [f32; 2] {
        let mut heard = [0.0; 2];
        for (heard, splash) in heard.iter_mut().zip(&mut self.splash) {
            // There at once, and running off for a tenth of a second.
            let quick = if splash.much > splash.now {
                0.004
            } else {
                0.000_25
            };
            splash.now += (splash.much - splash.now) * quick;
            // Lower and fuller than the rain, some 250 Hz to 3 kHz, in lumps as a wheel throws it.
            let noise = self.noise.sample();
            let all = splash.high[0].pass(noise, 0.32);
            let all = splash.high[1].pass(all, 0.32);
            let rush = all - splash.low.pass(all, 0.033);
            let lumps = 0.75 + (splash.lumps.pass(noise, 0.004) * 9.0).clamp(-0.6, 0.6);
            *heard = rush * lumps * splash.now * SPLASH;
        }
        heard
    }

    fn rain_falls(&mut self) -> [f32; 2] {
        let gust = self.gusts.pass(self.noise.sample(), 0.000_06) * 60.0;
        let loud = self.now * (1.0 - 0.6 * self.under) * (1.0 + gust.clamp(-0.25, 0.35));
        let mut heard = [0.0; 2];
        for (heard, ear) in heard.iter_mut().zip(&mut self.ears) {
            // Between some 500 Hz and 5 kHz, as water on a road; without the hiss above that.
            let noise = self.noise.sample();
            let all = ear.high[0].pass(noise, 0.5);
            let all = ear.high[1].pass(all, 0.5);
            let hiss = all - ear.low.pass(all, 0.065);
            if self.noise.next().is_multiple_of(DROPS) {
                ear.drop = self.noise.sample();
            }
            ear.drop *= 0.985;
            let drop = ear.drop * self.noise.sample();
            let drop = ear.drop_low.pass(drop, 0.3);
            *heard = loud * (hiss * RAIN + drop * DROP);
        }
        heard
    }

    fn thunder_rolls(&mut self) -> [f32; 2] {
        let Some(roll) = &mut self.thunder else {
            return [0.0; 2];
        };
        let time = roll.frame as f32 / RATE;
        roll.frame += 1;
        let left = 1.0 - time / ROLLS;
        let near = roll.near;
        let mut ears = [0.0; 2];
        for (ear, (low, hills)) in ears
            .iter_mut()
            .zip(roll.low.iter_mut().zip(&mut roll.hills))
        {
            // Under some 150 to 230 Hz, which small speakers still have, louder and softer as it rolls.
            let noise = self.noise.sample();
            let deep = low.pass(noise, 0.02 + 0.01 * near);
            let hill = 0.55 + (hills.pass(noise, 0.000_35) * 45.0).clamp(-0.45, 1.0);
            *ear = deep * 6.5 * hill * left * left * (time * 9.0).min(1.0);
        }
        // Close by it begins with a crack.
        let crack = roll.crack.pass(self.noise.sample(), 0.16);
        let tears = (1.0 - time * 2.6).max(0.0);
        let crack = crack * tears * tears * near * near * 0.8 * (time * 60.0).min(1.0);
        let loud = THUNDER * (0.28 + 0.72 * near);
        if left <= 0.0 {
            self.thunder = None;
        }
        ears.map(|ear| ((ear + crack) * loud).clamp(-26_000.0, 26_000.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: usize = crate::AUDIO_FRAMES_PER_TICK * 2;

    /// How loud `ticks` of it are over a sound of so much, by the mean of its squares.
    fn loud(weather: &mut Weather, ticks: usize, rain: f32, other: i64) -> f64 {
        let mut sum = 0.0;
        for _ in 0..ticks {
            weather.is(rain, None);
            let mut out = vec![other; TICK];
            weather.mix_into(&mut out, true);
            sum += out
                .iter()
                .map(|&s| ((s - other) as f64) * ((s - other) as f64))
                .sum::<f64>();
        }
        (sum / (ticks * TICK) as f64).sqrt()
    }

    /// By day not a sample changes; the rain comes and goes softly, also when a race ends and
    /// nobody asks for it any more; and it gives way to guns and calls.
    #[test]
    fn the_rain_comes_and_goes_and_gives_way() {
        let mut weather = Weather::default();
        assert_eq!(loud(&mut weather, 5, 0.0, 77), 0.0);
        let first = loud(&mut weather, 2, 1.0, 0);
        loud(&mut weather, 100, 1.0, 0);
        let whole = loud(&mut weather, 50, 1.0, 0);
        assert!((150.0..1500.0).contains(&whole), "{whole}");
        assert!(first < whole / 3.0, "{first} {whole}");
        loud(&mut weather, 20, 1.0, 25_000);
        let under = loud(&mut weather, 20, 1.0, 25_000);
        assert!(under < whole * 0.6, "{under} {whole}");
        loud(&mut weather, 400, 0.0, 0);
        assert_eq!(loud(&mut weather, 5, 0.0, 0), 0.0);
    }

    /// A puddle is heard as a car goes through it, at the ear it is on, and not before or long after.
    #[test]
    fn a_puddle_is_heard_on_its_side_and_ends() {
        let mut weather = Weather::default();
        let mut tick = |ears: [f32; 2]| {
            weather.splashes(ears);
            let mut out = vec![0; TICK];
            weather.mix_into(&mut out, true);
            let ear = |ear: usize| out.iter().skip(ear).step_by(2).map(|s| s.abs()).max();
            (ear(0).unwrap_or(0), ear(1).unwrap_or(0))
        };
        assert_eq!(tick([0.0; 2]), (0, 0));
        let _ = tick([1.0, 0.3]);
        let (left, right) = tick([1.0, 0.3]);
        assert!(
            left > 1_000 && left > 2 * right && right > 0,
            "{left} {right}"
        );
        for _ in 0..60 {
            let _ = tick([0.0; 2]);
        }
        assert_eq!(tick([0.0; 2]), (0, 0));
    }

    /// Thunder ends by itself, never wraps round, and near is louder than far.
    #[test]
    fn thunder_rolls_and_is_over() {
        let roll = |near: f32| {
            let mut weather = Weather::default();
            let mut most = 0;
            let mut out = Vec::new();
            for tick in 0..400 {
                weather.is(1.0, (tick == 0).then_some(near));
                out = vec![0; TICK];
                weather.mix_into(&mut out, false);
                most = out.iter().fold(most, |most: i64, s| most.max(s.abs()));
            }
            assert!(weather.thunder.is_none());
            assert!(
                out.chunks(2).all(|ears| ears[0] == ears[1]),
                "without stereo"
            );
            most
        };
        let (near, far) = (roll(1.0), roll(0.0));
        assert!(
            near < 32_000 && near > 2 * far && far > 1_500,
            "{near} {far}"
        );
    }
}
