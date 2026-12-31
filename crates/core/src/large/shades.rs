//! Which palette entries show the colours of a sharp picture. The nearest one, a difference in hue
//! counting for more than one in brightness: white letters get no yellow edges. But the menus move
//! some of the palette on its own: the lit rows pulse, the background's red turns to violet, much
//! is in the player's colour, and the market fades all but the title. An entry that is near in
//! colour now would shine out of its place then. So where such an entry is among the original's
//! pixels round a place, it is shown in one of the ramps those are in, and in no other.

use std::ops::Range;

use deadrally_gamedata::image::Palette;

use super::{FOUR, TIMES};
use crate::menu::palette::{PLACE_RAMPS, copper_ramp, place_ramp, player_ramp};
use crate::sharp::{Brush, CHANNELS, Colour, greater, lesser, weighted};

/// The menus' palette's ramps that move on their own: the pulse, the drivers' two (the player's is
/// both), the title's fire, the player's again, the background, and the other two drivers'.
const MOVING: [Range<usize>; 8] = [
    16..32,
    64..80,
    80..96,
    96..128,
    176..183,
    192..224,
    224..240,
    240..256,
];
/// Those that move only with all the others: black, the greys, blues, fire, skin and the rest.
const STEADY: [Range<usize>; 10] = [
    0..1,
    1..16,
    32..48,
    48..64,
    128..144,
    144..152,
    152..160,
    160..168,
    168..176,
    183..192,
];
/// What one step of the background's ramp is, as bright as its brightest row and no two the same.
const BACKGROUND_STEP: [f32; 3] = [0.8, 0.2, 0.4];
/// A driver's colour for the ramps to be made in: which one it is changes little of where they go.
const DRIVER: [u8; 3] = [16, 40, 20];
/// How many times more than a difference in brightness one in hue counts.
const HUE: f32 = 2.0;
/// The steps a colour is looked up in for each of red, green and blue: the palette's.
const STEPS: usize = 64;

/// A palette as pictures are made in it: where it moves, at one moment for all.
#[derive(Debug)]
pub(super) struct Look {
    pub(super) brush: Brush<TIMES, FOUR>,
    colours: Vec<Colour>,
    /// A bit for the ramp each entry is in, and those of all that are steady.
    ramps: Vec<u32>,
    steady: u32,
}

impl Look {
    /// The menus' `palette`.
    pub(super) fn menu(palette: &Palette) -> Look {
        let mut colours = palette.0.map(|rgb| rgb.map(f32::from));
        let ramp = player_ramp(DRIVER).map(|rgb| rgb.map(f32::from));
        colours[64..96].copy_from_slice(&ramp);
        let ramp = copper_ramp(DRIVER).map(|rgb| rgb.map(f32::from));
        colours[176..183].copy_from_slice(&ramp);
        for (step, colour) in colours[192..224].iter_mut().enumerate() {
            *colour = BACKGROUND_STEP.map(|of_a_step| of_a_step * step as f32);
        }
        Look::new(&colours, &MOVING, &STEADY)
    }

    /// The same with the four places' ramps, as the results have them.
    pub(super) fn results(palette: &Palette) -> Look {
        let mut colours = palette.0.map(|rgb| rgb.map(f32::from));
        for first in PLACE_RAMPS {
            let ramp = place_ramp(DRIVER).map(|rgb| rgb.map(f32::from));
            colours[first..first + ramp.len()].copy_from_slice(&ramp);
        }
        Look::new(&colours, &MOVING, &STEADY)
    }

    /// The `palette` of a screen of its own, which moves only as a whole.
    pub(super) fn of_its_own(palette: &Palette) -> Look {
        let all = std::slice::from_ref(&(0..256));
        Look::new(&palette.0.map(|rgb| rgb.map(f32::from)), &[], all)
    }

    fn new(colours: &[[f32; 3]; 256], moving: &[Range<usize>], steady: &[Range<usize>]) -> Look {
        let colours: Vec<Colour> = colours.iter().map(|&rgb| weighted(rgb)).collect();
        let mut ramps = vec![0; 256];
        for (number, ramp) in steady.iter().chain(moving).enumerate() {
            ramps[ramp.clone()].fill(1 << number);
        }
        Look {
            brush: Brush::over_black(colours.iter().copied()),
            colours,
            ramps,
            steady: (1 << steady.len()) - 1,
        }
    }

    /// The ramps to show a place in that has these entries round it: a bit for each.
    pub(super) fn ramps_of(&self, near: &[u8]) -> u32 {
        let ramps = near.iter().map(|&entry| self.ramps[usize::from(entry)]);
        let ramps = ramps.fold(0, |all, ramp| all | ramp);
        if ramps & !self.steady == 0 {
            self.steady
        } else {
            ramps
        }
    }

    /// How a place is shown that has nothing round it that moves on its own.
    pub(super) fn steady(&self) -> (u32, bool) {
        (self.steady, false)
    }

    pub(super) fn colour(&self, entry: u8) -> [f32; 3] {
        let [red, green, blue, _] = self.colours[usize::from(entry)];
        [red, green, blue]
    }

    /// The darkest entry of a screen's own palette.
    pub(super) fn nearest_to_black(&self) -> u8 {
        self.search(self.steady(), [0.0; 3])
    }

    /// The entry that shows `part` of entry `over` and the rest of entry `under`.
    pub(super) fn between(&self, over: u8, under: u8, part: f32) -> u8 {
        let ramps = self.ramps_of(&[over, under]);
        let [over, under] = [over, under].map(usize::from);
        let [over_colour, under_colour] = [over, under].map(|entry| &self.colours[entry]);
        let colour =
            std::array::from_fn(|k| under_colour[k] + (over_colour[k] - under_colour[k]) * part);
        self.search((ramps, false), colour)
    }

    /// The entry of `ramps` nearest to `colour`; not 0 if that is `clear`.
    fn search(&self, (ramps, clear): (u32, bool), colour: [f32; 3]) -> u8 {
        let mut best = (f32::INFINITY, 0);
        let entries = (0..=255u8).zip(&self.colours).zip(&self.ramps);
        for ((entry, other), ramp) in entries.skip(usize::from(clear)) {
            if ramp & ramps == 0 {
                continue;
            }
            let off: [f32; 3] = std::array::from_fn(|k| colour[k] - other[k]);
            let all = off[0] * off[0] + off[1] * off[1] + off[2] * off[2];
            let light = off[0] + off[1] + off[2];
            // The part of it that is brightness is a third of `light` squared.
            let far = all * HUE * HUE - light * light * (HUE * HUE - 1.0) / 3.0;
            if far < best.0 {
                best = (far, entry);
            }
        }
        best.1
    }
}

/// The entries found last for the colours of one [`Look`]: each has one place it can be in, with
/// the colour and the ramps it was asked for, and is searched for again once another has taken it.
#[derive(Debug)]
pub(super) struct Found {
    look: usize,
    places: Vec<(u64, u8)>,
}

impl Default for Found {
    fn default() -> Found {
        Found {
            look: usize::MAX,
            places: vec![(NOTHING, 0); 1 << PLACE_BITS],
        }
    }
}

/// How many places there are, in bits: as many as the processor has near at hand.
const PLACE_BITS: u32 = 15;
/// No colour's number: they have far fewer bits.
const NOTHING: u64 = u64::MAX;

impl Found {
    /// What is found from now on is for the look of this `number`.
    pub(super) fn look_is(&mut self, number: usize) {
        if self.look != number {
            self.places.fill((NOTHING, 0));
            self.look = number;
        }
    }

    /// The entry of `look`'s that shows `colour`.
    pub(super) fn nearest(
        &mut self,
        look: &Look,
        (ramps, clear): (u32, bool),
        colour: [f32; 3],
    ) -> u8 {
        /// Odd, and its bits evenly spread, so that near colours are not in the same places.
        const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;
        const LAST: f32 = (STEPS - 1) as f32;
        let steps: [u64; 3] = std::array::from_fn(|k| {
            (lesser(greater(colour[k] / CHANNELS[k], 0.0), LAST) + 0.5) as u64
        });
        let number = (u64::from(ramps) << 1 | u64::from(clear)) << (3 * STEPS.ilog2());
        let number = steps
            .iter()
            .zip([12, 6, 0])
            .fold(number, |all, (step, by)| all | step << by);
        let place = number.wrapping_mul(SPREAD) >> (u64::BITS - PLACE_BITS);
        let found = &mut self.places[place as usize];
        if found.0 != number {
            let [red, green, blue, _] = weighted(steps.map(|step| step as f32));
            let entry = look.search((ramps, clear), [red, green, blue]);
            *found = (number, entry);
        }
        found.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The market fades all but the title's fire, the lit rows pulse, and a row of the results is
    /// in the player's colour: a grey letter's edge shown in an entry of the first two would
    /// flicker or stay when the letter has gone, and on the row in one of another hue have dots.
    #[test]
    fn what_moves_on_its_own_is_only_where_the_original_has_it() {
        let mut palette = Palette([[0, 0, 0]; 256]);
        palette.0[8] = [40, 40, 40];
        // Just the colour asked for, but in the pulse, the fire and the background.
        for entry in [20, 60, 100, 230] {
            palette.0[entry] = [30, 30, 30];
        }
        let look = Look::menu(&palette);
        let grey = [30.0, 30.0, 30.0];
        let shown = |near: [u8; 9]| {
            let [red, green, blue, _] = weighted(grey);
            let ramps = (look.ramps_of(&near), false);
            Found::default().nearest(&look, ramps, [red, green, blue])
        };
        assert_eq!(shown([8; 9]), 60, "a steady one");
        assert_eq!(shown([8, 8, 8, 8, 8, 17, 17, 17, 17]), 20);
        assert_eq!(shown([8, 8, 8, 8, 8, 200, 200, 200, 200]), 8);
        assert_eq!(shown([8, 8, 8, 8, 8, 100, 8, 8, 8]), 100);
        assert_eq!(shown([20; 9]), 20);
        assert_eq!(shown([100, 100, 100, 100, 100, 0, 0, 0, 0]), 100);
    }

    /// Colours that fall into the same place are found anew, not taken for each other.
    #[test]
    fn a_colour_found_before_is_the_same_again() {
        let look = Look::menu(&super::super::tests::greys());
        let mut found = Found::default();
        let colours = || (0..4000).map(|at| [at % 80, at / 7 % 110, at % 61].map(|k| k as f32));
        let first: Vec<u8> = colours()
            .map(|colour| found.nearest(&look, (1, false), colour))
            .collect();
        let anew = colours().map(|colour| Found::default().nearest(&look, (1, false), colour));
        for (at, (before, anew)) in first.iter().zip(anew).enumerate().step_by(97) {
            assert_eq!(*before, anew, "{at}");
        }
        let again = colours().map(|colour| found.nearest(&look, (1, false), colour));
        assert!(again.eq(first));
    }
}
