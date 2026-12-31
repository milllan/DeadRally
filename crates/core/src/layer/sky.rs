//! The hour and the weather an HD race is seen in ([`crate::Game::set_hd_picture`]): the picture and
//! the layer over it are painted as by day, and get darker, wet and lit as they are turned into
//! colours. So a night needs no picture of its own, and the race, its fades and its marks nothing
//! of it.
//!
//! A pixel is what the air shows of it, an entry of a dark palette, and as much more of its day's
//! colour as light falls on it. The light is a small picture of its own ([`Lights`]), a cell for
//! 8x8 pixels, as nothing in it has an edge. What a pixel does with the light is a number for each
//! ([`GROUND`]): a roof gets nothing from the lamps under it, a text shines by itself.

use std::ops::Range;

use super::Pixel;
use super::plane::Plane;
use super::used::BLOCK;

/// The road and all that is painted into it, which is wet in the rain.
pub(crate) const GROUND: u8 = 128;
/// What stands on it. Less than that takes less of the light, 0 none.
pub(crate) const OBJECT: u8 = 127;
/// As by day, whatever the hour. What is between it and [`GROUND`] shows some of its day's colours.
pub(crate) const DAY: u8 = 255;

/// A cell's side in the picture's pixels.
pub(crate) const CELL: usize = 8;
/// A light in which a pixel has its day's colours added once.
pub(crate) const WHOLE: f32 = 64.0;
/// The water there is at least where there is a puddle.
pub(crate) const PUDDLE: u8 = 128;

/// The entries of fire, which no track is painted in: they shine by themselves. And those of
/// lamps and embers, which do for three quarters.
const FIRE: std::ops::RangeInclusive<usize> = 55..=63;
const LAMPS: std::ops::RangeInclusive<usize> = 72..=78;

/// What there may be in a block of a row: light, a puddle, what shows some of its own colours, what
/// is as by day, and spray.
const LIGHT: u8 = 1;
const WATER: u8 = 2;
const OWN: u8 = 4;
const WRITTEN: u8 = 8;
const SPRAY: u8 = 16;

/// How far each of a cell's pixels is from its left corner.
const PARTS: [u16; 4 * CELL] = {
    let mut parts = [0; 4 * CELL];
    let mut at = 0;
    while at < parts.len() {
        parts[at] = (at / 4) as u16;
        at += 1;
    }
    parts
};

type Colour = [u8; 4];
type Colours = [Colour; 256];

/// What the air does to every colour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Air {
    /// How much of the red, green and blue is left, of 256.
    pub(crate) light: [u16; 3],
    /// How grey the colours get, of 256.
    pub(crate) grey: u16,
    /// How much less of that the brightest ones lose, of 256: a white line on the road or a lamp
    /// on a roof is found by night too.
    pub(crate) keeps: u16,
    /// What the air itself gives off, all over: no black is quite black in it.
    pub(crate) haze: [u8; 3],
    /// Whether the ground is wet, the sky's light in its puddles, and the drops'.
    pub(crate) wet: bool,
    pub(crate) sheen: [u8; 3],
    pub(crate) drops: [u8; 3],
}

impl Air {
    /// A colour in this air without any other light.
    fn dark(&self, [r, g, b, a]: Colour) -> Colour {
        let bright = (77 * u32::from(r) + 150 * u32::from(g) + 29 * u32::from(b)) >> 8;
        // From 0 at 100 to all at 210.
        let shines = (bright.saturating_sub(100) * 256 / 110).min(256);
        let shines = (shines * u32::from(self.keeps)) >> 8;
        let grey = (u32::from(self.grey) * (256 - shines)) >> 8;
        let mut dark = [r, g, b, a];
        for (channel, &light) in dark.iter_mut().zip(&self.light) {
            let own = (u32::from(*channel) * (256 - grey) + bright * grey) >> 8;
            let light = u32::from(light);
            let light = light + ((256u32.saturating_sub(light) * shines) >> 8);
            *channel = ((own * light + 128) >> 8).min(255) as u8;
        }
        for (channel, haze) in dark.iter_mut().zip(self.haze) {
            // The less the brighter it is there.
            let left = (u16::from(!*channel) * u16::from(haze)) >> 8;
            *channel += left as u8;
        }
        dark
    }

    /// The palette's colours in this air, and what light adds of each.
    fn colours(&self, day: &Colours) -> (Colours, Colours) {
        let (mut dark, mut lit) = (day.map(|colour| self.dark(colour)), *day);
        for entry in FIRE {
            (dark[entry], lit[entry]) = (day[entry], [0, 0, 0, 255]);
        }
        for entry in LAMPS {
            let [r, g, b, a] = day[entry];
            let most = |a: u8, b: u8| a.max((u16::from(b) * 3 / 4) as u8);
            let own = dark[entry];
            dark[entry] = [most(own[0], r), most(own[1], g), most(own[2], b), a];
            lit[entry] = [r / 4, g / 4, b / 4, a];
        }
        (dark, lit)
    }
}

/// The light on a picture, red, green and blue in [`WHOLE`]ths, and the water on its ground: for the
/// corners of cells of [`CELL`] pixels, row after row.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Lights {
    /// How far right of the first cell's corner, and down, the picture's first pixel is.
    pub(crate) off: (usize, usize),
    /// How many corners there are in a row.
    pub(crate) across: usize,
    pub(crate) cells: Vec<[u8; 4]>,
    /// How deep the water is, from [`PUDDLE`] on to be seen, and how much spray hangs over it, of
    /// 255; nothing where it does not rain.
    pub(crate) water: Vec<[u8; 2]>,
}

impl Lights {
    fn row(&self, row: usize) -> &[[u8; 4]] {
        &self.cells[row * self.across..][..self.across]
    }

    /// Between which rows of corners the picture's row `y` is, and how far from the first.
    fn rows(&self, y: usize) -> (usize, usize) {
        ((y + self.off.1) / CELL, (y + self.off.1) % CELL)
    }

    /// Marks in `blocks` where there is any [`LIGHT`] in the rows of the picture between the
    /// corners' `row` and the next, and any [`WATER`].
    fn mark(&self, row: usize, blocks: &mut [u8]) {
        blocks.fill(0);
        for (at, (above, below)) in self.row(row).iter().zip(self.row(row + 1)).enumerate() {
            let is = |of: &[u8; 4]| {
                if of[0] | of[1] | of[2] != 0 { LIGHT } else { 0 }
            };
            let mut marks = is(above) | is(below);
            let water = |row: usize| self.water.get(row * self.across + at);
            for &[deep, spray] in [water(row), water(row + 1)].into_iter().flatten() {
                marks |= if deep > PUDDLE { WATER } else { 0 };
                marks |= if spray != 0 { SPRAY } else { 0 };
            }
            if marks != 0 {
                // It counts for the cells on both sides of it.
                let first = (at * CELL).saturating_sub(CELL + self.off.0) / BLOCK;
                let last = ((at + 1) * CELL).saturating_sub(self.off.0 + 1) / BLOCK;
                for block in blocks.iter_mut().take(last + 1).skip(first) {
                    *block |= marks;
                }
            }
        }
    }

    /// What the corners of row `y` have between the rows above and below it, in [`CELL`]ths: the
    /// light, or the water.
    fn corners<const EACH: usize>(
        &self,
        of: &[[u8; EACH]],
        y: usize,
        corners: &mut Vec<[u16; EACH]>,
    ) {
        let (row, down) = self.rows(y);
        let (above, below) = of[row * self.across..][..2 * self.across].split_at(self.across);
        let (upper, lower) = ((CELL - down) as u16, down as u16);
        corners.resize(self.across, [0; EACH]);
        let of = above.as_flattened().iter().zip(below.as_flattened());
        for (corner, (&above, &below)) in corners.as_flattened_mut().iter_mut().zip(of) {
            *corner = (u16::from(above).wrapping_mul(upper))
                .wrapping_add(u16::from(below).wrapping_mul(lower));
        }
    }

    /// The water on `columns`, or where `which` is 1 the spray over it, between the `corners` of
    /// their row; it goes on a little further.
    fn water_between<'a>(
        &self,
        corners: &[[u16; 2]],
        which: usize,
        columns: Range<usize>,
        water: &'a mut [u8],
    ) -> &'a [u8] {
        let from = columns.start + self.off.0;
        let cells = (from % CELL + columns.len() + AHEAD).div_ceil(CELL);
        let pairs = corners[from / CELL..].windows(2).take(cells);
        for (pixels, pair) in water.as_chunks_mut::<CELL>().0.iter_mut().zip(pairs) {
            let (left, right) = (pair[0][which], pair[1][which]);
            for (part, pixel) in (0u16..).zip(pixels) {
                let sum = left
                    .wrapping_mul((CELL as u16).wrapping_sub(part))
                    .wrapping_add(right.wrapping_mul(part));
                *pixel = (sum >> 6) as u8;
            }
        }
        &water[from % CELL..]
    }

    /// The light on `columns`, evenly between the `corners` of their row; and a
    /// little further.
    fn between<'a>(
        &self,
        corners: &[[u16; 4]],
        columns: Range<usize>,
        light: &'a mut [[u8; 4]],
    ) -> &'a [[u8; 4]] {
        let (first, off) = (
            (columns.start + self.off.0) / CELL,
            (columns.start + self.off.0) % CELL,
        );
        let cells = (off + columns.len() + AHEAD).div_ceil(CELL);
        let pairs = corners[first..].windows(2).take(cells);
        for (pixels, pair) in light.as_chunks_mut::<CELL>().0.iter_mut().zip(pairs) {
            let mut sides = [[0; 4 * CELL]; 2];
            for (side, corner) in sides.iter_mut().zip(pair) {
                for pixel in side.as_chunks_mut::<4>().0 {
                    *pixel = *corner;
                }
            }
            let sides = sides[0].iter().zip(&sides[1]).zip(&PARTS);
            for (channel, ((&left, &right), &part)) in
                pixels.as_flattened_mut().iter_mut().zip(sides)
            {
                let sum = left
                    .wrapping_mul((CELL as u16).wrapping_sub(part))
                    .wrapping_add(right.wrapping_mul(part));
                *channel = (sum >> 6) as u8;
            }
        }
        &light[off..]
    }

    /// The light and the water at a place in the picture.
    pub(crate) fn at(&self, (x, y): (i32, i32)) -> ([u8; 4], [u8; 2]) {
        let (x, y) = (x + self.off.0 as i32, y + self.off.1 as i32);
        let down = self.cells.len() / self.across.max(1);
        let cell = CELL as i32;
        let (column, row) = (x.div_euclid(cell), y.div_euclid(cell));
        if column < 0 || row < 0 || column as usize + 1 >= self.across || row as usize + 1 >= down {
            return ([0; 4], [0; 2]);
        }
        let parts = (x.rem_euclid(cell), y.rem_euclid(cell));
        let first = row as usize * self.across + column as usize;
        let light = mixed(&self.cells, (first, self.across), parts);
        let water = if self.water.is_empty() {
            [0; 2]
        } else {
            mixed(&self.water, (first, self.across), parts)
        };
        (light, water)
    }
}

/// What is between the corner `first`, the one right of it and the two `across` further on, so far
/// `right` and `below` of the first.
fn mixed<const EACH: usize>(
    of: &[[u8; EACH]],
    (first, across): (usize, usize),
    (right, below): (i32, i32),
) -> [u8; EACH] {
    let cell = CELL as i32;
    std::array::from_fn(|k| {
        let row =
            |at: usize| i32::from(of[at][k]) * (cell - right) + i32::from(of[at + 1][k]) * right;
        ((row(first) * (cell - below) + row(first + across) * below) / (cell * cell)) as u8
    })
}

/// The columns of a row in which nothing shows its own colours.
const NONE: (usize, usize) = (usize::MAX, 0);

/// The air over a picture and all that is in it.
#[derive(Debug)]
pub(crate) struct Sky {
    width: usize,
    /// What each pixel does with the light.
    takes: Plane,
    /// What is painted from now on does.
    painting: u8,
    /// From which column of each row to which there may be some that shows its own colours.
    own: Vec<(usize, usize)>,
    /// The drops.
    rain: Plane,
    /// The column it begins at: left of it is the status bar.
    pub(crate) from: usize,
    pub(crate) air: Air,
    pub(crate) lights: Lights,
}

impl Sky {
    pub(super) fn new(width: usize, height: usize) -> Sky {
        Sky {
            width,
            takes: Plane::new(GROUND, width, height),
            painting: GROUND,
            own: vec![NONE; height],
            rain: Plane::new(0, width, height),
            from: 0,
            air: Air::default(),
            lights: Lights::default(),
        }
    }

    pub(super) fn painting(&mut self, takes: u8) {
        self.painting = takes;
    }

    pub(super) fn is_day(&self) -> bool {
        self.painting == DAY
    }

    /// A new picture is painted: nothing in it shows its own colours yet, but the status bar if it
    /// stays, and where that is nobody asks.
    pub(super) fn begin(&mut self) {
        self.painting = GROUND;
        self.own.fill(NONE);
    }

    /// There may be some of that at `columns` of row `y`.
    fn widen(&mut self, y: usize, columns: Range<usize>) {
        let (first, end) = self.own[y];
        self.own[y] = (first.min(columns.start), end.max(columns.end));
    }

    /// Something opaque is painted at `columns` of row `y`.
    #[inline]
    pub(super) fn cover(&mut self, y: usize, columns: Range<usize>) {
        if columns.is_empty() {
            return;
        }
        self.rain.reset(y, columns.clone());
        if self.painting > GROUND {
            self.widen(y, columns.clone());
        }
        if self.painting == GROUND {
            self.takes.reset(y, columns);
        } else {
            self.takes.written(y, columns).fill(self.painting);
        }
    }

    /// The same where `line`, from column `left` on, is not 0.
    #[inline]
    pub(super) fn cover_by(&mut self, y: usize, left: usize, line: &[u8]) {
        if line.is_empty() {
            return;
        }
        self.rain.reset_by(y, left, line);
        if self.painting == GROUND {
            self.takes.reset_by(y, left, line);
            return;
        }
        if self.painting > GROUND {
            self.widen(y, left..left + line.len());
        }
        let takes = self.takes.written(y, left..left + line.len());
        for (takes, &new) in takes.iter_mut().zip(line) {
            *takes = if new == 0 { *takes } else { self.painting };
        }
    }

    /// These `pixels` of the layer from column `first` of row `y` on are as by day as far as they
    /// hide what is under them.
    pub(super) fn show_through(&mut self, y: usize, first: usize, pixels: &[Pixel]) {
        let columns = first..first + pixels.len();
        self.widen(y, columns.clone());
        let takes = self.takes.written(y, columns);
        for (takes, &[_, _, hides]) in takes.iter_mut().zip(pixels) {
            // Half of 255 and [`GROUND`] is [`DAY`].
            let shows = GROUND + hides / 2;
            *takes = if hides == 0 {
                *takes
            } else {
                shows.max(*takes)
            };
        }
    }

    /// What `columns` of row `y` do with the light, to be written.
    #[inline]
    pub(super) fn takes(&mut self, y: usize, columns: Range<usize>) -> &mut [u8] {
        self.takes.written(y, columns)
    }

    /// Whether what is at column `x` of row `y` stands high.
    pub(super) fn is_high(&self, x: usize, y: usize) -> bool {
        self.takes.row(y)[x] < OBJECT
    }

    /// The drops at `columns` of row `y`.
    #[inline]
    pub(super) fn rain(&mut self, y: usize, columns: Range<usize>) -> &mut [u8] {
        self.rain.written(y, columns)
    }

    pub(super) fn take_row(
        &mut self,
        to: (usize, usize),
        from: &Sky,
        from_y: usize,
        columns: Range<usize>,
    ) {
        if from.own[from_y] != NONE {
            self.widen(to.1, to.0..to.0 + columns.len());
        }
        self.takes
            .take_row(to, &from.takes, from_y, columns.clone());
        self.rain.take_row(to, &from.rain, from_y, columns);
    }

    pub(super) fn take(&mut self, to: (usize, usize), from: &Sky, from_y: usize, columns: &[u32]) {
        if from.own[from_y] != NONE {
            self.widen(to.1, to.0..to.0 + columns.len());
        }
        self.takes.take(to, &from.takes, from_y, columns);
        self.rain.take(to, &from.rain, from_y, columns);
    }
}

impl PartialEq for Sky {
    fn eq(&self, other: &Sky) -> bool {
        (self.from, self.air) == (other.from, other.air)
            && self.lights == other.lights
            && self.rain == other.rain
            && self.takes == other.takes
    }
}

impl Clone for Sky {
    fn clone(&self) -> Sky {
        Sky {
            takes: self.takes.clone(),
            rain: self.rain.clone(),
            own: self.own.clone(),
            lights: self.lights.clone(),
            ..*self
        }
    }

    /// In the memory it has.
    fn clone_from(&mut self, from: &Sky) {
        self.takes.clone_from(&from.takes);
        self.rain.clone_from(&from.rain);
        self.own.clone_from(&from.own);
        self.lights.cells.clone_from(&from.lights.cells);
        self.lights.water.clone_from(&from.lights.water);
        (self.lights.off, self.lights.across) = (from.lights.off, from.lights.across);
        (self.width, self.painting) = (from.width, from.painting);
        (self.from, self.air) = (from.from, from.air);
    }
}

/// So many pixels on, a puddle's light side is told from its dark one.
const AHEAD: usize = 8;

/// What a frame's rows are turned into colours with, in the dark: the palette's colours by day, in
/// the air alone, and what light adds of them; and a row of each thing on the way.
pub(super) struct Dark<'a> {
    sky: &'a Sky,
    day: &'a Colours,
    dark: Colours,
    lit_colours: Colours,
    own: Vec<Colour>,
    corners: Vec<[u16; 4]>,
    light: Vec<[u8; 4]>,
    /// No light.
    none: Vec<[u8; 4]>,
    wet_corners: Vec<[u16; 2]>,
    water: Vec<u8>,
    /// What is in each block of the row, as far as the light goes for the row of corners named.
    lit: (usize, Vec<u8>),
    blocks: Vec<u8>,
}

impl<'a> Dark<'a> {
    pub(super) fn new(sky: &'a Sky, day: &'a Colours) -> Dark<'a> {
        let (dark, lit) = sky.air.colours(day);
        Dark {
            sky,
            day,
            dark,
            lit_colours: lit,
            own: vec![[0; 4]; sky.width],
            corners: Vec::new(),
            light: vec![[0; 4]; sky.width + 4 * CELL],
            none: vec![[0; 4]; sky.width + 4 * CELL],
            wet_corners: Vec::new(),
            water: vec![0; sky.width + 4 * CELL],
            lit: (usize::MAX, vec![0; sky.width.div_ceil(BLOCK)]),
            blocks: Vec::new(),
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
        let sky = self.sky;
        let from = sky.from.max(first);
        if first < from {
            paint(rgba, first..from, self.day);
        }
        paint(rgba, from..sky.width, &self.dark);
        let drops = |rgba: &mut [Colour], columns: Range<usize>, drops: [u8; 3]| {
            for run in sky.rain.runs(y, columns) {
                let [r, g, b] = drops;
                let much = &sky.rain.row(y)[run.clone()];
                super::under::light_row(&mut rgba[run], much, [r, g, b, 0]);
            }
        };
        drops(rgba, from..sky.width, sky.air.drops);
        let (row, _) = sky.lights.rows(y);
        if self.lit.0 != row {
            self.lit.0 = row;
            sky.lights.mark(row, &mut self.lit.1);
        }
        self.blocks.clone_from(&self.lit.1);
        let takes = sky.takes.row(y);
        let (first, end) = sky.own[y];
        for start in (first.max(from) / BLOCK * BLOCK..end).step_by(BLOCK) {
            let block = &takes[start..(start + BLOCK).min(sky.width)];
            let most = block.iter().fold(0, |most, &takes| most.max(takes));
            self.blocks[start / BLOCK] |= match most {
                DAY => WRITTEN,
                most if most > GROUND => OWN,
                _ => 0,
            };
        }
        let lights = &sky.lights;
        lights.corners(&lights.cells, y, &mut self.corners);
        if sky.air.wet {
            lights.corners(&lights.water, y, &mut self.wet_corners);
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
        for (is_written, colours) in [(false, &self.lit_colours), (true, self.day)] {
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

// All of this is written so that the compiler does many pixels at once: 16-bit sums that never are
// past their bits, whose checks would keep it from that.

/// `light` on `rgba`, which are as dark as the air has them: as much of their `own` colours more,
/// by what each `takes`.
fn shine(rgba: &mut [Colour], own: &[Colour], light: &[[u8; 4]], takes: &[u8], wet: bool) {
    let whole = rgba.len() / BLOCK * BLOCK;
    let (blocks, rest) = rgba.as_chunks_mut::<BLOCK>();
    let parts = own.as_chunks::<BLOCK>().0.iter();
    let parts = parts.zip(light.as_chunks::<BLOCK>().0);
    let parts = parts.zip(takes.as_chunks::<BLOCK>().0);
    for (rgba, ((own, light), takes)) in blocks.iter_mut().zip(parts) {
        shine_block(rgba, own, light, takes, wet);
    }
    if !rest.is_empty() {
        let (mut all, on, take) = whole_block(rest, &light[whole..], &takes[whole..]);
        let mut of = [[0; 4]; BLOCK];
        of[..rest.len()].copy_from_slice(&own[whole..]);
        shine_block(&mut all, &of, &on, &take, wet);
        rest.copy_from_slice(&all[..rest.len()]);
    }
}

#[inline]
fn shine_block(
    rgba: &mut [Colour; BLOCK],
    own: &[Colour; BLOCK],
    light: &[[u8; 4]; BLOCK],
    takes: &[u8; BLOCK],
    wet: bool,
) {
    if *takes == [GROUND; BLOCK] {
        return add_light(rgba, own, light, wet);
    }
    if *takes == [0; BLOCK] {
        return;
    }
    // What shows its own colours needs less, and what is as by day none.
    let (mut part, mut most) = ([0; BLOCK], 0);
    for (part, &takes) in part.iter_mut().zip(takes) {
        most = if takes > most { takes } else { most };
        let some = if takes > GROUND { GROUND / 2 } else { takes };
        *part = if takes == DAY { 0 } else { some };
    }
    if most > GROUND {
        shine_by_themselves(rgba, own, takes);
    }
    let part = spread(&part);
    let mut falls = [[0; 4]; BLOCK];
    let of = light.as_flattened().iter().zip(part.as_flattened());
    for (falls, (&light, &part)) in falls.as_flattened_mut().iter_mut().zip(of) {
        *falls = (u16::from(light).wrapping_mul(u16::from(part)) >> 7) as u8;
    }
    add_light(rgba, own, &falls, wet);
}

/// As much of their `own` colours more as light `falls` on them.
#[inline]
fn add_light(
    rgba: &mut [Colour; BLOCK],
    own: &[Colour; BLOCK],
    falls: &[[u8; 4]; BLOCK],
    wet: bool,
) {
    // A wet road gives back more of the light as it is, whatever colour the road has.
    let gloss = if wet { 3 } else { 4 };
    let of = own.as_flattened().iter().zip(falls.as_flattened());
    for (channel, (&own, &falls)) in rgba.as_flattened_mut().iter_mut().zip(of) {
        let falls = u16::from(falls);
        let sum = (u16::from(own).wrapping_mul(falls) >> 6)
            .wrapping_add(u16::from(*channel))
            .wrapping_add(falls >> gloss) as i16;
        *channel = if sum > 255 { 255 } else { sum as u8 };
    }
}

/// What takes more than [`GROUND`] towards its day's colours.
fn shine_by_themselves(rgba: &mut [Colour; BLOCK], own: &[Colour; BLOCK], takes: &[u8; BLOCK]) {
    let mut parts = [0; BLOCK];
    for (part, &takes) in parts.iter_mut().zip(takes) {
        *part = takes.saturating_sub(GROUND);
    }
    let parts = spread(&parts);
    let channels = rgba.as_flattened_mut().iter_mut().zip(own.as_flattened());
    for ((channel, &own), &more) in channels.zip(parts.as_flattened()) {
        let more = u16::from(more);
        let part = more.wrapping_mul(2).wrapping_add(more >> 6 << 1);
        let sum = u16::from(*channel)
            .wrapping_mul(256u16.wrapping_sub(part))
            .wrapping_add(u16::from(own).wrapping_mul(part))
            .wrapping_add(255);
        *channel = (sum >> 8) as u8;
    }
}

/// Three times each, for the red, green and blue of a pixel, whose alpha stays.
#[inline]
fn spread(values: &[u8; BLOCK]) -> [[u8; 4]; BLOCK] {
    let mut spread = [[0; 4]; BLOCK];
    for (spread, &value) in spread.iter_mut().zip(values) {
        *spread = u32::from(value).wrapping_mul(0x0001_0101).to_le_bytes();
    }
    spread
}

/// The puddles on the ground: they darken it, and have the sky's `sheen` and the `light` that falls
/// on them in them, most at the edge on the side the sky's light comes from, the left.
fn lay_puddles(
    rgba: &mut [Colour],
    (water, light, takes): (&[u8], &[[u8; 4]], &[u8]),
    sheen: [u8; 3],
) {
    let whole = rgba.len() / BLOCK * BLOCK;
    let (blocks, rest) = rgba.as_chunks_mut::<BLOCK>();
    let parts = takes.as_chunks::<BLOCK>().0.iter();
    let parts = parts.zip(light.as_chunks::<BLOCK>().0);
    let parts = parts.zip(water.windows(BLOCK + AHEAD).step_by(BLOCK));
    for (rgba, ((takes, light), water)) in blocks.iter_mut().zip(parts) {
        if let Some(water) = water.first_chunk() {
            lay_puddle(rgba, (water, light, takes), sheen);
        }
    }
    if !rest.is_empty() {
        let (mut all, on, take) = whole_block(rest, &light[whole..], &takes[whole..]);
        let mut deep = [0; BLOCK + AHEAD];
        deep[..rest.len() + AHEAD].copy_from_slice(&water[whole..][..rest.len() + AHEAD]);
        lay_puddle(&mut all, (&deep, &on, &take), sheen);
        rest.copy_from_slice(&all[..rest.len()]);
    }
}

/// The last pixels of a row, fewer than a block, their light and what they take, made one.
fn whole_block(
    rest: &[Colour],
    light: &[[u8; 4]],
    takes: &[u8],
) -> ([Colour; BLOCK], [[u8; 4]; BLOCK], [u8; BLOCK]) {
    let (mut all, mut on, mut take) = ([[0; 4]; BLOCK], [[0; 4]; BLOCK], [0; BLOCK]);
    all[..rest.len()].copy_from_slice(rest);
    on[..rest.len()].copy_from_slice(&light[..rest.len()]);
    take[..rest.len()].copy_from_slice(&takes[..rest.len()]);
    (all, on, take)
}

/// The `spray` over the ground, in half the `drops`' colour and the light that is on it. What
/// stands on the ground is not hidden by it.
fn lay_spray(
    rgba: &mut [Colour],
    (spray, light, takes): (&[u8], &[[u8; 4]], &[u8]),
    drops: [u8; 3],
) {
    let whole = rgba.len() / BLOCK * BLOCK;
    let (blocks, rest) = rgba.as_chunks_mut::<BLOCK>();
    let parts = takes.as_chunks::<BLOCK>().0.iter();
    let parts = parts.zip(light.as_chunks::<BLOCK>().0);
    let parts = parts.zip(spray.as_chunks::<BLOCK>().0);
    for (rgba, ((takes, light), spray)) in blocks.iter_mut().zip(parts) {
        spray_block(rgba, (spray, light, takes), drops);
    }
    if !rest.is_empty() {
        let (mut all, on, take) = whole_block(rest, &light[whole..], &takes[whole..]);
        let mut hangs = [0; BLOCK];
        hangs[..rest.len()].copy_from_slice(&spray[whole..][..rest.len()]);
        spray_block(&mut all, (&hangs, &on, &take), drops);
        rest.copy_from_slice(&all[..rest.len()]);
    }
}

fn spray_block(
    rgba: &mut [Colour; BLOCK],
    (spray, light, takes): (&[u8; BLOCK], &[[u8; 4]; BLOCK], &[u8; BLOCK]),
    [r, g, b]: [u8; 3],
) {
    let mut much = [0; BLOCK];
    for (much, (&spray, &takes)) in much.iter_mut().zip(spray.iter().zip(takes)) {
        *much = if takes == GROUND { spray } else { 0 };
    }
    if much == [0; BLOCK] {
        return;
    }
    let much = spread(&much);
    let own = [[r / 2, g / 2, b / 2, 0]; BLOCK];
    let parts = light.as_flattened().iter().zip(own.as_flattened());
    let parts = parts.zip(much.as_flattened());
    for (channel, ((&light, &own), &much)) in rgba.as_flattened_mut().iter_mut().zip(parts) {
        let light = u16::from(light);
        let there = u16::from(own).wrapping_add(light).wrapping_add(light >> 1) as i16;
        let there = if there > 255 { 255 } else { there } as u16;
        let much = u16::from(much);
        let sum = (u16::from(*channel).wrapping_mul(255u16.wrapping_sub(much)))
            .wrapping_add(there.wrapping_mul(much))
            .wrapping_add(255);
        *channel = (sum >> 8) as u8;
    }
}

fn lay_puddle(
    rgba: &mut [Colour; BLOCK],
    (water, light, takes): (&[u8; BLOCK + AHEAD], &[[u8; 4]; BLOCK], &[u8; BLOCK]),
    [r, g, b]: [u8; 3],
) {
    let (mut deep, mut falling) = ([0; BLOCK], [0; BLOCK]);
    for (deep, (&water, &takes)) in deep.iter_mut().zip(water.iter().zip(takes)) {
        let above = water.saturating_sub(PUDDLE);
        // Ten times as much, at most all: in sums, as there are no products of bytes.
        let twice = above.saturating_add(above);
        let four = twice.saturating_add(twice);
        let ten = four.saturating_add(four).saturating_add(twice);
        *deep = if takes == GROUND { ten } else { 0 };
    }
    if deep == [0; BLOCK] {
        return;
    }
    for (falling, (&here, &there)) in falling.iter_mut().zip(water.iter().zip(&water[AHEAD..])) {
        let down = there.saturating_sub(here);
        let down = if down > 25 { 25 } else { down };
        *falling = down.wrapping_shl(3).wrapping_add(down.wrapping_shl(1));
    }
    let (deep, falling) = (spread(&deep), spread(&falling));
    let sheen = [[r, g, b, 0]; BLOCK];
    let falls = light.as_flattened().iter().zip(sheen.as_flattened());
    let parts = falls.zip(deep.as_flattened().iter().zip(falling.as_flattened()));
    for (channel, ((&falls, &sheen), (&deep, &falling))) in
        rgba.as_flattened_mut().iter_mut().zip(parts)
    {
        let (falls, deep) = (u16::from(falls), u16::from(deep));
        let left = u16::from(*channel).wrapping_mul(256u16.wrapping_sub(deep >> 1)) >> 8;
        let edge = deep.wrapping_mul(255u16.wrapping_sub(deep)) >> 8;
        let edge = edge.wrapping_mul(u16::from(falling).wrapping_add(40)) >> 6;
        // By half of it, as the whole of a flash on a steep edge is more than 16 bits hold.
        let there = (u16::from(sheen).wrapping_mul(edge.wrapping_add(84) >> 1) >> 7)
            .wrapping_add(falls.wrapping_mul(edge.wrapping_add(96) >> 1) >> 7)
            as i16;
        let there = if there > 255 { 255 } else { there } as u16;
        let sum = left.wrapping_add(there.wrapping_mul(deep) >> 8) as i16;
        *channel = if sum > 255 { 255 } else { sum as u8 };
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Layer, Shading};
    use super::*;
    use crate::frame::colours;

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

    /// A flash lights a puddle: whatever its depth and its edge, more light never makes it darker.
    #[test]
    fn a_puddle_is_never_darker_for_more_light() {
        for deep in (PUDDLE..=255).step_by(3) {
            for falls in [0, 8, 25] {
                let mut water = [deep; BLOCK + AHEAD];
                water[AHEAD..].fill(deep.saturating_add(falls));
                water[..AHEAD].fill(deep);
                for lamp in [0, 90, 255] {
                    let mut last = 0;
                    for sheen in 0..=255 {
                        let mut rgba = [[80; 4]; BLOCK];
                        let light = [[lamp; 4]; BLOCK];
                        lay_puddle(&mut rgba, (&water, &light, &[GROUND; BLOCK]), [sheen; 3]);
                        assert!(rgba[0][0] >= last, "{deep} {falls} {lamp} {sheen}");
                        last = rgba[0][0];
                    }
                }
            }
        }
    }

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
        };
        paint(&mut layer);
        let mut rgba = vec![[0; 4]; 2 * WIDTH];
        layer.write_dark(&mut rgba, &pixels(), &day(), 0);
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
                water: Vec::new(),
            };
            let (mut corners, mut light) = (Vec::new(), vec![[0; 4]; WIDTH + 32]);
            lights.corners(&lights.cells, y, &mut corners);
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

    /// A wall is lit less and less from its foot to its top, and rain on a day's picture leaves the
    /// alpha alone, which a texture would show.
    #[test]
    fn a_wall_is_lit_at_its_foot() {
        let rgba = shown(NIGHT, [64, 64, 64, 0], |layer| {
            layer.paint_as(OBJECT);
            layer.cover(0, 0..WIDTH);
            layer.takes(0, 0..WIDTH, &Shading::new(-60.0, -0.99, 0.0));
            layer.rain(0, 10..30).fill(200);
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
