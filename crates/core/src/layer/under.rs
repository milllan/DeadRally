//! What an HD race's slick look ([`crate::Game::set_slick`]) has between a picture's own colours and
//! the layer over them: how much brighter or darker the buildings are, and the lights on the
//! ground. In the layer proper they would cost several times as much, as they cover much of the
//! view and most of a layer is empty; and a shadow or smoke, which are in the layer, lies over them.

use std::ops::Range;

use super::plane::Plane;
use super::used::BLOCK;

/// A pixel as it is; one with half as much is half as bright.
const PLAIN: u8 = 128;

/// The lights on the ground.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Glow {
    Fire,
    Lamps,
}

/// The palette's entry of each, an orange and a warm white that are the same on every track.
const ENTRIES: [u8; 2] = [60, 62];

/// Light and shade that run evenly over a picture, in 128ths of 65536ths.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shading {
    /// What the pixel at its top left has, and how much more each step to the right and down.
    from: i32,
    across: i32,
    down: i32,
    /// How much more each of a block's pixels has than its first, in 64ths: their sums fit in 16
    /// bits, so the compiler does many at once.
    further: [i16; BLOCK],
}

impl Shading {
    /// So much brighter than the picture at its corner's corner, in 128ths, darker below 0, and so
    /// much more to the right and down. Less than 1 each: it is `from + across * x + down * y` that
    /// has to be between -128 and 127, and that only where something is shaded.
    pub(crate) fn new(from: f32, across: f32, down: f32) -> Shading {
        let fixed = |part: f64| (part * 65_536.0) as i64 as i32;
        let [from, across, down] = [from, across, down].map(f64::from);
        // To the middles of the pixels, and to the nearest number.
        let from = from + f64::from(PLAIN) + 0.5 + (across + down) / 2.0;
        let step = (across * 1024.0) as i16;
        Shading {
            from: fixed(from),
            across: fixed(across),
            down: fixed(down),
            further: std::array::from_fn(|at| step.wrapping_mul(at as i16) >> 4),
        }
    }

    /// The same from row `y` on, which is its first then.
    pub(crate) fn below(self, y: usize) -> Shading {
        Shading {
            from: self.at(0, y),
            ..self
        }
    }

    /// Whatever of it is past 32 bits on the way is gone again at the end.
    #[inline]
    fn at(&self, x: usize, y: usize) -> i32 {
        self.from
            .wrapping_add(self.across.wrapping_mul(x as i32))
            .wrapping_add(self.down.wrapping_mul(y as i32))
    }

    /// Its light, 128 and more or less, in `values` from column `first` of row `y` on.
    #[inline]
    pub(super) fn write(&self, y: usize, first: usize, values: &mut [u8]) {
        let mut from = self.at(first, y);
        let block = |from: i32| {
            let from = (from >> 10) as i16;
            self.further.map(|further| {
                let light = from.wrapping_add(further) >> 6;
                let light = if light < 0 { 0 } else { light };
                if light > 255 { 255 } else { light as u8 }
            })
        };
        let last = self.at((first + values.len()).saturating_sub(BLOCK), y);
        if values.len() < BLOCK {
            let count = values.len();
            values.copy_from_slice(&block(from)[..count]);
            return;
        }
        let step = self.across.wrapping_mul(BLOCK as i32);
        for values in values.as_chunks_mut::<BLOCK>().0 {
            *values = block(from);
            from = from.wrapping_add(step);
        }
        // Some of them once more, rather than the rest one by one.
        if let Some(values) = values.last_chunk_mut::<BLOCK>() {
            *values = block(last);
        }
    }
}

#[derive(Debug)]
pub(super) struct Under {
    /// How bright each pixel is.
    pub(super) shade: Plane,
    /// How much of each light there is on it, of 255.
    pub(super) glows: [Plane; ENTRIES.len()],
    /// From which column of each row to which there may be a light: everything that is painted
    /// asks, and mostly there is none.
    ends: Vec<(usize, usize)>,
}

/// The ends of a row that has no light.
const NONE: (usize, usize) = (usize::MAX, 0);

/// A row's colours, 8-bit red, green, blue and alpha each.
type Colours = [[u8; 4]];

impl Under {
    pub(super) fn new(width: usize, height: usize) -> Under {
        Under {
            shade: Plane::new(PLAIN, width, height),
            glows: [0, 0].map(|none| Plane::new(none, width, height)),
            ends: vec![NONE; height],
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.shade.is_empty() && self.glows.iter().all(Plane::is_empty)
    }

    /// Whether it changes no pixel, wherever something may be.
    pub(super) fn is_usual(&self) -> bool {
        self.shade.is_usual() && self.glows.iter().all(Plane::is_usual)
    }

    /// Something opaque is painted at `columns` of row `y`.
    #[inline(always)]
    pub(super) fn reset(&mut self, y: usize, columns: Range<usize>) {
        self.shade.reset(y, columns.clone());
        self.reset_glows(y, columns);
    }

    /// The same where `line`, from column `left` on, is not 0.
    #[inline]
    pub(super) fn reset_by(&mut self, y: usize, left: usize, line: &[u8]) {
        self.shade.reset_by(y, left, line);
        for glow in &mut self.glows {
            glow.reset_by(y, left, line);
        }
    }

    /// The same, but it is as bright as what it is painted on.
    #[inline(always)]
    pub(super) fn reset_glows(&mut self, y: usize, columns: Range<usize>) {
        let (first, end) = self.ends[y];
        if columns.start < end && first < columns.end {
            self.clear_glows(y, columns);
        }
    }

    fn clear_glows(&mut self, y: usize, columns: Range<usize>) {
        let (first, end) = self.ends[y];
        if columns.start <= first && end <= columns.end {
            self.ends[y] = NONE;
        }
        for glow in &mut self.glows {
            glow.reset(y, columns.clone());
        }
    }

    /// See [`super::Layer::glow`].
    #[inline]
    pub(super) fn glow(
        &mut self,
        glow: Glow,
        y: usize,
        columns: Range<usize>,
        change: impl FnMut(usize, &mut [u8]),
    ) {
        self.widen(y, &columns);
        self.glows[glow as usize].change(y, columns, change);
    }

    pub(super) fn widen(&mut self, y: usize, columns: &Range<usize>) {
        if !columns.is_empty() {
            let (first, end) = self.ends[y];
            self.ends[y] = (first.min(columns.start), end.max(columns.end));
        }
    }

    /// See [`super::Strip::shade`].
    #[inline]
    pub(super) fn shade(&mut self, y: usize, columns: Range<usize>, shading: &Shading) {
        let first = columns.start;
        shading.write(y, first, self.shade.written(y, columns));
    }
    /// See [`super::Strip::change_shaded`].
    pub(super) fn as_shaded(&self, (x, y): (usize, usize), much: u8) -> u8 {
        let light = u32::from(much) * u32::from(self.shade.row(y)[x]);
        (light / u32::from(PLAIN)).min(255) as u8
    }

    /// `columns` of row `from_y` of `from`, to row `y` from column `x` on, over what is there.
    pub(super) fn take_row(
        &mut self,
        (x, y): (usize, usize),
        from: &Under,
        from_y: usize,
        columns: Range<usize>,
    ) {
        self.take_ends(y, x..x + columns.len(), from.ends[from_y]);
        self.shade
            .take_row((x, y), &from.shade, from_y, columns.clone());
        for (glow, from) in self.glows.iter_mut().zip(&from.glows) {
            glow.take_row((x, y), from, from_y, columns.clone());
        }
    }

    /// The same for these columns ([`Plane::take`]).
    pub(super) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Under,
        from_y: usize,
        columns: &[u32],
    ) {
        self.take_ends(y, x..x + columns.len(), from.ends[from_y]);
        self.shade.take((x, y), &from.shade, from_y, columns);
        for (glow, from) in self.glows.iter_mut().zip(&from.glows) {
            glow.take((x, y), from, from_y, columns);
        }
    }

    /// `columns` of row `y` have what a row with these `ends` has.
    fn take_ends(&mut self, y: usize, columns: Range<usize>, ends: (usize, usize)) {
        self.reset_glows(y, columns.clone());
        if ends != NONE {
            self.widen(y, &columns);
        }
    }

    /// The colours of a picture's row `y` from column `first` on, whose entries are `pixels` and
    /// whose palette is `colours`, with the shade on them; `false` where there is none.
    pub(super) fn write_shaded(
        &self,
        (y, first): (usize, usize),
        rgba: &mut Colours,
        pixels: &[u8],
        colours: &[[u8; 4]; 256],
    ) -> bool {
        let mut done = first;
        for run in self.shade.runs(y, first..pixels.len()) {
            look_up(
                &mut rgba[done..run.start],
                &pixels[done..run.start],
                colours,
            );
            done = run.end;
            let values = &self.shade.row(y)[run.clone()];
            shade_row(&mut rgba[run.clone()], &pixels[run], values, colours);
        }
        if done == first {
            return false;
        }
        look_up(&mut rgba[done..], &pixels[done..], colours);
        true
    }

    /// The lights added to `rgba`, a picture's row `y`, from column `first` on.
    pub(super) fn light(
        &self,
        (y, first): (usize, usize),
        rgba: &mut Colours,
        colours: &[[u8; 4]; 256],
    ) {
        if self.ends[y] == NONE {
            return;
        }
        for (glow, entry) in self.glows.iter().zip(ENTRIES) {
            for run in glow.runs(y, first..rgba.len()) {
                let colour = colours[usize::from(entry)];
                light_row(&mut rgba[run.clone()], &glow.row(y)[run], colour);
            }
        }
    }
}

/// The colours of `pixels`.
#[inline]
pub(crate) fn look_up(rgba: &mut Colours, pixels: &[u8], colours: &[[u8; 4]; 256]) {
    for (rgba, &index) in rgba.iter_mut().zip(pixels) {
        *rgba = colours[usize::from(index)];
    }
}

/// The colours of `pixels`, each as bright as its value says.
fn shade_row(rgba: &mut Colours, pixels: &[u8], values: &[u8], colours: &[[u8; 4]; 256]) {
    let (blocks, rest) = rgba.as_chunks_mut::<BLOCK>();
    let (of_blocks, of_rest) = pixels.as_chunks::<BLOCK>();
    let (values, last) = values.as_chunks::<BLOCK>();
    let of = |pixel: u8| colours[usize::from(pixel)];
    for ((rgba, pixels), values) in blocks.iter_mut().zip(of_blocks).zip(values) {
        if *pixels == [pixels[0]; BLOCK] {
            // Most of a building: one colour, which need not be looked up for each.
            shaded(rgba, &[of(pixels[0]); BLOCK], values);
        } else {
            shaded(rgba, &pixels.map(of), values);
        }
    }
    if !rest.is_empty() {
        let (mut all, mut own, mut most) = ([[0; 4]; BLOCK], [[0; 4]; BLOCK], [PLAIN; BLOCK]);
        for (own, &pixel) in own.iter_mut().zip(of_rest) {
            *own = of(pixel);
        }
        most[..last.len()].copy_from_slice(last);
        shaded(&mut all, &own, &most);
        rest.copy_from_slice(&all[..rest.len()]);
    }
}

/// As much of `colour` added to each as its value says.
pub(super) fn light_row(rgba: &mut Colours, values: &[u8], colour: [u8; 4]) {
    let (blocks, rest) = rgba.as_chunks_mut::<BLOCK>();
    let (values, last) = values.as_chunks::<BLOCK>();
    for (rgba, values) in blocks.iter_mut().zip(values) {
        lit(rgba, colour, values);
    }
    if !rest.is_empty() {
        let (mut all, mut most) = ([[0; 4]; BLOCK], [0; BLOCK]);
        all[..rest.len()].copy_from_slice(rest);
        most[..last.len()].copy_from_slice(last);
        lit(&mut all, colour, &most);
        rest.copy_from_slice(&all[..rest.len()]);
    }
}

/// `own` colours, each as bright as its value says. Written so that the compiler does many at once,
/// as [`lit`]: 32 bits for each pixel's values, no sum past its bits, whose checks would keep it from
/// that, and the last step in signed numbers, of which a processor of any age finds the least.
#[inline]
fn shaded(rgba: &mut [[u8; 4]; BLOCK], own: &[[u8; 4]; BLOCK], values: &[u8; BLOCK]) {
    let mut times = [[0; 4]; BLOCK];
    for (times, &value) in times.iter_mut().zip(values) {
        // The alpha stays.
        let value = u32::from(value).wrapping_mul(0x0001_0101);
        *times = (value | u32::from(PLAIN) << 24).to_le_bytes();
    }
    let own = own.as_flattened().iter().zip(times.as_flattened());
    for (channel, (&own, &times)) in rgba.as_flattened_mut().iter_mut().zip(own) {
        let product = u16::from(own).wrapping_mul(times.into());
        let product = (product.wrapping_add(u16::from(PLAIN / 2)) >> 7) as i16;
        *channel = if product > 255 { 255 } else { product as u8 };
    }
}

/// As much of `colour` added as each value says.
#[inline]
fn lit(rgba: &mut [[u8; 4]; BLOCK], colour: [u8; 4], values: &[u8; BLOCK]) {
    let mut times = [[0; 4]; BLOCK];
    for (times, &value) in times.iter_mut().zip(values) {
        *times = u32::from(value).wrapping_mul(0x0001_0101).to_le_bytes();
    }
    let colour = [colour; BLOCK];
    let light = colour.as_flattened().iter().zip(times.as_flattened());
    for (channel, (&colour, &times)) in rgba.as_flattened_mut().iter_mut().zip(light) {
        let part = u16::from(colour)
            .wrapping_mul(times.into())
            .wrapping_add(128);
        *channel = channel.saturating_add((part.wrapping_add(part >> 8) >> 8) as u8);
    }
}

impl PartialEq for Under {
    /// By what the pixels have, not by where something may be.
    fn eq(&self, other: &Under) -> bool {
        self.shade == other.shade && self.glows == other.glows
    }
}

impl Clone for Under {
    fn clone(&self) -> Under {
        Under {
            shade: self.shade.clone(),
            glows: self.glows.clone(),
            ends: self.ends.clone(),
        }
    }

    /// In the memory it has.
    fn clone_from(&mut self, from: &Under) {
        self.shade.clone_from(&from.shade);
        for (glow, from) in self.glows.iter_mut().zip(&from.glows) {
            glow.clone_from(from);
        }
        self.ends.clone_from(&from.ends);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Light and shade run evenly along a row and end where the building does, a light on the
    /// ground adds to what is there and never wraps round to dark, and every other pixel stays as
    /// it was to the bit.
    #[test]
    fn only_what_is_shaded_or_lit_changes() {
        let mut colours = [[100, 200, 7, 255]; 256];
        colours[9] = [10, 20, 30, 255];
        colours[usize::from(ENTRIES[0])] = [255, 128, 0, 255];
        let mut under = Under::new(40, 1);
        let shading =
            |left: f32, light: f32, step: f32| Shading::new(light - (left + 0.5) * step, step, 0.0);
        under.shade(0, 5..37, &shading(5.0, -32.0, 0.99));
        under.glow(Glow::Fire, 0, 36..39, |_, values| values.fill(51));
        // One colour all over, and one pixel of another.
        for other in [None, Some(20)] {
            let mut pixels = vec![1; 40];
            if let Some(x) = other {
                pixels[x] = 9;
            }
            let mut rgba = vec![[1, 2, 3, 4]; 40];
            assert!(under.write_shaded((0, 2), &mut rgba, &pixels, &colours));
            under.light((0, 2), &mut rgba, &colours);
            let plain = [100, 200, 7, 255];
            assert_eq!(rgba[..2], [[1, 2, 3, 4]; 2], "left of the first");
            assert_eq!((rgba[4], rgba[39]), (plain, plain));
            assert_eq!((rgba[5], rgba[21]), ([75, 150, 5, 255], [88, 175, 6, 255]));
            assert_eq!(rgba[35], [98, 197, 7, 255]);
            assert_eq!(rgba[36], [99 + 51, 198 + 26, 7, 255]);
            assert_eq!(rgba[38], [151, 226, 7, 255]);
            if other.is_some() {
                assert_eq!(rgba[20], [9, 17, 26, 255]);
            }
        }
        under.reset(0, 0..40);
        assert!(under.is_empty());
    }

    /// The light on a wall goes on in a strip where the one above it ended: or every wall would have
    /// a step each 64 rows.
    #[test]
    fn a_strip_s_light_goes_on_from_the_one_above() {
        let shading = Shading::new(-70.0, 0.31, 0.77);
        for y in [1, 64, 130] {
            let lights = |shading: Shading, y: usize| {
                let mut values = [0; 40];
                shading.write(y, 3, &mut values);
                values
            };
            assert_eq!(lights(shading.below(y), 5), lights(shading, y + 5), "{y}");
        }
    }

    /// Whichever way a row is cut into blocks, its light is the same: or it would have steps where
    /// the blocks meet, and flicker as the view moves.
    #[test]
    fn a_row_s_light_does_not_depend_on_where_it_starts() {
        let lights = |start: usize| {
            let mut under = Under::new(200, 1);
            let from = 30.0 + (start as f32 + 0.5) * 0.37;
            under.shade(0, start..start + 100, &Shading::new(from, -0.37, 0.0));
            let shade = &under.shade;
            (start..start + 100)
                .map(|x| shade.at(x, 0))
                .collect::<Vec<_>>()
        };
        for start in [1, 7, 33] {
            let other = lights(start);
            assert!(
                lights(0)
                    .iter()
                    .zip(&other)
                    .all(|(a, b)| a.abs_diff(*b) <= 1)
            );
        }
        let first = lights(0);
        assert!(first.is_sorted_by(|a, b| a >= b));
        assert_eq!((first[0], first[99]), (158, 121));
    }
}
