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

use super::drops::Raindrop;
use super::lights::Lights;
use super::plane::Plane;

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

/// The air over a picture and all that is in it; what the picture's pixels do in it is their strips'
/// ([`super::takes`]).
#[derive(Debug, PartialEq)]
pub(crate) struct Sky {
    pub(super) width: usize,
    /// The drops over the picture as they are put down, and the column from which on they show.
    pub(super) drops: Vec<Raindrop>,
    pub(super) drops_from: usize,
    /// The column it begins at: left of it is the status bar.
    pub(crate) from: usize,
    pub(crate) air: Air,
    pub(crate) lights: Lights,
}

impl Sky {
    pub(super) fn new(width: usize) -> Sky {
        Sky {
            width,
            drops: Vec::new(),
            drops_from: 0,
            from: 0,
            air: Air::default(),
            lights: Lights::default(),
        }
    }

    pub(super) fn is_raining(&self) -> bool {
        !self.drops.is_empty()
    }

    /// The drops in these `rows`, into `rain`, whose first row is the first of those; `dry` is
    /// where their strip stays dry, where the first of them is row `first`.
    pub(super) fn draw_rain(
        &self,
        rows: Range<usize>,
        (dry, first): (&Plane, usize),
        rain: &mut Plane,
    ) {
        for y in 0..rows.len() {
            rain.reset(y, 0..self.width);
        }
        for drop in &self.drops {
            drop.draw(rows.clone(), self.drops_from, rain);
        }
        for (y, of_rain) in (first..).zip(0..rows.len()) {
            for run in dry.runs(y, 0..self.width) {
                rain.reset_by(of_rain, run.start, &dry.row(y)[run]);
            }
        }
    }
}

impl Clone for Sky {
    fn clone(&self) -> Sky {
        Sky {
            drops: self.drops.clone(),
            lights: self.lights.clone(),
            ..*self
        }
    }

    /// In the memory it has.
    fn clone_from(&mut self, from: &Sky) {
        self.drops.clone_from(&from.drops);
        self.drops_from = from.drops_from;
        self.lights.clone_from(&from.lights);
        self.width = from.width;
        (self.from, self.air) = (from.from, from.air);
    }
}
