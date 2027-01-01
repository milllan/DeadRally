//! The layer laid over the picture's colours.

use std::ops::Range;

use super::dark::Dark;
use super::under::look_up;
use super::used::BLOCK as AT_ONCE;
use super::{EMPTY, Layer, Pixel, ROWS};

/// Lays `from` over `to`, as many pixels in red, green, blue and alpha. Looked up first and then
/// blended all alike, so that the compiler does many at once; and none of the sums is past its
/// bits, whose checks would keep it from that.
fn blend(to: &mut [[u8; 4]; AT_ONCE], from: &[Pixel; AT_ONCE], colours: &[[u8; 4]; 256]) {
    if *from == [EMPTY; AT_ONCE] {
        return;
    }
    let (mut lights, mut hidden) = ([[0; 4]; AT_ONCE], [[0; 4]; AT_ONCE]);
    let mut differ = 0;
    let pixels = lights.iter_mut().zip(&mut hidden).zip(from);
    for ((lights, hidden), &[colour, light, hides]) in pixels {
        *lights = colours[usize::from(colour)];
        *hidden = u32::from(hides).wrapping_mul(0x0101_0101).to_ne_bytes();
        differ |= light ^ hides;
    }
    // By 255, rounded to the nearest: exactly the picture where it hides nothing.
    let part = |of: u8, by: u8| {
        let part = u16::from(of).wrapping_mul(by.into()).wrapping_add(128);
        (part.wrapping_add(part >> 8) >> 8) as u8
    };
    let lights = lights.as_flattened();
    let channels = to.as_flattened_mut().iter_mut().zip(lights);
    if differ == 0 {
        // An edge or a shade between two colours: as much of the one as is hidden of the other.
        for ((to, &light), &hides) in channels.zip(hidden.as_flattened()) {
            *to = part(*to, !hides).wrapping_add(part(light, hides));
        }
        return;
    }
    // A shadow, or a light of its own. Nothing of the alpha is hidden, nor anything added to it.
    let mut added = [[0; 4]; AT_ONCE];
    for ((hidden, added), &[_, light, hides]) in hidden.iter_mut().zip(&mut added).zip(from) {
        *hidden = [hides, hides, hides, 0];
        *added = [light, light, light, 0];
    }
    let of_each = hidden.as_flattened().iter().zip(added.as_flattened());
    for ((to, &light), (&hides, &adds)) in channels.zip(of_each) {
        *to = part(*to, !hides).saturating_add(part(light, adds));
    }
}

/// The same for a block that may be cut at the picture's side.
fn lay(to: &mut [[u8; 4]], from: &[Pixel], colours: &[[u8; 4]; 256]) {
    if let (Ok(to), Ok(from)) = ((&mut *to).try_into(), from.try_into()) {
        blend(to, from, colours);
        return;
    }
    let (mut under, mut over) = ([[0; 4]; AT_ONCE], [EMPTY; AT_ONCE]);
    under[..to.len()].copy_from_slice(to);
    over[..from.len()].copy_from_slice(from);
    blend(&mut under, &over, colours);
    to.copy_from_slice(&under[..to.len()]);
}

/// The colours of the rows' left parts worked out ahead: the status bar stays the same from
/// frame to frame but for a few rows, and to blend all of it each time takes as long as to paint
/// the track. They count only for the picture and the palette they were worked out for.
#[derive(Debug)]
pub(super) struct Ahead {
    rgba: Vec<[u8; 4]>,
    palette: [[u8; 3]; 256],
    /// Whether they are the picture's as it is now.
    good: bool,
}

impl Ahead {
    pub(super) const NOTHING: Ahead = Ahead {
        rgba: Vec::new(),
        palette: [[0; 3]; 256],
        good: false,
    };
}

impl Layer {
    /// Lays its row `y` over `rgba`, a picture's in 8-bit red, green, blue and alpha, whose
    /// palette is `colours`; only the right part without `left`.
    pub(crate) fn lay_over(
        &self,
        y: usize,
        rgba: &mut [[u8; 4]],
        colours: &[[u8; 4]; 256],
        left: bool,
    ) {
        let first = if left { 0 } else { self.split };
        self.lay_part(y, rgba, colours, first..self.width);
    }

    fn lay_part(
        &self,
        y: usize,
        rgba: &mut [[u8; 4]],
        colours: &[[u8; 4]; 256],
        columns: Range<usize>,
    ) {
        for (x, from) in self.parts(y, columns) {
            lay(&mut rgba[x..x + from.len()], from, colours);
        }
    }

    /// What its picture, whose palette is `colours`, is turned into colours with in the air it is
    /// seen in; none by day.
    pub(crate) fn dark(&self, colours: &[[u8; 4]; 256]) -> Option<Dark<'_>> {
        self.sky.as_ref().map(|sky| Dark::new(self, sky, colours))
    }

    /// The colours of its picture's row `y`, `pixels`, in the air it is seen in, with the layer over
    /// it: all but the columns up to `left`, which are there.
    pub(crate) fn write_dark(
        &self,
        (y, left): (usize, usize),
        rgba: &mut [[u8; 4]],
        pixels: &[u8],
        dark: &mut Dark,
    ) {
        dark.write_row((y, left), rgba, |rgba, columns, colours| {
            let end = columns.end;
            self.write_row(
                (y, columns.start),
                &mut rgba[..end],
                &pixels[..end],
                colours,
            );
            self.lay_part(y, rgba, colours, columns);
        });
    }

    /// The colours of its picture's row `y` from column `first` on, whose entries are `pixels` and
    /// whose palette is `colours`, as it is laid over: with the light and shade that are under it.
    #[inline]
    pub(crate) fn write_row(
        &self,
        (y, first): (usize, usize),
        rgba: &mut [[u8; 4]],
        pixels: &[u8],
        colours: &[[u8; 4]; 256],
    ) {
        let (strip, y) = self.at(y);
        let under = strip.under.as_deref();
        if !under.is_some_and(|under| under.write_shaded((y, first), rgba, pixels, colours)) {
            look_up(&mut rgba[first..], &pixels[first..], colours);
        }
        if let Some(under) = under {
            under.light((y, first), rgba, colours);
        }
    }

    /// The left parts' colours, worked out ahead for `palette`, if they are.
    pub(crate) fn ahead(&self, palette: &[[u8; 3]; 256]) -> Option<(usize, &[[u8; 4]])> {
        let ahead = &self.ahead;
        (ahead.good && ahead.palette == *palette).then_some((self.split, ahead.rgba.as_slice()))
    }

    /// The picture is painted anew: what was worked out ahead is not its colours.
    pub(crate) fn forget_ahead(&mut self) {
        self.ahead.good = false;
    }

    /// Takes what was worked out ahead for `other`, if anything, whose picture has the same left
    /// part but for the rows that are told to have changed next.
    pub(crate) fn take_ahead(&mut self, other: &mut Layer) {
        if !other.ahead.rgba.is_empty() {
            self.ahead = std::mem::replace(&mut other.ahead, Ahead::NOTHING);
            self.forget_ahead();
        }
    }

    /// Works the left parts' colours out ahead for `palette`, the picture's entries being
    /// `pixels`: of the rows `changed` since the last time, or of all when the palette is not
    /// that time's. While it fades, they are not worth it.
    pub(crate) fn work_ahead(
        &mut self,
        pixels: &[u8],
        palette: &[[u8; 3]; 256],
        changed: &[Range<usize>],
    ) {
        if self.ahead.palette != *palette {
            self.ahead.palette = *palette;
            self.ahead.rgba.clear();
            return;
        }
        let colours = crate::frame::colours(palette);
        let all = 0..self.height;
        let changed = if self.ahead.rgba.is_empty() {
            self.ahead.rgba.resize(self.split * all.len(), [0; 4]);
            std::slice::from_ref(&all)
        } else {
            changed
        };
        for y in changed.iter().cloned().flatten() {
            let row = &mut self.ahead.rgba[y * self.split..][..self.split];
            for (to, &index) in row.iter_mut().zip(&pixels[y * self.width..]) {
                *to = colours[usize::from(index)];
            }
            let strip = &self.strips[y / ROWS];
            for (x, from) in strip.blocks.parts(y % ROWS, 0..self.split) {
                lay(&mut row[x..x + from.len()], from, &colours);
            }
        }
        self.ahead.good = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 100;

    fn palette(blue: u8) -> [[u8; 3]; 256] {
        std::array::from_fn(|at| [at as u8 / 4, 63 - at as u8 / 4, blue])
    }

    /// The picture's colours with what was worked out ahead, if it counts, and without.
    fn both(layer: &Layer, pixels: &[u8], palette: &[[u8; 3]; 256]) -> [Vec<u8>; 2] {
        let frame = |layer| {
            let frame = crate::Frame {
                width: WIDTH as u32,
                height: 3,
                pixels,
                palette,
                aspect: (4, 3),
                layer: Some(layer),
                painting: None,
                film: None,
                sides: None,
            };
            let mut rgba = vec![0; pixels.len() * 4];
            frame.write_rgba(&mut rgba);
            rgba
        };
        [frame(layer), frame(&layer.clone())]
    }

    /// Worked out ahead or not, the colours are the same: of a picture that has changed since,
    /// or in a palette that has moved on, the ones from before do not count.
    #[test]
    fn what_was_worked_out_ahead_is_what_the_picture_has() {
        let mut layer = Layer::split_at(WIDTH, 3, 64);
        let mut pixels: Vec<u8> = (0..WIDTH * 3).map(|at| (at % 251) as u8).collect();
        for x in (0..WIDTH).filter(|x| x % 3 > 0) {
            layer.put(x, 1, [x as u8, 100, 100]);
            layer.put(x, 2, [9, x as u8, 200]);
        }
        let (now, later) = (palette(1), palette(2));
        for _ in 0..2 {
            layer.work_ahead(&pixels, &now, &[]);
        }
        assert!(layer.ahead(&now).is_some() && layer.ahead(&later).is_none());
        for palette in [&now, &later] {
            let [ahead, without] = both(&layer, &pixels, palette);
            assert!(ahead == without);
        }
        layer.forget_ahead();
        pixels[WIDTH + 5] = 77;
        layer.put(6, 1, [3, 50, 50]);
        let [ahead, without] = both(&layer, &pixels, &now);
        assert!(ahead == without, "forgotten");
        layer.work_ahead(&pixels, &now, std::slice::from_ref(&(1..2)));
        assert!(layer.ahead(&now).is_some());
        let [ahead, without] = both(&layer, &pixels, &now);
        assert!(ahead == without, "one row again");
    }
}
