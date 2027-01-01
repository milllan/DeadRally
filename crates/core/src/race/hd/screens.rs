//! What shows the HD race's picture other than as it is: wavering, tilted by the intro and at
//! the race's end, turned at its other end, under the pause's box, and behind the help's pages.
//! The original's screens say how far each has got; their pictures are not used, but for the
//! help's pages.

use deadrally_gamedata::image::Palette;

use super::super::buffer::HEIGHT as ORIGINAL_HEIGHT;
use super::super::intro::{self, HUD};
use super::super::pause;
use super::enlarge::Enlarger;
use super::letters::{Ink, SMALL, at};
use super::{HEIGHT, Hd, SCALE, TIMES, pause_box};
use crate::layer::DAY;
use crate::sharp::Source;

/// The effect power-up's waves for a frame, right of column `left` of the original's: each
/// square of 2 of the original's pixels by its corner, in the original's pixels, and how far
/// from there it is pulled, in quarters of them. Between two ticks they go with the status bar's
/// edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::race) struct Waves {
    pub(in crate::race) left: i32,
    pub(in crate::race) squares: Vec<((i32, i32), (i32, i32))>,
}

/// What shows the picture painted, and how, so that it can show another one in its place
/// ([`Hd::set_slick`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Screen {
    /// The picture as it is, or wavering.
    #[default]
    Race,
    Tilted(f64, bool),
    Turned((i32, i32)),
    /// Under the pause's box, whose squares are kept beside it.
    Box,
    /// One of the help's pages, or nothing: none of it shows.
    Other,
}

/// `count` columns from `first` on, each `step` 65536ths further than the one before it, into
/// `columns`.
fn spread(columns: &mut Vec<u32>, count: usize, (first, step): (u32, u32)) {
    /// So many at once, that the compiler sees they do not depend on each other.
    const AT_ONCE: usize = 8;
    let mut next: [u32; AT_ONCE] = std::array::from_fn(|at| step.wrapping_mul(at as u32));
    columns.resize(count.next_multiple_of(AT_ONCE), 0);
    for some in columns.as_chunks_mut::<AT_ONCE>().0 {
        *some = next.map(|at| first.wrapping_add(at >> 16));
        next = next.map(|at| at.wrapping_add(step.wrapping_mul(AT_ONCE as u32)));
    }
    columns.truncate(count);
}

impl Hd {
    /// The picture painted shown wavering.
    pub(super) fn waver(&mut self, waves: &Waves) {
        const SIDE: i32 = 2 * TIMES;
        let left = self.left;
        let slid = left - waves.left * TIMES;
        self.paints();
        self.as_painted = false;
        self.picture.layer.settle();
        self.shown.copy(&self.picture);
        let (width, height) = (self.width as i32, HEIGHT as i32);
        for &((x, y), (dx, dy)) in &waves.squares {
            let (x, y) = (x * TIMES + slid, y * TIMES);
            if x >= width {
                continue;
            }
            let (from_x, from_y) = (x + dx, y + dy);
            let inside =
                from_x >= left && from_x + SIDE <= width && from_y >= 0 && from_y + SIDE <= height;
            // At the right side a square may be cut off as they slide.
            let count = SIDE.min(width - x);
            if inside {
                let from = (from_x as usize, from_y as usize);
                let part = (&self.picture, from, (count as usize, SIDE as usize));
                self.shown.paint_part(part, (x, y));
                continue;
            }
            for row in 0..SIDE {
                let to = (x as usize, (y + row) as usize);
                self.shown.blacken(to, count as usize);
            }
        }
    }

    /// The intro's and the race's end's view of the picture painted, tilted `factor` degrees
    /// from edge-on ([`intro::view_row`]): the status bar's right part in at the left, each row
    /// of the view from further down it and narrowed towards the middle; `from_below` as the
    /// race's end tilts it, about its bottom.
    pub(in crate::race) fn show_tilted(&mut self, factor: f64, from_below: bool) {
        let screen = Screen::Tilted(factor, from_below);
        if self.stands && self.screen == screen {
            // As it holds, and as only its colours change.
            return;
        }
        self.paints();
        (self.screen, self.stands) = (screen, true);
        let bar = HUD * SCALE;
        let bar_shown = ((factor * intro::HUD_PER_DEGREE) as usize * SCALE).min(bar);
        let (row_step, narrowing) = intro::tilt(factor);
        let across = self.width - bar;
        self.as_painted = false;
        self.picture.layer.settle();
        self.shown.layer.begin_as(&self.picture.layer);
        let picture = &self.picture;
        self.helpers.each(self.shown.bands(), |band| {
            let mut columns = Vec::new();
            for y in band.its_rows() {
                band.blacken(y);
                band.take_row((0, y), picture, y, bar - bar_shown..bar);
                let down = if from_below { HEIGHT - 1 - y } else { y };
                let from = (down * row_step.max(0) as usize) >> 8;
                if from >= HEIGHT {
                    continue;
                }
                // Of a row of 256, `narrowing` 256ths of a pixel for each of the original's
                // rows down.
                let narrow =
                    from * narrowing.max(0) as usize * across / (SCALE * intro::VIEW * 256);
                let shown = across - narrow.min(across - 1);
                let from = if from_below { HEIGHT - 1 - from } else { from };
                // 16 bits of fraction: a row is at most 2240 wide.
                let step = ((across << 16) / shown) as u32;
                spread(&mut columns, shown, (bar as u32, step));
                band.take((bar + narrow / 2, y), picture, from, &columns);
            }
        });
        self.light_shown(bar, |x, y| {
            let (x, y) = (x as usize, y as usize);
            let down = if from_below {
                HEIGHT.saturating_sub(1 + y)
            } else {
                y
            };
            let from = (down * row_step.max(0) as usize) >> 8;
            let narrow = from * narrowing.max(0) as usize * across / (SCALE * intro::VIEW * 256);
            let shown = across - narrow.min(across - 1);
            let place = x.checked_sub(bar + narrow / 2)?;
            let is_there = from < HEIGHT && place <= shown;
            let row = if from_below {
                HEIGHT - 1 - from.min(HEIGHT - 1)
            } else {
                from
            };
            is_there.then(|| ((bar + place * across / shown) as i32, row as i32))
        });
    }

    /// The race's other end's view of the picture painted, turned about its top left corner by
    /// the angle whose cosine and sine these are, times 1024 ([`super::outro::Spin`]).
    pub(in crate::race) fn show_turned(&mut self, (cos, sin): (i32, i32)) {
        self.paints();
        self.screen = Screen::Turned((cos, sin));
        self.as_painted = false;
        self.picture.layer.settle();
        self.shown.layer.begin_as(&self.picture.layer);
        let (width, height) = (self.width as i32, HEIGHT as i32);
        let shaded = !self.picture.layer.is_empty();
        let picture = &self.picture;
        self.helpers.each(self.shown.bands(), |band| {
            for down in band.its_rows() {
                band.blacken(down);
                let y_in_band = down - band.top;
                let row = &mut band.pixels[y_in_band * width as usize..][..width as usize];
                let (mut from_x, mut from_y) = (-sin * down as i32, cos * down as i32);
                for (across, pixel) in row.iter_mut().enumerate() {
                    let (x, y) = (from_x >> 10, from_y >> 10);
                    if x >= TIMES && x < width - TIMES && y >= TIMES && y < height - TIMES {
                        *pixel = picture.pixels[(y * width + x) as usize];
                        if shaded {
                            let from = (x as usize, y as usize);
                            let to = (across, y_in_band);
                            band.layer.take(to, &picture.layer, from);
                        }
                    }
                    from_x += cos;
                    from_y += sin;
                }
            }
        });
        self.light_shown(0, |x, y| {
            let place = ((x * cos - y * sin) >> 10, (x * sin + y * cos) >> 10);
            Some(place)
        });
    }

    /// The pause's box with `lines` in it.
    pub(in crate::race) fn open_box(&mut self, lines: &[Vec<u8>]) {
        self.stands = false;
        self.pause_box = pause_box::empty().clone();
        pause_box::write(&mut self.pause_box, &mut self.letters, lines);
    }

    /// The picture painted with the pause's `tiles` over it, each a square of the box at its
    /// column and row in the box, and its place on the screen (16.16).
    pub(in crate::race) fn show_box(&mut self, tiles: &[pause::Shown]) {
        const SIDE: usize = pause::TILE * SCALE;
        if self.stands && self.screen == Screen::Box && self.tiles == tiles {
            // Once all of it has landed.
            return;
        }
        self.paints();
        (self.screen, self.stands) = (Screen::Box, true);
        self.tiles.clear();
        self.tiles.extend_from_slice(tiles);
        self.as_painted = false;
        self.shown.copy(&self.picture);
        self.shown.layer.paint_as(DAY);
        for tile in tiles {
            // To the nearest, as the original: a landed tile is a little off its place.
            let at = |at: i32| ((i64::from(at) * i64::from(TIMES) + 0x8000) >> 16) as i32;
            let from = (tile.column * SCALE, tile.row * SCALE);
            let part = (&self.pause_box, from, (SIDE, SIDE));
            self.shown.paint_part(part, (at(tile.x), at(tile.y)));
        }
    }

    /// The help opens over the picture shown.
    pub(in crate::race) fn open_help(&mut self) {
        if self.moving {
            self.show_between(0.0);
            self.moving = false;
        }
        self.behind = self.screen;
    }

    /// The help shows the screen it opened over again.
    pub(in crate::race) fn show_behind(&mut self) {
        self.show_as(self.behind);
    }

    /// The picture painted shown as `screen` shows it.
    pub(super) fn show_as(&mut self, screen: Screen) {
        match screen {
            Screen::Race => self.show_painted(),
            Screen::Tilted(factor, from_below) => self.show_tilted(factor, from_below),
            Screen::Turned(turn) => self.show_turned(turn),
            Screen::Box => {
                let tiles = std::mem::take(&mut self.tiles);
                self.show_box(&tiles);
            }
            Screen::Other => {}
        }
    }

    /// The help shows a page, the original's as wide as the race, in its own `palette`.
    pub(in crate::race) fn show_page(&mut self, pixels: &[u8], palette: &Palette) {
        self.paints();
        self.screen = Screen::Other;
        self.as_painted = false;
        self.shown.layer.forget_sky();
        self.shown.layer.clear();
        self.shown.pixels = Enlarger::new(palette).whole(Source {
            pixels,
            width: self.width / SCALE,
            height: ORIGINAL_HEIGHT,
            clear: false,
        });
    }

    /// `lines` written on the page shown, each on its row of the original's from column `left`.
    pub(in crate::race) fn write_page(&mut self, lines: &[(usize, Vec<u8>)], left: usize) {
        self.paints();
        for (row, line) in lines {
            let place = at(left as i32, *row as i32);
            let page = &mut self.shown;
            self.letters.write(page, line, place, SMALL, Ink::WHITE);
        }
    }

    /// The screen cleared.
    pub(in crate::race) fn clear(&mut self) {
        self.paints();
        self.screen = Screen::Other;
        self.as_painted = false;
        self.shown.layer.forget_sky();
        self.shown.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::picture::Picture;
    use super::super::tests::{all_of, car, frame, hd, smooth_or_not};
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

    /// While the view stands, tilted or under the box, it is not made again; once the race behind it
    /// is painted anew it is, or a look turned on in a pause would only show after it.
    #[test]
    fn a_view_that_stands_is_made_once() {
        let mut hd = hd(320);
        frame(&mut hd, car((200.0, 150.0), 0.0), |_| {});
        hd.stop();
        hd.open_box(&[]);
        let tilt = |hd: &mut Hd| hd.show_tilted(60.0, false);
        let cover = |hd: &mut Hd| hd.show_box(&[]);
        for show in [tilt, cover] {
            show(&mut hd);
            let first = Arc::clone(hd.painting());
            show(&mut hd);
            assert!(Arc::ptr_eq(&first, hd.painting()), "as it was");
            hd.paint_between(1.0);
            show(&mut hd);
            assert!(!Arc::ptr_eq(&first, hd.painting()), "made anew");
        }
    }

    /// The box in its place shows whole: rounded down, tiles a hair short of their places would
    /// leave cracks between them.
    #[test]
    fn the_landed_box_has_no_cracks() {
        let mut hd = painted();
        hd.open_box(&[b"PAUSED".to_vec()]);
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
        for (y, line) in hd.pause_box.pixels.chunks(204 * 4).enumerate() {
            let row = &hd.shown.pixels[(64 * 4 + y) * 1280..][89 * 4..(89 + 204) * 4];
            assert!(row == line, "row {y}");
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
        hd.left = 64 * TIMES;
        hd.waver(&Waves { left: 64, squares });
        with_it(&hd, "the waves");
        hd.open_help();
        hd.show_page(&[5; 320 * 200], &Palette::BLACK);
        assert!(hd.layer().is_none(), "the page");
        hd.show_behind();
        with_it(&hd, "after the help");
        hd.open_box(&[b"PAUSED".to_vec()]);
        let (column, row) = (0, 0);
        let (x, y) = (10 << 16, 20 << 16);
        hd.show_box(&[pause::Shown { column, row, x, y }]);
        let hides =
            |picture: &Picture, x: usize, y: usize| picture.layer.hides()[y * picture.width + x];
        for (x, y) in (38..58).flat_map(|x| (78..98).map(move |y| (x, y))) {
            let tile = (40..56).contains(&x) && (80..96).contains(&y);
            let there = if tile {
                hides(&hd.pause_box, x - 40, y - 80)
            } else {
                hides(&hd.picture, x, y)
            };
            assert_eq!(hides(&hd.shown, x, y), there, "({x}, {y})");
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
        hd.left = 64 * TIMES;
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

    /// While the status bar slides, in or out, the waves begin at its edge as it is drawn: nothing
    /// of the bar wavers and nothing beside it stands still. Each square here is pulled from 4
    /// pixels to its left, so the first two columns of them are black.
    #[test]
    fn the_waves_go_with_the_sliding_bar_s_edge() {
        for (from, to) in [(56, 60), (64, 62), (2, 0), (0, 4)] {
            let mut hd = smooth_or_not(320, true);
            all_of(&mut hd, 1);
            let slide = |hd: &mut Hd, left: i32| {
                frame(hd, car((200.0, 150.0), 0.0), |hd| hd.next.view.left = left);
            };
            slide(&mut hd, from);
            let columns = (from..320).step_by(2);
            let squares = columns.flat_map(|x| (0..200).step_by(2).map(move |y| (x, y)));
            let squares = squares.map(|at| (at, (-4 * TIMES, 0))).collect();
            hd.show(Some(Waves {
                left: from,
                squares,
            }));
            slide(&mut hd, to);
            for fraction in [0.0, 0.3, 0.7, 1.0] {
                hd.draw_between(fraction);
                let edge = hd.left as u16;
                for y in [0, 333, 799] {
                    for x in 0..edge {
                        assert_eq!(hd.shown.pixel((x, y)), hd.picture.pixel((x, y)));
                    }
                    let beside = (edge..edge + 40).map(|x| hd.shown.pixel((x, y)).0);
                    let black = beside.take_while(|&entry| entry == 0).count();
                    assert_eq!(black, 16, "{from} to {to}, {fraction}");
                }
            }
        }
    }
}
