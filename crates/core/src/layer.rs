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

use std::ops::Range;

/// Its light's palette entry, how much of that it adds, and how much it hides.
type Pixel = [u8; 3];
const EMPTY: Pixel = [0; 3];

/// The layer of a picture as large as itself. Most of it is empty most of the time, so it knows
/// where it is not, and an empty one costs nothing.
#[derive(Debug, Default)]
pub struct Layer {
    width: usize,
    pixels: Vec<Pixel>,
    /// For each row the columns that may have something; the others are empty.
    used: Vec<Range<usize>>,
}

impl Layer {
    pub(crate) fn new(width: usize, height: usize) -> Layer {
        Layer {
            width,
            pixels: vec![EMPTY; width * height],
            used: vec![0..0; height],
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.used.iter().all(Range::is_empty)
    }

    pub(crate) fn clear(&mut self) {
        for y in 0..self.used.len() {
            self.cover(y, 0..self.width);
        }
    }

    /// Something opaque is painted under it over `columns` of row `y`: they are empty again.
    pub(crate) fn cover(&mut self, y: usize, columns: Range<usize>) {
        let used = &mut self.used[y];
        let both = columns.start.max(used.start)..columns.end.min(used.end);
        if both.is_empty() {
            return;
        }
        let row = y * self.width;
        self.pixels[row + both.start..row + both.end].fill(EMPTY);
        if both == *used {
            *used = 0..0;
        } else if both.start == used.start {
            used.start = both.end;
        } else if both.end == used.end {
            used.end = both.start;
        }
    }

    /// The same where `line`, painted from column `left` of row `y`, is not 0.
    pub(crate) fn cover_by(&mut self, y: usize, left: usize, line: &[u8]) {
        let used = self.used[y].clone();
        let both = left.max(used.start)..(left + line.len()).min(used.end);
        if both.is_empty() {
            return;
        }
        let row = y * self.width;
        let pixels = &mut self.pixels[row + both.start..row + both.end];
        for (pixel, &new) in pixels.iter_mut().zip(&line[both.start - left..]) {
            *pixel = if new == 0 { *pixel } else { EMPTY };
        }
    }

    /// The same, but where `line` is `shadow` nothing is painted: at least `by` of what is under
    /// it is hidden there. One shadow in another is no darker.
    pub(crate) fn darken(&mut self, (y, left): (usize, usize), line: &[u8], shadow: u8, by: u8) {
        let is_shadow = |&pixel: &u8| pixel == shadow;
        let Some(first) = line.iter().position(is_shadow) else {
            self.cover_by(y, left, line);
            return;
        };
        let end = line.iter().rposition(is_shadow).unwrap_or(first) + 1;
        let row = y * self.width + left;
        for (pixel, &new) in self.pixels[row..].iter_mut().zip(line) {
            let [colour, light, hides] = *pixel;
            *pixel = if new == shadow {
                [colour, light, hides.max(by)]
            } else if new == 0 {
                *pixel
            } else {
                EMPTY
            };
        }
        self.use_columns(y, left + first..left + end);
    }

    /// A light in palette entry `colour` on row `y` from column `left` on, `line` of how bright
    /// it is, over whatever is there. One light in another is the brighter of the two.
    pub(crate) fn light(&mut self, (y, left): (usize, usize), line: &[u8], colour: u8) {
        let is_lit = |&light: &u8| light != 0;
        let Some(first) = line.iter().position(is_lit) else {
            return;
        };
        let end = line.iter().rposition(is_lit).unwrap_or(first) + 1;
        let row = y * self.width + left;
        for (pixel, &new) in self.pixels[row..].iter_mut().zip(line) {
            if new > pixel[1] {
                *pixel = [colour, new, pixel[2]];
            }
        }
        self.use_columns(y, left + first..left + end);
    }

    /// Whether row `y` may have something.
    pub(crate) fn has_row(&self, y: usize) -> bool {
        !self.used[y].is_empty()
    }

    /// Takes the pixel at column `from_x` of row `from_y` of `from` to column `x` of row `y`,
    /// which is empty.
    pub(crate) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Layer,
        (from_x, from_y): (usize, usize),
    ) {
        if !from.used[from_y].contains(&from_x) {
            return;
        }
        let pixel = from.pixels[from_y * from.width + from_x];
        if pixel != EMPTY {
            self.pixels[y * self.width + x] = pixel;
            self.use_columns(y, x..x + 1);
        }
    }

    /// `columns` of row `y` have something now.
    fn use_columns(&mut self, y: usize, columns: Range<usize>) {
        let used = &mut self.used[y];
        *used = if Range::is_empty(used) {
            columns
        } else {
            used.start.min(columns.start)..used.end.max(columns.end)
        };
    }

    /// Lays it over `rgba`, a picture of its size in 8-bit red, green, blue and alpha, whose
    /// palette is `colours`.
    pub(crate) fn lay_over(&self, rgba: &mut [u8], colours: &[[u8; 4]; 256]) {
        let rows = rgba.as_chunks_mut::<4>().0.chunks_mut(self.width.max(1));
        for (y, row) in rows.enumerate() {
            let used = self.used[y].clone();
            let from = &self.pixels[y * self.width..][used.clone()];
            for (to, &[colour, light, hides]) in row[used].iter_mut().zip(from) {
                // By 255, rounded to the nearest: exactly the picture where it hides nothing.
                let part = |of: u8, by: u8| {
                    let part = u16::from(of) * u16::from(by) + 128;
                    ((part + (part >> 8)) >> 8) as u8
                };
                let light = colours[usize::from(colour)].map(|c| part(c, light));
                let shown =
                    |channel: usize| part(to[channel], 255 - hides).saturating_add(light[channel]);
                *to = [shown(0), shown(1), shown(2), 255];
            }
        }
    }

    /// How much each of its pixels hides.
    #[cfg(test)]
    pub(crate) fn hides(&self) -> Vec<u8> {
        self.pixels.iter().map(|pixel| pixel[2]).collect()
    }

    /// How much light each of its pixels adds.
    #[cfg(test)]
    pub(crate) fn lights(&self) -> Vec<u8> {
        self.pixels.iter().map(|pixel| pixel[1]).collect()
    }

    /// Its rows, only where they may have something.
    fn rows(&self) -> impl Iterator<Item = &[Pixel]> {
        let rows = self.pixels.chunks(self.width.max(1)).zip(&self.used);
        rows.map(|(row, used)| &row[used.clone()])
    }
}

impl PartialEq for Layer {
    fn eq(&self, other: &Layer) -> bool {
        self.width == other.width && self.used == other.used && self.rows().eq(other.rows())
    }
}

impl Clone for Layer {
    fn clone(&self) -> Layer {
        let mut layer = Layer::new(self.width, self.used.len());
        layer.clone_from(self);
        layer
    }

    /// Of one of the same size only what may have something is copied.
    fn clone_from(&mut self, from: &Layer) {
        if (self.width, self.used.len()) != (from.width, from.used.len()) {
            *self = Layer::new(from.width, from.used.len());
        }
        self.clear();
        for (y, line) in from.rows().enumerate() {
            let used = from.used[y].clone();
            self.pixels[y * self.width..][used.clone()].copy_from_slice(line);
            self.used[y] = used;
        }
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

    /// `rgba` is what the player sees: a shadow darkens the ground by its part and the ground
    /// still shows, a glow adds to it and never wraps round to dark, a soft edge has some of
    /// both, and where there is nothing the ground is as it was, to the bit.
    #[test]
    fn it_darkens_blends_and_glows() {
        let mut colours = [[0; 4]; 256];
        (colours[7], colours[9]) = ([100, 50, 0, 255], [9, 8, 7, 255]);
        let mut layer = Layer::new(5, 1);
        layer.pixels[1..].copy_from_slice(&[[0, 0, 51], [7, 153, 0], [7, 255, 127], [9, 255, 255]]);
        layer.used[0] = 0..5;
        let mut rgba = [200, 100, 252, 255].repeat(5);
        layer.lay_over(&mut rgba, &colours);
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
        layer.lay_over(&mut rgba, &[[0, 0, 0, 255]; 256]);
        assert_eq!(rgba, [0, 0, 0, 255].repeat(5));
        let every: Vec<u8> = (0..=255).flat_map(|c| [c, c, c, 255]).collect();
        let mut layer = Layer::new(256, 1);
        layer.used[0] = 0..256;
        let mut rgba = every.clone();
        layer.lay_over(&mut rgba, &colours);
        assert_eq!(rgba, every);
    }

    /// Two lamps close together light the ground as one light, not as a spot twice as bright
    /// where they cross; and a light in a shadow leaves the shadow.
    #[test]
    fn a_light_in_a_light_is_the_brighter() {
        let mut layer = darkened(&[1, 1]);
        layer.light((0, 1), &[0, 10, 20, 10, 0], 5);
        layer.light((0, 3), &[15, 15, 0, 0], 5);
        assert_eq!(layer.lights()[..8], [0, 0, 10, 20, 15, 0, 0, 0]);
        assert_eq!(layer.hides()[..8], [0, 0, 100, 100, 0, 0, 0, 0]);
        assert_eq!(layer.used[0], 2..5);
        layer.light((1, 0), &[0; 8], 5);
        assert!(!layer.has_row(1), "no light");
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
            assert_eq!(layer.is_empty(), left == [0; 8]);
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
        assert_eq!(layer.used[1], 3..4);
    }
}
