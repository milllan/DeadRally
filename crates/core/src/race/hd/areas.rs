//! The pictures of the race's power-ups and people, and of what is left of the people, made
//! from the original's. Unlike an effect they have several colours side by side, whose entries
//! lie apart in the palette: between a red and a grey there is no red-grey, but a green. So each
//! colour is an area of its own ([`super::field`] says how much of it is round a place, and which
//! of its shades is there), and at a place there is the area there is most of. Where two meet, a
//! pixel has some of both, one entry in the picture and one in the layer.
//!
//! The areas and their shades are taken along the picture's lines ([`super::lines`]): a dollar's
//! bars and a wrench's shine are one pixel wide in the original.

use std::ops::RangeInclusive;

use super::SCALE;
use super::effect_pictures::{Effect, OUTLINE, pixel};
use super::enlarge::Source;
use super::field::{MARGIN, cover_along, shades_along};
use super::shapes::mixed;

/// The palette's ramps of shades these pictures are in, the same on every track: black (their
/// shadows, apart from the greys so that metal does not run into them), greys, fire, greens, reds
/// and browns.
const RAMPS: [RangeInclusive<u8>; 6] = [4..=5, 6..=14, 55..=63, 64..=67, 72..=79, 80..=85];
/// How wide an edge is, as a part of what is there round a place: about a pixel of the HD
/// picture.
const EDGE: f32 = 0.35;

/// The shades `entry` runs into, itself alone if it is in no ramp.
fn ramp(entry: u8) -> RangeInclusive<u8> {
    let ramp = RAMPS.iter().find(|ramp| ramp.contains(&entry));
    ramp.cloned().unwrap_or(entry..=entry)
}

/// One colour of a picture: how much of it is round each place, and its shade there.
struct Area {
    there: Vec<f32>,
    shades: Vec<f32>,
}

fn areas(source: Source) -> Vec<Area> {
    let mut ramps: Vec<RangeInclusive<u8>> = Vec::new();
    for &entry in source.pixels.iter().take(source.width * source.height) {
        if entry != 0 && !ramps.iter().any(|ramp| ramp.contains(&entry)) {
            ramps.push(ramp(entry));
        }
    }
    let area = |ramp: RangeInclusive<u8>| Area {
        there: cover_along(source, |entry| ramp.contains(&entry)),
        shades: shades_along(source, |entry| ramp.contains(&entry)),
    };
    ramps.into_iter().map(area).collect()
}

/// How much there is of an area at a place, and its shade.
type Part = (f32, f32);

/// The two areas there is most of at place `at`.
fn two_most(areas: &[Area], at: usize) -> [Part; 2] {
    let parts = areas.iter().map(|area| (area.there[at], area.shades[at]));
    parts.fold([(0.0, 0.0); 2], |[most, next], part| {
        if part.0 > most.0 {
            [part, most]
        } else if part.0 > next.0 {
            [most, part]
        } else {
            [most, next]
        }
    })
}

impl Effect {
    /// The original's picture `source`, which has several colours, enlarged.
    pub(super) fn of_areas(source: Source) -> Effect {
        let areas = areas(source);
        let there = cover_along(source, |_| true);
        let pixels = there.iter().enumerate().map(|(at, there)| {
            let there = ((there - OUTLINE) / EDGE + 0.5).clamp(0.0, 1.0);
            let hides = (there * 255.0 + 0.5) as u8;
            let [most, next] = two_most(&areas, at);
            let (entry, over) = if hides < 255 {
                pixel(most.1, hides)
            } else {
                let of_next = (0.5 - (most.0 - next.0) / (2.0 * EDGE)).max(0.0);
                let ([low, up], [next_low, next_up]) = (between(most.1), between(next.1));
                mixed(
                    [low.0, up.0, next_low.0, next_up.0],
                    [
                        (1.0 - of_next) * low.1,
                        (1.0 - of_next) * up.1,
                        of_next * next_low.1,
                        of_next * next_up.1,
                    ],
                )
            };
            (hides, entry, over)
        });
        Effect::of_pixels((source.width + 2 * MARGIN) * SCALE, pixels)
    }
}

/// The two entries `shade` is between, and its share of each.
fn between(shade: f32) -> [(u8, f32); 2] {
    let low = shade as u8;
    let part = shade - f32::from(low);
    [(low, 1.0 - part), (low.saturating_add(1), part)]
}

#[cfg(test)]
mod tests {
    use super::super::effect_pictures::Run;
    use super::*;

    /// A block of reds, one pixel of it grey, beside a block of greys over a black shadow, 16x16.
    fn picture() -> Vec<u8> {
        let entry = |x: usize, y: usize| match (x, y) {
            (5, 5) => 11,
            (2..=7, 2..=9) => 73 + (y % 4) as u8,
            (8..=12, 2..=9) => 7 + (x % 5) as u8,
            (4..=13, 10..=13) => 4,
            _ => 0,
        };
        (0..256).map(|at| entry(at % 16, at / 16)).collect()
    }

    fn enlarged() -> Effect {
        Effect::of_areas(Source {
            pixels: &picture(),
            width: 16,
            height: 16,
            clear: true,
        })
    }

    /// Each pixel that has something: its place, its entry, what is over it, and whether that is
    /// all of the pixel.
    fn pixels(effect: &Effect) -> impl Iterator<Item = (usize, u8, [u8; 3], bool)> {
        let rows = effect.rows.iter().enumerate();
        rows.flat_map(move |(row, runs)| {
            runs.iter().flat_map(move |Run { columns, whole }| {
                let at = row * effect.width;
                let places = at + columns.start..at + columns.end;
                places.map(|at| (at, effect.entries[at], effect.over[at], *whole))
            })
        })
    }

    /// Between the reds and the greys lie the browns in the palette, between the greys and the
    /// reds the drivers' colours: a pixel at the edge of two has an entry of either, and none
    /// between them, or a red bullet would have a brown or a green rim.
    #[test]
    fn colours_side_by_side_do_not_run_into_each_other() {
        let ours = [4..=4, 7..=11, 73..=76];
        let ours = |entry: u8| ours.iter().any(|ramp| ramp.contains(&entry));
        let (mut within, mut across) = (0, 0);
        for (at, entry, [colour, light, hides], whole) in pixels(&enlarged()) {
            assert!(ours(entry), "{entry} at {at}");
            assert_eq!(light, hides);
            if hides == 0 {
                continue;
            }
            assert!(ours(colour), "{colour} at {at}");
            if whole && ramp(entry) != ramp(colour) {
                across += 1;
            } else if whole {
                assert_eq!(entry.abs_diff(colour), 1, "at {at}");
                within += 1;
            }
        }
        assert!(across > 50 && within > 500, "{across}, {within}");
    }

    /// As large as the original's, each colour of it too: what looks like a hit is one, and a
    /// dollar keeps the holes, one pixel large, that one knows it by.
    #[test]
    fn every_area_is_as_large_as_the_original_s() {
        let effect = enlarged();
        let of = |ramp: RangeInclusive<u8>| {
            let there = pixels(&effect).map(|(_, entry, [colour, _, hides], whole)| {
                let over = f32::from(hides) / 255.0;
                let part = |entry: u8, by: f32| if ramp.contains(&entry) { by } else { 0.0 };
                part(colour, over) + if whole { part(entry, 1.0 - over) } else { 0.0 }
            });
            there.sum::<f32>() / 16.0
        };
        for ramp in RAMPS {
            let there = picture()
                .iter()
                .filter(|entry| ramp.contains(entry))
                .count() as f32;
            let ours = of(ramp.clone());
            assert!(
                (ours - there).abs() <= 0.05 * there,
                "{ramp:?}: {ours}, {there}"
            );
        }
        let hole = ((5 + MARGIN) * SCALE + 2) * effect.width + (5 + MARGIN) * SCALE + 2;
        assert_eq!(ramp(effect.entries[hole]), 6..=14);
    }

    /// An entry in no ramp is a colour of its own: nothing lies between it and the next.
    #[test]
    fn an_entry_of_no_ramp_stays_as_it_is() {
        let effect = Effect::of_areas(Source {
            pixels: &[[200; 128], [203; 128]].concat(),
            width: 16,
            height: 16,
            clear: true,
        });
        let entries = |(_, entry, [colour, ..], _): (usize, u8, [u8; 3], bool)| [entry, colour];
        let mut entries = pixels(&effect).flat_map(entries);
        assert!(entries.all(|entry| [0, 200, 203].contains(&entry)));
    }
}
