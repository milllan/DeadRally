//! Makes the HD race's track and the pictures stuck on its buildings from the original's: their
//! colours at this size ([`crate::sharp`]) and the palette entries that show them
//! ([`super::entries`]). A square of a picture at a time, each as it is in the whole
//! ([`super::making`] says when).

use deadrally_gamedata::image::{Image, Palette};

use super::entries::Entries;
use super::picture::Picture;
use super::{PLACES, SCALE, Still};
use crate::layer::EMPTY;
use crate::sharp::{Blend, Brush, Found, Original, part};

/// How much narrower than the blend has it the edge of what is clear is.
const STEEPER: f32 = 1.6;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Painter {
    brush: Brush<SCALE, PLACES>,
    /// For the track, and for what is stuck on the buildings, which nothing turns through a table.
    of_track: Entries,
    of_scene: Entries,
}

impl Painter {
    pub(super) fn new(palette: &Palette, track: &Image, still: &Still) -> Painter {
        let mut used = [false; 256];
        for &entry in track.pixels.iter().chain(&still.scene.pixels) {
            used[usize::from(entry)] = true;
        }
        let tables = [&still.lit.turned, &still.skid, &still.blood];
        let of_track = Entries::new(palette, &used, &tables);
        Painter {
            brush: Brush::new((0..=255).map(|entry| of_track.colour(entry))),
            of_scene: Entries::new(palette, &used, &[]),
            of_track,
        }
    }
}

impl Painter {
    /// A square of the track, its pixels row after row into `square`.
    pub(super) fn paint_track(
        &self,
        picture: &Original,
        at: (usize, usize),
        size: (usize, usize),
        square: &mut Vec<u8>,
    ) -> usize {
        let entries = &self.of_track;
        let width = size.0 * SCALE;
        square.resize(width * size.1 * SCALE, 0);
        self.brush.paint::<3>(picture, at, size, |(x, y), found| {
            let shown = match found {
                Found::Flat(entry, _) => [entry; PLACES],
                Found::Blended(blend) => entries.show(blend.colours, blend.near),
            };
            let first = (y - at.1) * SCALE * width + (x - at.0) * SCALE;
            for (row, line) in shown.as_chunks::<SCALE>().0.iter().enumerate() {
                square[first + row * width..][..SCALE].copy_from_slice(line);
            }
        })
    }

    /// A square of a picture stuck on a building; `hides` is how much each pixel hides of what is
    /// under it, from the square's first row on, rows as wide as the picture.
    pub(super) fn paint_stuck_on(
        &self,
        picture: &Original,
        at: (usize, usize),
        size: (usize, usize),
        (ground, hides): (&mut Picture, &mut [u8]),
    ) -> usize {
        let top = at.1 * SCALE;
        let entries = &self.of_scene;
        self.brush.paint::<4>(picture, at, size, |(x, y), found| {
            let (shown, there) = match found {
                Found::Flat(entry, there) => {
                    ([entry; PLACES], [f32::from(u8::from(there)); PLACES])
                }
                Found::Blended(Blend { near, colours, .. }) => {
                    (entries.show(colours, near), colours[3].map(part))
                }
            };
            let (x, y) = (x * SCALE, y * SCALE);
            let mut over = [EMPTY; PLACES];
            for (place, there) in there.into_iter().enumerate() {
                let part = ((there - 0.5) * STEEPER + 0.5).clamp(0.0, 1.0);
                let part = (part * 255.0 + 0.5) as u8;
                hides[(y - top + place / SCALE) * ground.width + x + place % SCALE] = part;
                if part < 255 {
                    let of_part = [shown[place], part, part];
                    over[place] = if part == 0 { EMPTY } else { of_part };
                }
            }
            ground.put_square((x, y), &shown);
            for (y, over) in (y..).zip(over.as_chunks::<SCALE>().0) {
                ground.layer.replace((x, y), over);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::hd::{Setup, Table};
    use crate::sharp::Source;
    use deadrally_gamedata::race::{Scene, Shadows};

    /// Greys rising with the entry, and the tables that turn every entry into itself but `turn`.
    fn painter(track: &Image, turn: impl Fn(u8) -> u8) -> Painter {
        let mut palette = Palette::BLACK;
        for (entry, rgb) in palette.0.iter_mut().enumerate() {
            *rgb = [(entry / 4) as u8; 3];
        }
        let same: [u8; 256] = std::array::from_fn(|entry| entry as u8);
        let scene = Scene::default();
        let still = Still {
            setup: Setup::new(&scene),
            scene,
            shadows: Shadows::default(),
            lit: Table::new(same.map(turn)),
            shade: Table::new(same),
            skid: same,
            blood: same,
        };
        Painter::new(&palette, track, &still)
    }

    fn image(side: usize, entry: impl Fn(usize, usize) -> u8) -> Image {
        Image {
            width: side as u32,
            height: side as u32,
            pixels: (0..side * side)
                .map(|at| entry(at % side, at / side))
                .collect(),
        }
    }

    /// The whole track, whose tables turn every entry into itself but `turn`.
    fn ground(track: &Image, turn: impl Fn(u8) -> u8) -> Picture {
        let (width, height) = (track.width as usize, track.height as usize);
        let original = Original::of(Source {
            pixels: &track.pixels,
            width,
            height,
            clear: false,
        });
        let mut ground = Picture::new(width * SCALE, height * SCALE);
        let size = (width, height);
        painter(track, turn).paint_track(&original, (0, 0), size, &mut ground.pixels);
        ground
    }

    /// How bright each pixel is that is shown, in entries.
    fn shown(ground: &Picture) -> Vec<f32> {
        let mut shown: Vec<f32> = ground.pixels.iter().map(|&entry| entry.into()).collect();
        for y in 0..ground.height() {
            for (x, line) in ground.layer.parts(y, 0..ground.width) {
                for (at, &[entry, part, _]) in (y * ground.width + x..).zip(line) {
                    let part = f32::from(part) / 255.0;
                    shown[at] += (f32::from(entry) - shown[at]) * part;
                }
            }
        }
        shown
    }

    /// A kerb that rises by one pixel in five has steps in the original. Here each column's edge is
    /// where a straight one is, to little more than a pixel of this picture, and is not a blur.
    #[test]
    fn a_shallow_slope_is_straight() {
        // The shades between the two are somewhere else on the track.
        let track = image(30, |x, y| match (x, y) {
            (_, 0) => 40 + 5 * x as u8,
            _ => [40, 200][usize::from(5 * y > x + 50)],
        });
        let ground = ground(&track, |entry| entry);
        let shown = shown(&ground);
        for x in 20..100 {
            let column: Vec<f32> = (20..120).map(|y| shown[y * 120 + x]).collect();
            // The bright part's rows, a pixel of the edge by as much as it has.
            let bright: f32 = column.iter().map(|shown| (shown - 40.0) / 160.0).sum();
            let straight = 120.0 - (x as f32 + 0.5 + 4.0 * 50.5) / 5.0 - 1.5;
            assert!(
                (bright - straight).abs() < 1.4,
                "{x}: {bright}, {straight} {column:?}"
            );
            let between = column.iter().filter(|shown| (60.0..180.0).contains(*shown));
            assert!(between.count() <= 3, "{x}");
        }
    }

    /// A groove one pixel wide on a slant is as dark all along: it must not fall apart into dots.
    #[test]
    fn a_thin_slanting_line_stays_whole() {
        let track = image(30, |x, y| if x == y { 40 } else { 200 });
        let ground = ground(&track, |entry| entry);
        let shown = shown(&ground);
        for at in 20..100 {
            assert!(
                shown[at * 120 + at] < 90.0,
                "{at}: {}",
                shown[at * 120 + at]
            );
        }
    }

    /// Gravel has no lines: it keeps its grain, neither smoothed away nor drawn out into worms, and
    /// is as bright.
    #[test]
    fn grain_stays_grain() {
        let mut seed = 7u32;
        let pixels: Vec<u8> = (0..40 * 40)
            .map(|_| {
                seed = seed.wrapping_mul(214_013).wrapping_add(2_531_011);
                100 + 4 * ((seed >> 16) as u8 % 15)
            })
            .collect();
        let track = image(40, |x, y| pixels[y * 40 + x]);
        let ground = ground(&track, |entry| entry);
        let shown = shown(&ground);
        let mean = |x: usize, y: usize| {
            let rows = (4 * y..4 * y + 4).map(|y| &shown[y * 160 + 4 * x..][..4]);
            rows.flatten().sum::<f32>() / 16.0
        };
        let (mut ours, mut theirs, mut light) = (0.0, 0.0, 0.0);
        for y in 5..35 {
            for x in 5..35 {
                let original = |x: usize| f32::from(pixels[y * 40 + x]);
                ours += (mean(x, y) - mean(x + 1, y)).abs();
                theirs += (original(x) - original(x + 1)).abs();
                light += mean(x, y) - original(x);
            }
        }
        assert!(ours / theirs > 0.7, "{}", ours / theirs);
        assert!((light / 900.0).abs() < 1.0, "{light}");
    }

    /// The headlights turn entries: one that lies between two in colour, but that they turn into
    /// something else, would shine out of the road as they pass.
    #[test]
    fn an_entry_that_is_turned_otherwise_is_not_taken() {
        let track = image(30, |x, y| match (x, y) {
            (0..3, 0) => [88, 95, 102][x],
            _ => [80, 110][x / 2 % 2],
        });
        let of = |turn: fn(u8) -> u8| {
            let ground = ground(&track, turn);
            let far = ground.pixels.chunks(120).skip(20).flatten();
            far.filter(|entry| [88, 95, 102].contains(*entry)).count()
        };
        assert!(of(|entry| entry) > 0);
        assert_eq!(
            of(|entry| if (88..=102).contains(&entry) {
                0
            } else {
                entry
            }),
            0
        );
    }

    /// The drivers' colours are other ones in the next race: none may get into the track.
    #[test]
    fn a_driver_s_colour_stays_where_it_was() {
        let track = image(30, |x, y| match (x, y) {
            (0, 0) => 30,
            _ => [10, 60][x / 2 % 2],
        });
        let ground = ground(&track, |entry| entry);
        let far = ground.pixels.chunks(120).skip(20).flatten();
        assert!(far.into_iter().all(|entry| !(15..=54).contains(entry)));
    }
}
