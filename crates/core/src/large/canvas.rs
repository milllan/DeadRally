//! The larger picture beside a canvas's own: the same operations with the sharp pictures, where
//! the original's puts its own.

use std::ops::Range;
use std::sync::Arc;

use deadrally_gamedata::image::Image;

use super::{MenuPictures, TIMES, WHOLE};
use crate::canvas::{HEIGHT, WIDTH};

const LARGE_WIDTH: usize = WIDTH * TIMES;

/// The menus copy whole screens to and fro: so what canvases have alike they share, and one takes a
/// copy when something is drawn on it.
#[derive(Clone, Debug)]
pub(crate) struct Large {
    pixels: Arc<[u8]>,
    /// What lies under the soft edges, and is the same as the pixels elsewhere. The menus draw
    /// some letters again and again over themselves: mixed with what they left the last time, their
    /// edges would grow hard.
    under: Arc<[u8]>,
    pictures: Arc<MenuPictures>,
}

impl PartialEq for Large {
    fn eq(&self, other: &Large) -> bool {
        self.pixels == other.pixels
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

impl Large {
    /// The larger picture of a canvas that shows `picture`.
    pub(crate) fn of(picture: &Image, pictures: Arc<MenuPictures>) -> Large {
        // One that nothing has been drawn on yet is black, however large.
        let pixels = if picture.pixels.iter().all(|&pixel| pixel == 0) {
            vec![0; LARGE_WIDTH * HEIGHT * TIMES].into()
        } else {
            pictures.get(picture, false).pixels
        };
        Large {
            under: Arc::clone(&pixels),
            pixels,
            pictures,
        }
    }

    pub(crate) fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub(crate) fn pictures(&self) -> &MenuPictures {
        &self.pictures
    }

    /// The pixels and what is under them, to draw on.
    fn both(&mut self) -> [&mut [u8]; 2] {
        [&mut self.pixels, &mut self.under].map(Arc::make_mut)
    }

    /// `image`'s `lines` drawn with the first at `offset`; `clear` where its colour 0 is.
    pub(crate) fn draw(&mut self, image: &Image, lines: Range<usize>, offset: usize, clear: bool) {
        let pictures = Arc::clone(&self.pictures);
        let picture = pictures.get(image, clear);
        let [all, all_under] = self.both();
        let (width, first) = (image.width as usize, lines.start);
        for span in spans(offset, width, lines.len()) {
            let from = (span.from.0, first + span.from.1);
            let from = rows(from, span.count, width * TIMES);
            for (from, to) in from.zip(rows(span.to, span.count, LARGE_WIDTH)) {
                let new = &picture.pixels[from.clone()];
                let (pixels, under) = (&mut all[to.clone()], &mut all_under[to]);
                let Some(there) = &picture.there else {
                    pixels.copy_from_slice(new);
                    under.copy_from_slice(new);
                    continue;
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
        }
    }

    /// `width` x `height` pixels at `offset` of `picture`, as large as the canvas, put into the
    /// same place.
    pub(crate) fn restore(&mut self, picture: &Image, offset: usize, width: usize, height: usize) {
        let picture = self.pictures.get(picture, false);
        self.take([&picture.pixels; 2], offset, width, height);
    }

    /// The same from another canvas.
    pub(crate) fn copy_from(&mut self, other: &Large, offset: usize, width: usize, height: usize) {
        self.take([&other.pixels, &other.under], offset, width, height);
    }

    fn take(&mut self, from: [&Arc<[u8]>; 2], offset: usize, width: usize, height: usize) {
        if (offset, width, height) == (0, WIDTH, HEIGHT) {
            [self.pixels, self.under] = from.map(Arc::clone);
            return;
        }
        let [pixels, under] = self.both();
        for span in spans(offset, width, height) {
            for row in rows(span.to, span.count, LARGE_WIDTH) {
                pixels[row.clone()].copy_from_slice(&from[0][row.clone()]);
                under[row.clone()].copy_from_slice(&from[1][row]);
            }
        }
    }

    /// `other`'s pixels where `mask`, placed at `offset`, is not 0.
    pub(crate) fn blit_mask(&mut self, mask: &Image, other: &Large, offset: usize) {
        let Some(cover) = self.pictures.get(mask, true).there else {
            return;
        };
        let width = mask.width as usize;
        let [pixels, under] = self.both();
        for span in spans(offset, width, mask.height as usize) {
            let from = rows(span.from, span.count, width * TIMES);
            for (from, to) in from.zip(rows(span.to, span.count, LARGE_WIDTH)) {
                for (at, &there) in to.zip(&cover[from]) {
                    if there > WHOLE / 2 {
                        pixels[at] = other.pixels[at];
                        under[at] = other.under[at];
                    }
                }
            }
        }
    }

    pub(crate) fn fill(&mut self, offset: usize, width: usize, height: usize, colour: u8) {
        let [pixels, under] = self.both();
        for span in spans(offset, width, height) {
            for row in rows(span.to, span.count, LARGE_WIDTH) {
                pixels[row.clone()].fill(colour);
                under[row].fill(colour);
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
}
