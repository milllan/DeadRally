//! The HD race (DeadRally's, off unless asked for): the race's picture at 4 times the
//! original's size each way, made beside the original's from the same state. Each layer
//! paints the original's picture as ever, then puts down here what it shows and where
//! ([`moment`]) if there is an HD picture ([`super::buffer::Buffer`] holds both), so what the
//! original's drawing moves on (the fires' pictures, the puffs' ages) moves on once, and
//! nothing the race computes comes from here. The picture is painted from that ([`between`]),
//! for a tick or for a moment between two.
//!
//! Places on the track are in quarters of the original's pixels, this picture's own: the
//! camera, the cars and all else are rounded to them once, before they are taken from each
//! other, so nothing shakes against the track. The pictures are the original's enlarged
//! ([`enlarge`]; the smoke, the shots, the fires and the blasts with soft edges, [`effects`]), or
//! the player's own for the cars, scorched when damaged ([`damage`]), and the buildings the original's geometry
//! drawn at this size ([`scene`]).
//! [`screens`] has what shows it another way: the intro, the race's ends, the pause, the help.

mod between;
mod blank;
mod boards;
mod damage;
mod dial;
mod effect_pictures;
mod effects;
mod enlarge;
mod field;
mod figures;
mod letter_shapes;
mod letters;
mod moment;
mod panels;
mod parts;
mod pause_box;
mod picture;
mod raster;
mod scene;
mod screens;
mod shapes;
mod small_board;
mod status_bar;

use std::ops::Range;
use std::rc::Rc;

use deadrally_gamedata::image::{Image, Palette};
use deadrally_gamedata::race::{Scene, Shadows};

use crate::layer::Layer;

use super::buffer::HEIGHT as ORIGINAL_HEIGHT;
use super::cars::FRAMES;
use super::driving::Car;
use super::intro::HUD;
use super::marks::Stain;
use super::raster::ftol;
use super::scene::Setup;

use self::damage::Soot;
use self::effect_pictures::Effect;
use self::enlarge::{Enlarger, Source};
use self::letters::Letters;
use self::moment::{Moment, Paint, Piece, Place, View};
use self::picture::Picture;
use self::raster::Point;
use self::small_board::SmallBoard;
use self::status_bar::StatusBar;

pub(super) use self::moment::{Arm, At};
pub(super) use self::screens::Waves;

/// How many times as wide and as high as the original's the HD picture is.
pub(crate) const SCALE: usize = 4;
const TIMES: i32 = SCALE as i32;
const HEIGHT: usize = ORIGINAL_HEIGHT * SCALE;
/// A car's picture's side.
const CAR: usize = 40 * SCALE;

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
    Lights,
    Flag,
}

/// How many there are, [`Sheet::index`]'s end.
const SHEETS: usize = 20;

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
            Sheet::Lights => 18,
            Sheet::Flag => 19,
        }
    }

    /// Its pictures' width and height in the original.
    fn size(self) -> (usize, usize) {
        match self {
            Sheet::Cars => (40, 40),
            Sheet::Smoke | Sheet::Mine | Sheet::Flashes(_) | Sheet::Sparks => (8, 8),
            Sheet::Lights | Sheet::Flag => (80, 60),
            _ => (16, 16),
        }
    }

    /// Picture `which` of its `pictures`.
    fn source(self, pictures: &[u8], which: usize) -> Source<'_> {
        let (width, height) = self.size();
        Source {
            pixels: pictures.get(which * width * height..).unwrap_or(&[]),
            width,
            height,
            clear: self.clear(),
        }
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

/// What of the race stays as it is while it runs: the scene and what the original has worked out
/// of it, the shadows' triangles, and the tables the headlights, the shadows, the skid marks and
/// the red tracks turn colours through.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Still {
    pub(super) scene: Scene,
    pub(super) setup: Setup,
    pub(super) shadows: Shadows,
    pub(super) lit: [u8; 256],
    pub(super) shade: [u8; 256],
    pub(super) skid: [u8; 256],
    pub(super) blood: [u8; 256],
}

/// The HD picture and what it is painted from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hd {
    /// Its columns.
    width: usize,
    /// The race's picture as painted last, and the picture shown when that is not it as it is
    /// (`as_painted`).
    picture: Picture,
    shown: Picture,
    as_painted: bool,
    /// Whether the movement between the ticks shows, and whether the race is what shows.
    smooth: bool,
    moving: bool,
    /// The race as the last tick showed it, and as the race has drawn it for the next (the
    /// original's screen and its buffer).
    last: Moment,
    next: Moment,
    /// What pulls the picture shown while the effect power-up lasts.
    waves: Option<Waves>,
    still: Rc<Still>,
    enlarger: Enlarger,
    /// The track's picture, with the skid marks, the mines and the craters painted in; what the
    /// next tick's frame has more than that; and what has come since that frame was drawn.
    ground: Vec<u8>,
    ground_width: usize,
    painted: Vec<Paint>,
    to_paint: Vec<Paint>,
    /// The view's corner on the track, and the picture's column the view starts at, for the
    /// picture painted last.
    camera: (i32, i32),
    left: i32,
    /// The view's lead ahead of the player's car in the original's pixels, unrounded.
    lead: [f64; 2],
    /// The enlarged pictures of the sheets, or the player's own; an empty one has not shown yet.
    sheets: Vec<Vec<Vec<u8>>>,
    /// The same of the sheets that are effects.
    effects: Vec<Vec<Effect>>,
    /// What a damaged car has over its picture.
    soot: Soot,
    /// The scene's pictures.
    stuck_on: Vec<Vec<u8>>,
    letters: Letters,
    status_bar: StatusBar,
    /// Whether the picture painted last has all of it, and its rows that have changed since its
    /// colours were worked out ahead.
    bar_stays: bool,
    changed: Vec<Range<usize>>,
    small_board: SmallBoard,
    /// The screen the help came over, and the pause's box.
    behind: Picture,
    pause_box: Picture,
    empty_box: Picture,
}

impl Hd {
    /// The HD picture for a race `width` of the original's columns wide on the track whose
    /// picture is `track`, before anything is painted into it, with `still` on it, in the race's
    /// `palette`; `smooth` with the movement between ticks.
    pub(super) fn new(
        width: usize,
        track: &Image,
        mut still: Still,
        palette: &Palette,
        smooth: bool,
    ) -> Hd {
        let enlarger = Enlarger::new(palette);
        let ground = enlarger.whole(Source {
            pixels: &track.pixels,
            width: track.width as usize,
            height: track.height as usize,
            clear: false,
        });
        let scene = &mut still.scene;
        let pixels = std::mem::take(&mut scene.pixels);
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
                    pixels: pixels.get(size(picture.offset)..).unwrap_or(&[]),
                    width,
                    height,
                    clear: true,
                })
            })
            .collect();
        let mut letters = Letters::default();
        let width = width * SCALE;
        let picture = || Picture::beside(HUD * SCALE, width, HEIGHT);
        Hd {
            width,
            picture: picture(),
            shown: picture(),
            as_painted: true,
            smooth,
            moving: false,
            last: Moment::default(),
            next: Moment::default(),
            waves: None,
            still: Rc::new(still),
            enlarger,
            ground,
            ground_width: track.width as usize * SCALE,
            painted: Vec::new(),
            to_paint: Vec::new(),
            camera: (0, 0),
            left: 0,
            lead: [0.0; 2],
            sheets: vec![Vec::new(); SHEETS],
            effects: vec![Vec::new(); SHEETS],
            soot: Soot::new(),
            stuck_on,
            empty_box: pause_box::empty(&mut letters),
            letters,
            status_bar: StatusBar::default(),
            bar_stays: false,
            changed: Vec::new(),
            small_board: SmallBoard::default(),
            behind: picture(),
            pause_box: Picture::new(1, 0),
        }
    }

    /// Takes the player's own pictures of the cars, driver after driver, in the place of the
    /// original's enlarged; an empty one leaves the original's.
    pub(super) fn set_cars(&mut self, pictures: Vec<Vec<u8>>) {
        self.sheets[Sheet::Cars.index()] = pictures;
    }

    /// Its columns and rows, and the picture shown.
    pub(super) fn shown(&self) -> (usize, usize, &[u8]) {
        (self.width, HEIGHT, &self.on_screen().pixels)
    }

    /// The true colours over the picture shown, if it has any.
    pub(super) fn layer(&self) -> Option<&Layer> {
        Some(&self.on_screen().layer).filter(|layer| !layer.is_empty())
    }

    fn on_screen(&self) -> &Picture {
        if self.as_painted {
            &self.picture
        } else {
            &self.shown
        }
    }

    /// Where the view's corner is on the track for the picture painted last, in its pixels, while
    /// the race moves.
    pub(super) fn view(&self) -> Option<(i32, i32)> {
        self.moving.then_some(self.camera)
    }

    /// The race's next frame, from the view on: its `cars`, the view over the one in place
    /// `player` and `left` of the original's pixels from the picture's left. The view's lead
    /// goes towards `target` in the original's `steps`, but unrounded.
    pub(super) fn move_view(
        &mut self,
        (cars, player): (&[Car], usize),
        target: [f64; 2],
        steps: i32,
        left: i32,
    ) {
        if steps > 0 {
            for (at, target) in self.lead.iter_mut().zip(target) {
                *at += (target - *at) / f64::from(steps);
            }
        }
        // A frame the race has drawn but not shown leaves its marks too.
        self.keep_painted();
        self.painted.append(&mut self.to_paint);
        self.next.view = View {
            player,
            lead: self.lead,
            left,
        };
        self.next.cars.clear();
        self.next.cars.extend(cars.iter().map(Place::of));
        self.next.pieces.clear();
    }

    /// Where a place on the track, in quarters of the original's pixels, is in the picture.
    fn in_picture(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (x - self.camera.0 + self.left, y - self.camera.1)
    }

    /// The track under the camera, and nothing over it yet.
    fn track(&mut self) {
        let (x, y) = (self.camera.0 as usize, self.camera.1 as usize);
        // Left of it the status bar comes over everything.
        let left = self.left as usize;
        let bar = HUD * SCALE;
        self.picture.left = if self.bar_stays && left == bar {
            bar
        } else {
            0
        };
        self.bar_stays = false;
        self.picture.layer.forget_ahead();
        for y in 0..HEIGHT {
            self.picture.layer.cover(y, left..self.width);
        }
        let across = (self.width - left).min(self.ground_width - x);
        let ground = self.ground.chunks(self.ground_width).skip(y);
        for (row, line) in self.picture.pixels.chunks_mut(self.width).zip(ground) {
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
            let source = sheet.source(pictures, which);
            sheet_pictures[which] = if sheet == Sheet::Mine {
                effect_pictures::mine(source)
            } else {
                self.enlarger.whole(source)
            };
        }
    }

    /// Picture `which` of `pictures`, `sheet`'s in the original, for the race's next frame.
    pub(super) fn picture(&mut self, sheet: Sheet, pictures: &[u8], which: usize, at: At) {
        if sheet.is_effect() {
            self.enlarge_effect(sheet, pictures, which);
        } else {
            self.enlarge(sheet, pictures, which);
        }
        self.next.pieces.push(Piece::Picture { sheet, which, at });
    }

    /// What a power-up gave for the race's next frame, `text` with its first letter's top left at
    /// this place on the track, in quarters of the original's pixels.
    pub(super) fn note(&mut self, text: Vec<u8>, at: (i32, i32)) {
        self.next.pieces.push(Piece::Note(text, at));
    }

    /// The same, its top left at a whole pixel of the original's track.
    pub(super) fn on_track(
        &mut self,
        sheet: Sheet,
        pictures: &[u8],
        which: usize,
        (x, y): (i32, i32),
    ) {
        self.picture(sheet, pictures, which, At::Track((x * TIMES, y * TIMES)));
    }

    /// `car` for the race's next frame, its brake lights lit when it brakes, and scorched when it
    /// is damaged; `sprites` all the cars' in the original.
    pub(super) fn car(&mut self, car: &Car, sprites: &[u8]) {
        const ROUND: i32 = FRAMES as i32;
        let slot = car.slot();
        let next = self.next.cars[slot].picture() as i32;
        let last = self.last.cars.get(slot);
        let last = last.map_or(next, |car| car.picture() as i32);
        // Between the two ticks it shows the pictures between theirs, the short way round.
        let by = (next - last + ROUND + ROUND / 2) % ROUND - ROUND / 2;
        for step in 0..=by.abs() {
            let direction = (last + step * by.signum()).rem_euclid(ROUND) as usize;
            self.enlarge(Sheet::Cars, sprites, slot * FRAMES + direction);
        }
        let damage = damage::step(car.handling.damage);
        self.next.pieces.push(Piece::Car(slot, car.braking, damage));
    }

    /// Picture `which` of `sheet`, enlarged already, its top left at (`x`, `y`) of the picture.
    fn sprite(&mut self, sheet: Sheet, which: usize, (x, y): (i32, i32)) {
        if sheet.is_effect() {
            // Its soft edge reaches past the original's sides, and it is cut at the picture's.
            let effect = &self.effects[sheet.index()][which];
            self.picture.paint_effect(effect, (x, y));
            return;
        }
        let (width, height) = sheet.size();
        let (across, down) = ((width * SCALE) as i32, (height * SCALE) as i32);
        if x <= -across || y <= -down || x >= self.width as i32 || y >= HEIGHT as i32 {
            return;
        }
        let picture = (&*self.sheets[sheet.index()][which], width * SCALE);
        if sheet == Sheet::Cars {
            self.picture.paint_car(picture, (x, y));
        } else {
            self.picture.paint(picture, (x, y), sheet.clear());
        }
    }

    /// Picture `which` of `pictures` painted into the track, its top left at (`x`, `y`) of the
    /// original's track.
    pub(super) fn paint_track(
        &mut self,
        sheet: Sheet,
        pictures: &[u8],
        which: usize,
        (x, y): (i32, i32),
    ) {
        self.enlarge(sheet, pictures, which);
        let at = (x * TIMES, y * TIMES);
        self.to_paint.push(Paint::Picture { sheet, which, at });
    }

    /// A tire's mark on the track, `when` of the tick gone as it was made: the original's 2x2
    /// pixels from the wheel's place, from its place in quarters.
    pub(super) fn mark(&mut self, [x, y]: [f32; 2], stain: Stain, when: f64) {
        let quarter = |at: f32| quarters(f64::from(at) + 0.125).max(0);
        let at = (quarter(x), quarter(y));
        self.to_paint.push(Paint::Mark { at, stain, when });
    }

    /// The track's shadows for the race's next frame.
    pub(super) fn shadows(&mut self) {
        self.next.pieces.push(Piece::Shadows);
    }

    /// The scene for the race's next frame, its objects in `order`; the pictures stuck on them
    /// only with `pictures`.
    pub(super) fn buildings(&mut self, order: Vec<usize>, pictures: bool) {
        self.next.pieces.push(Piece::Scene(order, pictures));
    }

    /// A triangle of the headlights' cone of the car in place `slot` for the race's next frame:
    /// its two far corners.
    pub(super) fn headlight(&mut self, slot: usize, far: [Arm; 2]) {
        self.next.pieces.push(Piece::Light(slot, far));
    }

    /// One of the track's shadows, its corners whole pixels of the original's track.
    fn shadow(&mut self, corners: [(i32, i32); 3], table: &[u8; 256]) {
        let corners = corners.map(|(x, y)| {
            let (x, y) = self.in_picture((x * TIMES, y * TIMES));
            (x as f32, y as f32)
        });
        self.picture.shade(corners, table);
    }

    /// A triangle of a headlight's cone from the car at (`x`, `y`) of the picture: its two far
    /// corners from there, in the original's pixels.
    fn light(&mut self, (x, y): (i32, i32), far: [(f64, f64); 2], table: &[u8; 256]) {
        let from = (x as f32, y as f32);
        let times = f64::from(TIMES);
        let [a, b] = far.map(|(dx, dy)| -> Point {
            (from.0 + (dx * times) as f32, from.1 + (dy * times) as f32)
        });
        self.picture.turn([from, a, b], table);
    }
}

#[cfg(test)]
mod tests {
    use super::super::driving::Handling;
    use super::super::hud::{Board, Instruments, Shown, UnderTurbo};
    use super::*;

    /// A track of 400x300 whose colours change every pixel, and no scene.
    pub(super) fn hd(columns: usize) -> Hd {
        smooth_or_not(columns, false)
    }

    /// The same, the movement between ticks showing when `smooth`.
    pub(super) fn smooth_or_not(columns: usize, smooth: bool) -> Hd {
        let track = Image {
            width: 400,
            height: 300,
            pixels: (0..400 * 300).map(|at| (at % 251) as u8).collect(),
        };
        let mut palette = Palette::BLACK;
        for (index, entry) in palette.0.iter_mut().enumerate() {
            *entry = [(index % 64) as u8, (index / 4) as u8, 10];
        }
        let scene = Scene::default();
        let turned = |to: u8| [to; 256];
        let still = Still {
            setup: Setup::new(&scene),
            scene,
            shadows: Shadows::default(),
            lit: turned(3),
            shade: turned(4),
            skid: turned(5),
            blood: turned(6),
        };
        Hd::new(columns, &track, still, &palette, smooth)
    }

    /// A car at (`x`, `y`) turned `angle` degrees.
    pub(super) fn car((x, y): (f32, f32), angle: f32) -> Car {
        let handling = Handling {
            car: 1,
            engine: 2.5,
            engine_backup: 2.5,
            tires: 0.5,
            size: 9.0,
            steering: 2.5,
            damage: 0x1_0000,
            armour: 400,
            rocket: 1,
            weapons_bar: 102_400,
            turbo: 102_400,
            rocket_used: false,
            mines: 0,
            money: 0,
            weapons: true,
            guns: Default::default(),
        };
        let mut car = Car::new((x, y, 0), 0, handling, 0);
        car.angle = angle;
        car.direction = super::super::driving::direction_of(f64::from(angle));
        car
    }

    /// What the status bar shows of a race of four cars that has just started.
    pub(super) fn shown() -> Shown {
        let board = |slot: usize| Board {
            slot,
            name: b"TESTER".to_vec(),
            lap: 1,
            medal: 7 * slot,
            damage_bar: 102_400,
            finished: false,
        };
        Shown {
            instruments: Instruments {
                speed: 1,
                turbo: 57,
                under_turbo: UnderTurbo::Weapons { left: 55, mines: 0 },
                damage: 0,
            },
            car: 0,
            boards: (0..4).map(board).collect(),
            covered: vec![0; 4],
            laps: 4,
        }
    }

    /// The race's next frame over `car`, with the status bar in: what `draw` puts down and
    /// the car's own picture, a dot of colour 9 in its middle.
    pub(super) fn frame(hd: &mut Hd, car: Car, draw: impl FnOnce(&mut Hd)) {
        let mut dot = vec![0; 160 * 160];
        dot[80 * 160 + 80] = 9;
        hd.set_cars(vec![dot; FRAMES]);
        let cars = [car];
        hd.move_view((&cars, 0), [0.0; 2], 0, 64);
        draw(hd);
        hd.car(&cars[0], &[]);
        hd.status_bar(shown());
    }

    /// The places of colour `index` in the picture shown, but for the status bar's columns.
    pub(super) fn places(hd: &Hd, index: u8) -> impl Iterator<Item = usize> {
        let (width, _, picture) = hd.shown();
        let view = move |at: &usize| at % width >= HUD * SCALE;
        (0..picture.len()).filter(move |at| view(at) && picture[*at] == index)
    }

    /// Where the only pixel of colour `index` is.
    pub(super) fn find(hd: &Hd, index: u8) -> (usize, usize) {
        let width = hd.width;
        let mut found = places(hd, index);
        let at = found.next().expect("shown");
        assert_eq!(found.next(), None, "only one");
        (at % width, at / width)
    }

    /// Where the player's car and a stone on the track show while the car drives on by less than
    /// a pixel a tick, at the ticks and between them: the car stands still in the picture and the
    /// stone goes one way, never back. Rounded apart, or drawn for different moments, the car
    /// would shake against the track.
    #[test]
    fn the_car_does_not_shake_against_the_track() {
        let mut hd = smooth_or_not(320, true);
        hd.ground.fill(1);
        hd.ground[140 * SCALE * 1600 + 220 * SCALE] = 2;
        let mut before: Option<(usize, usize)> = None;
        for tick in 0..40u8 {
            let at = (
                200.3 + f32::from(tick) * 0.37,
                150.6 - f32::from(tick) * 0.21,
            );
            frame(&mut hd, car(at, 80.0), |_| {});
            for fraction in [0.0, 0.2, 0.45, 0.55, 0.9] {
                if tick == 0 {
                    break;
                }
                hd.draw_between(fraction);
                assert_eq!(find(&hd, 9), (256 + 512, 400), "tick {tick} {fraction}");
                let stone = find(&hd, 2);
                if let Some((x, y)) = before {
                    assert!((0..=1).contains(&(x - stone.0)), "tick {tick} {fraction}");
                    assert!((0..=1).contains(&(stone.1 - y)), "tick {tick} {fraction}");
                }
                before = Some(stone);
            }
            hd.show(None);
        }
        let (first, last) = ((220 - 200) * 4 + 768, before.unwrap().0);
        assert!((first - last).abs_diff(38 * 37 * 4 / 100) <= 3, "{last}");
    }

    /// The lead goes to where the original's goes in as many steps, but not in whole pixels.
    #[test]
    fn the_lead_closes_in_as_the_original_s_without_its_rounding() {
        let mut hd = hd(320);
        for steps in (1..=5).rev() {
            hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [7.3, -4.1], steps, 64);
        }
        hd.show(None);
        assert!((hd.lead[0] - 7.3).abs() < 1e-9 && (hd.lead[1] + 4.1).abs() < 1e-9);
        assert_eq!(hd.camera, (72 * 4 + 29, 50 * 4 - 17));
    }

    /// The view stops at the track's edges, as the original's: past them there is no picture.
    #[test]
    fn the_view_stops_at_the_track_s_edges() {
        let mut hd = hd(320);
        for (at, corner) in [((3.0, 2.0), (0, 0)), ((399.0, 298.0), (144 * 4, 100 * 4))] {
            frame(&mut hd, car(at, 0.0), |_| {});
            hd.show(None);
            assert_eq!(hd.camera, corner);
        }
    }

    /// A sprite over any side of the picture is cut there: a power-up at the left edge must not come
    /// out at the right of the row above.
    #[test]
    fn a_sprite_across_the_picture_s_sides_is_cut() {
        // The columns and rows of the picture it covers.
        for (at, columns, rows) in [
            ((-20, 100), 0..44, 100..164),
            ((1270, 100), 1270..1280, 100..164),
            ((100, -30), 100..164, 0..34),
            ((100, 795), 100..164, 795..800),
            ((-64, 0), 0..0, 0..0),
            ((1280, 0), 0..0, 0..0),
        ] {
            let mut hd = hd(320);
            hd.enlarge(Sheet::PowerUps, &[7; 256], 0);
            hd.sprite(Sheet::PowerUps, 0, at);
            let mut painted = 0;
            for (place, _) in hd
                .picture
                .pixels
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
        for which in [0, 1] {
            hd.enlarge(Sheet::Cars, &original, which);
        }
        hd.sprite(Sheet::Cars, 1, (300, 200));
        let painted = |hd: &Hd, index| {
            hd.picture
                .pixels
                .iter()
                .filter(|&&pixel| pixel == index)
                .count()
        };
        assert_eq!((painted(&hd, 7), painted(&hd, 9)), (0, 1));
        assert_eq!(hd.picture.pixels[280 * 1280 + 380], 9);
        hd.sprite(Sheet::Cars, 0, (300, 200));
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
            Sheet::Lights,
            Sheet::Flag,
        ];
        sheets.extend((0..2).flat_map(|k| [Sheet::Splats(k), Sheet::Flames(k)]));
        sheets.extend((0..6).map(Sheet::Flashes));
        let mut places: Vec<usize> = sheets.into_iter().map(Sheet::index).collect();
        places.sort_unstable();
        assert_eq!(places, Vec::from_iter(0..SHEETS));
    }

    /// While the status bar is away the small board covers its place of the view whole, where its
    /// bars are used up too, and none of the track beside it.
    #[test]
    fn the_small_board_covers_its_own_place_only() {
        let mut hd = hd(320);
        hd.ground.fill(99);
        hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, 0);
        let mut empty = shown().instruments;
        empty.turbo = 0;
        hd.small_board(empty);
        hd.show(None);
        for (at, &pixel) in hd.picture.pixels.iter().enumerate() {
            let board = at % hd.width < HUD * SCALE && at / hd.width < 32 * SCALE;
            assert_eq!(pixel != 99, board, "({}, {})", at % hd.width, at / hd.width);
        }
    }

    /// A skid mark lies on the track where the wheel was, to a quarter of a pixel, two of the
    /// original's pixels wide.
    #[test]
    fn a_mark_is_as_wide_as_the_original_s() {
        let mut hd = hd(320);
        hd.ground.fill(1);
        hd.mark([50.5, 20.25], Stain::Skid, 1.0);
        frame(&mut hd, car((60.0, 20.0), 0.0), |_| {});
        hd.show(None);
        let marked: Vec<usize> = (0..hd.ground.len())
            .filter(|&at| hd.ground[at] == 5)
            .collect();
        assert_eq!(marked.len(), 8 * 8);
        assert_eq!((marked[0] % 1600, marked[0] / 1600), (202, 81));
    }
}
