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

use std::ops::Range;

use self::blend::Ahead;

/// Its light's palette entry, how much of that it adds, and how much it hides.
pub(crate) type Pixel = [u8; 3];
const EMPTY: Pixel = [0; 3];

/// The layer of a picture as large as itself. Most of it is empty most of the time, so it knows
/// where it is not, and an empty one costs nothing. It knows it for each row left and right of a
/// column of its own: the status bar at an HD race's left and a shadow at its right leave what is
/// between them empty.
#[derive(Debug)]
pub struct Layer {
    width: usize,
    /// The first column of a row's right part.
    split: usize,
    pixels: Vec<Pixel>,
    /// For each row the columns that may have something, of its left part and of its right; the
    /// others are empty.
    used: Vec<[Range<usize>; 2]>,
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
            pixels: vec![EMPTY; width * height],
            used: vec![[0..0, 0..0]; height],
            ahead: Ahead::NOTHING,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.used.iter().flatten().all(Range::is_empty)
    }

    pub(crate) fn clear(&mut self) {
        for y in 0..self.used.len() {
            self.cover(y, 0..self.width);
        }
    }

    /// Something opaque is painted under it over `columns` of row `y`: they are empty again.
    pub(crate) fn cover(&mut self, y: usize, columns: Range<usize>) {
        for used in &mut self.used[y] {
            let both = columns.start.max(used.start)..columns.end.min(used.end);
            if both.is_empty() {
                continue;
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
    }

    /// The same where `line`, painted from column `left` of row `y`, is not 0.
    pub(crate) fn cover_by(&mut self, y: usize, left: usize, line: &[u8]) {
        for used in self.used[y].clone() {
            let both = left.max(used.start)..(left + line.len()).min(used.end);
            if both.is_empty() {
                continue;
            }
            let row = y * self.width;
            let pixels = &mut self.pixels[row + both.start..row + both.end];
            for (pixel, &new) in pixels.iter_mut().zip(&line[both.start - left..]) {
                *pixel = if new == 0 { *pixel } else { EMPTY };
            }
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
        // Beside the shadow a car only covers what is there, which is quick.
        self.cover_by(y, left, &line[..first]);
        self.cover_by(y, left + end, &line[end..]);
        let row = y * self.width + left;
        let pixels = &mut self.pixels[row + first..row + end];
        for (pixel, &new) in pixels.iter_mut().zip(&line[first..end]) {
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

    /// The same shadow over what of a picture of two shades a pixel is in `columns`: it darkens
    /// both. Before [`Layer::darken`], which leaves what is in a shadow already.
    pub(crate) fn dim(
        &mut self,
        (y, left): (usize, usize),
        line: &[u8],
        (shadow, by): (u8, u8),
        columns: Range<usize>,
    ) {
        let columns = columns.start.max(left)..columns.end.min(left + line.len());
        if columns.is_empty() {
            return;
        }
        let dimmed = |of: u8| ((u32::from(of) * u32::from(255 - by) + 127) / 255) as u8;
        let row = y * self.width;
        let pixels = &mut self.pixels[row + columns.start..row + columns.end];
        for (pixel, &new) in pixels.iter_mut().zip(&line[columns.start - left..]) {
            let [colour, light, hides] = *pixel;
            // In a shadow already it hides more than its light.
            if new == shadow && light != 0 && light == hides {
                *pixel = [colour, dimmed(light), 255 - dimmed(255 - hides)];
            }
        }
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

    /// The lights over `columns` of row `y` turned through `table` with what is under them.
    pub(crate) fn turn(&mut self, y: usize, columns: Range<usize>, table: &[u8; 256]) {
        for used in &self.used[y] {
            let both = columns.start.max(used.start)..columns.end.min(used.end);
            if both.is_empty() {
                continue;
            }
            let row = y * self.width;
            for pixel in &mut self.pixels[row + both.start..row + both.end] {
                pixel[0] = table[usize::from(pixel[0])];
            }
        }
    }

    /// The pixels at `columns` of row `y`, which may all have something then.
    pub(crate) fn columns(&mut self, y: usize, columns: Range<usize>) -> &mut [Pixel] {
        self.use_columns(y, columns.clone());
        let row = y * self.width;
        &mut self.pixels[row + columns.start..row + columns.end]
    }

    /// Whether row `y` may have something in `columns`.
    pub(crate) fn has(&self, y: usize, columns: Range<usize>) -> bool {
        let both = |used: &Range<usize>| used.start.max(columns.start) < used.end.min(columns.end);
        self.used[y].iter().any(both)
    }

    /// Takes the pixel at column `from_x` of row `from_y` of `from` to column `x` of row `y`,
    /// which is empty.
    pub(crate) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Layer,
        (from_x, from_y): (usize, usize),
    ) {
        let pixel = from.pixel(from_x, from_y);
        if pixel != EMPTY {
            self.put(x, y, pixel);
        }
    }

    /// The same for these `columns` one after another, from column `x` of row `y` on.
    pub(crate) fn take_columns(
        &mut self,
        (x, y): (usize, usize),
        from: &Layer,
        from_y: usize,
        columns: impl Iterator<Item = usize>,
    ) {
        let line = &from.pixels[from_y * from.width..][..from.width];
        let row = &mut self.pixels[y * self.width + x..(y + 1) * self.width];
        let mut taken: Option<Range<usize>> = None;
        for (at, (to, column)) in row.iter_mut().zip(columns).enumerate() {
            let pixel = line[column];
            if pixel != EMPTY {
                *to = pixel;
                let first = taken.map_or(at, |taken| taken.start);
                taken = Some(first..at + 1);
            }
        }
        if let Some(taken) = taken {
            self.use_columns(y, x + taken.start..x + taken.end);
        }
    }

    /// Takes `columns` of row `from_y` of `from` whole, to row `y` from column `x` on.
    pub(crate) fn take_row(
        &mut self,
        (x, y): (usize, usize),
        from: &Layer,
        from_y: usize,
        columns: Range<usize>,
    ) {
        let line = &from.pixels[from_y * from.width..][columns.clone()];
        self.pixels[y * self.width + x..][..line.len()].copy_from_slice(line);
        for used in &from.used[from_y] {
            let both = columns.start.max(used.start)..columns.end.min(used.end);
            if !both.is_empty() {
                self.use_columns(
                    y,
                    x + both.start - columns.start..x + both.end - columns.start,
                );
            }
        }
    }

    pub(crate) fn pixel(&self, x: usize, y: usize) -> Pixel {
        self.pixels[y * self.width + x]
    }

    pub(crate) fn put(&mut self, x: usize, y: usize, pixel: Pixel) {
        self.pixels[y * self.width + x] = pixel;
        if pixel != EMPTY {
            self.use_columns(y, x..x + 1);
        }
    }

    /// `columns` of row `y` have something now.
    fn use_columns(&mut self, y: usize, columns: Range<usize>) {
        let parts = [
            columns.start..columns.end.min(self.split),
            columns.start.max(self.split)..columns.end,
        ];
        for (used, columns) in self.used[y].iter_mut().zip(parts) {
            if columns.is_empty() {
                continue;
            }
            *used = if Range::is_empty(used) {
                columns
            } else {
                used.start.min(columns.start)..used.end.max(columns.end)
            };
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
}

impl PartialEq for Layer {
    /// By what they have, not by where they may have something: that depends on what was painted
    /// before.
    fn eq(&self, other: &Layer) -> bool {
        if (self.width, self.used.len()) != (other.width, other.used.len()) {
            return false;
        }
        let mut rows = self.used.iter().zip(&other.used).enumerate();
        rows.all(|(y, (ours, theirs))| {
            let row = y * self.width;
            let both = ours.iter().chain(theirs);
            both.filter(|used| !used.is_empty()).all(|used| {
                let columns = row + used.start..row + used.end;
                self.pixels[columns.clone()] == other.pixels[columns]
            })
        })
    }
}

impl Clone for Layer {
    fn clone(&self) -> Layer {
        let mut layer = Layer::split_at(self.width, self.used.len(), self.split);
        layer.clone_from(self);
        layer
    }

    /// Of one of the same size only what may have something is copied.
    fn clone_from(&mut self, from: &Layer) {
        if (self.width, self.used.len(), self.split) != (from.width, from.used.len(), from.split) {
            *self = Layer::split_at(from.width, from.used.len(), from.split);
        }
        self.clear();
        for (y, used) in from.used.iter().enumerate() {
            for used in used {
                let row = y * self.width;
                let columns = row + used.start..row + used.end;
                self.pixels[columns.clone()].copy_from_slice(&from.pixels[columns]);
            }
        }
        self.used.clone_from(&from.used);
        self.forget_ahead();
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
        layer.columns(0, 2..6).fill([9, 100, 120]);
        let mut table = [0; 256];
        table[9] = 7;
        layer.turn(0, 3..5, &table);
        let entries: Vec<u8> = (0..8).map(|x| layer.pixel(x, 0)[0]).collect();
        assert_eq!(entries, [0, 0, 9, 7, 7, 9, 0, 0]);
        assert_eq!(layer.pixel(3, 0), [7, 100, 120]);
        assert!(layer.has(0, 5..6) && !layer.has(0, 6..8));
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
        layer.used[0][0] = 0..5;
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
        layer.used[0][0] = 0..256;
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
        assert_eq!(layer.lights()[..8], [0, 0, 10, 20, 15, 0, 0, 0]);
        assert_eq!(layer.hides()[..8], [0, 0, 100, 100, 0, 0, 0, 0]);
        assert_eq!(layer.used[0][0], 2..5);
        layer.light((1, 0), &[0; 8], 5);
        assert!(!layer.has(1, 0..8), "no light");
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
            layer.dim((0, 1), &[1, 7, 1, 1], (1, 153), 0..8);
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
        assert_eq!(layer.used[1][0], 3..4);
    }

    /// The status bar at the left of a row and a shadow at its right leave what is between them
    /// empty: laid over all of it, the bar would cost the whole picture's time each frame.
    #[test]
    fn the_two_parts_of_a_row_are_apart() {
        let mut layer = Layer::split_at(12, 1, 4);
        for x in [1, 3, 9] {
            layer.put(x, 0, [5, 50, 50]);
        }
        assert_eq!(layer.used[0], [1..4, 9..10]);
        assert!(!layer.has(0, 4..9) && layer.has(0, 2..5));
        layer.darken((0, 2), &[1; 4], 1, 100);
        assert_eq!(layer.used[0], [1..4, 4..10]);
        layer.cover(0, 0..5);
        assert_eq!(layer.used[0], [0..0, 5..10]);
        let mut same = Layer::split_at(12, 1, 4);
        same.take_row((5, 0), &layer, 0, 5..10);
        same.used[0] = [0..4, 4..12];
        assert!(same == layer && layer == same, "the same pixels");
        same.put(1, 0, [5, 1, 1]);
        assert!(same != layer && layer != same);
        let mut other = Layer::split_at(12, 1, 4);
        other.take_row((2, 0), &layer, 0, 5..10);
        assert_eq!(other.used[0], [2..4, 4..7]);
        assert_eq!(other.pixel(6, 0), [5, 50, 50]);
    }
}
