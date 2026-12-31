//! When it lightens and thunders in a storm: by the storm's own clock alone, so the picture and the
//! sound have the same one and the race knows nothing of it.

use super::super::slick::{mixed, part};
use crate::layer::smooth;

/// One in each so many ticks, which are 18 seconds, somewhere in the first of these: so there are 12
/// to 25 from one to the next.
const EACH: u32 = 1320;
const WITHIN: f32 = 460.0;
/// The first one is not long after the start.
const FIRST: u32 = 330;
/// The ticks of a flash.
const LASTS: f32 = 46.0;

/// A flash of lightning.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flash {
    /// The tick it comes at.
    at: u32,
    /// How far off it is, 0 to 1.
    far: f32,
    seed: u32,
}

impl Flash {
    fn of(which: u32) -> Flash {
        let seed = mixed(which as i32, 4711);
        Flash {
            at: which * EACH + FIRST + (part(seed, 1) * WITHIN) as u32,
            far: part(seed, 2),
            seed,
        }
    }

    /// The ticks from the flash to its thunder: 0.6 to 1.5 seconds.
    fn thunder(&self) -> u32 {
        43 + (self.far * 64.0) as u32
    }
}

/// How bright the sky is by lightning, 0 to 1, `since` after `tick` of the storm.
pub(super) fn bright(tick: u32, since: f32) -> f32 {
    let flash = Flash::of(tick / EACH);
    if tick + 1 < flash.at {
        return 0.0;
    }
    let age = (tick as f32 - flash.at as f32) + since;
    if !(0.0..LASTS).contains(&age) {
        return 0.0;
    }
    // Two strokes, a distant light and then the bright one, and what is left of that.
    let stroke = |from: f32, lasts: f32| {
        let on = age - from;
        smooth(0.0, 1.5, on) * smooth(lasts, 1.0, on)
    };
    let second = 13.0 + 6.0 * part(flash.seed, 3);
    let most = (stroke(0.0, 11.0) * 0.45).max(stroke(second, LASTS - second));
    most * (1.0 - 0.25 * flash.far)
}

/// How near the lightning was whose thunder begins at `tick`, 0 to 1, if one does.
pub(super) fn thunder(tick: u32) -> Option<f32> {
    let flash = Flash::of(tick / EACH);
    (tick == flash.at + flash.thunder()).then_some(1.0 - flash.far)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flash is something that happens now and then: 12 to 25 seconds apart, a distant light
    /// before the bright one, and its thunder 0.6 to 1.5 seconds after it.
    #[test]
    fn it_lightens_now_and_then_and_thunders_after() {
        const SECOND: f32 = 1000.0 / 14.0;
        let ticks = 0..40 * EACH;
        let begins = |&tick: &u32| bright(tick, 0.5) > 0.0 && bright(tick - 1, 0.5) == 0.0;
        let mut flashes: Vec<u32> = ticks.clone().skip(1).filter(begins).collect();
        // Its second stroke is of the same flash.
        flashes.dedup_by(|second, first| *second - *first < 46);
        let thunders: Vec<u32> = ticks.filter(|&tick| thunder(tick).is_some()).collect();
        assert_eq!((flashes.len(), thunders.len()), (40, 40));
        for (flash, thunder) in flashes.iter().zip(&thunders) {
            let after = (thunder - flash) as f32 / SECOND;
            assert!((0.58..1.55).contains(&after), "{after}");
            let most = |ticks: std::ops::Range<u32>| {
                ticks.map(|by| bright(flash + by, 0.0)).fold(0.0, f32::max)
            };
            assert!(most(0..12) < most(12..46), "{flash}");
        }
        for pair in flashes.windows(2) {
            let apart = (pair[1] - pair[0]) as f32 / SECOND;
            assert!((11.9..25.1).contains(&apart), "{apart}");
        }
    }
}
