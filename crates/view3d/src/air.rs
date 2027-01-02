//! The hour and the weather as light: what the sky, the ground and all that stands on it have of it
//! ([`Air`]), by the track and its [`Sky`].

use deadrally_core::world::{Sky, Track3d, Weather};

type Rgb = [f32; 3];

/// A track's air by day: the sky at the horizon, overhead, and where the sun goes down.
struct Tint {
    horizon: Rgb,
    zenith: Rgb,
    glow: Rgb,
}

/// Linear, by track number.
const TINTS: [Tint; 10] = [
    // The Arena: rust.
    tint(
        [0.150, 0.062, 0.032],
        [0.020, 0.011, 0.012],
        [0.42, 0.16, 0.05],
    ),
    // Suburbia: a late, orange evening.
    tint(
        [0.235, 0.098, 0.042],
        [0.030, 0.026, 0.050],
        [0.70, 0.27, 0.07],
    ),
    // Downtown: a city's murk.
    tint(
        [0.135, 0.090, 0.066],
        [0.022, 0.023, 0.036],
        [0.36, 0.20, 0.10],
    ),
    // Smog.
    tint(
        [0.170, 0.135, 0.076],
        [0.034, 0.034, 0.034],
        [0.40, 0.29, 0.12],
    ),
    // Rock Zone: something glows behind the rocks.
    tint(
        [0.150, 0.056, 0.034],
        [0.021, 0.013, 0.015],
        [0.46, 0.13, 0.05],
    ),
    // The desert: red dust.
    tint(
        [0.330, 0.092, 0.030],
        [0.062, 0.020, 0.020],
        [0.90, 0.30, 0.07],
    ),
    // The valley: dusty light.
    tint(
        [0.215, 0.135, 0.072],
        [0.036, 0.034, 0.044],
        [0.56, 0.32, 0.13],
    ),
    // The velodrome: cold and violet.
    tint(
        [0.118, 0.112, 0.180],
        [0.021, 0.022, 0.046],
        [0.32, 0.26, 0.34],
    ),
    // Green and sick.
    tint(
        [0.060, 0.120, 0.098],
        [0.008, 0.017, 0.017],
        [0.16, 0.34, 0.25],
    ),
    // The jungle: amber.
    tint(
        [0.225, 0.130, 0.036],
        [0.030, 0.030, 0.022],
        [0.64, 0.34, 0.08],
    ),
];

const fn tint(horizon: Rgb, zenith: Rgb, glow: Rgb) -> Tint {
    Tint {
        horizon,
        zenith,
        glow,
    }
}

/// How much of each grain the ground of a track gets: stones in tar, pebbles, cracks.
const GRAINS: [[f32; 3]; 10] = [
    [0.60, 0.15, 0.55],
    [1.05, 0.10, 0.70],
    [1.10, 0.08, 0.80],
    [0.65, 0.05, 0.65],
    [0.35, 0.80, 0.35],
    [0.55, 0.75, 0.00],
    [0.40, 0.85, 0.20],
    [0.95, 0.00, 0.35],
    [0.60, 0.00, 0.45],
    [0.35, 0.65, 0.00],
];

/// What the ground of a track is like: how bright its road usually is, as light, and the colour it goes
/// on in past its picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Land {
    pub usual: f32,
    pub beyond: Rgb,
}

/// The air of a moment; all colours are light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// The sky far away and overhead, where the sun goes down or the moon is, and the way there.
    pub far: Rgb,
    zenith: Rgb,
    glow: Rgb,
    towards: Rgb,
    /// The light on the ground's picture, and on what stands there: from above, from below, and from
    /// one side.
    ground: Rgb,
    above: Rgb,
    below: Rgb,
    key: Rgb,
    /// How thick it is, and how much of the sky is clouds.
    fog: f32,
    clouds: f32,
    /// How much of a night it is, how bright the stars are and how much the track's own lamps shine.
    night: f32,
    stars: f32,
    painted: f32,
    /// How bright the sky is by lightning.
    flash: f32,
    wet: f32,
    /// The light on what hangs in the air, and what a drop of water looks like.
    pub light: Rgb,
    pub drops: Rgb,
    /// How hard it rains: 1, or more in a storm.
    pub rain: f32,
    /// How much a car's lamp or a fire shows, from 0 on a dry day to 1 by night.
    pub lamps: f32,
    /// How much of the original's own dark and light a picture from above has: its ground, and all else. By day
    /// that is all; by night and in a storm the HD picture lifts the ground a little, and in the rain as much as
    /// the view does.
    as_painted: [f32; 2],
}

fn mix(a: Rgb, b: Rgb, by: f32) -> Rgb {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * by)
}

fn times(a: Rgb, by: f32) -> Rgb {
    a.map(|part| part * by)
}

pub fn bright(c: Rgb) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn grey(c: Rgb, by: f32) -> Rgb {
    mix(c, [bright(c); 3], by)
}

/// The way to the light of one side: from the upper left on the track's picture, as the original has it
/// on its buildings.
pub const SUN: Rgb = [-0.55, 0.62, -0.56];

impl Tint {
    /// The same for a track in other colours: as bright, with some of the hue of its `land`.
    fn over(&self, land: Land) -> Tint {
        let hue = times(land.beyond, 1.0 / bright(land.beyond).max(1e-4));
        let of = |c: Rgb| times(mix([1.0; 3], hue, 0.6), bright(c));
        Tint {
            horizon: of(self.horizon),
            zenith: of(self.zenith),
            glow: of(self.glow),
        }
    }
}

impl Air {
    /// That of `track`, whose ground is this `land`, in this `weather`.
    pub fn of(track: &Track3d, land: Land, weather: &Weather) -> Air {
        let tint = &TINTS[track.number.min(TINTS.len() - 1)];
        let mut air = if track.reversed {
            Air::under(weather.sky, &tint.over(land))
        } else {
            Air::under(weather.sky, tint)
        };
        air.wet = f32::from(u8::from(weather.water.is_some()));
        air.flash = weather.flash.clamp(0.0, 1.0);
        for (what, lit) in [
            (&mut air.far, [0.30, 0.35, 0.50]),
            (&mut air.zenith, [0.12, 0.15, 0.25]),
            (&mut air.ground, [1.05, 1.15, 1.40]),
            (&mut air.above, [0.75, 0.85, 1.10]),
            (&mut air.key, [0.9, 1.0, 1.3]),
            (&mut air.light, [0.75, 0.85, 1.10]),
            (&mut air.drops, [0.55, 0.60, 0.72]),
        ] {
            *what = mix(*what, lit, air.flash);
        }
        air
    }

    fn under(sky: Sky, tint: &Tint) -> Air {
        let Tint {
            horizon,
            zenith,
            glow,
        } = *tint;
        let day = Air {
            far: horizon,
            zenith,
            glow,
            towards: [-0.72, 0.07, -0.62],
            ground: [1.12; 3],
            above: mix([0.54, 0.55, 0.60], times(grey(zenith, 0.3), 12.0), 0.35),
            below: mix([0.24; 3], times(horizon, 1.5), 0.5),
            key: mix([0.95, 0.90, 0.84], times(glow, 1.6), 0.5),
            fog: 1.0 / 185.0,
            clouds: 0.55,
            night: 0.0,
            stars: 0.0,
            painted: 0.25,
            flash: 0.0,
            wet: 0.0,
            light: [1.1, 1.08, 1.04],
            drops: [0.40, 0.42, 0.46],
            rain: 0.0,
            lamps: 0.0,
            as_painted: [1.0; 2],
        };
        let moon = [-0.72, 0.42, -0.62];
        let far = |by: Rgb| std::array::from_fn(|k| grey(horizon, 0.5)[k] * by[k]);
        match sky {
            Sky::Day => day,
            Sky::Night => Air {
                far: mix(far([0.16, 0.22, 0.36]), [0.010, 0.014, 0.027], 0.5),
                zenith: [0.0016, 0.0026, 0.0065],
                glow: [0.030, 0.038, 0.055],
                towards: moon,
                ground: [0.27, 0.335, 0.47],
                above: [0.15, 0.195, 0.30],
                below: [0.07, 0.08, 0.11],
                key: [0.11, 0.15, 0.24],
                fog: 1.0 / 180.0,
                clouds: 0.35,
                night: 1.0,
                stars: 1.0,
                painted: 1.0,
                light: [0.13, 0.185, 0.34],
                drops: [0.08, 0.10, 0.16],
                lamps: 1.0,
                as_painted: [0.85, 0.0],
                ..day
            },
            Sky::Rain => Air {
                far: mix(
                    times(grey(horizon, 0.45), 0.80),
                    [0.080, 0.092, 0.106],
                    0.45,
                ),
                zenith: mix(times(grey(zenith, 0.4), 1.2), [0.028, 0.033, 0.041], 0.45),
                glow: times(grey(glow, 0.8), 0.10),
                ground: [0.78, 0.83, 0.88],
                above: [0.50, 0.55, 0.62],
                below: [0.20, 0.21, 0.23],
                key: [0.08, 0.09, 0.10],
                fog: 1.0 / 88.0,
                clouds: 1.0,
                night: 0.18,
                painted: 0.55,
                light: [0.66, 0.74, 0.82],
                rain: 1.0,
                lamps: 0.35,
                as_painted: [0.0; 2],
                ..day
            },
            Sky::Storm => Air {
                far: [0.018, 0.023, 0.035],
                zenith: [0.0030, 0.0042, 0.0080],
                glow: [0.010, 0.013, 0.020],
                towards: moon,
                ground: [0.26, 0.315, 0.43],
                above: [0.13, 0.165, 0.24],
                below: [0.055, 0.063, 0.082],
                key: [0.03, 0.04, 0.06],
                fog: 1.0 / 80.0,
                clouds: 1.0,
                night: 1.0,
                painted: 1.0,
                light: [0.12, 0.17, 0.30],
                drops: [0.10, 0.13, 0.20],
                rain: 1.5,
                lamps: 1.0,
                as_painted: [1.0, 0.0],
                ..day
            },
        }
    }

    /// Whether the road is.
    pub fn is_wet(&self) -> bool {
        self.wet > 0.0
    }

    /// Its part of the shaders' numbers, on track `number` with this `land` (`shaders/frame.wgsl`), in a picture
    /// that is so much one from above ([`crate::camera::Seen::as_above`]).
    pub fn rows(&self, number: usize, land: Land, as_above: f32) -> [[f32; 4]; 13] {
        let with = |[r, g, b]: Rgb, fourth: f32| [r, g, b, fourth];
        let narrow = if self.night > 0.5 { 60.0 } else { 6.0 };
        let whole = (0.034 / land.usual.max(1e-5)).powf(0.62).clamp(0.85, 3.4);
        let way = |to: Rgb| crate::maths::Vec3(to).unit().0;
        let [own_ground, own] = self.as_painted.map(|much| much * as_above);
        // What has the original's colours has its light's hue in them already.
        let hueless = |c: Rgb| grey(c, 0.8 * own);
        [
            with(GRAINS[number.min(GRAINS.len() - 1)], as_above),
            with(self.zenith, self.night),
            with(self.far, self.wet),
            with(self.glow, narrow),
            with(way(self.towards), self.flash),
            with(hueless(self.above), self.painted),
            with(hueless(self.below), self.clouds),
            with(hueless(self.key), self.stars),
            with(way(SUN), self.fog),
            with(mix(self.ground, [1.0; 3], own), land.usual),
            with(land.beyond, whole),
            with(self.light, own),
            with(self.drops, own_ground),
        ]
    }
}
