//! The effects' colours, out of the race's own palette: fire goes through the shades the original's
//! fire has, smoke is its grey, and dust has the ground's.

use super::space::{Vec3, mix, smooth};
use crate::colours::light;

/// The entries of fire, from the red of its edge to white; of smoke; and of the soot and the
/// darkest greys: the same on every track (`race/hd/slick/ramp.rs`, `race/hd/damage.rs`).
const FIRE: std::ops::RangeInclusive<usize> = 58..=63;
const SMOKE: usize = 85;
const SOOT: usize = 6;
/// The heat from which on fire hides what is under it.
const WHOLE: f32 = 0.24;

/// The rows of the table of heat.
pub const ROW_FIRE: u32 = 0;
pub const ROW_SPARK: u32 = 1;
pub const ROW_JET: u32 = 2;
pub const ROWS: u32 = 3;
pub const STEPS: u32 = 256;

#[derive(Clone, Debug)]
pub struct Colours {
    /// What heat looks like, for each step: sRGB and how much it hides.
    pub heat: Vec<[u8; 4]>,
    pub smoke: Vec3,
    pub soot: Vec3,
}

impl Colours {
    pub fn new(palette: &[[u8; 3]; 256]) -> Colours {
        let fire: Vec<[f32; 3]> = FIRE.map(|entry| palette[entry].map(f32::from)).collect();
        let shade = |at: f32| {
            let at = at.clamp(0.0, 1.0) * (fire.len() - 1) as f32;
            let low = (at as usize).min(fire.len() - 2);
            [0, 1, 2].map(|k| mix(fire[low][k], fire[low + 1][k], at - low as f32) as u8)
        };
        let row = |of: &dyn Fn(f32) -> ([u8; 3], f32)| -> Vec<[u8; 4]> {
            let step = |heat: u32| {
                let ([r, g, b], hides) = of(heat as f32 / (STEPS - 1) as f32);
                [r, g, b, (hides * 255.0) as u8]
            };
            (0..STEPS).map(step).collect()
        };
        let mut heat = row(&|heat| {
            // Its edge is dark red going out, not a pale one.
            let [r, g, b] = shade((heat - WHOLE) / (1.0 - WHOLE));
            let dim = 0.45 + 0.55 * smooth(0.05, WHOLE + 0.1, heat);
            let colour = [r, g, b].map(|c| (f32::from(c) * dim) as u8);
            (colour, smooth(0.0, WHOLE, heat))
        });
        heat.extend(row(&|heat| {
            (shade(0.35 + 0.65 * heat), (heat * 1.6).min(1.0))
        }));
        heat.extend(row(&|heat| {
            let [r, g, b] = shade((heat - 0.12) / 0.8);
            ([r, g, b], smooth(0.0, 0.45, heat))
        }));
        Colours {
            heat,
            smoke: light(palette[SMOKE]),
            soot: light(palette[SOOT]),
        }
    }
}
