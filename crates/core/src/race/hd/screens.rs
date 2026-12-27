//! What shows the HD race's picture other than as it is: wavering, tilted by the intro and at
//! the race's end, turned at its other end, under the pause's box, and behind the help's pages.
//! The original's screens say how far each has got; their pictures are not used, but for the
//! help's pages.

use deadrally_gamedata::image::Palette;

use super::super::buffer::HEIGHT as ORIGINAL_HEIGHT;
use super::super::intro::{self, HUD};
use super::super::pause;
use super::enlarge::{Enlarger, Source};
use super::{HEIGHT, Hd, SCALE, TIMES};

/// The effect power-up's waves for a frame, right of column `left` of the original's: each
/// square of 2 of the original's pixels by its corner, in the original's pixels, and how far
/// from there it is pulled, in quarters of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::race) struct Waves {
    pub(in crate::race) left: i32,
    pub(in crate::race) squares: Vec<((i32, i32), (i32, i32))>,
}

impl Hd {
    /// The picture painted shown wavering.
    pub(super) fn waver(&mut self, waves: &Waves) {
        const SIDE: i32 = 2 * TIMES;
        let left = waves.left;
        self.as_painted = false;
        self.shown.copy(&self.picture);
        let (width, height) = (self.width as i32, HEIGHT as i32);
        for &((x, y), (dx, dy)) in &waves.squares {
            let (x, y) = (x * TIMES, y * TIMES);
            let (from_x, from_y) = (x + dx, y + dy);
            let inside = from_x >= left * TIMES
                && from_x + SIDE <= width
                && from_y >= 0
                && from_y + SIDE <= height;
            for row in 0..SIDE {
                let (to, count) = ((x as usize, (y + row) as usize), SIDE.min(width - x));
                self.shown.blacken(to, count as usize);
                if inside {
                    let columns = (from_x..from_x + count).map(|x| x as usize);
                    let row = (from_y + row) as usize;
                    self.shown.take(to, &self.picture, row, columns);
                }
            }
        }
    }

    /// The intro's and the race's end's view of the picture painted, tilted `factor` degrees
    /// from edge-on ([`intro::view_row`]): the status bar's right part in at the left, each row
    /// of the view from further down it and narrowed towards the middle; `from_below` as the
    /// race's end tilts it, about its bottom.
    pub(in crate::race) fn show_tilted(&mut self, factor: f64, from_below: bool) {
        let bar = HUD * SCALE;
        let bar_shown = ((factor * intro::HUD_PER_DEGREE) as usize * SCALE).min(bar);
        let (row_step, narrowing) = intro::tilt(factor);
        let across = self.width - bar;
        self.as_painted = false;
        self.shown.clear();
        for y in 0..HEIGHT {
            let columns = bar - bar_shown..bar;
            self.shown.take((0, y), &self.picture, y, columns);
            let down = if from_below { HEIGHT - 1 - y } else { y };
            let from = (down * row_step.max(0) as usize) >> 8;
            if from >= HEIGHT {
                continue;
            }
            // Of a row of 256, `narrowing` 256ths of a pixel for each of the original's
            // rows down.
            let narrow = from * narrowing.max(0) as usize * across / (SCALE * intro::VIEW * 256);
            let shown = across - narrow.min(across - 1);
            let from = if from_below { HEIGHT - 1 - from } else { from };
            // 16 bits of fraction: a row is at most 2240 wide.
            let step = (across << 16) / shown;
            let columns = (0..shown).map(|x| bar + ((x * step) >> 16));
            let to = (bar + narrow / 2, y);
            self.shown.take(to, &self.picture, from, columns);
        }
    }

    /// The race's other end's view of the picture painted, turned about its top left corner by
    /// the angle whose cosine and sine these are, times 1024 ([`super::outro::Spin`]).
    pub(in crate::race) fn show_turned(&mut self, (cos, sin): (i32, i32)) {
        self.as_painted = false;
        self.shown.clear();
        let (width, height) = (self.width as i32, HEIGHT as i32);
        let shaded = !self.picture.layer.is_empty();
        let rows = self.shown.pixels.chunks_mut(self.width);
        for (down, row) in rows.enumerate() {
            let (mut from_x, mut from_y) = (-sin * down as i32, cos * down as i32);
            for (across, pixel) in row.iter_mut().enumerate() {
                let (x, y) = (from_x >> 10, from_y >> 10);
                if x >= TIMES && x < width - TIMES && y >= TIMES && y < height - TIMES {
                    *pixel = self.picture.pixels[(y * width + x) as usize];
                    if shaded {
                        let from = (x as usize, y as usize);
                        let layer = &mut self.shown.layer;
                        layer.take((across, down), &self.picture.layer, from);
                    }
                }
                from_x += cos;
                from_y += sin;
            }
        }
    }

    /// The pause's box, `pixels` the original's with its text.
    pub(in crate::race) fn open_box(&mut self, pixels: &[u8]) {
        self.pause_box = self.enlarger.whole(Source {
            pixels,
            width: pause::BOX_WIDTH,
            height: pause::BOX_HEIGHT,
            clear: false,
        });
    }

    /// The picture painted with the pause's `tiles` over it, each a square of the box at its
    /// column and row in the box, and its place on the screen (16.16).
    pub(in crate::race) fn show_box(&mut self, tiles: &[pause::Shown]) {
        const SIDE: usize = pause::TILE * SCALE;
        const WIDTH: usize = pause::BOX_WIDTH * SCALE;
        self.as_painted = false;
        self.shown.copy(&self.picture);
        for tile in tiles {
            let mut square = [0; SIDE * SIDE];
            for (y, line) in square.chunks_mut(SIDE).enumerate() {
                let from = (tile.row * SCALE + y) * WIDTH + tile.column * SCALE;
                line.copy_from_slice(&self.pause_box[from..from + SIDE]);
            }
            // To the nearest, as the original: a landed tile is a little off its place.
            let at = |at: i32| ((i64::from(at) * i64::from(TIMES) + 0x8000) >> 16) as i32;
            let place = (at(tile.x), at(tile.y));
            self.shown.paint((&square, SIDE), place, false);
        }
    }

    /// The help opens over the picture shown.
    pub(in crate::race) fn open_help(&mut self) {
        if self.moving {
            self.show_between(0.0);
            self.moving = false;
        }
        let shown = if self.as_painted {
            &self.picture
        } else {
            &self.shown
        };
        self.behind.copy(shown);
    }

    /// The help shows the screen it opened over again.
    pub(in crate::race) fn show_behind(&mut self) {
        self.as_painted = false;
        self.shown.copy(&self.behind);
    }

    /// The help shows a page, the original's as wide as the race, in its own `palette`.
    pub(in crate::race) fn show_page(&mut self, pixels: &[u8], palette: &Palette) {
        self.as_painted = false;
        self.shown.layer.clear();
        self.shown.pixels = Enlarger::new(palette).whole(Source {
            pixels,
            width: self.width / SCALE,
            height: ORIGINAL_HEIGHT,
            clear: false,
        });
    }

    /// The screen cleared.
    pub(in crate::race) fn clear(&mut self) {
        self.as_painted = false;
        self.shown.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::hd;
    use super::*;

    /// The race's picture painted, each pixel by its place.
    fn painted() -> Hd {
        let mut hd = hd(320);
        for (at, pixel) in hd.picture.pixels.iter_mut().enumerate() {
            *pixel = (at % 1280 % 101 + at / 1280 % 97) as u8 + 1;
        }
        hd
    }

    /// The intro ends, and the race's end starts, on the race's picture as it is: a view a
    /// little off it would jump as the race starts.
    #[test]
    fn the_whole_view_upright_is_the_picture() {
        for from_below in [false, true] {
            let mut hd = painted();
            hd.show_tilted(90.0, from_below);
            assert!(hd.shown == hd.picture, "from below: {from_below}");
        }
    }

    /// Half way up the view narrows downwards from its whole top row, black under and beside
    /// it; at the race's end upwards from its bottom one. The status bar is half in.
    #[test]
    fn a_tilted_view_narrows_away_from_its_near_edge() {
        let mut hd = painted();
        hd.show_tilted(45.0, false);
        let width = |hd: &Hd, y: usize| {
            let row = &hd.shown.pixels[y * 1280 + 256..(y + 1) * 1280];
            row.iter().filter(|&&pixel| pixel != 0).count()
        };
        assert_eq!(width(&hd, 0), 1024);
        let rows = [100, 300, 500].map(|y| width(&hd, y));
        assert!(rows.is_sorted_by(|a, b| a > b), "{rows:?}");
        assert_eq!(width(&hd, 700), 0);
        assert_eq!(
            (hd.shown.pixels[127], hd.shown.pixels[128]),
            (hd.picture.pixels[255], 0)
        );
        hd.show_tilted(45.0, true);
        assert_eq!((width(&hd, 799), width(&hd, 100)), (1024, 0));
    }

    /// The box in its place shows whole: rounded down, tiles a hair short of their places would
    /// leave cracks between them.
    #[test]
    fn the_landed_box_has_no_cracks() {
        let mut hd = painted();
        hd.open_box(&vec![200; pause::BOX_WIDTH * pause::BOX_HEIGHT]);
        let tiles: Vec<pause::Shown> = (0..pause::BOX_WIDTH / 4)
            .flat_map(|x| (0..pause::BOX_HEIGHT / 4).map(move |y| (4 * x, 4 * y)))
            .map(|(column, row)| pause::Shown {
                column,
                row,
                x: ((89 + column as i32) << 16) - 60 + column as i32 % 100,
                y: ((64 + row as i32) << 16) - 60 + row as i32 % 100,
            })
            .collect();
        hd.show_box(&tiles);
        for y in 64 * 4..(64 + 76) * 4 {
            let row = &hd.shown.pixels[y * 1280..][89 * 4..(89 + 204) * 4];
            assert!(row.iter().all(|&pixel| pixel == 200), "row {y}");
        }
        assert_eq!(
            hd.shown.pixels[..64 * 4 * 1280],
            hd.picture.pixels[..64 * 4 * 1280]
        );
    }

    /// The help gives back the screen it opened over.
    #[test]
    fn the_help_gives_the_race_s_screen_back() {
        let mut hd = painted();
        hd.open_help();
        hd.show_page(&[5; 320 * 200], &Palette::BLACK);
        assert!(hd.shown.pixels.iter().all(|&pixel| pixel == 5));
        hd.show_behind();
        assert!(hd.shown == hd.picture);
        assert!(hd.shown().2 == hd.picture.pixels);
    }

    /// Every one of these screens moves the true colours as it moves the picture under them, and
    /// nothing opaque leaves any: a shadow beside its car, or over the pause's box or the help's
    /// page, would show at once.
    #[test]
    fn the_true_colours_go_with_the_picture() {
        let mut hd = painted();
        for (y, row) in hd.picture.pixels.chunks(1280).enumerate() {
            for (x, &pixel) in row.iter().enumerate() {
                hd.picture.layer.darken((y, x), &[1], 1, pixel);
            }
        }
        let with_it = |hd: &Hd, screen: &str| {
            assert!(hd.shown.layer.hides() == hd.shown.pixels, "{screen}");
        };
        hd.show_tilted(45.0, false);
        with_it(&hd, "the intro");
        hd.show_tilted(30.0, true);
        with_it(&hd, "the race's end");
        hd.show_turned((900, 200));
        with_it(&hd, "its other end");
        let squares = vec![((102, 50), (3, -5)), ((64, 0), (0, -1))];
        hd.waver(&Waves { left: 64, squares });
        with_it(&hd, "the waves");
        hd.open_help();
        hd.show_page(&[5; 320 * 200], &Palette::BLACK);
        assert!(hd.layer().is_none(), "the page");
        hd.show_behind();
        with_it(&hd, "after the help");
        hd.open_box(&vec![200; pause::BOX_WIDTH * pause::BOX_HEIGHT]);
        let (column, row) = (0, 0);
        let (x, y) = (10 << 16, 20 << 16);
        hd.show_box(&[pause::Shown { column, row, x, y }]);
        let hides = hd.shown.layer.hides();
        for (at, (&hides, &pixel)) in hides.iter().zip(&hd.shown.pixels).enumerate() {
            assert_eq!(hides, if pixel == 200 { 0 } else { pixel }, "{at}");
        }
        hd.clear();
        assert!(hd.layer().is_none(), "the screen cleared");
    }

    /// While the effect power-up lasts, still waves show the picture as it is, a square pulled
    /// from outside is black, and nothing left of the view moves.
    #[test]
    fn the_wavering_view_pulls_its_squares_from_the_picture() {
        let mut hd = painted();
        let squares = vec![
            ((100, 50), (0, 0)),
            ((102, 50), (3, -5)),
            ((64, 0), (0, -1)),
        ];
        hd.waver(&Waves { left: 64, squares });
        let at = |picture: &[u8], x: usize, y: usize| picture[y * 1280 + x];
        assert_eq!(
            at(&hd.shown.pixels, 401, 201),
            at(&hd.picture.pixels, 401, 201)
        );
        assert_eq!(
            at(&hd.shown.pixels, 409, 201),
            at(&hd.picture.pixels, 412, 196)
        );
        assert_eq!(at(&hd.shown.pixels, 257, 1), 0);
        assert_eq!(at(&hd.shown.pixels, 255, 1), at(&hd.picture.pixels, 255, 1));
    }
}
