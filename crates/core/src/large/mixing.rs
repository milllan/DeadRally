//! The entry between two others, for a soft edge over whatever is under it.

use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};

use super::WHOLE;
use super::shades::Look;

/// The parts between nothing and all.
const PARTS: usize = WHOLE as usize - 1;
/// The entries of a palette.
const ALL: usize = 256;

/// What has been found so far, by the part, the entry over the other, and that: 0 for nothing yet,
/// or one more than the entry. It is the same whoever finds it, so threads may at once.
#[derive(Debug)]
pub(super) struct Mixed {
    found: Vec<AtomicU16>,
    /// The first entry over all others not taken yet by [`Mixed::make_all`].
    next: AtomicUsize,
}

impl Mixed {
    pub(super) fn new() -> Mixed {
        Mixed {
            found: (0..PARTS * ALL * ALL).map(|_| AtomicU16::new(0)).collect(),
            next: AtomicUsize::new(0),
        }
    }

    /// The entry of `look` that shows `part` of the first entry over the second.
    #[inline]
    pub(super) fn mix(&self, look: &Look, (over, under): (u8, u8), part: u8) -> u8 {
        let at = (usize::from(part) - 1) * ALL + usize::from(over);
        let found = &self.found[at * ALL + usize::from(under)];
        let entry = match found.load(Ordering::Relaxed) {
            0 => {
                let part = f32::from(part) / f32::from(WHOLE);
                let entry = u16::from(look.between(over, under, part)) + 1;
                found.store(entry, Ordering::Relaxed);
                entry
            }
            entry => entry,
        };
        (entry - 1) as u8
    }

    /// Finds them all. Called on several threads at once each does its part.
    pub(super) fn make_all(&self, look: &Look) {
        while let Ok(over) = u8::try_from(self.next.fetch_add(1, Ordering::Relaxed)) {
            for under in 0..=255 {
                for part in 1..WHOLE {
                    self.mix(look, (over, under), part);
                }
            }
        }
    }
}
