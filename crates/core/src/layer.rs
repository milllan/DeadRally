//! True colours over a picture of palette indices, for what 256 colours cannot show: an HD
//! race's see-through shadows ([`crate::Frame::layer`]). The picture stays indices, which the
//! fades, the headlights and the skid marks work on, and the layer is laid over it as it is
//! turned into colours, so whatever the palette does shows through it.
//!
//! A pixel is the light it adds and how much it hides of what is under it (0 to 255):
//! `under * (255 - hides) / 255 + light`. Black that hides half is a shadow; a soft edge is a
//! colour, already less by as much, that hides less; and a light that hides nothing is a glow.
//! The light is so much (0 to 255) of an entry of the palette, so it fades, turns grey and
//! flashes with the rest of the picture.

mod blend;
mod blocks;
mod dark;
mod drops;
mod falls;
mod lamps;
mod lights;
mod parts;
mod plane;
mod pulled;
mod sky;
mod strip;
mod takes;
mod under;
mod used;

use std::ops::Range;

use self::blend::Ahead;
use self::sky::Sky;
use self::takes::Takes;

pub(crate) use self::dark::Dark;
pub(crate) use self::drops::Raindrop;
pub(crate) use self::lamps::{BEHIND, Light, Point, RAYS, SPREAD, TALL, smooth};
pub(crate) use self::lights::Lights;
pub(crate) use self::pulled::{Pulled, SIDE, Square, pull};
pub(crate) use self::sky::{Air, CELL, DAY, GROUND, OBJECT, PUDDLE};
pub(crate) use self::strip::{ROWS, Strip, ends_of};
pub(crate) use self::under::{Glow, Shading, look_up};
use crate::share::Helping;

/// Its light's palette entry, how much of that it adds, and how much it hides.
pub(crate) type Pixel = [u8; 3];
pub(crate) const EMPTY: Pixel = [0; 3];

/// The layer of a picture as large as itself. Most of it is empty, which costs nothing. It is in
/// strips of a few rows each ([`Strip`]), so that several can be painted at once.
#[derive(Debug)]
pub struct Layer {
    width: usize,
    height: usize,
    /// The first column of a row's right part: what is left of it stays from picture to picture,
    /// and its colours can be worked out ahead.
    split: usize,
    strips: Vec<Strip>,
    /// The hour and the weather it is seen in; none by day. Where there is one, every strip has what
    /// its pixels do in it.
    sky: Option<Box<Sky>>,
    ahead: Ahead,
}

impl Layer {
    pub(crate) fn new(width: usize, height: usize) -> Layer {
        Layer::split_at(width, height, width)
    }

    /// One whose rows are in two parts, the right one from column `split` on.
    pub(crate) fn split_at(width: usize, height: usize, split: usize) -> Layer {
        let strips = (0..height).step_by(ROWS);
        Layer {
            width,
            height,
            split,
            strips: strips
                .map(|top| Strip::new(width, ROWS.min(height - top)))
                .collect(),
            sky: None,
            ahead: Ahead::NOTHING,
        }
    }

    /// The strip row `y` is in, and which of its rows that is.
    #[inline(always)]
    fn at(&self, y: usize) -> (&Strip, usize) {
        (&self.strips[y / ROWS], y % ROWS)
    }

    #[inline(always)]
    fn at_mut(&mut self, y: usize) -> (&mut Strip, usize) {
        (&mut self.strips[y / ROWS], y % ROWS)
    }

    /// Its strips from the top, each [`ROWS`] high but the last.
    pub(crate) fn strips_mut(&mut self) -> impl Iterator<Item = &mut Strip> {
        self.strips.iter_mut()
    }

    /// Whether nothing is in it, by its blocks: one cleared part by part still counts as some.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sky.is_none() && self.strips.iter().all(Strip::is_empty)
    }

    pub(crate) fn clear(&mut self) {
        self.begin();
        for y in 0..self.height {
            self.cover(y, 0..self.width);
        }
    }

    /// Something opaque is painted under it over `columns` of row `y`: they are empty again.
    #[inline]
    pub(crate) fn cover(&mut self, y: usize, columns: Range<usize>) {
        let (strip, y) = self.at_mut(y);
        strip.cover(y, columns);
    }

    /// See [`Strip::cover_by`].
    pub(crate) fn cover_by(&mut self, y: usize, left: usize, line: &[u8]) {
        let (strip, y) = self.at_mut(y);
        strip.cover_by(y, left, line);
    }

    /// See [`Strip::darken`].
    pub(crate) fn darken(&mut self, (y, left): (usize, usize), line: &[u8], shadow: u8, by: u8) {
        let (strip, y) = self.at_mut(y);
        strip.darken((y, left), line, shadow, by);
    }

    /// See [`Strip::light`].
    pub(crate) fn light(&mut self, (y, left): (usize, usize), line: &[u8], colour: u8) {
        let (strip, y) = self.at_mut(y);
        strip.light((y, left), line, colour);
    }

    /// Calls `change` with how much of the light `glow` there is on what is painted at `columns` of
    /// row `y` so far, a few pixels at a time, and the column of the first of those. What is
    /// painted later lies over it.
    #[inline]
    pub(crate) fn glow(
        &mut self,
        glow: Glow,
        y: usize,
        columns: Range<usize>,
        change: impl FnMut(usize, &mut [u8]),
    ) {
        let (strip, y) = self.at_mut(y);
        strip.under().glow(glow, y, columns, change);
    }

    /// Nothing of the light and shade under it stays, nor the memory it takes.
    pub(crate) fn forget_under(&mut self) {
        for strip in &mut self.strips {
            strip.under = None;
        }
    }

    /// The picture is seen by day again.
    pub(crate) fn forget_sky(&mut self) {
        self.sky = None;
        for strip in &mut self.strips {
            strip.takes = None;
        }
    }

    /// It is seen in this air from its column `from` on.
    pub(crate) fn set_air(&mut self, air: Air, from: usize) {
        let sky = self.sky();
        (sky.air, sky.from) = (air, from);
    }

    pub(crate) fn air(&self) -> Option<Air> {
        self.sky.as_ref().map(|sky| sky.air)
    }

    /// The light on it, to be worked out anew.
    pub(crate) fn lights_mut(&mut self) -> &mut Lights {
        &mut self.sky().lights
    }

    pub(crate) fn lights(&self) -> Option<&Lights> {
        self.sky.as_ref().map(|sky| &sky.lights)
    }

    /// A new picture is painted over the last one.
    pub(crate) fn begin(&mut self) {
        if let Some(sky) = &mut self.sky {
            sky.drops.clear();
        }
        self.each_takes(Takes::begin);
    }

    /// `change` for what the pixels of each strip do in the dark, if it is.
    fn each_takes(&mut self, change: impl FnMut(&mut Takes)) {
        let takes = self
            .strips
            .iter_mut()
            .filter_map(|strip| strip.takes.as_deref_mut());
        takes.for_each(change);
    }

    /// What is painted from now on does this with the light ([`GROUND`]).
    pub(crate) fn paint_as(&mut self, takes: u8) {
        self.each_takes(|own| own.painting(takes));
    }

    /// Whether a building is at column `x` of row `y`.
    pub(crate) fn is_high(&self, x: usize, y: usize) -> bool {
        let (strip, y) = self.at(y);
        strip
            .takes
            .as_ref()
            .is_some_and(|takes| takes.is_high(x, y))
    }

    /// The last picture's drops, for their memory.
    pub(crate) fn take_drops(&mut self) -> Vec<Raindrop> {
        self.let_rain(0, Vec::new())
    }

    /// These `drops` over all that is painted so far; they show from column `from` on. Gives those
    /// there were.
    pub(crate) fn let_rain(&mut self, from: usize, drops: Vec<Raindrop>) -> Vec<Raindrop> {
        let is_raining = !drops.is_empty();
        let sky = self.sky();
        sky.drops_from = from;
        let last = std::mem::replace(&mut sky.drops, drops);
        self.each_takes(|takes| takes.is_raining = is_raining);
        last
    }

    /// The picture is about to be shown in another way: its lights and its drops are worked out all
    /// over it, for parts of it to be taken.
    pub(crate) fn settle(&mut self, helpers: &Helping) {
        if let Some(sky) = &mut self.sky {
            sky.lights.settle();
        }
        self.settle_rain(helpers);
    }

    /// The same for its drops alone, where the light stays in its place.
    pub(crate) fn settle_rain(&mut self, helpers: &Helping) {
        let Some(sky) = self.sky.as_mut().filter(|sky| sky.is_raining()) else {
            return;
        };
        let (raining, strips) = (&**sky, (0..).step_by(ROWS).zip(&mut self.strips));
        helpers.each(strips, |(top, strip)| {
            if let Some(takes) = &mut strip.takes {
                let rows = *top..*top + takes.own.len();
                raining.draw_rain(rows, (&takes.dry, 0), &mut takes.rain);
                takes.dry_up();
            }
        });
        sky.drops.clear();
    }

    fn sky(&mut self) -> &mut Sky {
        if self.sky.is_none() {
            for strip in &mut self.strips {
                strip.takes();
            }
        }
        self.sky
            .get_or_insert_with(|| Box::new(Sky::new(self.width)))
    }

    /// See [`Strip::change`].
    #[inline]
    pub(crate) fn change(
        &mut self,
        y: usize,
        columns: Range<usize>,
        change: impl FnMut(usize, &mut [Pixel]),
    ) {
        let (strip, y) = self.at_mut(y);
        strip.change(y, columns, change);
    }

    /// See [`Strip::paint`].
    #[inline]
    pub(crate) fn paint(
        &mut self,
        y: usize,
        columns: Range<usize>,
        paint: impl FnMut(usize, &mut [Pixel], &mut [u8]),
    ) {
        let (strip, y) = self.at_mut(y);
        strip.paint(y, columns, paint);
    }

    /// Something opaque at row `y` from column `x` on, with `line` over it.
    #[inline]
    pub(crate) fn replace(&mut self, (x, y): (usize, usize), line: &[Pixel]) {
        let (strip, y) = self.at_mut(y);
        strip.replace((x, y), line);
    }

    pub(crate) fn pixel(&self, x: usize, y: usize) -> Pixel {
        let (strip, y) = self.at(y);
        strip.pixel(x, y)
    }

    pub(crate) fn put(&mut self, x: usize, y: usize, pixel: Pixel) {
        let (strip, y) = self.at_mut(y);
        strip.put(x, y, pixel);
    }

    /// Its pixels, row after row.
    #[cfg(test)]
    fn pixels(&self) -> impl Iterator<Item = Pixel> {
        (0..self.height).flat_map(move |y| (0..self.width).map(move |x| self.pixel(x, y)))
    }

    /// How much each of its pixels hides.
    #[cfg(test)]
    pub(crate) fn hides(&self) -> Vec<u8> {
        self.pixels().map(|pixel| pixel[2]).collect()
    }

    /// How much light each of its pixels adds.
    #[cfg(test)]
    pub(crate) fn lit(&self) -> Vec<u8> {
        self.pixels().map(|pixel| pixel[1]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layer of 8x2 with `line` from column 2 of its first row darkened by 100 where it is 1.
    fn darkened(line: &[u8]) -> Layer {
        let mut layer = Layer::new(8, 2);
        layer.darken((0, 2), line, 1, 100);
        layer
    }

    /// A building's shadow over smoke darkens both of a pixel's shades, and leaves how much there
    /// is of them: with one of the two as it was, the smoke would be spotted.
    #[test]
    fn a_table_turns_the_light_with_what_is_under_it() {
        let mut layer = Layer::split_at(8, 1, 4);
        layer.replace((2, 0), &[[9, 100, 120]; 4]);
        let mut table = [0; 256];
        table[9] = 7;
        layer.at_mut(0).0.turn(0, 3..5, &table);
        let entries: Vec<u8> = (0..8).map(|x| layer.pixel(x, 0)[0]).collect();
        assert_eq!(entries, [0, 0, 9, 7, 7, 9, 0, 0]);
        assert_eq!(layer.pixel(3, 0), [7, 100, 120]);
    }

    /// `rgba` is what the player sees: a shadow darkens the ground by its part and the ground
    /// still shows, a glow adds to it and never wraps round to dark, a soft edge has some of
    /// both, and where there is nothing the ground is as it was, to the bit.
    #[test]
    fn it_darkens_blends_and_glows() {
        let mut colours = [[0; 4]; 256];
        (colours[7], colours[9]) = ([100, 50, 0, 255], [9, 8, 7, 255]);
        let mut layer = Layer::new(5, 1);
        let line = [[0, 0, 51], [7, 153, 0], [7, 255, 127], [9, 255, 255]];
        layer.replace((1, 0), &line);
        let mut rgba = [200, 100, 252, 255].repeat(5);
        layer.lay_over(0, rgba.as_chunks_mut::<4>().0, &colours, true);
        assert_eq!(
            rgba.as_chunks::<4>().0,
            [
                [200, 100, 252, 255],
                [160, 80, 202, 255],
                [255, 130, 252, 255],
                [200, 100, 126, 255],
                [9, 8, 7, 255],
            ]
        );
        // The race fades to black, and its lights with it.
        let mut rgba = [0, 0, 0, 255].repeat(5);
        layer.lay_over(0, rgba.as_chunks_mut::<4>().0, &[[0, 0, 0, 255]; 256], true);
        assert_eq!(rgba, [0, 0, 0, 255].repeat(5));
        let every: Vec<u8> = (0..=255).flat_map(|c| [c, c, c, 255]).collect();
        let mut layer = Layer::new(256, 1);
        layer.change(0, 0..256, |_, _| {});
        let mut rgba = every.clone();
        layer.lay_over(0, rgba.as_chunks_mut::<4>().0, &colours, true);
        assert_eq!(rgba, every);
    }

    /// Two lamps close together light the ground as one light, not as a spot twice as bright
    /// where they cross; and a light in a shadow leaves the shadow.
    #[test]
    fn a_light_in_a_light_is_the_brighter() {
        let mut layer = darkened(&[1, 1]);
        layer.light((0, 1), &[0, 10, 20, 10, 0], 5);
        layer.light((0, 3), &[15, 15, 0, 0], 5);
        assert_eq!(layer.lit()[..8], [0, 0, 10, 20, 15, 0, 0, 0]);
        assert_eq!(layer.hides()[..8], [0, 0, 100, 100, 0, 0, 0, 0]);
        layer.light((1, 0), &[0; 8], 5);
        assert!(layer.parts(1, 0..8).next().is_none(), "no light");
    }

    /// Two cars side by side share their shadow: darker where they cross, it would show as a
    /// shape no light makes.
    #[test]
    fn a_shadow_in_a_shadow_is_no_darker() {
        let mut layer = darkened(&[1, 1, 0, 1]);
        layer.darken((0, 3), &[1, 1, 1], 1, 100);
        assert_eq!(layer.hides()[..8], [0, 0, 100, 100, 100, 100, 0, 0]);
        // The second car itself hides the first one's.
        layer.darken((0, 1), &[7, 7, 1, 0, 7, 1], 1, 100);
        assert_eq!(layer.hides()[..8], [0, 0, 0, 100, 100, 0, 100, 0]);
    }

    /// A pixel of two shades in a shadow is as much darker as one of one shade: were only one of
    /// the two darker, the shades of a power-up under a car would show as rings.
    #[test]
    fn a_shadow_darkens_both_shades_of_a_picture() {
        let mut layer = Layer::new(8, 1);
        for (x, pixel) in [
            (1, [9, 100, 100]),
            (2, [9, 100, 100]),
            (3, [0; 3]),
            (4, [9, 60, 0]),
        ] {
            layer.put(x, 0, pixel);
        }
        // Twice, as two cars' shadows would.
        for _ in 0..2 {
            layer.darken((0, 1), &[1, 0, 1, 1], 1, 153);
        }
        // 0.4 of the 100, and of the 155 under it.
        assert_eq!(layer.pixel(1, 0), [9, 40, 193]);
        assert_eq!(layer.pixel(2, 0), [9, 100, 100], "beside the shadow");
        // Of one shade, and a lamp's light, as ever.
        assert_eq!(
            (layer.pixel(3, 0), layer.pixel(4, 0)),
            ([0, 0, 153], [9, 60, 153])
        );
    }

    /// What is painted over a shadow hides it, and leaves it beside: a shadow left over a car or
    /// a roof would lie on top of it.
    #[test]
    fn what_is_painted_over_it_covers_it() {
        let shadow = [1; 6];
        for (columns, left) in [
            (0..4, [0, 0, 0, 0, 100, 100, 100, 100]),
            (6..8, [0, 0, 100, 100, 100, 100, 0, 0]),
            (4..5, [0, 0, 100, 100, 0, 100, 100, 100]),
            (0..8, [0; 8]),
        ] {
            let mut layer = darkened(&shadow);
            layer.cover(0, columns.clone());
            assert_eq!(layer.hides()[..8], left, "{columns:?}");
            assert!(!layer.is_empty() || left == [0; 8]);
        }
        let mut layer = darkened(&shadow);
        layer.cover_by(0, 1, &[7, 0, 7, 0]);
        assert_eq!(layer.hides()[..8], [0, 0, 100, 0, 100, 100, 100, 100]);
    }

    /// The layer is used again for each frame: what the last one left must be gone, wherever it
    /// was.
    #[test]
    fn nothing_of_the_frame_before_stays() {
        let mut layer = darkened(&[1, 0, 1, 1]);
        layer.cover(0, 4..5);
        layer.clear();
        assert_eq!(layer.hides(), [0; 16]);
        let mut layer = darkened(&[1, 1, 1, 1]);
        let other = darkened(&[0, 0, 0, 0, 0, 1]);
        layer.clone_from(&other);
        assert_eq!(layer.hides(), other.hides());
        assert!(layer == other && layer != darkened(&[1]));
        // Taken elsewhere, only what is there goes.
        for (from, to) in [((7, 0), (3, 1)), ((6, 0), (4, 1))] {
            layer.at_mut(to.1).0.take((to.0, to.1), &other, from);
        }
        assert_eq!(layer.hides()[8..], [0, 0, 0, 100, 0, 0, 0, 0]);
    }

    /// A part of a layer is taken whole: what was in its place is gone, and its empty pixels are
    /// empty there too.
    #[test]
    fn a_part_is_taken_over_what_was_there() {
        let mut from = Layer::new(80, 1);
        for x in [13, 30, 70] {
            from.put(x, 0, [x as u8, 50, 50]);
        }
        let mut to = Layer::new(80, 2);
        to.replace((0, 1), &[[5, 1, 1]; 80]);
        to.take_row((7, 1), &from, 0, 10..50);
        for x in 0..80 {
            let expected = match x {
                10 => [13, 50, 50],
                27 => [30, 50, 50],
                7..47 => EMPTY,
                _ => [5, 1, 1],
            };
            assert_eq!((to.pixel(x, 0), to.pixel(x, 1)), (EMPTY, expected), "{x}");
        }
        // The columns a narrower row takes, some twice.
        let mut to = Layer::new(80, 1);
        let columns: Vec<u32> = (0..60).map(|x| x * 3 / 2).collect();
        to.at_mut(0).0.take_columns((3, 0), &from, 0, &columns);
        let there: Vec<usize> = (0..80).filter(|&x| to.pixel(x, 0) != EMPTY).collect();
        assert_eq!(there, [3 + 9, 3 + 20, 3 + 47]);
    }
}
