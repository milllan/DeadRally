//! The hour and the weather an HD race is seen in ([`crate::Game::set_hd_picture`]): the picture and
//! the layer over it are painted as by day, and get darker, wet and lit as they are turned into
//! colours. So a night needs no picture of its own, and the race, its fades and its marks nothing
//! of it.
//!
//! A pixel is what the air shows of it, an entry of a dark palette, and as much more of its day's
//! colour as light falls on it. The light is a small picture of its own ([`Lights`]), a cell for
//! 8x8 pixels, as nothing in it has an edge. What a pixel does with the light is a number for each
//! ([`GROUND`]): a roof gets nothing from the lamps under it, a text shines by itself.
//!
//! Here is what is put down while the picture is painted; [`super::dark`] makes the colours of it.

use std::ops::Range;

use super::Pixel;
use super::drops::Raindrop;
use super::lights::Lights;
use super::plane::Plane;
use super::under::Shading;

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
pub(super) const FIRE: std::ops::RangeInclusive<usize> = 55..=63;
const LAMPS: std::ops::RangeInclusive<usize> = 72..=78;

pub(super) type Colour = [u8; 4];
pub(super) type Colours = [Colour; 256];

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
    pub(super) fn colours(&self, day: &Colours) -> (Colours, Colours) {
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

/// The columns of a row in which nothing shows its own colours.
const NONE: (usize, usize) = (usize::MAX, 0);

/// What is painted does this with the light: all of it alike, or as light and shade run over it.
#[derive(Clone, Copy, Debug)]
enum Painting {
    All(u8),
    Evenly(Shading),
}

/// The air over a picture and all that is in it.
#[derive(Debug)]
pub(crate) struct Sky {
    pub(super) width: usize,
    /// What each pixel does with the light.
    pub(super) takes: Plane,
    /// What is painted from now on does.
    painting: Painting,
    /// From which column of each row to which there may be some that shows its own colours.
    pub(super) own: Vec<(usize, usize)>,
    /// The drops over the picture as they are put down, the column from which on they show, and
    /// where something has been painted over them since.
    drops: Vec<Raindrop>,
    drops_from: usize,
    dry: Plane,
    /// How bright the drops are at each pixel, where they are settled ([`Sky::settle`]).
    pub(super) rain: Plane,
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
            painting: Painting::All(GROUND),
            own: vec![NONE; height],
            drops: Vec::new(),
            drops_from: 0,
            dry: Plane::new(0, width, height),
            rain: Plane::new(0, width, height),
            from: 0,
            air: Air::default(),
            lights: Lights::default(),
        }
    }

    pub(super) fn painting(&mut self, takes: u8) {
        self.painting = Painting::All(takes);
    }

    pub(super) fn is_day(&self) -> bool {
        matches!(self.painting, Painting::All(DAY))
    }

    pub(super) fn painting_evenly(&mut self, takes: Shading) {
        self.painting = Painting::Evenly(takes);
    }

    /// A new picture is painted: nothing in it shows its own colours yet, but the status bar if it
    /// stays, and where that is nobody asks.
    pub(super) fn begin(&mut self) {
        self.painting = Painting::All(GROUND);
        self.own.fill(NONE);
        self.dry_up();
    }

    /// There may be some of that at `columns` of row `y`.
    fn widen(&mut self, y: usize, columns: Range<usize>) {
        let (first, end) = self.own[y];
        self.own[y] = (first.min(columns.start), end.max(columns.end));
    }

    /// No drops any more.
    fn dry_up(&mut self) {
        self.drops.clear();
        if !self.dry.is_empty() {
            for y in 0..self.own.len() {
                self.dry.reset(y, 0..self.width);
            }
        }
    }

    /// Something opaque is painted at `columns` of row `y`.
    #[inline]
    pub(super) fn cover(&mut self, y: usize, columns: Range<usize>) {
        if columns.is_empty() {
            return;
        }
        self.rain.reset(y, columns.clone());
        if self.is_raining() {
            self.dry.written(y, columns.clone()).fill(1);
        }
        match self.painting {
            Painting::All(GROUND) => self.takes.reset(y, columns),
            Painting::All(takes) => {
                if takes > GROUND {
                    self.widen(y, columns.clone());
                }
                self.takes.written(y, columns).fill(takes);
            }
            Painting::Evenly(takes) => {
                takes.write(y, columns.start, self.takes.written(y, columns));
            }
        }
    }

    /// The same where `line`, from column `left` on, is not 0.
    #[inline]
    pub(super) fn cover_by(&mut self, y: usize, left: usize, line: &[u8]) {
        if line.is_empty() {
            return;
        }
        self.rain.reset_by(y, left, line);
        if self.is_raining() {
            let dry = self.dry.written(y, left..left + line.len());
            for (dry, &new) in dry.iter_mut().zip(line) {
                *dry |= u8::from(new != 0);
            }
        }
        let painting = match self.painting {
            Painting::All(takes) => takes,
            // Only triangles are painted so, which cover whole pieces of a row.
            Painting::Evenly(_) => OBJECT,
        };
        if painting == GROUND {
            self.takes.reset_by(y, left, line);
            return;
        }
        if painting > GROUND {
            self.widen(y, left..left + line.len());
        }
        let takes = self.takes.written(y, left..left + line.len());
        for (takes, &new) in takes.iter_mut().zip(line) {
            *takes = if new == 0 { *takes } else { painting };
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

    /// Whether what is at column `x` of row `y` stands high.
    pub(super) fn is_high(&self, x: usize, y: usize) -> bool {
        self.takes.row(y)[x] < OBJECT
    }

    /// The drops that fall over all that is painted so far, to be put down; they show from column
    /// `from` on.
    pub(super) fn rain(&mut self, from: usize) -> &mut Vec<Raindrop> {
        self.drops_from = from;
        &mut self.drops
    }

    pub(super) fn is_raining(&self) -> bool {
        !self.drops.is_empty()
    }

    /// The drops in these `rows`, into `rain`, whose first row is the first of those.
    pub(super) fn draw_rain(&self, rows: Range<usize>, rain: &mut Plane) {
        let rows = rows.start..rows.end.min(self.own.len());
        for y in 0..rows.len() {
            rain.reset(y, 0..self.width);
        }
        for drop in &self.drops {
            drop.draw(rows.clone(), self.drops_from, rain);
        }
        for (y, of_rain) in rows.zip(0..) {
            for run in self.dry.runs(y, 0..self.width) {
                rain.reset_by(of_rain, run.start, &self.dry.row(y)[run]);
            }
        }
    }

    /// Works out the light and the drops all over the picture, which is about to be shown in
    /// another way: what is taken from it takes them along.
    pub(super) fn settle(&mut self) {
        self.lights.settle();
        if !self.is_raining() {
            return;
        }
        let height = self.own.len();
        let mut rain = std::mem::replace(&mut self.rain, Plane::new(0, self.width, 0));
        self.draw_rain(0..height, &mut rain);
        self.rain = rain;
        self.dry_up();
    }

    pub(super) fn take_row(
        &mut self,
        to: (usize, usize),
        from: &Sky,
        from_y: usize,
        columns: Range<usize>,
    ) {
        debug_assert!(!from.is_raining(), "not settled");
        if from.own[from_y] != NONE {
            self.widen(to.1, to.0..to.0 + columns.len());
        }
        self.takes
            .take_row(to, &from.takes, from_y, columns.clone());
        self.rain.take_row(to, &from.rain, from_y, columns);
    }

    pub(super) fn take(&mut self, to: (usize, usize), from: &Sky, from_y: usize, columns: &[u32]) {
        debug_assert!(!from.is_raining(), "not settled");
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
            && (self.drops_from, &self.drops) == (other.drops_from, &other.drops)
            && self.dry == other.dry
            && self.rain == other.rain
            && self.takes == other.takes
    }
}

impl Clone for Sky {
    fn clone(&self) -> Sky {
        Sky {
            takes: self.takes.clone(),
            drops: self.drops.clone(),
            dry: self.dry.clone(),
            rain: self.rain.clone(),
            own: self.own.clone(),
            lights: self.lights.clone(),
            ..*self
        }
    }

    /// In the memory it has.
    fn clone_from(&mut self, from: &Sky) {
        self.takes.clone_from(&from.takes);
        self.drops.clone_from(&from.drops);
        self.drops_from = from.drops_from;
        self.dry.clone_from(&from.dry);
        self.rain.clone_from(&from.rain);
        self.own.clone_from(&from.own);
        self.lights.clone_from(&from.lights);
        (self.width, self.painting) = (from.width, from.painting);
        (self.from, self.air) = (from.from, from.air);
    }
}
