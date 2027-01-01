//! What heat looks like, for each of 256 steps. A pixel has two entries of the palette, its own and
//! the one in the layer over it ([`crate::layer`]), so where fire hides the ground it is any colour
//! between two of the shades the original's fire has, and there is no step from one to the next.
//! Its edge is one shade alone, which there is less and less of.

use crate::layer::{Pixel, smooth};

/// The entries of fire, from the red of its edge to white, the same on every track.
const EDGE: u8 = 58;
const WHITE: u8 = 63;
/// The least hot of a spark.
const SPARK: u8 = 60;
/// The heat from which on fire hides what is under it.
const WHOLE: f32 = 0.26;

/// A pixel of an effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shade {
    /// Its own entry, where it hides what is there.
    pub(super) under: Option<u8>,
    pub(super) over: Pixel,
}

impl Shade {
    /// Whether anything of it is seen.
    #[inline]
    pub(super) fn shows(self) -> bool {
        self.under.is_some() || self.over[1] != 0
    }
}

/// Whether a pixel's own `entry` is fire: no track is painted in these. White, which a car's
/// headlamps are, it only has in the layer.
#[inline]
pub(super) fn is_burning(entry: u8) -> bool {
    (EDGE..WHITE).contains(&entry)
}

/// Whether this is fire that hides what is under it.
#[inline]
pub(super) fn is_fire(Shade { over, .. }: Shade) -> bool {
    (EDGE..=WHITE).contains(&over[0]) && over[1] == over[2]
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ramp([Shade; 256]);

fn byte(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// So `much` of `entry` over what is there.
fn some(entry: u8, much: u8) -> Shade {
    Shade {
        under: None,
        over: [entry, much, much],
    }
}

impl Ramp {
    pub(super) fn fire() -> Ramp {
        Ramp(std::array::from_fn(|heat| {
            let heat = heat as f32 / 255.0;
            if heat < WHOLE {
                return some(EDGE, byte(smooth(0.0, WHOLE, heat)));
            }
            let at = f32::from(EDGE) + (heat - WHOLE) / (1.0 - WHOLE) * f32::from(WHITE - EDGE);
            let entry = (at as u8).min(WHITE - 1);
            let next = byte(at - f32::from(entry));
            Shade {
                under: Some(entry),
                over: [entry + 1, next, next],
            }
        }))
    }

    /// Sparks and bullets: light that hides nothing, so that over a fire's white they are no darker.
    /// They are too thin for a step between two shades to show.
    pub(super) fn sparks() -> Ramp {
        Ramp(std::array::from_fn(|heat| {
            let entry = SPARK + (heat as f32 / 255.0 * f32::from(WHITE - SPARK)) as u8;
            Shade {
                under: None,
                over: [entry, byte(heat as f32 / 255.0 * 1.6), 0],
            }
        }))
    }

    /// Something in one `entry` that hides what is under it as much as it is there.
    pub(super) fn plain(entry: u8) -> Ramp {
        Ramp(std::array::from_fn(|much| some(entry, much as u8)))
    }

    /// As if everything were `times` as hot and then `less` colder.
    pub(super) fn at(&self, times: f32, less: f32) -> Ramp {
        Ramp(std::array::from_fn(|heat| {
            self.of(byte(heat as f32 / 255.0 * times - less))
        }))
    }

    #[inline]
    pub(super) fn of(&self, heat: u8) -> Shade {
        self.0[usize::from(heat)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shades of a fire run into each other: seen close up, a step between two of them is an
    /// outline round a flat patch.
    #[test]
    fn fire_has_no_steps_between_its_colours() {
        // The original's, in 6 bits.
        let colours: [[u8; 3]; 6] = [
            [53, 13, 2],
            [56, 22, 2],
            [59, 33, 2],
            [61, 44, 2],
            [63, 54, 29],
            [63, 61, 55],
        ];
        let colour = |entry: u8| colours[usize::from(entry - EDGE)].map(f32::from);
        let shown = |heat: u8, ground: [f32; 3]| {
            let Shade { under, over } = Ramp::fire().of(heat);
            let part = f32::from(over[2]) / 255.0;
            assert_eq!(over[1], over[2]);
            let (under, over) = (under.map_or(ground, colour), colour(over[0]));
            [0, 1, 2].map(|k| under[k] + (over[k] - under[k]) * part)
        };
        for ground in [[0.0; 3], [63.0; 3]] {
            assert_eq!(shown(0, ground), ground);
            assert_eq!(shown(255, ground), colour(WHITE));
            for heat in 0..255 {
                let (a, b) = (shown(heat, ground), shown(heat + 1, ground));
                let most = [0, 1, 2]
                    .map(|k| (a[k] - b[k]).abs())
                    .into_iter()
                    .fold(0.0, f32::max);
                assert!(most < 1.6, "{heat}: {a:?} {b:?}");
            }
        }
    }
}
