//! The marks the tires leave on a wet road, which the rain washes out again: pixel by pixel, so
//! that they thin before they are gone. What was there before the rain stays, and what is left as
//! it stops.

use std::collections::BTreeMap;

use super::super::picture::Picture;
use super::super::slick::mixed;

/// How long a pixel of a mark stays, in ticks: 4 seconds, and up to as long again.
const STAYS: u32 = 285;

/// A pixel of a mark: what is under it, what it is now, and the tick it goes at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stained {
    clean: u8,
    now: u8,
    goes: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Wash {
    /// By their place in the track's picture, and those that go at a tick. One that got another mark
    /// since is there as well, and goes at that one's.
    pixels: BTreeMap<usize, Stained>,
    going: BTreeMap<u32, Vec<usize>>,
}

impl Wash {
    /// `stain` leaves a mark on the `ground` in `tick`, somewhere in the `area` of these columns
    /// and rows.
    pub(super) fn stain(
        &mut self,
        ground: &mut Picture,
        ((left, top), (across, down)): ((i32, i32), (usize, usize)),
        tick: u32,
        stain: impl FnOnce(&mut Picture),
    ) {
        let width = ground.width;
        let from = |at: i32, by: usize, size: usize| {
            let first = usize::try_from(at).unwrap_or(0).min(size);
            first
                ..usize::try_from(at + by as i32)
                    .unwrap_or(0)
                    .clamp(first, size)
        };
        let columns = from(left, across, width);
        let rows = from(top, down, ground.height());
        let places = move || {
            let columns = columns.clone();
            rows.clone()
                .flat_map(move |y| columns.clone().map(move |x| y * width + x))
        };
        let before: Vec<u8> = places().map(|at| ground.pixels[at]).collect();
        stain(ground);
        for (at, before) in places().zip(before) {
            let now = ground.pixels[at];
            if now == before {
                continue;
            }
            let goes = tick + STAYS + mixed(at as i32, 5) % STAYS;
            let new = Stained {
                clean: before,
                now,
                goes,
            };
            let pixel = self.pixels.entry(at).or_insert(new);
            if pixel.now == before {
                // A mark on a mark: under both is the road.
                (pixel.now, pixel.goes) = (now, goes);
            } else {
                *pixel = new;
            }
            self.going.entry(goes).or_default().push(at);
        }
    }

    /// What goes by `tick` is as clean again, but for what something else is painted on since;
    /// `washed` gets each place that is.
    pub(super) fn wash(&mut self, ground: &mut Picture, tick: u32, mut washed: impl FnMut(usize)) {
        while let Some(first) = self
            .going
            .first_entry()
            .filter(|first| *first.key() <= tick)
        {
            let (goes, places) = first.remove_entry();
            for at in places {
                let Some(pixel) = self.pixels.get(&at).filter(|pixel| pixel.goes == goes) else {
                    continue;
                };
                if ground.pixels[at] == pixel.now {
                    ground.pixels[at] = pixel.clean;
                    washed(at);
                }
                self.pixels.remove(&at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: ((i32, i32), (usize, usize)) = ((-3, 0), (13, 4));

    fn road() -> Picture {
        let mut road = Picture::new(20, 4);
        road.pixels.fill(9);
        road
    }

    /// Two tires over the same place leave no trace that outlasts the rain on it, and the mark
    /// thins on the way instead of going at once.
    #[test]
    fn a_mark_on_a_mark_washes_out_whole() {
        let (mut road, mut wash) = (road(), Wash::default());
        wash.stain(&mut road, AREA, 100, |road| road.pixels[..8].fill(5));
        wash.stain(&mut road, AREA, 150, |road| road.pixels[4..10].fill(3));
        wash.wash(&mut road, 100 + STAYS - 1, |_| {});
        assert_eq!(road.pixels[..11], [5, 5, 5, 5, 3, 3, 3, 3, 3, 3, 9]);
        let left = |road: &Picture| road.pixels.iter().filter(|&&pixel| pixel != 9).count();
        wash.wash(&mut road, 150 + STAYS * 3 / 2, |_| {});
        assert!((1..10).contains(&left(&road)), "{:?}", &road.pixels[..11]);
        wash.wash(&mut road, 150 + 2 * STAYS, |_| {});
        assert_eq!(left(&road), 0);
        assert!(wash == Wash::default());
    }

    /// A crater over a mark stays: the rain washes the road, not what lies on it.
    #[test]
    fn what_is_painted_over_a_mark_stays() {
        let (mut road, mut wash) = (road(), Wash::default());
        wash.stain(&mut road, AREA, 0, |road| road.pixels[..4].fill(5));
        road.pixels[2] = 80;
        wash.wash(&mut road, 2 * STAYS, |_| {});
        assert_eq!(road.pixels[..4], [9, 9, 80, 9]);
    }
}
