//! Which palette entries show a colour of the enlarged track ([`crate::sharp`]). One of all
//! the entries the track is painted in, if the headlights, the skid marks and the blood turn it
//! into much the same as the pixel's own: so there are shades between two of them, and whatever
//! turns or fades entries does to them what it does to the pixels round them.

use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU16, Ordering};

use deadrally_gamedata::image::Palette;

use super::PLACES;
use crate::sharp::{CHANNELS, Colour, Places, greater, lesser, weighted};

/// The drivers' colours, different from race to race: none is like any other entry, so they show
/// only where the original has them.
const DRIVERS: RangeInclusive<u8> = 15..=54;
/// How much further from each other than they are themselves a table may turn two entries that are
/// taken for each other: so many times, and by so much.
const TIMES: f32 = 1.5;
const BEYOND: f32 = 3.0;
/// How far (squared) an entry may be off a colour before all are looked through for a better one.
const FAR: f32 = 100.0;
/// The steps a colour is looked up in for each of red, green and blue: the palette's.
const STEPS: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entries {
    colours: Vec<Colour>,
    /// Those that any colour may be shown in, and the nearest of them to each colour that has
    /// been asked for (0 for none yet, or one more than the entry).
    any: Vec<u8>,
    any_colours: Vec<[[f32; 8]; 3]>,
    found: Kept,
    /// For each two whether every table turns them alike.
    alike: Vec<bool>,
}

/// What has been found, by whichever thread: it is the same whoever finds it, so there is nothing to
/// wait for.
#[derive(Debug)]
struct Kept(Vec<AtomicU16>);

impl Clone for Kept {
    fn clone(&self) -> Kept {
        let found = self.0.iter().map(|found| found.load(Ordering::Relaxed));
        Kept(found.map(AtomicU16::new).collect())
    }
}

impl PartialEq for Kept {
    /// What has been asked for so far changes nothing.
    fn eq(&self, _: &Kept) -> bool {
        true
    }
}

/// The entries near a pixel, and all their reds, greens and blues, as many as the compiler works
/// out at once.
struct Near {
    entries: [u8; 9],
    colours: [[f32; 12]; 3],
}

impl Near {
    fn of(entries: &[u8; 9], colours: &[Colour]) -> Near {
        let mut near = [[1.0e6; 12]; 3];
        for (at, &entry) in entries.iter().enumerate() {
            for k in 0..3 {
                near[k][at] = colours[usize::from(entry)][k];
            }
        }
        Near {
            entries: *entries,
            colours: near,
        }
    }

    fn nearest(&self, colour: &Colour) -> u8 {
        let mut far = [0.0; 12];
        for (colours, colour) in self.colours.iter().zip(colour) {
            for (far, other) in far.iter_mut().zip(colours) {
                *far += (other - colour) * (other - colour);
            }
        }
        // Which one it is in each number's last bits, which count for nothing: so the least of the
        // numbers says it.
        const WHICH: u32 = 15;
        for (at, far) in (0..).zip(&mut far) {
            *far = f32::from_bits(far.to_bits() & !WHICH | at);
        }
        let (mut least, others) = ([far[0], far[1], far[2], far[3]], &far[4..]);
        for four in others.as_chunks::<4>().0 {
            for (least, far) in least.iter_mut().zip(four) {
                *least = lesser(*least, *far);
            }
        }
        let least = lesser(lesser(least[0], least[1]), lesser(least[2], least[3]));
        self.entries[(least.to_bits() & WHICH) as usize % 9]
    }
}

fn distance(a: &Colour, b: &Colour) -> f32 {
    let off = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    off[0] * off[0] + off[1] * off[1] + off[2] * off[2]
}

impl Entries {
    /// Of `palette`, for pictures painted in the entries `used`, which the race turns through
    /// `tables`.
    pub(super) fn new(palette: &Palette, used: &[bool; 256], tables: &[&[u8; 256]]) -> Entries {
        let colours: Vec<Colour> = palette.0.iter().map(of_palette).collect();
        let any = (0..=255).filter(|&entry| used[usize::from(entry)]);
        let far =
            |a: u8, b: u8| distance(&colours[usize::from(a)], &colours[usize::from(b)]).sqrt();
        let alike = (0..=255u8).flat_map(|a| (0..=255u8).map(move |b| (a, b)));
        let alike = alike.map(|(a, b)| {
            let most = far(a, b) * TIMES + BEYOND;
            let turned = |table: &&[u8; 256]| far(table[usize::from(a)], table[usize::from(b)]);
            let drivers = DRIVERS.contains(&a) || DRIVERS.contains(&b);
            a == b || !drivers && tables.iter().map(turned).all(|far| far <= most)
        });
        let any: Vec<u8> = any.collect();
        let eight = |eight: &[u8]| {
            let of = |k: usize, at: usize| {
                eight
                    .get(at)
                    .map_or(0.0, |&entry| colours[usize::from(entry)][k])
            };
            std::array::from_fn(|k| std::array::from_fn(|at| of(k, at)))
        };
        Entries {
            any_colours: any.chunks(8).map(eight).collect(),
            any,
            alike: alike.collect(),
            colours,
            found: Kept(
                (0..STEPS * STEPS * STEPS)
                    .map(|_| AtomicU16::new(0))
                    .collect(),
            ),
        }
    }

    pub(super) fn colour(&self, entry: u8) -> Colour {
        self.colours[usize::from(entry)]
    }

    /// Where in `found` the colours at a pixel's places are.
    #[inline(always)]
    fn steps(colours: &[Places<PLACES>]) -> [u32; PLACES] {
        /// Added to a number up to 63 it leaves that, rounded, in the lowest bits.
        const WHOLE: f32 = 8_388_608.0;
        const LAST: f32 = (STEPS - 1) as f32;
        let mut steps = [0; PLACES];
        for (colours, by) in colours.iter().zip(CHANNELS) {
            let part = 1.0 / by;
            for (step, colour) in steps.iter_mut().zip(colours) {
                let colour = lesser(greater(colour * part, 0.0), LAST);
                *step = *step << STEPS.ilog2() | (colour + WHOLE).to_bits() & (STEPS as u32 - 1);
            }
        }
        steps
    }

    /// The entry of all that is nearest to the colour at `step` of `found`, `other` if there is
    /// none.
    #[inline(always)]
    fn nearest(&self, step: u32, other: u8) -> u8 {
        let step = step as usize;
        let kept = &self.found.0[step];
        match kept.load(Ordering::Relaxed) {
            0 => {
                let steps = [step / STEPS / STEPS, step / STEPS % STEPS, step % STEPS];
                let colour = weighted(steps.map(|step| step as f32));
                let entry = self
                    .search(&colour, |_| true)
                    .map_or(other, |(entry, _)| entry);
                kept.store(u16::from(entry) + 1, Ordering::Relaxed);
                entry
            }
            found => (found - 1) as u8,
        }
    }

    /// The entry of all that is nearest to `colour` and is `good`, and how far (squared) it is.
    #[inline(never)]
    fn search(&self, colour: &Colour, good: impl Fn(u8) -> bool) -> Option<(u8, f32)> {
        // Eight at once.
        let (mut best, mut found) = (f32::INFINITY, None);
        for (eight, colours) in self.any.chunks(8).zip(&self.any_colours) {
            let mut far = [0.0; 8];
            for (colours, colour) in colours.iter().zip(colour) {
                for (far, other) in far.iter_mut().zip(colours) {
                    *far += (other - colour) * (other - colour);
                }
            }
            for (far, entry) in far.iter().zip(eight) {
                if *far < best && good(*entry) {
                    (best, found) = (*far, Some((*entry, *far)));
                }
            }
        }
        found
    }

    /// The entries that show `colours` at the places of a pixel, the middle one of the nine `near`.
    #[inline(always)]
    pub(super) fn show<const N: usize>(
        &self,
        colours: &[Places<PLACES>; N],
        near: &[u8; 9],
    ) -> [u8; PLACES] {
        let steps = Entries::steps(colours);
        let own = usize::from(near[4]) * 256;
        let mut shown = [near[4]; PLACES];
        let mut unlike = false;
        for (entry, step) in shown.iter_mut().zip(steps) {
            *entry = self.nearest(step, near[4]);
            unlike |= !self.alike[own..own + 256][usize::from(*entry)];
        }
        if unlike {
            self.look_closer(colours, near, &mut shown);
        }
        shown
    }

    /// The same where one of the entries `shown` so far is not like the pixel's own: then the nearest
    /// of those `near`, or if that is far off, of all that are like it.
    fn look_closer<const N: usize>(
        &self,
        colours: &[Places<PLACES>; N],
        near: &[u8; 9],
        shown: &mut [u8; PLACES],
    ) {
        let near = Near::of(near, &self.colours);
        let alike = &self.alike[usize::from(near.entries[4]) * 256..][..256];
        for (place, entry) in shown.iter_mut().enumerate() {
            if !alike[usize::from(*entry)] && !near.entries.contains(entry) {
                let colour = [colours[0][place], colours[1][place], colours[2][place], 0.0];
                *entry = near.nearest(&colour);
                let off = distance(&colour, &self.colour(*entry));
                if off > FAR {
                    let other = self.search(&colour, |entry| alike[usize::from(entry)]);
                    if let Some((other, _)) = other.filter(|(_, far)| *far < off) {
                        *entry = other;
                    }
                }
            }
        }
    }
}

/// An entry of a palette as the enlarging compares colours.
fn of_palette(rgb: &[u8; 3]) -> Colour {
    weighted(rgb.map(f32::from))
}
