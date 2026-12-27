//! The HD race (DeadRally's, off unless asked for): the race's picture at 4 times the
//! original's size each way, painted beside the original's from the same state. Each layer
//! paints the original's picture as ever, then this one if there is one ([`super::buffer::Buffer`]
//! holds both), so what the original's drawing moves on (the fires' pictures, the puffs'
//! ages) moves on once, and nothing the race computes comes from here.
//!
//! Places on the track are in quarters of the original's pixels, this picture's own: the
//! camera, the cars and all else are rounded to them once, before they are taken from each
//! other, so nothing shakes against the track. The pictures are the original's enlarged
//! ([`enlarge`]), or the player's own for the cars, and the buildings the original's geometry
//! drawn at this size ([`scene`]).
//! [`screens`] has what shows it another way: the intro, the race's ends, the pause, the help.

mod enlarge;
mod raster;
mod scene;
mod screens;

use deadrally_gamedata::image::{Image, Palette};
use deadrally_gamedata::race::Scene;

use super::buffer::{Buffer, HEIGHT as ORIGINAL_HEIGHT, Layout};
use super::intro::HUD;
use super::raster::ftol;

use self::enlarge::{Enlarger, Kept, Source};
use self::raster::{Point, Target};

/// How many times as wide and as high as the original's the HD picture is.
pub(crate) const SCALE: usize = 4;
const TIMES: i32 = SCALE as i32;
const HEIGHT: usize = ORIGINAL_HEIGHT * SCALE;
/// The small board's rows.
const SMALL_BOARD: usize = 32;

/// The files of small pictures the race's layers draw from, each picture enlarged when it
/// first shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sheet {
    Cars,
    Pedestrians,
    Splats(usize),
    Smoke,
    Fire,
    Mine,
    Blast,
    PowerUps,
    Flashes(usize),
    Sparks,
    Flames(usize),
    Font,
    Lights,
    Flag,
}

/// How many there are, [`Sheet::index`]'s end.
const SHEETS: usize = 21;

impl Sheet {
    fn index(self) -> usize {
        match self {
            Sheet::Cars => 0,
            Sheet::Pedestrians => 1,
            Sheet::Splats(kind) => 2 + kind.min(1),
            Sheet::Smoke => 4,
            Sheet::Fire => 5,
            Sheet::Mine => 6,
            Sheet::Blast => 7,
            Sheet::PowerUps => 8,
            Sheet::Flashes(kind) => 9 + kind.min(5),
            Sheet::Sparks => 15,
            Sheet::Flames(which) => 16 + which.min(1),
            Sheet::Font => 18,
            Sheet::Lights => 19,
            Sheet::Flag => 20,
        }
    }

    /// Its pictures' width and height in the original.
    fn size(self) -> (usize, usize) {
        match self {
            Sheet::Cars => (40, 40),
            Sheet::Smoke | Sheet::Mine | Sheet::Flashes(_) | Sheet::Sparks => (8, 8),
            Sheet::Font => (6, 6),
            Sheet::Lights | Sheet::Flag => (80, 60),
            _ => (16, 16),
        }
    }

    /// Half its pictures' width in the HD picture.
    pub(super) fn half_in_hd(self) -> i32 {
        (self.size().0 * SCALE / 2) as i32
    }

    /// Whether its 0 bytes are clear: the lights and the flag are drawn whole.
    fn clear(self) -> bool {
        !matches!(self, Sheet::Lights | Sheet::Flag)
    }
}

/// A place in quarters of the original's pixels, rounded down as [`ftol`] rounds the
/// original's down to whole ones.
fn quarters(at: f64) -> i32 {
    ftol((at * f64::from(TIMES)).floor())
}

/// `picture` (its 0 bytes left out when `clear`) with its top left at (`x`, `y`) of `to`, rows
/// of `stride`; what falls outside is left out.
fn paint(
    to: &mut [u8],
    stride: usize,
    (picture, width): (&[u8], usize),
    (x, y): (i32, i32),
    clear: bool,
) {
    let skipped = usize::try_from(-i64::from(x)).unwrap_or(0).min(width);
    let left = usize::try_from(x).unwrap_or(0).min(stride);
    let shown = (width - skipped).min(stride - left);
    let above = usize::try_from(-i64::from(y)).unwrap_or(0);
    let top = usize::try_from(y).unwrap_or(0);
    let rows = to.chunks_mut(stride).skip(top);
    for (row, line) in rows.zip(picture.chunks(width).skip(above)) {
        let row = &mut row[left..left + shown];
        let line = &line[skipped..skipped + shown];
        if clear {
            for (pixel, &new) in row.iter_mut().zip(line) {
                // Written either way, so that the compiler does many at once.
                *pixel = if new == 0 { *pixel } else { new };
            }
        } else {
            row.copy_from_slice(line);
        }
    }
}

/// The HD picture and what it is painted from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hd {
    /// Its columns.
    width: usize,
    /// The picture being painted, and the one shown (the original's buffer and its screen).
    picture: Vec<u8>,
    shown: Vec<u8>,
    enlarger: Enlarger,
    /// The track's picture, with the skid marks, the mines and the craters painted in.
    ground: Vec<u8>,
    ground_width: usize,
    /// The view's corner on the track, and the picture's column the view starts at.
    camera: (i32, i32),
    left: i32,
    /// The view's lead ahead of the player's car in the original's pixels, unrounded.
    lead: [f64; 2],
    /// The enlarged pictures of the sheets, or the player's own; an empty one has not shown yet.
    sheets: Vec<Vec<Vec<u8>>>,
    /// The scene's pictures.
    stuck_on: Vec<Vec<u8>>,
    status_bar: Kept,
    small_board: Kept,
    /// Where the small board is drawn to tell what of it is clear.
    scratch: [Buffer; 2],
    /// The screen the help came over, and the pause's box.
    behind: Vec<u8>,
    pause_box: Vec<u8>,
}

impl Hd {
    /// The HD picture for a race `width` of the original's columns wide on the track whose
    /// picture is `track`, before anything is painted into it, and whose scene is `scene`, in
    /// the race's `palette`.
    pub(super) fn new(width: usize, track: &Image, scene: &Scene, palette: &Palette) -> Hd {
        let enlarger = Enlarger::new(palette);
        let ground = enlarger.whole(Source {
            pixels: &track.pixels,
            width: track.width as usize,
            height: track.height as usize,
            clear: false,
        });
        let stuck_on = scene
            .textures
            .iter()
            .map(|picture| {
                let size = |side: i32| usize::try_from(side).unwrap_or(0);
                let (width, height) = (size(picture.width), size(picture.height));
                if width * height == 0 {
                    return Vec::new();
                }
                enlarger.whole(Source {
                    pixels: scene.pixels.get(size(picture.offset)..).unwrap_or(&[]),
                    width,
                    height,
                    clear: true,
                })
            })
            .collect();
        let width = width * SCALE;
        Hd {
            width,
            picture: vec![0; width * HEIGHT],
            shown: vec![0; width * HEIGHT],
            enlarger,
            ground,
            ground_width: track.width as usize * SCALE,
            camera: (0, 0),
            left: 0,
            lead: [0.0; 2],
            sheets: vec![Vec::new(); SHEETS],
            stuck_on,
            status_bar: Kept::new(HUD, ORIGINAL_HEIGHT, false),
            small_board: Kept::new(HUD, SMALL_BOARD, true),
            scratch: [Buffer::default(), Buffer::default()],
            behind: Vec::new(),
            pause_box: Vec::new(),
        }
    }

    /// Takes the player's own pictures of the cars, driver after driver, in the place of the
    /// original's enlarged; an empty one leaves the original's.
    pub(super) fn set_cars(&mut self, pictures: Vec<Vec<u8>>) {
        self.sheets[Sheet::Cars.index()] = pictures;
    }

    /// Its columns and rows, and the picture shown.
    pub(super) fn shown(&self) -> (usize, usize, &[u8]) {
        (self.width, HEIGHT, &self.shown)
    }

    /// The camera for this frame over the car at `car`, the view `width` of the original's
    /// pixels wide from column `left`: as the original's (`recalculateCircuitImageOffset`
    /// 0x40D560), but nothing is rounded before the end. The lead goes towards `target` in the
    /// original's `steps`.
    pub(super) fn move_view(
        &mut self,
        car: (f32, f32),
        target: [f64; 2],
        steps: i32,
        (left, width): (i32, i32),
    ) {
        if steps > 0 {
            for (at, target) in self.lead.iter_mut().zip(target) {
                *at += (target - *at) / f64::from(steps);
            }
        }
        let size = (
            self.ground_width as i32,
            (self.ground.len() / self.ground_width) as i32,
        );
        let corner = |car: f32, lead: f64, half: i32, most: i32| {
            (quarters(f64::from(car)) - half * TIMES + quarters(lead)).clamp(0, most.max(0))
        };
        self.left = left * TIMES;
        self.camera = (
            corner(car.0, self.lead[0], width >> 1, size.0 - width * TIMES),
            corner(
                car.1,
                self.lead[1],
                ORIGINAL_HEIGHT as i32 / 2,
                size.1 - HEIGHT as i32,
            ),
        );
    }

    /// Where a place on the track, in the original's pixels, is in the picture.
    pub(super) fn place(&self, (x, y): (f32, f32)) -> (i32, i32) {
        (
            quarters(f64::from(x)) - self.camera.0 + self.left,
            quarters(f64::from(y)) - self.camera.1,
        )
    }

    /// The same for a whole pixel of the original's.
    pub(super) fn pixel(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (
            x * TIMES - self.camera.0 + self.left,
            y * TIMES - self.camera.1,
        )
    }

    /// The track under the camera.
    pub(super) fn track(&mut self) {
        let (x, y) = (self.camera.0 as usize, self.camera.1 as usize);
        let left = self.left as usize;
        let across = (self.width - left).min(self.ground_width - x);
        let ground = self.ground.chunks(self.ground_width).skip(y);
        for (row, line) in self.picture.chunks_mut(self.width).zip(ground) {
            row[left..left + across].copy_from_slice(&line[x..x + across]);
        }
    }

    /// Picture `which` of `pictures`, enlarged the first time it shows.
    fn enlarge(&mut self, sheet: Sheet, pictures: &[u8], which: usize) {
        let sheet_pictures = &mut self.sheets[sheet.index()];
        if sheet_pictures.len() <= which {
            sheet_pictures.resize(which + 1, Vec::new());
        }
        if sheet_pictures[which].is_empty() {
            let (width, height) = sheet.size();
            sheet_pictures[which] = self.enlarger.whole(Source {
                pixels: pictures.get(which * width * height..).unwrap_or(&[]),
                width,
                height,
                clear: sheet.clear(),
            });
        }
    }

    /// Picture `which` of `pictures`, `sheet`'s in the original, its top left at `at` of the
    /// picture.
    pub(super) fn sprite(
        &mut self,
        sheet: Sheet,
        pictures: &[u8],
        which: usize,
        (x, y): (i32, i32),
    ) {
        let (width, height) = sheet.size();
        let (across, down) = ((width * SCALE) as i32, (height * SCALE) as i32);
        if x <= -across || y <= -down || x >= self.width as i32 || y >= HEIGHT as i32 {
            return;
        }
        self.enlarge(sheet, pictures, which);
        paint(
            &mut self.picture,
            self.width,
            (&self.sheets[sheet.index()][which], width * SCALE),
            (x, y),
            sheet.clear(),
        );
    }

    /// The same, centred `off` in the original's pixels from the car at `at`.
    pub(super) fn sprite_from(
        &mut self,
        sheet: Sheet,
        pictures: &[u8],
        which: usize,
        (x, y): (i32, i32),
        off: (f64, f64),
    ) {
        let half = sheet.half_in_hd();
        let at = (x + quarters(off.0) - half, y + quarters(off.1) - half);
        self.sprite(sheet, pictures, which, at);
    }

    /// The same at the picture's top right, `slide` of the original's pixels right of its
    /// place there.
    pub(super) fn corner(&mut self, sheet: Sheet, pictures: &[u8], which: usize, slide: i32) {
        let x = self.width as i32 + (slide - sheet.size().0 as i32) * TIMES;
        self.sprite(sheet, pictures, which, (x, 0));
    }

    /// The same painted into the track, its top left at (`x`, `y`) of the original's track.
    pub(super) fn paint_track(
        &mut self,
        sheet: Sheet,
        pictures: &[u8],
        which: usize,
        (x, y): (i32, i32),
    ) {
        self.enlarge(sheet, pictures, which);
        paint(
            &mut self.ground,
            self.ground_width,
            (&self.sheets[sheet.index()][which], sheet.size().0 * SCALE),
            (x * TIMES, y * TIMES),
            sheet.clear(),
        );
    }

    /// A tire's mark on the track: the original's 2x2 pixels from the wheel's place turned
    /// through `table`, from its place in quarters.
    pub(super) fn mark(&mut self, [x, y]: [f32; 2], table: &[u8; 256]) {
        let quarter = |at: f32| usize::try_from(quarters(f64::from(at) + 0.125)).unwrap_or(0);
        let (left, top) = (quarter(x).min(self.ground_width), quarter(y));
        let right = (left + 2 * SCALE).min(self.ground_width);
        let rows = self.ground.chunks_mut(self.ground_width).skip(top);
        for row in rows.take(2 * SCALE) {
            for pixel in &mut row[left..right] {
                *pixel = table[usize::from(*pixel)];
            }
        }
    }

    fn target(&mut self) -> Target<'_> {
        Target {
            pixels: &mut self.picture,
            width: self.width,
        }
    }

    /// One of the track's shadows, its corners whole pixels of the original's track.
    pub(super) fn shadow(&mut self, corners: [(i32, i32); 3], table: &[u8; 256]) {
        let corners = corners.map(|corner| {
            let (x, y) = self.pixel(corner);
            (x as f32, y as f32)
        });
        self.target().turn(corners, table);
    }

    /// A triangle of a headlight's cone from the car at `at`: its two far corners from there,
    /// in the original's pixels.
    pub(super) fn light(&mut self, (x, y): (i32, i32), far: [(f64, f64); 2], table: &[u8; 256]) {
        let from = (x as f32, y as f32);
        let times = f64::from(TIMES);
        let [a, b] = far.map(|(dx, dy)| -> Point {
            (from.0 + (dx * times) as f32, from.1 + (dy * times) as f32)
        });
        self.target().turn([from, a, b], table);
    }

    /// The status bar, the original's as `pixels` has it, `left` of the original's pixels of
    /// it in view.
    pub(super) fn status_bar(&mut self, pixels: &[u8], left: i32) {
        let enlarged = self.status_bar.enlarged(&self.enlarger, pixels);
        let at = ((left - HUD as i32) * TIMES, 0);
        paint(
            &mut self.picture,
            self.width,
            (enlarged, HUD * SCALE),
            at,
            false,
        );
    }

    /// The small board over the track, as `draw` draws it into a buffer: drawn over 0 and over
    /// 1, what stays different is clear.
    pub(super) fn small_board(&mut self, draw: impl Fn(&mut Buffer)) {
        let [over_0, over_1] = &mut self.scratch;
        let (width, height) = (HUD as i64, SMALL_BOARD as i64);
        for (buffer, under) in [(&mut *over_0, 0), (&mut *over_1, 1)] {
            buffer.fill(Layout::ORIGINAL.at(0, 0), width, height, under);
            draw(buffer);
        }
        // Colour 0 where it is drawn (a bar's used part) must not be taken for clear.
        let black = self.enlarger.like_0();
        let pixels: Vec<u8> = (0..SMALL_BOARD)
            .flat_map(|y| (0..HUD).map(move |x| (x, y)))
            .map(|(x, y)| match (over_0.pixel(x, y), over_1.pixel(x, y)) {
                (0, 0) => black,
                (a, b) if a == b => a,
                _ => 0,
            })
            .collect();
        let enlarged = self.small_board.enlarged(&self.enlarger, &pixels);
        paint(
            &mut self.picture,
            self.width,
            (enlarged, HUD * SCALE),
            (0, 0),
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A track of 400x300 whose colours change every pixel, and no scene.
    pub(super) fn hd(columns: usize) -> Hd {
        let track = Image {
            width: 400,
            height: 300,
            pixels: (0..400 * 300).map(|at| (at % 251) as u8).collect(),
        };
        let mut palette = Palette::BLACK;
        for (index, entry) in palette.0.iter_mut().enumerate() {
            *entry = [(index % 64) as u8, (index / 4) as u8, 10];
        }
        Hd::new(columns, &track, &Scene::default(), &palette)
    }

    /// Where the player's car and a stone on the track show while the car drives on by less than
    /// a pixel a tick: the car stands still in the picture and the stone goes one way, never
    /// back. Rounded apart, the car would shake against the track.
    #[test]
    fn the_car_does_not_shake_against_the_track() {
        let mut hd = hd(320);
        let mut before = None;
        for tick in 0..40u8 {
            let car = (
                200.3 + f32::from(tick) * 0.37,
                150.6 - f32::from(tick) * 0.21,
            );
            hd.move_view(car, [0.0; 2], 0, (64, 256));
            assert_eq!(hd.place(car), (256 + 512, 400), "tick {tick}");
            let stone = hd.pixel((220, 140));
            if let Some((x, y)) = before {
                assert!((1..=2).contains(&(x - stone.0)), "tick {tick}");
                assert!((0..=1).contains(&(stone.1 - y)), "tick {tick}");
            }
            before = Some(stone);
        }
    }

    /// The lead goes to where the original's goes in as many steps, but not in whole pixels.
    #[test]
    fn the_lead_closes_in_as_the_original_s_without_its_rounding() {
        let mut hd = hd(320);
        for steps in (1..=5).rev() {
            hd.move_view((200.0, 150.0), [7.3, -4.1], steps, (64, 256));
        }
        assert!((hd.lead[0] - 7.3).abs() < 1e-9 && (hd.lead[1] + 4.1).abs() < 1e-9);
        assert_eq!(hd.camera, (72 * 4 + 29, 50 * 4 - 17));
    }

    /// The view stops at the track's edges, as the original's: past them there is no picture.
    #[test]
    fn the_view_stops_at_the_track_s_edges() {
        let mut hd = hd(320);
        for (car, corner) in [((3.0, 2.0), (0, 0)), ((399.0, 298.0), (144 * 4, 100 * 4))] {
            hd.move_view(car, [0.0; 2], 0, (64, 256));
            hd.track();
            assert_eq!(hd.camera, corner);
        }
    }

    /// A sprite over any side of the picture is cut there: a puff at the left edge must not come
    /// out at the right of the row above.
    #[test]
    fn a_sprite_across_the_picture_s_sides_is_cut() {
        // The columns and rows of the picture it covers.
        for (at, columns, rows) in [
            ((-20, 100), 0..12, 100..132),
            ((1270, 100), 1270..1280, 100..132),
            ((100, -30), 100..132, 0..2),
            ((100, 795), 100..132, 795..800),
            ((-32, 0), 0..0, 0..0),
            ((1280, 0), 0..0, 0..0),
        ] {
            let mut hd = hd(320);
            hd.sprite(Sheet::Smoke, &[7; 64], 0, at);
            let mut painted = 0;
            for (place, _) in hd
                .picture
                .iter()
                .enumerate()
                .filter(|(_, pixel)| **pixel == 7)
            {
                let (x, y) = (place % 1280, place / 1280);
                assert!(columns.contains(&x) && rows.contains(&y), "({x}, {y})");
                painted += 1;
            }
            // Its own corners are rounded off, a pixel each.
            let covered = columns.len() * rows.len();
            assert!(
                (covered.saturating_sub(4)..=covered).contains(&painted),
                "{at:?}"
            );
        }
    }

    /// A car the player has pictures of shows them as they are, and one without shows the
    /// original's enlarged.
    #[test]
    fn the_player_s_own_pictures_show_in_the_place_of_the_enlarged_ones() {
        let mut hd = hd(320);
        let original = [7; 2 * 40 * 40];
        let mut own = vec![0; 160 * 160];
        own[80 * 160 + 80] = 9;
        hd.set_cars(vec![Vec::new(), own]);
        hd.sprite(Sheet::Cars, &original, 1, (300, 200));
        let painted = |hd: &Hd, index| hd.picture.iter().filter(|&&pixel| pixel == index).count();
        assert_eq!((painted(&hd, 7), painted(&hd, 9)), (0, 1));
        assert_eq!(hd.picture[280 * 1280 + 380], 9);
        hd.sprite(Sheet::Cars, &original, 0, (300, 200));
        assert!(painted(&hd, 7) > 150 * 150);
    }

    /// Every file of pictures keeps its own enlarged ones: two sharing a place would show a mine
    /// for a flash.
    #[test]
    fn every_sheet_has_a_place_of_its_own() {
        let mut sheets = vec![
            Sheet::Cars,
            Sheet::Pedestrians,
            Sheet::Smoke,
            Sheet::Fire,
            Sheet::Mine,
            Sheet::Blast,
            Sheet::PowerUps,
            Sheet::Sparks,
            Sheet::Font,
            Sheet::Lights,
            Sheet::Flag,
        ];
        sheets.extend((0..2).flat_map(|k| [Sheet::Splats(k), Sheet::Flames(k)]));
        sheets.extend((0..6).map(Sheet::Flashes));
        let mut places: Vec<usize> = sheets.into_iter().map(Sheet::index).collect();
        places.sort_unstable();
        assert_eq!(places, Vec::from_iter(0..SHEETS));
    }

    /// The small board's used bars are black, not holes with the track in them, and round the
    /// board the track shows.
    #[test]
    fn the_small_board_s_black_is_drawn_and_its_clear_parts_are_not() {
        let mut hd = hd(320);
        hd.picture.fill(99);
        hd.small_board(|buffer| {
            let at = Layout::ORIGINAL.at(10, 10);
            buffer.fill(at, 20, 8, 50);
            buffer.fill(at + 4, 8, 8, 0);
        });
        let at = |x: usize, y: usize| hd.picture[(y * SCALE + 2) * hd.width + x * SCALE + 2];
        assert_eq!((at(5, 14), at(12, 14)), (99, 50));
        let black = at(18, 14);
        assert!(black != 99 && black != 50 && black != 0);
        assert_eq!(hd.enlarger.like_0(), black);
    }

    /// A skid mark lies on the track where the wheel was, to a quarter of a pixel, two of the
    /// original's pixels wide.
    #[test]
    fn a_mark_is_as_wide_as_the_original_s() {
        let mut hd = hd(320);
        hd.ground.fill(1);
        let mut table = [0; 256];
        table[1] = 2;
        hd.mark([50.5, 20.25], &table);
        let marked: Vec<usize> = (0..hd.ground.len())
            .filter(|&at| hd.ground[at] == 2)
            .collect();
        assert_eq!(marked.len(), 8 * 8);
        assert_eq!((marked[0] % 1600, marked[0] / 1600), (202, 81));
    }
}
