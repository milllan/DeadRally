//! A picture's rows turned into colours in the dark ([`super::sky`]): the air's own, the light that
//! falls on them, and what the rain leaves on them. Each row for itself, with what it takes of the
//! lights and the drops worked out when it is its turn.

use std::ops::Range;

use super::falls::{lay_puddles, lay_spray, shine};
use super::lamps::Row;
use super::lights::Lights;
use super::plane::Plane;
use super::sky::{CELL, Colour, Colours, DAY, GROUND, Sky};
use super::takes::Takes;
use super::used::BLOCK;
use super::{Layer, ROWS};

/// What there may be in a block of a row: light, a puddle, what shows some of its own colours, what
/// is as by day, and spray.
pub(super) const LIGHT: u8 = 1;
pub(super) const WATER: u8 = 2;
const OWN: u8 = 4;
const WRITTEN: u8 = 8;
pub(super) const SPRAY: u8 = 16;

/// So many pixels on, a puddle's light side is told from its dark one.
pub(super) const AHEAD: usize = 8;

/// So many rows' drops are drawn at once.
const AT_ONCE: usize = 32;

/// What a frame's rows are turned into colours with, in the dark: the palette's colours by day, in
/// the air alone, and what light adds of them; and a row of each thing on the way.
#[derive(Clone, Debug)]
pub(crate) struct Dark<'a> {
    sky: &'a Sky,
    /// What the pixels of each strip of the picture do in it.
    strips: Vec<&'a Takes>,
    day: Colours,
    dark: Colours,
    lit_colours: Colours,
    own: Vec<Colour>,
    /// Which row of corners the light is worked out for, that light, and the next one's.
    row: Option<usize>,
    above: Vec<[u8; 4]>,
    below: Vec<[u8; 4]>,
    with: Row,
    /// What is in each block of a row between those two, as far as the light goes.
    lit: Vec<u8>,
    marks: Vec<u8>,
    corners: Vec<[u16; 4]>,
    light: Vec<[u8; 4]>,
    /// No light.
    none: Vec<[u8; 4]>,
    wet_corners: Vec<[u16; 2]>,
    water: Vec<u8>,
    blocks: Vec<u8>,
    /// The drops of some rows, and which rows those are.
    rain: Option<Plane>,
    rained: Range<usize>,
}

impl<'a> Dark<'a> {
    pub(super) fn new(layer: &'a Layer, sky: &'a Sky, day: &Colours) -> Dark<'a> {
        let (dark, lit) = sky.air.colours(day);
        let further = sky.width + 4 * CELL;
        let strips = layer.strips.iter();
        Dark {
            sky,
            strips: strips.filter_map(|strip| strip.takes.as_deref()).collect(),
            day: *day,
            dark,
            lit_colours: lit,
            own: vec![[0; 4]; sky.width],
            row: None,
            above: Vec::new(),
            below: Vec::new(),
            with: Row::default(),
            lit: vec![0; sky.width.div_ceil(BLOCK)],
            marks: Vec::new(),
            corners: Vec::new(),
            light: vec![[0; 4]; further],
            none: vec![[0; 4]; further],
            wet_corners: Vec::new(),
            water: vec![0; further],
            blocks: Vec::new(),
            rain: (sky.is_raining()).then(|| Plane::new(0, sky.width, AT_ONCE)),
            rained: 0..0,
        }
    }

    /// Works the light out on the two rows of corners the picture's row `y` is between, and the
    /// drops round that row, unless they are.
    fn reach(&mut self, y: usize) {
        let lights = &self.sky.lights;
        let (row, _) = lights.rows(y);
        if self.row != Some(row) {
            if row
                .checked_sub(1)
                .is_some_and(|last| self.row == Some(last))
            {
                std::mem::swap(&mut self.above, &mut self.below);
            } else {
                lights.lit(row, &mut self.above, &mut self.with);
            }
            lights.lit(row + 1, &mut self.below, &mut self.with);
            self.row = Some(row);
            let between = (row, &*self.above, &*self.below);
            lights.mark(between, &mut self.marks, &mut self.lit);
        }
        if let Some(rain) = self.rain.as_mut().filter(|_| !self.rained.contains(&y)) {
            let first = y / AT_ONCE * AT_ONCE;
            let takes = self.strips[y / ROWS];
            let end = (first + AT_ONCE).min(first / ROWS * ROWS + takes.own.len());
            self.rained = first..end;
            self.sky
                .draw_rain(first..end, (&takes.dry, first % ROWS), rain);
        }
    }

    /// The colours of row `y` from column `first` on into `rgba`. `paint` turns the columns it is
    /// given into colours of such a palette, the layer over them and all.
    pub(super) fn write_row(
        &mut self,
        (y, first): (usize, usize),
        rgba: &mut [Colour],
        paint: impl Fn(&mut [Colour], Range<usize>, &Colours),
    ) {
        self.reach(y);
        let (sky, strip, of_strip) = (self.sky, self.strips[y / ROWS], y % ROWS);
        let from = sky.from.max(first);
        if first < from {
            paint(rgba, first..from, &self.day);
        }
        paint(rgba, from..sky.width, &self.dark);
        let (rain, of_rain) = match &self.rain {
            Some(rain) => (rain, y - self.rained.start),
            None => (&strip.rain, of_strip),
        };
        let drops = |rgba: &mut [Colour], columns: Range<usize>, drops: [u8; 3]| {
            for run in rain.runs(of_rain, columns) {
                let [r, g, b] = drops;
                let much = &rain.row(of_rain)[run.clone()];
                super::under::light_row(&mut rgba[run], much, [r, g, b, 0]);
            }
        };
        drops(rgba, from..sky.width, sky.air.drops);
        self.blocks.clone_from(&self.lit);
        let takes = strip.light.row(of_strip);
        let (first, end) = strip.own[of_strip];
        // By whole blocks, also where the status bar comes in and ends within one.
        for part in strip.light.of(of_strip, from / BLOCK * BLOCK..sky.width) {
            let marks = &mut self.blocks[part.start / BLOCK];
            let has_own = part.start < end && first < part.end;
            if *marks == 0 && !has_own {
                continue;
            }
            let mut block = [0; BLOCK];
            match takes[part.clone()].first_chunk() {
                Some(whole) => block = *whole,
                None => block[..part.len()].copy_from_slice(&takes[part]),
            }
            if block == [0; BLOCK] {
                // A roof has nothing of the light, nor of what is on the ground.
                *marks = 0;
            } else if has_own {
                *marks |= match block.iter().fold(0, |most, &takes| most.max(takes)) {
                    DAY => WRITTEN,
                    most if most > GROUND => OWN,
                    _ => 0,
                };
            }
        }
        let lights = &sky.lights;
        let (row, down) = lights.rows(y);
        Lights::corners((&self.above, &self.below), down, &mut self.corners);
        if sky.air.wet {
            let water = &lights.water[row * lights.across..][..2 * lights.across];
            let water = water.split_at(lights.across);
            Lights::corners(water, down, &mut self.wet_corners);
        }
        // The puddles and the spray at some columns, whose light begins at column `first`.
        let mut wet =
            |rgba: &mut [Colour], columns: Range<usize>, light: &[[u8; 4]], first: usize| {
                for which in [WATER, SPRAY] {
                    let is_there = |marks: u8| sky.air.wet && marks & which != 0;
                    for columns in runs(&self.blocks, is_there, columns.clone()) {
                        let corners = &self.wet_corners;
                        let channel = usize::from(which == SPRAY);
                        let (at, water) = (columns.clone(), &mut self.water);
                        let water = lights.water_between(corners, channel, at, water);
                        let light = &light[columns.start - first..];
                        let (rgba, takes) = (&mut rgba[columns.clone()], &takes[columns]);
                        if which == WATER {
                            lay_puddles(rgba, (water, light, takes), sky.air.sheen);
                        } else {
                            lay_spray(rgba, (water, light, takes), sky.air.drops);
                        }
                    }
                }
            };
        for (is_written, colours) in [(false, &self.lit_colours), (true, &self.day)] {
            // The red of a board is the red of a lamp, and shines there as by day.
            let is_there = |marks: u8| {
                marks & (LIGHT | OWN | WRITTEN) != 0 && (marks & WRITTEN != 0) == is_written
            };
            for columns in runs(&self.blocks, is_there, from..sky.width) {
                paint(&mut self.own, columns.clone(), colours);
                let bright = sky.air.drops.map(|part| part.saturating_mul(2));
                drops(&mut self.own, columns.clone(), bright);
                let light = lights.between(&self.corners, columns.clone(), &mut self.light);
                let own = &self.own[columns.clone()];
                let (part, of) = (&mut rgba[columns.clone()], &takes[columns.clone()]);
                shine(part, own, light, of, sky.air.wet);
                wet(rgba, columns.clone(), light, columns.start);
            }
        }
        let is_unlit = |marks: u8| marks & (LIGHT | OWN | WRITTEN) == 0 && marks != 0;
        for columns in runs(&self.blocks, is_unlit, from..sky.width) {
            wet(rgba, columns.clone(), &self.none, columns.start);
        }
    }
}

/// The columns of `within` whose blocks have the marks asked for.
fn runs(
    blocks: &[u8],
    has: impl Fn(u8) -> bool,
    within: Range<usize>,
) -> impl Iterator<Item = Range<usize>> {
    let mut block = within.start / BLOCK;
    let blocks = &blocks[..within.end.div_ceil(BLOCK).min(blocks.len())];
    std::iter::from_fn(move || {
        while !has(*blocks.get(block)?) {
            block += 1;
        }
        let start = block;
        while blocks.get(block).is_some_and(|&block| has(block)) {
            block += 1;
        }
        Some((start * BLOCK).max(within.start)..(block * BLOCK).min(within.end))
    })
}

#[cfg(test)]
mod tests {
    use super::super::sky::FIRE;
    use super::super::{Air, Raindrop, Shading};
    use super::*;
    use crate::frame::colours;
    use crate::share::Helping;

    const WIDTH: usize = 80;
    const NIGHT: Air = Air {
        light: [60, 70, 100],
        grey: 100,
        keeps: 150,
        haze: [3, 6, 13],
        wet: false,
        sheen: [30, 40, 60],
        drops: [80, 90, 120],
    };

    fn day() -> Colours {
        colours(&std::array::from_fn(|at| {
            [at as u8 % 60, 63 - at as u8 % 50, at as u8 % 23]
        }))
    }

    /// Two rows of a picture in this air with this light all over it, once `paint` has been there.
    fn shown(air: Air, light: [u8; 4], paint: impl FnOnce(&mut Layer)) -> Vec<Colour> {
        let mut layer = Layer::new(WIDTH, 2);
        layer.set_air(air, 0);
        *layer.lights_mut() = Lights {
            off: (3, 5),
            across: WIDTH / CELL + 3,
            cells: vec![light; (WIDTH / CELL + 3) * 3],
            water: vec![[if air.wet { 200 } else { 0 }, 90]; (WIDTH / CELL + 3) * 3],
            ..Lights::default()
        };
        paint(&mut layer);
        let mut rgba = vec![[0; 4]; 2 * WIDTH];
        let mut dark = layer.dark(&day()).expect("in the dark");
        let rows = rgba.chunks_mut(WIDTH).enumerate();
        for ((y, rgba), pixels) in rows.zip(pixels().chunks(WIDTH)) {
            layer.write_dark((y, 0), rgba, pixels, &mut dark);
        }
        rgba
    }

    fn pixels() -> Vec<u8> {
        (0..2 * WIDTH).map(|at| (at * 7 % 256) as u8).collect()
    }

    /// The panel and all that is written stay as by day, to the bit, in the darkest night, under the
    /// brightest lamp and in a puddle: they are read at a glance.
    #[test]
    fn what_is_written_is_as_bright_as_by_day() {
        let day: Vec<Colour> = pixels().iter().map(|&at| day()[usize::from(at)]).collect();
        for wet in [false, true] {
            for light in [[0; 4], [120, 90, 60, 0]] {
                let shown = shown(Air { wet, ..NIGHT }, light, |layer| {
                    layer.paint_as(DAY);
                    layer.cover(0, 5..61);
                    layer.paint_as(GROUND);
                });
                assert!(shown[5..61] == day[5..61], "{wet} {light:?}");
                assert!(shown[61..WIDTH] != day[61..WIDTH]);
            }
        }
    }

    /// The map lets the track show through, which stays dark there: a halo of day round it would be
    /// the brightest thing in the night. Its own colours are as by day as far as they are there.
    #[test]
    fn what_shows_through_the_map_stays_dark() {
        const WHITE: u8 = 14;
        let laid = |hides: u8| {
            let lay = |layer: &mut Layer| {
                layer.paint_as(DAY);
                layer.change(0, 0..WIDTH, |_, over| over.fill([WHITE, hides, hides]));
            };
            shown(NIGHT, [0; 4], lay)
        };
        let (dark, day) = (shown(NIGHT, [0; 4], |_| {}), day());
        let near = |a: Colour, b: Colour, by: u8| (0..3).all(|k| a[k].abs_diff(b[k]) <= by);
        let (faint, whole) = (laid(8), laid(255));
        for (x, dark) in dark[..WIDTH].iter().enumerate() {
            assert!(near(faint[x], *dark, 16), "{x}");
            assert!(near(whole[x], day[usize::from(WHITE)], 1), "{x}");
        }
    }

    /// A lamp shows the road under it and not the roof over it, and fire burns as by day in the
    /// dark: by the entries, so with the look and without.
    #[test]
    fn a_lamp_lights_the_ground_and_not_a_roof() {
        let bright = |rgba: &[Colour]| -> u32 {
            let parts = rgba.iter().flat_map(|colour| &colour[..3]);
            parts.map(|&part| u32::from(part)).sum()
        };
        let roof = |layer: &mut Layer| {
            layer.paint_as(0);
            layer.cover(0, 0..40);
        };
        let (dark, lit) = (
            shown(NIGHT, [0; 4], roof),
            shown(NIGHT, [64, 64, 64, 0], roof),
        );
        assert!(dark[..40] == lit[..40], "the roof");
        assert!(bright(&lit[40..WIDTH]) > 2 * bright(&dark[40..WIDTH]));
        let (own, _) = NIGHT.colours(&day());
        for entry in FIRE {
            assert_eq!(own[entry], day()[entry]);
        }
        assert!(own[30] != day()[30]);
    }

    /// The light runs evenly over the cells and goes with the track, whichever pixel of a cell the
    /// picture begins at, and as it is worked out for the intro's tilt: or it would crawl as the
    /// view moves.
    #[test]
    fn the_light_stays_on_its_place_as_the_view_moves() {
        let across = 14;
        let cells = (0..across * 5).map(|at| [(at * 37 % 200) as u8, (at * 3) as u8, 9, 0]);
        let cells: Vec<[u8; 4]> = cells.collect();
        let row = |off: (usize, usize), y: usize| {
            let lights = Lights {
                off,
                across,
                cells: cells.clone(),
                ..Lights::default()
            };
            let (mut corners, mut light) = (Vec::new(), vec![[0; 4]; WIDTH + 32]);
            let (first, down) = lights.rows(y);
            let rows = lights.cells[first * across..][..2 * across].split_at(across);
            Lights::corners(rows, down, &mut corners);
            let light = lights.between(&corners, 0..WIDTH, &mut light)[..WIDTH].to_vec();
            for (x, light) in light.iter().enumerate() {
                assert_eq!(*light, lights.at((x as i32, y as i32)).0, "{off:?} {x}");
            }
            light
        };
        let whole = row((0, 0), 12);
        for off in 1..8 {
            assert!(row((off, 5), 7)[..WIDTH - off] == whole[off..], "{off}");
        }
    }

    /// No row needs another one: several threads may do some each, whichever is first, and a picture
    /// that is about to be tilted has its lights and its drops worked out all over it. A seam where
    /// two of them meet, or a drop over the panel, would be seen in every frame.
    #[test]
    fn rows_are_the_same_whoever_does_them_and_in_any_order() {
        const HIGH: usize = 100;
        let mut layer = Layer::new(WIDTH, HIGH);
        layer.set_air(Air { wet: true, ..NIGHT }, 0);
        let across = WIDTH / CELL + 3;
        let lights = layer.lights_mut();
        (lights.off, lights.across, lights.unseen) = ((3, 5), across, 6);
        lights.cells = vec![[9; 4]; across * (HIGH / CELL + 3)];
        lights.water = vec![[150, 30]; lights.cells.len()];
        lights.round((30.0, 33.0), 40.0, [1.0, 0.5, 0.2]);
        lights.beam(((10.0, 60.0), (0.8, -0.6), 90.0), [70.0; 33], [1.5; 3]);
        let streak = Raindrop::streak((9.0, 70.0), (60.0, 20.0), (1.6, 130.0), HIGH);
        let ring = Raindrop::ring((40.0, 64.0), 14.0, (1.3, 100.0), HIGH);
        layer.let_rain(0, vec![streak, ring]);
        layer.paint_as(DAY);
        for y in 40..80 {
            layer.cover(y, 25..50);
        }
        let pixels: Vec<u8> = (0..WIDTH * HIGH).map(|at| (at * 7 % 256) as u8).collect();
        let turned = |layer: &Layer, parts: &[Range<usize>]| {
            let mut rgba = vec![[0; 4]; WIDTH * HIGH];
            for rows in parts {
                let mut dark = layer.dark(&day()).expect("in the dark");
                for y in rows.clone() {
                    let row = y * WIDTH..(y + 1) * WIDTH;
                    layer.write_dark((y, 0), &mut rgba[row.clone()], &pixels[row], &mut dark);
                }
            }
            rgba
        };
        let whole = turned(&layer, std::slice::from_ref(&(0..HIGH)));
        assert!(whole == turned(&layer, &[70..HIGH, 0..33, 33..70]));
        let rain = [(20, 59), (54, 64)].map(|(x, y): (usize, usize)| y * WIDTH + x);
        let mut dry = layer.clone();
        dry.take_drops();
        let dry = turned(&dry, std::slice::from_ref(&(0..HIGH)));
        assert!(rain.iter().all(|&at| whole[at] != dry[at]), "it rains");
        let covered = 64 * WIDTH + 26;
        assert!(whole[covered] == day()[usize::from(pixels[covered])]);
        layer.settle(&Helping::default());
        assert!(whole == turned(&layer, std::slice::from_ref(&(0..HIGH))));
    }

    /// A wall is lit less and less from its foot to its top, and rain on a day's picture leaves the
    /// alpha alone, which a texture would show.
    #[test]
    fn a_wall_is_lit_at_its_foot() {
        let rgba = shown(NIGHT, [64, 64, 64, 0], |layer| {
            let strips = layer.strips_mut();
            strips.for_each(|strip| strip.paint_evenly(Shading::new(-60.0, -0.99, 0.0)));
            layer.cover(0, 0..WIDTH);
            let streak = Raindrop::streak((10.0, 1.0), (30.0, 1.0), (1.5, 200.0), 2);
            layer.let_rain(0, vec![streak]);
        });
        assert!(rgba.iter().all(|colour| colour[3] == 255));
        let plain = shown(NIGHT, [0; 4], |_| {});
        let more = |x: usize| u32::from(rgba[x][1]) - u32::from(plain[x][1]);
        // The same entry, 36 further on each time in the test's palette.
        assert!(rgba[79] == plain[79]);
        assert!(
            more(1) > 0 && more(1) >= more(37),
            "{} {}",
            more(1),
            more(37)
        );
    }
}
