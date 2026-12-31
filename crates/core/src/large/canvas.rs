//! The larger picture beside a canvas's own: the same operations with the sharp pictures, where
//! the original's puts its own.

use std::ops::Range;
use std::sync::Arc;

use deadrally_gamedata::image::Image;

use super::sides::ROW;
use super::{Made, MenuPictures, TIMES, WHOLE};
use crate::canvas::{HEIGHT, WIDTH};

const LARGE_WIDTH: usize = WIDTH * TIMES;

/// The menus copy whole screens to and fro: so what canvases have alike they share, and one takes a
/// copy when something is drawn on it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Layers {
    pixels: Arc<[u8]>,
    /// What lies under the soft edges, and is the same as the pixels elsewhere. The menus draw
    /// some letters again and again over themselves: mixed with what they left the last time, their
    /// edges would grow hard.
    under: Arc<[u8]>,
}

impl Layers {
    fn of(pixels: Arc<[u8]>) -> Layers {
        Layers {
            under: Arc::clone(&pixels),
            pixels,
        }
    }

    /// The pixels and what is under them, to draw on.
    fn both(&mut self) -> [&mut [u8]; 2] {
        [&mut self.pixels, &mut self.under].map(Arc::make_mut)
    }

    /// Those of `other` in `places` put into the same ones.
    fn copy(&mut self, other: &Layers, places: impl Iterator<Item = Range<usize>>) {
        let [pixels, under] = self.both();
        for place in places {
            pixels[place.clone()].copy_from_slice(&other.pixels[place.clone()]);
            under[place.clone()].copy_from_slice(&other.under[place]);
        }
    }

    fn fill(&mut self, colour: u8, places: impl Iterator<Item = Range<usize>>) {
        let [pixels, under] = self.both();
        for place in places {
            pixels[place.clone()].fill(colour);
            under[place].fill(colour);
        }
    }
}

/// The larger picture of a canvas, and on a wide screen what shows beside it ([`super::sides`]):
/// where something is drawn over a row's end, what goes on past the edge there does with it.
#[derive(Clone, Debug)]
pub(crate) struct Large {
    middle: Layers,
    sides: Option<Layers>,
    pictures: Arc<MenuPictures>,
}

impl PartialEq for Large {
    fn eq(&self, other: &Large) -> bool {
        self.middle.pixels == other.middle.pixels
    }
}

impl Eq for Large {}

/// Pixels side by side of the original's: the column and row of the first in the picture that is
/// drawn, and on the canvas, and how many.
struct Span {
    from: (usize, usize),
    to: (usize, usize),
    count: usize,
}

/// The rows of `width` x `height` pixels drawn at `offset` of a canvas. What runs past the right
/// edge goes on at the start of the next row, and nothing is past the end, as in [`Canvas`].
///
/// [`Canvas`]: crate::canvas::Canvas
fn spans(offset: usize, width: usize, height: usize) -> impl Iterator<Item = Span> {
    (0..height).flat_map(move |row| {
        let start = offset + row * WIDTH;
        let end = (start + width).min(WIDTH * HEIGHT);
        let mut next = start;
        std::iter::from_fn(move || {
            let count = (WIDTH - next % WIDTH).min(end.checked_sub(next)?);
            let span = Span {
                from: (next - start, row),
                to: (next % WIDTH, next / WIDTH),
                count,
            };
            next += count;
            (count > 0).then_some(span)
        })
    })
}

/// Where pixels from (`x`, `y`) on are in a larger picture `width` wide, row by row.
fn rows((x, y): (usize, usize), count: usize, width: usize) -> impl Iterator<Item = Range<usize>> {
    (0..TIMES).map(move |row| {
        let start = (y * TIMES + row) * width + x * TIMES;
        start..start + count * TIMES
    })
}

/// Where the side that begins past the end of a `span` is in the sides' rows, for each side it
/// touches.
fn beside(span: &Span) -> impl Iterator<Item = Range<usize>> + use<> {
    let (x, y) = span.to;
    let left = (x == 0).then_some(0..ROW / 2);
    let right = (x + span.count == WIDTH).then_some(ROW / 2..ROW);
    left.into_iter().chain(right).flat_map(move |side| {
        (y * TIMES..(y + 1) * TIMES).map(move |row| row * ROW + side.start..row * ROW + side.end)
    })
}

/// `picture`'s pixels in `from` laid over those in `to`.
fn lay(
    [all, all_under]: [&mut [u8]; 2],
    to: Range<usize>,
    (picture, from): (&Made, Range<usize>),
    pictures: &MenuPictures,
) {
    let new = &picture.pixels[from.clone()];
    let (pixels, under) = (&mut all[to.clone()], &mut all_under[to]);
    let Some(there) = &picture.there else {
        pixels.copy_from_slice(new);
        under.copy_from_slice(new);
        return;
    };
    let old = pixels.iter_mut().zip(under);
    for ((&new, &there), (pixel, under)) in new.iter().zip(&there[from]).zip(old) {
        match there {
            0 => {}
            WHOLE => (*pixel, *under) = (new, new),
            part => *pixel = pictures.mix(new, *under, part),
        }
    }
}

impl Large {
    /// The larger picture of a canvas that shows `picture`.
    pub(crate) fn of(picture: &Image, pictures: Arc<MenuPictures>) -> Large {
        // One that nothing has been drawn on yet is black, however large.
        let blank = picture.pixels.iter().all(|&pixel| pixel == 0);
        let made = (!blank).then(|| pictures.get(picture, false));
        let black = |width| Arc::from(vec![0; width * HEIGHT * TIMES]);
        let sides = made.as_ref().and_then(|made| made.sides.as_ref());
        let sides = sides.map(|sides| Arc::clone(&sides.pixels));
        let sides = pictures.wide().then(|| sides.unwrap_or_else(|| black(ROW)));
        Large {
            middle: Layers::of(made.map_or_else(|| black(LARGE_WIDTH), |made| made.pixels)),
            sides: sides.map(Layers::of),
            pictures,
        }
    }

    pub(crate) fn pixels(&self) -> &[u8] {
        &self.middle.pixels
    }

    /// What shows beside them on a wide screen.
    pub(crate) fn sides(&self) -> Option<&Arc<[u8]>> {
        self.sides.as_ref().map(|sides| &sides.pixels)
    }

    pub(crate) fn pictures(&self) -> &MenuPictures {
        &self.pictures
    }

    /// `image`'s `lines` drawn with the first at `offset`; `clear` where its colour 0 is.
    pub(crate) fn draw(&mut self, image: &Image, lines: Range<usize>, offset: usize, clear: bool) {
        let pictures = &*self.pictures;
        let picture = pictures.get(image, clear);
        let [all, all_under] = self.middle.both();
        let (width, first) = (image.width as usize, lines.start);
        for span in spans(offset, width, lines.len()) {
            let from = (span.from.0, first + span.from.1);
            let from = rows(from, span.count, width * TIMES);
            for (from, to) in from.zip(rows(span.to, span.count, LARGE_WIDTH)) {
                lay([all, all_under], to, (&picture, from), pictures);
            }
        }
        if let (Some(sides), Some(beside)) = (&mut self.sides, &picture.sides) {
            let [all, all_under] = sides.both();
            let (first, top) = (first * TIMES, offset / WIDTH * TIMES);
            let count = (lines.len() * TIMES).min(HEIGHT * TIMES - top);
            for row in 0..count {
                let [from, to] = [first + row, top + row].map(|row| row * ROW..(row + 1) * ROW);
                lay([all, all_under], to, (beside, from), pictures);
            }
        }
    }

    /// `width` x `height` pixels at `offset` of `picture`, as large as the canvas, put into the
    /// same place.
    pub(crate) fn restore(&mut self, picture: &Image, offset: usize, width: usize, height: usize) {
        let picture = self.pictures.get(picture, false);
        let sides = picture.sides.as_ref();
        let sides = sides.map(|sides| Layers::of(Arc::clone(&sides.pixels)));
        let middle = Layers::of(picture.pixels);
        self.take((&middle, sides.as_ref()), offset, (width, height));
    }

    /// The same from another canvas.
    pub(crate) fn copy_from(&mut self, other: &Large, offset: usize, width: usize, height: usize) {
        let from = (&other.middle, other.sides.as_ref());
        self.take(from, offset, (width, height));
    }

    fn take(
        &mut self,
        (middle, sides): (&Layers, Option<&Layers>),
        offset: usize,
        (width, height): (usize, usize),
    ) {
        let sides = self.sides.as_mut().zip(sides);
        if (offset, width, height) == (0, WIDTH, HEIGHT) {
            self.middle = middle.clone();
            if let Some((to, from)) = sides {
                *to = from.clone();
            }
            return;
        }
        let touched = spans(offset, width, height);
        let touched = touched.flat_map(|span| rows(span.to, span.count, LARGE_WIDTH));
        self.middle.copy(middle, touched);
        if let Some((to, from)) = sides {
            let mut touched = spans(offset, width, height).flat_map(|span| beside(&span));
            // Most of what the menus copy is nowhere near an edge.
            if let Some(first) = touched.next() {
                to.copy(from, std::iter::once(first).chain(touched));
            }
        }
    }

    /// `other`'s pixels where `mask`, placed at `offset`, is not 0.
    pub(crate) fn blit_mask(&mut self, mask: &Image, other: &Large, offset: usize) {
        let Some(cover) = self.pictures.get(mask, true).there else {
            return;
        };
        let width = mask.width as usize;
        let [pixels, under] = self.middle.both();
        for span in spans(offset, width, mask.height as usize) {
            let from = rows(span.from, span.count, width * TIMES);
            for (from, to) in from.zip(rows(span.to, span.count, LARGE_WIDTH)) {
                for (at, &there) in to.zip(&cover[from]) {
                    if there > WHOLE / 2 {
                        pixels[at] = other.middle.pixels[at];
                        under[at] = other.middle.under[at];
                    }
                }
            }
            // A side turns row by row, each with the pixel it goes on from.
            let (x, y) = span.from;
            let last = if span.to.0 == 0 {
                x
            } else {
                x + span.count - 1
            };
            if mask.pixels[y * width + last] != 0
                && let (Some(sides), Some(other)) = (&mut self.sides, &other.sides)
            {
                sides.copy(other, beside(&span));
            }
        }
    }

    pub(crate) fn fill(&mut self, offset: usize, width: usize, height: usize, colour: u8) {
        let filled = || spans(offset, width, height);
        let places = filled().flat_map(|span| rows(span.to, span.count, LARGE_WIDTH));
        self.middle.fill(colour, places);
        if let Some(sides) = self.sides.as_mut().filter(|_| width == WIDTH) {
            sides.fill(colour, filled().flat_map(|span| beside(&span)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::sides::Beside;
    use super::super::tests::{greys, letter};
    use super::*;
    use crate::canvas::{Canvas, at};

    fn canvas() -> Canvas {
        let mut canvas = Canvas::default();
        canvas.sharpen(&Arc::new(MenuPictures::none(&greys())));
        canvas
    }

    /// The larger picture's entry at the first of the places of pixel (`x`, `y`).
    fn shown(canvas: &Canvas, x: usize, y: usize) -> u8 {
        canvas.large().unwrap()[y * TIMES * LARGE_WIDTH + x * TIMES]
    }

    /// "Yes" and "no" are drawn over themselves at each Left and Right: their edges must not get
    /// harder each time, and what was under them must not get lost.
    #[test]
    fn letters_drawn_again_stay_as_they_are() {
        let slope = letter(20, 20, |x, y| x > y);
        let mut canvas = canvas();
        canvas.fill(0, WIDTH, HEIGHT, 200);
        canvas.draw(&slope, at(50, 50), true);
        let once = canvas.large().unwrap().to_vec();
        assert!(once.iter().any(|entry| ![200, 60].contains(entry)), "soft");
        for _ in 0..5 {
            canvas.draw(&slope, at(50, 50), true);
        }
        assert!(canvas.large().unwrap() == once);
    }

    /// Text that runs past the right edge shows at the left of the next row in the original, and
    /// so it does here; and nothing is drawn past the end.
    #[test]
    fn what_runs_past_the_right_edge_goes_on_in_the_next_row() {
        let mut canvas = canvas();
        canvas.draw(&letter(6, 4, |_, _| true), at(637, 10), false);
        let there = [(637, 10), (639, 13), (0, 11), (2, 14)];
        assert!(there.iter().all(|&(x, y)| shown(&canvas, x, y) == 60));
        let beside = [(636, 10), (0, 10), (3, 11), (637, 14)];
        assert!(beside.iter().all(|&(x, y)| shown(&canvas, x, y) == 0));
        canvas.fill(at(639, 479), 5, 5, 3);
        assert_eq!(shown(&canvas, 639, 479), 3);
    }

    /// A screen kept for later must not change with the one drawn on, whose pixels it shares.
    #[test]
    fn a_copy_keeps_its_picture() {
        let mut screen = canvas();
        screen.fill(0, WIDTH, HEIGHT, 9);
        let kept = screen.clone();
        screen.fill(at(5, 5), 10, 10, 60);
        assert_eq!((shown(&kept, 6, 6), shown(&screen, 6, 6)), (9, 60));
        let mut back = kept.clone();
        back.copy_from(&screen, at(5, 5), 4, 4);
        assert_eq!((shown(&back, 8, 8), shown(&back, 9, 9)), (60, 9));
    }

    /// The wipe shows the new screen where its mask is, and the old one beside.
    #[test]
    fn a_mask_lets_the_new_screen_through() {
        let (mut old, mut new) = (canvas(), canvas());
        old.fill(0, WIDTH, HEIGHT, 9);
        new.fill(0, WIDTH, HEIGHT, 60);
        old.blit_mask(&letter(12, 12, |x, _| x < 6), &new, at(100, 100));
        assert_eq!((shown(&old, 102, 105), shown(&old, 109, 105)), (60, 9));
        assert_eq!(shown(&old, 98, 105), 9);
    }

    /// A wide screen's canvas with a background of entry 200, and the line at the foot.
    fn wide() -> (Canvas, Image, Image) {
        let background = letter(WIDTH, HEIGHT, |_, _| true);
        let background = Image {
            pixels: vec![200; background.pixels.len()],
            ..background
        };
        let line = letter(WIDTH, 10, |_, y| (3..6).contains(&y));
        let mut pictures = MenuPictures::none(&greys());
        pictures.wide = true;
        pictures.add_beside(&background, false, 0, Beside::Rays);
        pictures.add_beside(&line, true, 0, Beside::Line);
        let mut canvas = Canvas::default();
        canvas.sharpen(&Arc::new(pictures));
        canvas.copy_all(&background);
        (canvas, background, line)
    }

    /// What shows left and right of row `y`, at the screen's edges and at the old ones.
    fn beside_row(canvas: &Canvas, y: usize) -> [bool; 4] {
        let row = &canvas.sides().unwrap()[y * TIMES * ROW..][..ROW];
        [0, ROW / 2 - 1, ROW / 2, ROW - 1].map(|at| row[at] == 60)
    }

    /// The preview has no lines at its foot and the sign-up does: were they not taken away with
    /// the rest, a piece of them would stay on both sides of it.
    #[test]
    fn what_goes_on_past_an_edge_comes_and_goes_with_what_it_goes_on_from() {
        let (mut screen, background, line) = wide();
        let empty = screen.clone();
        assert_eq!(beside_row(&screen, 304), [false; 4]);
        screen.draw(&line, at(0, 300), true);
        assert_eq!(beside_row(&screen, 304), [true; 4], "to the screen's edges");
        let lined = screen.clone();
        screen.copy_from(&empty, at(100, 290), 400, 30);
        assert_eq!(beside_row(&screen, 304), [true; 4], "nowhere near them");
        screen.copy_from(&empty, at(0, 290), 150, 30);
        assert_eq!(beside_row(&screen, 304), [false, false, true, true]);
        screen.restore(&background, at(0, 290), WIDTH, 30);
        assert_eq!(beside_row(&screen, 304), [false; 4]);
        // The wipe.
        screen.blit_mask(&letter(10, 15, |_, _| true), &lined, at(630, 295));
        assert_eq!(beside_row(&screen, 304), [false, false, true, true]);
        screen.fill(0, WIDTH, HEIGHT, 60);
        assert_eq!(beside_row(&screen, 100), [true; 4]);
    }
}
