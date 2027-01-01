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
//! ([`enlarge`], the track by [`painter`]; the smoke, the shots, the fires and the blasts with soft edges, [`effects`]), or
//! the player's own for the cars, scorched when damaged ([`damage`]), and the buildings the original's geometry
//! drawn at this size ([`scene`]).
//! [`screens`] has what shows it another way: the intro, the race's ends, the pause, the help; and
//! [`wavering`] the view while the effect power-up lasts.

mod ahead;
mod areas;
mod bands;
mod bar_ahead;
mod between;
mod blank;
mod boards;
mod contract;
mod cutout;
mod damage;
mod dial;
mod effect_pictures;
mod effects;
mod enlarge;
mod entries;
mod field;
mod figures;
mod ghost;
mod lap_end;
mod letter_shapes;
mod letters;
mod lines;
mod making;
mod map;
mod moment;
mod original_boards;
mod painter;
mod panels;
mod parts;
mod pause_box;
mod picture;
mod raster;
mod scene;
mod screens;
mod shake;
mod shapes;
mod sharp_board;
mod side_car;
mod slick;
mod small_board;
mod stains;
mod status_bar;
mod wavering;
mod weather;
mod world;

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use deadrally_gamedata::RacePanel;
use deadrally_gamedata::image::{Image, Palette};
use deadrally_gamedata::race::{Scene, Shadows};

use crate::layer::Layer;
use crate::share::Helping;
use crate::sharp::Source;

use super::buffer::HEIGHT as ORIGINAL_HEIGHT;
use super::cars::FRAMES;
use super::driving::Car;
use super::intro::HUD;
use super::marks::{Stain, Wheel};
use super::pause;
use super::raster::ftol;
use super::scene::Setup;
use super::smart::Beside;
use super::water::Water;

use self::ahead::Ahead;
use self::bands::ToPaint;
use self::damage::Soot;
pub(super) use self::damage::step as damage_step;
use self::effect_pictures::Effect;
use self::enlarge::Enlarger;
use self::letters::Letters;
use self::making::{Making, StuckOn};
use self::map::TrackMap;
use self::moment::{Moment, Paint, Piece, Place, View};
use self::original_boards::OriginalBoards;
use self::picture::Picture;
use self::raster::Point;
pub(super) use self::raster::Table;
use self::slick::{Hits, Slick};
use self::small_board::SmallBoard;
use self::stains::Step;
use self::status_bar::StatusBar;
use self::weather::{Squares, Weather};
pub use self::world::{Boards, Ground};
use self::world::{Clean, State, ThreeD};
use crate::world::Births;

pub(super) use self::lap_end::{GAP_ROW, MEDAL_ROWS, TIME_ROW, WITHIN_ROW};
pub(crate) use self::letters::NoteLetters;
pub(super) use self::moment::{Arm, At};
use self::screens::Screen;
use self::shake::Shake;
pub(super) use self::shake::{HARD, NEAR};
pub(crate) use self::slick::mixed;
pub(super) use self::slick::{Extra, Hit, Noise};
pub(super) use self::wavering::Waves;

/// How many times as wide and as high as the original's the HD picture is.
pub(crate) const SCALE: usize = 4;
/// The places in a pixel of the original's.
const PLACES: usize = SCALE * SCALE;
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

/// Makes some of what every race shows the same, whatever its track and its cars, and comes back
/// when all of it is made or being made. For threads of a frontend, before the first race: what is
/// not made is made as a race needs it.
pub(crate) fn ahead_of_races() {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    loop {
        match NEXT.fetch_add(1, Ordering::Relaxed) {
            0 => drop(pause_box::empty()),
            which if which <= slick::SHAPES_IN_ALL => slick::make_shape(which - 1),
            _ => return,
        }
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
    pub(super) lit: Table,
    pub(super) shade: Table,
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
    /// Another one whenever what shows is painted anew ([`crate::Frame::painting`]).
    painting: Arc<()>,
    /// How far from the last tick to the next that is.
    painted_at: f64,
    /// Whether it is painted in the slick look, what that is painted with, and the ticks shown so
    /// far, which its fires move by.
    slick: bool,
    slick_look: Rc<Slick>,
    ticks: u32,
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
    /// The track's picture, with the skid marks, the mines and the craters painted in, and what is under
    /// those; what the next tick's frame has more than that; and what has come since that frame was drawn.
    ground: Picture,
    clean: Clean,
    painted: Vec<Paint>,
    to_paint: Vec<Paint>,
    /// Each wheel's last step that left a mark.
    steps: Vec<Option<Step>>,
    /// The view's corner on the track, and the picture's column the view starts at, for the
    /// picture painted last.
    camera: (i32, i32),
    left: i32,
    /// The view's lead ahead of the player's car in the original's pixels, unrounded.
    lead: [f64; 2],
    /// The original's lead, unrounded: the view's unless it looks further ahead.
    original_lead: [f64; 2],
    /// What leads it when it looks further ahead than the original's, or goes back from there.
    ahead: Option<Ahead>,
    /// What jolts it, and how far off its place that has the picture painted last, in its pixels.
    shake: Shake,
    jolted: (i32, i32),
    /// The shots that hurt a car whose sprays show.
    hits: Hits,
    /// The hour and the weather.
    weather: Weather,
    /// The enlarged pictures of the sheets, or the player's own; an empty one has not shown yet.
    sheets: Vec<Vec<Vec<u8>>>,
    /// The same of the sheets that are effects.
    effects: Vec<Vec<Effect>>,
    /// What a damaged car has over its picture.
    soot: Soot,
    /// The entry a practice's ghost has for each of its car's.
    ghost_shades: [u8; 256],
    /// The scene's pictures, each that is not the same as another, and which of them each is.
    stuck_on: Vec<StuckOn>,
    which_stuck_on: Vec<Option<usize>>,
    /// What of the track and of those is still to be made.
    making: Option<Box<Making>>,
    /// The map of the circuit, and whether it shows.
    track_map: Option<TrackMap>,
    map_on: bool,
    letters: Letters,
    status_bar: StatusBar,
    /// Whether the picture painted last has all of it, and its rows that have changed since its
    /// colours were worked out ahead.
    bar_stays: bool,
    changed: Vec<Range<usize>>,
    /// The same rows since the picture shown wavering got the bar, if it has all of it.
    changed_since_wavering: Option<Vec<Range<usize>>>,
    small_board: SmallBoard,
    /// Which panel shows: those two, or the original's own boards.
    panel: RacePanel,
    original_boards: OriginalBoards,
    /// How many of the bars it will show have been made ahead.
    bars_ahead: usize,
    /// What shows the picture painted now, and what did as the help came over it.
    screen: Screen,
    behind: Screen,
    /// Whether what shows is still that of the picture painted last, tilted or under the box.
    stands: bool,
    /// The pause's box, and the squares of it that show.
    tiles: Vec<pause::Shown>,
    pause_box: Picture,
    /// Which car each driver has, and what a view in 3D is given, once there is one.
    kinds: Vec<(usize, bool)>,
    /// The way round the track, in the original's pixels.
    course: Vec<[f32; 2]>,
    three_d: Option<Box<ThreeD>>,
    /// What was born in the last ticks, for that view.
    births: Births,
    /// What is painted in bands next, kept for its memory, and who helps with it.
    to_paint_in_bands: ToPaint,
    helpers: Helping,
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
        let making = Making::new(palette, track, &still);
        let slick_look = Rc::new(Slick::new(palette));
        let pixels = std::mem::take(&mut still.scene.pixels);
        let (stuck_on, which_stuck_on) = making::stuck_on(&still.scene.textures, &pixels);
        let width = width * SCALE;
        let picture = || Picture::beside(HUD * SCALE, width, HEIGHT);
        Hd {
            width,
            picture: picture(),
            shown: picture(),
            as_painted: true,
            painting: Arc::default(),
            painted_at: 0.0,
            slick: false,
            slick_look,
            ticks: 0,
            smooth,
            moving: false,
            last: Moment::default(),
            next: Moment::default(),
            waves: None,
            still: Rc::new(still),
            enlarger: Enlarger::new(palette),
            ground: Picture::new(track.width as usize * SCALE, track.height as usize * SCALE),
            clean: Clean::default(),
            painted: Vec::new(),
            to_paint: Vec::new(),
            steps: Vec::new(),
            camera: (0, 0),
            left: 0,
            lead: [0.0; 2],
            original_lead: [0.0; 2],
            ahead: None,
            shake: Shake::default(),
            jolted: (0, 0),
            hits: Hits::default(),
            weather: Weather::new(Squares::default(), Vec::new(), None),
            sheets: vec![Vec::new(); SHEETS],
            effects: vec![Vec::new(); SHEETS],
            soot: Soot::new(),
            ghost_shades: [0; 256],
            stuck_on,
            which_stuck_on,
            making: Some(Box::new(making)),
            track_map: None,
            map_on: false,
            letters: Letters::default(),
            status_bar: StatusBar::default(),
            bar_stays: false,
            changed: Vec::new(),
            changed_since_wavering: None,
            small_board: SmallBoard::default(),
            panel: RacePanel::New,
            original_boards: OriginalBoards::new(palette),
            bars_ahead: 0,
            screen: Screen::default(),
            behind: Screen::default(),
            stands: false,
            tiles: Vec::new(),
            pause_box: Picture::new(1, 0),
            kinds: Vec::new(),
            course: Vec::new(),
            three_d: None,
            births: Births::default(),
            to_paint_in_bands: ToPaint::default(),
            helpers: Helping::default(),
        }
    }

    /// These help with what is painted from now on.
    pub(super) fn set_helpers(&mut self, helpers: &Helping) {
        self.helpers.clone_from(helpers);
        self.original_boards.set_helpers(helpers);
    }

    /// Takes the player's own pictures of the cars, driver after driver, in the place of the
    /// original's enlarged; an empty one leaves the original's.
    pub(super) fn set_cars(&mut self, pictures: Vec<Vec<u8>>) {
        self.sheets[Sheet::Cars.index()] = pictures;
    }

    /// The track's picture and its mask, which tell the weather where there are lamps, walls and
    /// puddles; and its road, with the water on it in a race whose road is wet.
    pub(super) fn set_ground(
        &mut self,
        (track, mask, palette): (&Image, &Image, &Palette),
        road: Vec<Beside>,
        water: Option<Rc<Water>>,
    ) {
        self.weather = Weather::new(Squares::new(track, mask, palette), road, water);
    }

    /// Its columns and rows, and the picture shown.
    pub(super) fn shown(&self) -> (usize, usize, &[u8]) {
        (self.width, HEIGHT, &self.on_screen().pixels)
    }

    /// The true colours over the picture shown, if it has any.
    pub(super) fn layer(&self) -> Option<&Layer> {
        Some(&self.on_screen().layer).filter(|layer| !layer.is_empty())
    }

    /// Which painting the picture shown is.
    pub(super) fn painting(&self) -> &Arc<()> {
        &self.painting
    }

    /// What shows is painted anew.
    fn paints(&mut self) {
        self.painting = Arc::default();
    }

    fn on_screen(&self) -> &Picture {
        if self.as_painted {
            &self.picture
        } else {
            &self.shown
        }
    }

    /// The first column of the track's view in the picture shown, `original` the original's, while
    /// the race moves.
    pub(super) fn view_left(&self, original: bool) -> Option<i32> {
        let left = if original {
            self.last.view.left * TIMES
        } else {
            self.left
        };
        self.moving.then_some(left)
    }

    /// Where the view's corner is on the track for the picture painted last, in its pixels, while
    /// the race moves.
    pub(super) fn view(&self) -> Option<(i32, i32)> {
        self.moving.then_some(self.camera)
    }

    /// The race's next frame, from the view on: its `cars`, the view over the one in place
    /// `player` and `left` of the original's pixels from the picture's left. The view's lead
    /// goes towards `target` in the original's `steps`, but unrounded; or as [`ahead`] has it.
    pub(super) fn move_view(
        &mut self,
        (cars, player): (&[Car], usize),
        target: [f64; 2],
        steps: i32,
        left: i32,
    ) {
        if steps > 0 {
            for (at, target) in self.original_lead.iter_mut().zip(target) {
                *at += (target - *at) / f64::from(steps);
            }
        }
        let before = self.next.cars.get(player);
        let step = before.and_then(|before| before.step(&Place::of(&cars[player])));
        self.lead_view(step.unwrap_or_default());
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
        let now = self.ticks.wrapping_add(1);
        let states = cars.iter().enumerate();
        let states = states.map(|(slot, car)| State::of(car, self.next.states.get(slot), now));
        self.next.states = states.collect();
        self.next.ghost = None;
        self.next.pieces.clear();
        self.next.people.clear();
    }

    /// The cars of the race's next frame are back on the grid: its view starts over the player's,
    /// who has not driven there, and no wheel's mark goes on from where it was.
    pub(super) fn put_back(&mut self) {
        self.next.cars.clear();
        self.next.states.clear();
        (self.lead, self.original_lead) = ([0.0; 2], [0.0; 2]);
        self.steps.clear();
        self.shake.stop();
        self.hits = Hits::default();
        self.births = Births::default();
        if let Some(ahead) = &mut self.ahead {
            ahead.stand();
        }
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
        if let Some(making) = &mut self.making {
            let part = ((x, y), (self.width - left, HEIGHT));
            making.make_track(&mut self.ground, part, &self.helpers);
        }
        self.picture
            .show_track(&self.ground, ((x, y), left), &self.helpers);
    }

    /// Picture `which` of `pictures`, enlarged the first time it shows.
    fn enlarge(&mut self, sheet: Sheet, pictures: &[u8], which: usize) {
        let sheet_pictures = &mut self.sheets[sheet.index()];
        if sheet_pictures.len() <= which {
            sheet_pictures.resize(which + 1, Vec::new());
        }
        if sheet_pictures[which].is_empty() {
            let source = sheet.source(pictures, which);
            sheet_pictures[which] = self.enlarger.whole(source);
        }
    }

    /// Picture `which` of `pictures`, `sheet`'s in the original, for the race's next frame.
    pub(super) fn picture(&mut self, sheet: Sheet, pictures: &[u8], which: usize, at: At) {
        if sheet.is_soft() {
            self.enlarge_soft(sheet, pictures, which);
        } else {
            self.enlarge(sheet, pictures, which);
        }
        self.next.pieces.push(Piece::Picture { sheet, which, at });
    }

    /// An armed mine at this pixel of the original's track, for the race's next frame.
    pub(super) fn mine(&mut self, (x, y): (i32, i32)) {
        self.next.pieces.push(Piece::Mine(x, y));
    }

    /// What only the slick look shows, for the race's next frame.
    pub(super) fn extra(&mut self, extra: Extra) {
        self.next.pieces.push(Piece::Extra(extra));
    }

    /// What a power-up gave for the race's next frame, `text` with its first letter's top left at
    /// this place on the track, in quarters of the original's pixels, for so many `ticks` more.
    pub(super) fn note(&mut self, text: Vec<u8>, at: (i32, i32), ticks: i32) {
        self.next.pieces.push(Piece::Note(text, at, ticks));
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
        let slot = car.slot();
        let next = self.next.cars[slot].picture();
        let last = self.last.cars.get(slot);
        let last = last.map_or(next, Place::picture);
        self.enlarge_turn(sprites, slot, (last, next));
        let damage = damage::step(car.handling.damage);
        self.next.pieces.push(Piece::Car(slot, car.braking, damage));
    }

    /// The pictures of the car in place `slot` that it shows between two ticks as it turns from
    /// one to the other, the short way round, enlarged.
    fn enlarge_turn(&mut self, sprites: &[u8], slot: usize, (last, next): (usize, usize)) {
        const ROUND: i32 = FRAMES as i32;
        let (last, next) = (last as i32, next as i32);
        let by = (next - last + ROUND + ROUND / 2) % ROUND - ROUND / 2;
        for step in 0..=by.abs() {
            let direction = (last + step * by.signum()).rem_euclid(ROUND) as usize;
            self.enlarge(Sheet::Cars, sprites, slot * FRAMES + direction);
        }
    }

    /// Picture `which` of `sheet`, enlarged already, its top left at (`x`, `y`) of the picture.
    fn sprite(&mut self, sheet: Sheet, which: usize, (x, y): (i32, i32)) {
        if sheet.is_soft() {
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
        self.enlarge_in_colours(sheet, pictures, which);
        let at = (x * TIMES, y * TIMES);
        self.to_paint.push(Paint::Picture { sheet, which, at });
    }

    /// The mark of the tire on `wheel` on the track, `when` of the tick gone as it was made: the
    /// original's 2x2 pixels from the wheel's place.
    pub(super) fn mark(&mut self, wheel: Wheel, stain: Stain, when: f64) {
        if self.steps.len() <= wheel.number {
            self.steps.resize(wheel.number + 1, None);
        }
        let last = &mut self.steps[wheel.number];
        let step = Step::new(wheel.at, wheel.step, last.as_ref());
        *last = Some(step);
        self.to_paint.push(Paint::Mark { step, stain, when });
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

    /// A triangle of a headlight's cone from the car at (`x`, `y`) of the picture: its two far
    /// corners from there, in the original's pixels.
    fn light(&mut self, (x, y): (i32, i32), far: [(f64, f64); 2], table: &Table) {
        let from = (x as f32, y as f32);
        let times = f64::from(TIMES);
        let [a, b] = far.map(|(dx, dy)| -> Point {
            (from.0 + (dx * times) as f32, from.1 + (dy * times) as f32)
        });
        self.picture.turn([from, a, b], table);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::driving::Handling;
    use super::super::hud::{Board, Instruments, Shown, UnderTurbo};
    use super::*;

    /// A track of 400x300 whose colours change every pixel, and no scene.
    pub(super) fn hd(columns: usize) -> Hd {
        smooth_or_not(columns, false)
    }

    /// The same, the movement between ticks showing when `smooth`.
    pub(super) fn smooth_or_not(columns: usize, smooth: bool) -> Hd {
        on_track((400, 300), columns, smooth)
    }

    /// The same on a track of this size.
    pub(super) fn on_track((width, height): (u32, u32), columns: usize, smooth: bool) -> Hd {
        let track = Image {
            width,
            height,
            pixels: (0..width * height).map(|at| (at % 251) as u8).collect(),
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
            lit: Table::new(turned(3)),
            shade: Table::new(turned(4)),
            skid: turned(5),
            blood: turned(6),
        };
        Hd::new(columns, &track, still, &palette, smooth)
    }

    /// The track all of one entry.
    pub(super) fn all_of(hd: &mut Hd, entry: u8) {
        hd.making = None;
        hd.ground.pixels.fill(entry);
        hd.ground.layer.clear();
    }

    /// A car at (`x`, `y`) turned `angle` degrees.
    pub(in crate::race) fn car((x, y): (f32, f32), angle: f32) -> Car {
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
            hunted: false,
            out: false,
            danger: false,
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
            laps: Some(4),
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
        hd.status_bar(shown(), bar(&shown()));
    }

    /// What the original's bar might look like that shows this: another where anything else shows.
    pub(super) fn bar(shown: &Shown) -> Vec<u8> {
        let speed = shown.instruments.speed;
        let of_board = |y: usize| shown.boards.get(y / 50).map_or(0, |board| board.medal);
        let pixel = |x: usize, y: usize| match (x + y * y / 7) % 9 {
            0 => 60,
            1 if x < speed => 8,
            _ => 20 + (of_board(y) + x / 16 + y / 9) as u8 % 30,
        };
        let places = (0..HUD * ORIGINAL_HEIGHT).map(|at| (at % HUD, at / HUD));
        places.map(|(x, y)| pixel(x, y)).collect()
    }

    /// A practice's bar: the player's board alone, without an end or a place.
    pub(super) fn alone() -> Shown {
        let mut shown = shown();
        shown.instruments.under_turbo = UnderTurbo::Time([0, 0, 0]);
        shown.boards.truncate(1);
        shown.covered.truncate(1);
        shown.laps = None;
        shown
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
        all_of(&mut hd, 1);
        hd.ground.pixels[140 * SCALE * 1600 + 220 * SCALE] = 2;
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

    /// A picture over any side of the picture is cut there: the start's lights sliding out at the
    /// right must not come in at the left of the row below.
    #[test]
    fn a_sprite_across_the_picture_s_sides_is_cut() {
        // The columns and rows of the picture it covers.
        for (at, columns, rows) in [
            ((-20, 100), 0..300, 100..340),
            ((1270, 100), 1270..1280, 100..340),
            ((100, -30), 100..420, 0..210),
            ((100, 795), 100..420, 795..800),
            ((-320, 0), 0..0, 0..0),
            ((1280, 0), 0..0, 0..0),
        ] {
            let mut hd = hd(320);
            hd.enlarge(Sheet::Lights, &[7; 80 * 60], 0);
            hd.sprite(Sheet::Lights, 0, at);
            let pixels = hd.picture.pixels.iter().enumerate();
            let painted = pixels.filter(|(_, pixel)| **pixel == 7);
            let mut count = 0;
            for (place, _) in painted {
                let (x, y) = (place % 1280, place / 1280);
                assert!(columns.contains(&x) && rows.contains(&y), "({x}, {y})");
                count += 1;
            }
            assert_eq!(count, columns.len() * rows.len(), "{at:?}");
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
        all_of(&mut hd, 99);
        hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, 0);
        let mut empty = shown().instruments;
        empty.turbo = 0;
        hd.small_board(empty, vec![4; HUD * 32]);
        hd.show(None);
        for (at, &pixel) in hd.picture.pixels.iter().enumerate() {
            let board = at % hd.width < HUD * SCALE && at / hd.width < 32 * SCALE;
            assert_eq!(pixel != 99, board, "({}, {})", at % hd.width, at / hd.width);
        }
    }
}
