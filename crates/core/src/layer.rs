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
mod sky;
mod under;
mod used;

use std::ops::Range;

use self::blend::Ahead;
use self::blocks::Blocks;
use self::sky::Sky;
use self::under::Under;
use self::used::BLOCK;

pub(crate) use self::dark::Dark;
pub(crate) use self::drops::Raindrop;
pub(crate) use self::lamps::{BEHIND, Light, Point, RAYS, SPREAD, TALL, smooth};
pub(crate) use self::lights::Lights;
pub(crate) use self::sky::{Air, CELL, DAY, GROUND, OBJECT, PUDDLE};
pub(crate) use self::under::{Glow, Shading, look_up};

/// Its light's palette entry, how much of that it adds, and how much it hides.
pub(crate) type Pixel = [u8; 3];
pub(crate) const EMPTY: Pixel = [0; 3];

/// The layer of a picture as large as itself. Most of it is empty, which costs nothing.
#[derive(Debug)]
pub struct Layer {
    width: usize,
    /// The first column of a row's right part: what is left of it stays from picture to picture,
    /// and its colours can be worked out ahead.
    split: usize,
    blocks: Blocks,
    /// The light and shade under all that; none until there is some.
    under: Option<Box<Under>>,
    /// The hour and the weather it is seen in; none by day.
    sky: Option<Box<Sky>>,
    ahead: Ahead,
}

impl Layer {
    pub(crate) fn new(width: usize, height: usize) -> Layer {
        Layer::split_at(width, height, width)
    }

    /// One whose rows are in two parts, the right one from column `split` on.
    pub(crate) fn split_at(width: usize, height: usize, split: usize) -> Layer {
        Layer {
            width,
            split,
            blocks: Blocks::new(width, height),
            under: None,
            sky: None,
            ahead: Ahead::NOTHING,
        }
    }

    /// Whether nothing is in it, by its blocks: one cleared part by part still counts as some.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
            && self.under.as_ref().is_none_or(|under| under.is_empty())
            && self.sky.is_none()
    }

    pub(crate) fn clear(&mut self) {
        self.begin();
        for y in 0..self.blocks.height() {
            self.cover(y, 0..self.width);
        }
    }

    /// Something opaque is painted under it over `columns` of row `y`: they are empty again.
    #[inline]
    pub(crate) fn cover(&mut self, y: usize, columns: Range<usize>) {
        if let Some(under) = &mut self.under {
            under.reset(y, columns.clone());
        }
        if let Some(sky) = &mut self.sky {
            sky.cover(y, columns.clone());
        }
        self.blocks.cover(y, columns);
    }

    /// The same where `line`, painted from column `left` of row `y`, is not 0.
    pub(crate) fn cover_by(&mut self, y: usize, left: usize, line: &[u8]) {
        let columns = left..left + line.len();
        if let Some(under) = &mut self.under {
            under.reset_by(y, left, line);
        }
        if let Some(sky) = &mut self.sky {
            sky.cover_by(y, left, line);
        }
        self.blocks.change(y, columns, |x, pixels| {
            for (pixel, &new) in pixels.iter_mut().zip(&line[x - left..]) {
                *pixel = if new == 0 { *pixel } else { EMPTY };
            }
        });
    }

    /// The same, but where `line` is `shadow` nothing is painted: at least `by` of what is under
    /// it is hidden there, and of a second shade or a soft edge as much as of the entry under it:
    /// with one of the two as it was, smoke would have rings. One shadow in another is no darker.
    pub(crate) fn darken(&mut self, (y, left): (usize, usize), line: &[u8], shadow: u8, by: u8) {
        let is_shadow = |&pixel: &u8| pixel == shadow;
        let Some(first) = line.iter().position(is_shadow) else {
            self.cover_by(y, left, line);
            return;
        };
        let end = line.iter().rposition(is_shadow).unwrap_or(first) + 1;
        // Beside the shadow a car only covers what is there, which is quick.
        self.cover_by(y, left, &line[..first]);
        self.cover_by(y, left + end, &line[end..]);
        let dimmed = |of: u8| ((u32::from(of) * u32::from(255 - by) + 127) / 255) as u8;
        self.paint(y, left + first..left + end, |x, pixels, covered| {
            let line = &line[x - left..];
            for ((pixel, covered), &new) in pixels.iter_mut().zip(covered).zip(line) {
                *covered = u8::from(new != shadow && new != 0);
                let [colour, light, hides] = *pixel;
                *pixel = if new == shadow && light != 0 && light == hides {
                    // In a shadow already it hides more than its light.
                    [colour, dimmed(light), 255 - dimmed(255 - hides)]
                } else if new == shadow {
                    [colour, light, hides.max(by)]
                } else if new == 0 {
                    *pixel
                } else {
                    EMPTY
                };
            }
        });
    }

    /// A light in palette entry `colour` on row `y` from column `left` on, `line` of how bright
    /// it is, over whatever is there. One light in another is the brighter of the two.
    pub(crate) fn light(&mut self, (y, left): (usize, usize), line: &[u8], colour: u8) {
        let is_lit = |&light: &u8| light != 0;
        let Some(first) = line.iter().position(is_lit) else {
            return;
        };
        let end = line.iter().rposition(is_lit).unwrap_or(first) + 1;
        self.change(y, left + first..left + end, |x, pixels| {
            for (pixel, &new) in pixels.iter_mut().zip(&line[x - left..]) {
                if new > pixel[1] {
                    *pixel = [colour, new, pixel[2]];
                }
            }
        });
    }

    /// Something opaque painted at `columns` of row `y` on what has light and shade on it
    /// ([`Layer::shade`]): that falls on it too.
    #[inline]
    pub(crate) fn cover_shaded(&mut self, y: usize, columns: Range<usize>) {
        if let Some(under) = &mut self.under {
            under.reset_glows(y, columns.clone());
        }
        if let Some(sky) = &mut self.sky {
            sky.cover(y, columns.clone());
        }
        self.blocks.cover(y, columns);
    }

    /// So `much` of a colour as it is on what is at column `x` of row `y`, in its light or shade.
    pub(crate) fn as_shaded(&self, (x, y): (usize, usize), much: u8) -> u8 {
        let under = self.under.as_ref();
        under.map_or(much, |under| under.as_shaded((x, y), much))
    }

    /// Light and shade over something opaque at `columns` of row `y`, in the place of what was
    /// there.
    #[inline]
    pub(crate) fn shade(&mut self, y: usize, columns: Range<usize>, shading: &Shading) {
        self.cover_shaded(y, columns.clone());
        self.under().shade(y, columns, shading);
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
        self.under().glow(glow, y, columns, change);
    }

    /// Nothing of the light and shade under it stays, nor the memory it takes.
    pub(crate) fn forget_under(&mut self) {
        self.under = None;
    }

    /// The picture is seen by day again.
    pub(crate) fn forget_sky(&mut self) {
        self.sky = None;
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
            sky.begin();
        }
    }

    /// What is painted from now on does this with the light ([`GROUND`]).
    pub(crate) fn paint_as(&mut self, takes: u8) {
        if let Some(sky) = &mut self.sky {
            sky.painting(takes);
        }
    }

    /// What is painted from now on takes less of the light the higher it is: as `takes` has it, as
    /// light and shade do.
    pub(crate) fn paint_evenly(&mut self, takes: Shading) {
        if let Some(sky) = &mut self.sky {
            sky.painting_evenly(takes);
        }
    }

    /// Whether a building is at column `x` of row `y`.
    pub(crate) fn is_high(&self, x: usize, y: usize) -> bool {
        self.sky.as_ref().is_some_and(|sky| sky.is_high(x, y))
    }

    /// The drops over all that is painted so far, to be put down; they show from column `from` on.
    pub(crate) fn rain(&mut self, from: usize) -> &mut Vec<Raindrop> {
        self.sky().rain(from)
    }

    /// The picture is about to be shown in another way: its lights and its drops are worked out all
    /// over it, for parts of it to be taken.
    pub(crate) fn settle(&mut self) {
        if let Some(sky) = &mut self.sky {
            sky.settle();
        }
    }

    fn sky(&mut self) -> &mut Sky {
        let size = (self.width, self.blocks.height());
        self.sky
            .get_or_insert_with(|| Box::new(Sky::new(size.0, size.1)))
    }

    #[inline]
    fn under(&mut self) -> &mut Under {
        let size = (self.width, self.blocks.height());
        self.under
            .get_or_insert_with(|| Box::new(Under::new(size.0, size.1)))
    }

    /// The lights over `columns` of row `y` turned through `table` with what is under them.
    pub(crate) fn turn(&mut self, y: usize, columns: Range<usize>, table: &[u8; 256]) {
        self.blocks.change(y, columns, |_, pixels| {
            for pixel in pixels {
                pixel[0] = table[usize::from(pixel[0])];
            }
        });
    }

    /// Calls `change` with the pixels at `columns` of row `y`, a few at a time, and the column of
    /// the first of those.
    #[inline]
    pub(crate) fn change(
        &mut self,
        y: usize,
        columns: Range<usize>,
        mut change: impl FnMut(usize, &mut [Pixel]),
    ) {
        let Some(sky) = self.sky.as_mut().filter(|sky| sky.is_day()) else {
            self.blocks.fill(y, columns, change);
            return;
        };
        self.blocks.fill(y, columns, |x, pixels| {
            change(x, pixels);
            // What shows through it stays as dark as it is.
            sky.show_through(y, x, pixels);
        });
    }

    /// The same, `paint` painting under them too: where it is opaque it puts 1 in the last of what
    /// it gets, which is 0.
    #[inline]
    pub(crate) fn paint(
        &mut self,
        y: usize,
        columns: Range<usize>,
        mut paint: impl FnMut(usize, &mut [Pixel], &mut [u8]),
    ) {
        let (under, sky) = (&mut self.under, &mut self.sky);
        self.blocks.fill(y, columns, |x, pixels| {
            let covered = &mut [0; BLOCK][..pixels.len()];
            paint(x, pixels, covered);
            if let Some(under) = under.as_mut().filter(|_| covered.contains(&1)) {
                under.reset_by(y, x, covered);
            }
            if let Some(sky) = sky.as_mut().filter(|_| covered.contains(&1)) {
                sky.cover_by(y, x, covered);
            }
        });
    }

    /// Something opaque at row `y` from column `x` on, with `line` over it.
    #[inline]
    pub(crate) fn replace(&mut self, (x, y): (usize, usize), line: &[Pixel]) {
        if let Some(under) = &mut self.under {
            under.reset(y, x..x + line.len());
        }
        if let Some(sky) = &mut self.sky {
            sky.cover(y, x..x + line.len());
        }
        self.blocks.replace((x, y), line);
    }

    pub(crate) fn pixel(&self, x: usize, y: usize) -> Pixel {
        self.blocks.pixel((x, y))
    }

    pub(crate) fn put(&mut self, x: usize, y: usize, pixel: Pixel) {
        if let Some(sky) = self.sky.as_mut().filter(|sky| sky.is_day()) {
            // A letter's soft edge is as bright as the letter.
            sky.cover(y, x..x + 1);
        }
        self.blocks.put((x, y), pixel);
    }

    /// Its pixels, row after row.
    #[cfg(test)]
    fn pixels(&self) -> impl Iterator<Item = Pixel> {
        let rows = 0..self.blocks.height();
        rows.flat_map(move |y| (0..self.width).map(move |x| self.pixel(x, y)))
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
        layer.turn(0, 3..5, &table);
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
            layer.take(to, &other, from);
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
        to.take_columns((3, 0), &from, 0, &columns);
        let there: Vec<usize> = (0..80).filter(|&x| to.pixel(x, 0) != EMPTY).collect();
        assert_eq!(there, [3 + 9, 3 + 20, 3 + 47]);
    }
}
