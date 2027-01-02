//! An HD race in 3D on the screen ([`deadrally_view3d`]): when it shows is worked out anew for every
//! frame, from what the player wishes, whether this race can be shown so now, and whether the
//! graphics chip works. The chip is looked for on a thread of its own the first time it is wanted,
//! which is before any race if the player had the last one in 3D, and the race's ground goes to it bit
//! by bit; until all is there the picture from above stays, and the race never waits. If anything goes wrong it is back at once, and the next race tries again.
//!
//! The view's frame and the boards over it are two pictures on SDL's side, laid over each other as the
//! overlay is.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Weak};
use std::time::Instant;

use deadrally_core::world::{Area, BoardsPicture, Rgba, Track3d};
use deadrally_core::{Game, TrackView};
use deadrally_gamedata::Camera;
use deadrally_view3d::{Adapters, Pixels, Shape, View, View3d};
use sdl3::keyboard::Scancode;
use sdl3::pixels::PixelFormat;
use sdl3::rect::Rect;
use sdl3::render::{BlendMode, FRect, ScaleMode, Texture, TextureCreator, WindowCanvas};
use sdl3::video::WindowContext;

use crate::pace::{self, Pace};

enum Chip {
    /// Not wanted so far, or to be tried again.
    Unknown,
    Starting(Receiver<Result<View3d, deadrally_view3d::Error>>),
    Ready(Box<View3d>),
    /// This computer has none that will do.
    None,
}

pub struct Race3d<'a> {
    /// The folder of the player's own car models.
    models: Option<PathBuf>,
    adapters: Adapters,
    chip: Chip,
    /// Whether there is a race that can show it, and whether something went wrong in that.
    in_race: bool,
    failed: bool,
    /// Whether this race is to show it and it is not there yet.
    is_coming: bool,
    /// The view's frame and the boards on SDL's side, and those boards as they are there.
    frame: Option<(Texture<'a>, [u32; 2])>,
    boards: Option<Texture<'a>>,
    kept: BoardsPicture,
    /// The race's track, which is another one in each race; and how large its frames are.
    track: Weak<Track3d>,
    pace: Pace,
    /// Whether the last frame shown was weighed, so that the next comes right after it.
    weighed: bool,
    /// Which painting of the world is in the frame and from where it is seen, and the moment of the
    /// last frame.
    drawn: Weak<()>,
    from: View,
    at: u64,
    /// How much of the frame's light shows, of 255: less as the help comes and goes.
    light: u8,
    /// Whether the frame or a board on it is another one than the screen has; and whether the screen has
    /// any of them.
    is_new: bool,
    on_screen: bool,
    /// The camera flies down from the picture from above, once there is a frame to begin with; and up
    /// to it again, which shows when it is there.
    comes: bool,
    goes: bool,
    /// The player wants a picture of the next one; and that.
    photo: bool,
    taken: Option<Photo>,
    /// The rows of every race's frames, for a measurement.
    pinned: Option<u32>,
    /// How long the parts of the last frame took, in seconds.
    pub took: Took,
}

/// A frame with the boards on it.
pub struct Photo {
    pub rgba: Vec<u8>,
    pub size: (u32, u32),
}

/// How long a frame's parts took: handing the scene to the chip, the boards, waiting for the
/// chip, and bringing the frame back and to SDL.
#[derive(Clone, Copy, Debug, Default)]
pub struct Took {
    pub draw: f64,
    pub boards: f64,
    pub waited: f64,
    pub back: f64,
    /// Whether it was also made into a picture to save, and whether the race stands while the camera
    /// flies on.
    pub saved: bool,
    pub stands: bool,
}

impl<'a> Race3d<'a> {
    /// The first race's frames have so many `rows`.
    pub fn new(models: Option<PathBuf>, rows: u32) -> Race3d<'a> {
        Race3d {
            models,
            adapters: Adapters::Chips,
            chip: Chip::Unknown,
            in_race: false,
            failed: false,
            is_coming: false,
            frame: None,
            boards: None,
            kept: BoardsPicture::default(),
            track: Weak::new(),
            pace: Pace::new(rows),
            weighed: false,
            drawn: Weak::new(),
            from: View::Above,
            at: 0,
            light: 255,
            is_new: false,
            on_screen: false,
            comes: false,
            goes: false,
            photo: false,
            taken: None,
            pinned: None,
            took: Took::default(),
        }
    }

    /// For tools, which draw on a program that pretends to be a chip too.
    pub fn take_any_adapter(&mut self) {
        self.adapters = Adapters::Any;
    }

    /// For measurements: frames of so many rows, whatever they take.
    pub fn pin(&mut self, rows: Option<u32>) {
        self.pinned = rows;
    }

    /// The view itself, once there is one: for tools that look at what it has drawn.
    pub fn view(&mut self) -> Option<&mut View3d> {
        match &mut self.chip {
            Chip::Ready(view) => Some(view),
            _ => None,
        }
    }

    /// From where the frame drawn last is seen.
    pub fn seen_from(&self) -> View {
        self.from
    }

    /// Whether `key` steps the view in the race that shows on `track`.
    pub fn has(key: Scancode, track: Option<TrackView>) -> bool {
        key == Scancode::V && track.is_some_and(|track| track.world.is_some())
    }

    /// Whether this computer cannot do it.
    pub fn is_out(&self) -> bool {
        matches!(self.chip, Chip::None)
    }

    /// Whether all of the race that `game` has now is there, so that it shows at once.
    pub fn is_there(&self, game: &Game) -> bool {
        match (&self.chip, game.world_ground()) {
            (Chip::Ready(view), Some((track, _))) => view.has(track),
            _ => false,
        }
    }

    /// Whether the player waits for it.
    pub fn is_coming(&self) -> bool {
        self.is_coming
    }

    /// The player has gone from one view to the next.
    pub fn step(&mut self, from: Camera, to: Camera) {
        self.goes = to == Camera::Above && self.shows();
        // One that is still on its way up turns round there.
        let comes = self.comes || from == Camera::Above;
        self.comes = comes && to.is_3d() && !self.shows();
    }

    /// Whether the race is to be drawn in 3D for `camera`: for the one from above until that is
    /// reached.
    pub fn wants(&self, camera: Camera) -> bool {
        camera.is_3d() || self.goes
    }

    /// Before each frame is painted: gets the race and the chip ready while it is `wanted`, and has the
    /// race give its world once they are. The window has so many `rows`. What to tell the player if that is
    /// not to be.
    pub fn prepare(
        &mut self,
        game: &mut Game,
        wanted: bool,
        rows: u32,
    ) -> Option<[&'static str; 2]> {
        let ready = game.world_ready();
        self.pass(ready.is_some());
        let wanted = wanted && !self.failed && !self.is_out();
        let mut problem = None;
        // That takes seconds, and need not wait for a race.
        if wanted {
            problem = self.start();
        }
        let can_show = wanted && ready.is_some();
        if !can_show {
            (self.comes, self.goes) = (false, false);
        }
        game.prepare_world(wanted);
        if let Some((track, _)) = game.world_ground() {
            self.race_on(track, rows);
        }
        let size = self.size(game.frame().aspect);
        let whole = match &mut self.chip {
            Chip::Ready(view) if wanted => take_race(view, game, size),
            _ => Ok(false),
        };
        let whole = whole.unwrap_or_else(|error| {
            problem = Some(self.fail(&error));
            false
        });
        game.show_world(whole);
        self.is_coming = can_show && !whole && problem.is_none();
        problem
    }

    /// Whether there is a race now that can show it: what went wrong in the last one is forgotten as it
    /// begins, and not before, or a chip that fails would be tried again and again in the menus.
    fn pass(&mut self, in_race: bool) {
        if in_race && !self.in_race {
            self.failed = false;
        }
        if self.in_race && !in_race {
            self.pace.end_race();
        }
        self.in_race = in_race;
    }

    /// The race is the one on this `track`, in a window of so many `rows`. Within it the picture's size does not
    /// change.
    fn race_on(&mut self, track: &Arc<Track3d>, rows: u32) {
        if !std::ptr::eq(self.track.as_ptr(), Arc::as_ptr(track)) {
            self.track = Arc::downgrade(track);
            self.pace.begin_race(rows);
        }
    }

    /// A frame has been shown, so many seconds `since` the last one, of which the game has `waited` some for
    /// the screen; that has a `refresh` of so many.
    pub fn weigh(&mut self, (since, waited): (f64, f64), refresh: f64) {
        // One of a pause says nothing, and one that is saved as a picture takes longer than the race does.
        let of_race = self.took.back > 0.0 && !self.took.stands && !self.took.saved;
        let of_race = self.shows() && of_race;
        if of_race && self.weighed {
            let pixels = self.took.waited + self.took.back;
            let took = pace::Took {
                since,
                waited,
                pixels,
            };
            self.pace.add(took, refresh);
        } else {
            self.pace.pause();
        }
        self.weighed = of_race;
    }

    /// The columns and rows of the race's frames on a screen of this shape.
    fn size(&self, aspect: (u32, u32)) -> [u32; 2] {
        let rows = self.rows();
        [rows * aspect.0 / aspect.1, rows]
    }

    /// The rows of the race's frames.
    pub fn rows(&self) -> u32 {
        self.pinned.unwrap_or(self.pace.rows())
    }

    /// Those of the next race, for the next start.
    pub fn next_rows(&self) -> u32 {
        self.pace.next()
    }

    /// Looks for the chip if nobody has yet, and whether that has been found.
    fn start(&mut self) -> Option<[&'static str; 2]> {
        if let Chip::Unknown = self.chip {
            let (tell, told) = channel();
            let (models, adapters) = (self.models.clone(), self.adapters);
            std::thread::spawn(move || {
                // Nobody listens once the game has ended.
                let _ = tell.send(View3d::new(adapters, models));
            });
            self.chip = Chip::Starting(told);
        }
        let Chip::Starting(told) = &self.chip else {
            return None;
        };
        match told.try_recv() {
            Err(TryRecvError::Empty) => None,
            Ok(Ok(view)) => {
                println!("3D view on {}", view.name());
                self.chip = Chip::Ready(Box::new(view));
                None
            }
            Ok(Err(deadrally_view3d::Error::NoChip(what))) => {
                eprintln!("warning: no 3D view: {what}");
                self.chip = Chip::None;
                Some(Self::NO_CHIP)
            }
            Ok(Err(error)) => Some(self.fail(&error)),
            Err(TryRecvError::Disconnected) => Some(self.fail(&"its thread is gone")),
        }
    }

    pub const NO_CHIP: [&'static str; 2] = ["NO 3D VIEW", "NO GRAPHICS CHIP FOR IT"];

    /// The race goes on from above, and the next one begins with a new chip.
    fn fail(&mut self, error: &dyn std::fmt::Display) -> [&'static str; 2] {
        eprintln!("warning: {error}");
        self.failed = true;
        self.chip = Chip::Unknown;
        self.drawn = Weak::new();
        // The boards there may have been changed in part.
        (self.frame, self.boards, self.photo) = (None, None, false);
        ["3D VIEW FAILED", "THE NEXT RACE TRIES AGAIN"]
    }

    /// SDL no longer has the textures: the next frame makes them anew, in a pause too.
    pub fn forget_textures(&mut self) {
        (self.frame, self.boards) = (None, None);
    }

    /// Draws the world `game` gives for `moment`, in nanoseconds, as `camera` sees it, if it gives one
    /// that is not in the frame yet. If that fails the race has its picture from above again, painted
    /// for this very frame, and what to tell the player comes back.
    pub fn draw(
        &mut self,
        game: &mut Game,
        creator: &'a TextureCreator<WindowContext>,
        (moment, camera): (u64, Camera),
    ) -> Option<[&'static str; 2]> {
        self.took = Took::default();
        if game.world().is_none() {
            // A picture asked for of this race is not to be one of the next.
            (self.drawn, self.photo) = (Weak::new(), false);
            self.goes = false;
            return None;
        }
        let error = self.draw_shown(game, creator, (moment, camera)).err()?;
        let lines = self.fail(&error);
        game.show_world(false);
        Some(lines)
    }

    fn draw_shown(
        &mut self,
        game: &mut Game,
        creator: &'a TextureCreator<WindowContext>,
        (moment, camera): (u64, Camera),
    ) -> Result<(), Box<dyn Error>> {
        let (size, columns) = (self.size(game.frame().aspect), game.frame().width.max(1));
        let (Chip::Ready(view), Some(shown)) = (&mut self.chip, game.world()) else {
            return Ok(());
        };
        let start = Instant::now();
        let light = (shown.light * 255.0 + 0.5) as u8;
        self.is_new |= std::mem::replace(&mut self.light, light) != light;
        let from = match camera {
            _ if self.comes => View::Above,
            Camera::Above => View::Above,
            Camera::Tilted => View::Tilted,
            Camera::High => View::High,
            Camera::Chase => View::Chase,
            Camera::Bonnet => View::Bonnet,
        };
        // In a pause the world stands, and its frame with it: only the boards move, and the camera from
        // one view to another.
        self.took.stands = std::ptr::eq(self.drawn.as_ptr(), Arc::as_ptr(&shown.world.painting));
        let stands = self.took.stands && self.from == from && !view.is_changing();
        let elapsed = moment.saturating_sub(std::mem::replace(&mut self.at, moment));
        // The ground's last changes come a frame or some after that.
        let draws = !stands || self.photo || view.is_behind() || self.frame.is_none();
        if draws {
            let shape = Shape {
                size,
                left: shown.world.view.left as f32 / columns as f32,
                // A picture taken in a pause is of the camera where it stands.
                elapsed: if stands { 0.0 } else { elapsed as f32 / 1e9 },
                view: from,
            };
            let small = |small| game.small_picture(small);
            view.draw(shown.world, &shown.ground, &small, shape)?;
            self.drawn = Arc::downgrade(&shown.world.painting);
            self.from = from;
            self.comes = false;
            self.goes &= view.is_changing();
        }
        self.is_new |= draws;
        self.took.draw = start.elapsed().as_secs_f64();

        // While the chip is at work on that.
        let start = Instant::now();
        let boards = game.world_boards();
        let changed = boards
            .map(|boards| boards.write(&mut self.kept))
            .unwrap_or_default();
        self.is_new |= !changed.is_empty();
        let of_boards = [self.kept.width as u32, self.kept.height as u32];
        put_boards(&mut self.boards, creator, (&self.kept, of_boards), &changed)?;
        self.took.boards = start.elapsed().as_secs_f64();

        let start = Instant::now();
        if draws {
            if self.frame.as_ref().is_none_or(|(_, known)| *known != size) {
                let format = PixelFormat::RGBA32;
                let mut texture = creator.create_texture_streaming(format, size[0], size[1])?;
                texture.set_blend_mode(BlendMode::None);
                texture.set_scale_mode(ScaleMode::Linear);
                self.frame = Some((texture, size));
            }
            let texture = self.frame.as_mut().map(|(texture, _)| texture);
            let texture = texture.expect("created above");
            let (kept, photo) = (&self.kept, std::mem::take(&mut self.photo));
            let (updated, taken) = view.read(|pixels| {
                let taken = photo.then(|| with_boards((&pixels, light), kept));
                let across = size[0] - pixels.left;
                let place = Rect::new(pixels.left as i32, 0, across, size[1]);
                (texture.update(place, pixels.bytes, pixels.row), taken)
            })?;
            updated?;
            self.took.saved = taken.is_some();
            self.taken = taken;
        }
        if let Some((texture, _)) = &mut self.frame {
            texture.set_color_mod(light, light, light);
        }
        self.took.waited = if draws {
            view.waited().as_secs_f64()
        } else {
            0.0
        };
        if draws {
            self.took.back = start.elapsed().as_secs_f64() - self.took.waited;
        }
        Ok(())
    }

    /// Whether the frame drawn last is the one to show.
    pub fn shows(&self) -> bool {
        self.drawn.strong_count() > 0
    }

    /// How far the race is turned on the screen, in degrees as a car's angle: not at all from above.
    pub fn turned(&self) -> f64 {
        match &self.chip {
            Chip::Ready(view) if self.shows() => view.turned().into(),
            _ => 0.0,
        }
    }

    /// Whether the screen has to change for it, now that it gets what there is: in a pause the race's own
    /// picture stands while the camera flies on, and as it gets to the one from above that may be the
    /// same as before.
    pub fn changes(&mut self) -> bool {
        let shows = self.shows();
        let is_new = std::mem::take(&mut self.is_new) && shows;
        is_new | (std::mem::replace(&mut self.on_screen, shows) != shows)
    }

    /// Lays the frame and the boards into this part of the screen.
    pub fn lay(&self, canvas: &mut WindowCanvas, target: FRect) -> Result<(), sdl3::Error> {
        let frame = self.frame.as_ref().map(|(texture, _)| texture);
        for texture in [frame, self.boards.as_ref()].into_iter().flatten() {
            canvas.copy(texture, None, Some(target))?;
        }
        Ok(())
    }

    /// The player wants a picture of what shows: the next frame is it.
    pub fn ask_for_photo(&mut self) {
        self.photo = true;
    }

    pub fn take_photo(&mut self) -> Option<Photo> {
        self.taken.take()
    }
}

/// Some more of the race that `game` has for the `view`; whether that has all of it.
fn take_race(
    view: &mut View3d,
    game: &Game,
    size: [u32; 2],
) -> Result<bool, deadrally_view3d::Error> {
    // Not while it loads: the screen has no shape of a race yet.
    if game.is_racing() {
        view.take_cars(&game.world_cars(), size)?;
    }
    let ground = game.world_ground();
    ground.map_or(Ok(false), |(track, ground)| {
        view.take_ground(track, &ground)
    })
}

/// The parts of the boards that have `changed` on SDL's side.
fn put_boards<'a>(
    texture: &mut Option<Texture<'a>>,
    creator: &'a TextureCreator<WindowContext>,
    (kept, size): (&BoardsPicture, [u32; 2]),
    changed: &[Area],
) -> Result<(), Box<dyn Error>> {
    let same = |texture: &Texture| [texture.width(), texture.height()] == size;
    let whole = [Area {
        x: 0,
        y: 0,
        width: kept.width,
        height: kept.height,
    }];
    let mut changed = changed;
    if !texture.as_ref().is_some_and(same) {
        let mut new = creator.create_texture_streaming(PixelFormat::RGBA32, size[0], size[1])?;
        new.set_blend_mode(BlendMode::Blend);
        new.set_scale_mode(ScaleMode::Linear);
        *texture = Some(new);
        changed = &whole;
    }
    let Some(texture) = texture else {
        return Ok(());
    };
    for area in changed {
        let first = area.y * kept.width + area.x;
        let end = first + (area.height - 1) * kept.width + area.width;
        let pixels: &[Rgba] = &kept.pixels[first..end];
        let [x, y, width, height] = [area.x, area.y, area.width, area.height].map(|at| at as i32);
        let place = Rect::new(x, y, width as u32, height as u32);
        texture.update(place, pixels.as_flattened(), kept.width * 4)?;
    }
    Ok(())
}

/// The rows of a frame whose pixels are as wide as the boards' are; those of the boards are higher.
const AS_WIDE: u32 = 960;

/// The frame, with so much of its `light`, and the boards on it, as SDL lays them: as large as the frame is,
/// but at least as wide as the boards, or a small one would take their sharpness too.
fn with_boards((frame, light): (&Pixels, u8), boards: &BoardsPicture) -> Photo {
    let [columns, rows] = frame.size.map(|side| side as usize);
    let [width, height] = if frame.size[1] > AS_WIDE {
        [columns, rows]
    } else {
        [boards.width, AS_WIDE as usize]
    };
    let left = frame.left as usize;
    // What is left of the frame is under the status bar.
    let of_frame = |row: usize, column: usize| -> &[u8] {
        let at = column.checked_sub(left);
        at.map_or(&[0; 4], |at| &frame.bytes[row * frame.row + at * 4..][..4])
    };
    let of_boards =
        |row: usize, column: usize| -> &[u8] { &boards.pixels[row * boards.width + column] };
    let places = |side: usize, of: usize| -> Vec<Between> {
        (0..side).map(|at| Between::new(at, side, of)).collect()
    };
    let (across, board_across) = (places(width, columns), places(width, boards.width));
    let (down, board_down) = (places(height, rows), places(height, boards.height));
    let light = f32::from(light) / 255.0;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for (down, board_down) in down.iter().zip(&board_down) {
        for (across, board_across) in across.iter().zip(&board_across) {
            let under = mixed(of_frame, down, across);
            let over = mixed(of_boards, board_down, board_across);
            let there = over[3] / 255.0;
            let shows = (1.0 - there) * light;
            for k in 0..3 {
                rgba.push((under[k] * shows + over[k] * there + 0.5) as u8);
            }
            rgba.push(255);
        }
    }
    Photo {
        rgba,
        size: (width as u32, height as u32),
    }
}

/// A place between two of a picture's rows or columns, and how much of the second it has.
struct Between {
    first: usize,
    second: usize,
    part: f32,
}

impl Between {
    /// The `at`th of `side` places along a picture's side `of` so many pixels.
    fn new(at: usize, side: usize, of: usize) -> Between {
        let at = ((at as f32 + 0.5) * of as f32 / side as f32 - 0.5).max(0.0);
        let first = (at as usize).min(of - 1);
        Between {
            first,
            second: (first + 1).min(of - 1),
            part: at - first as f32,
        }
    }
}

/// The pixel of a picture at a place between four of its own.
fn mixed<'p>(
    picture: impl Fn(usize, usize) -> &'p [u8],
    down: &Between,
    across: &Between,
) -> [f32; 4] {
    let four = [
        (
            down.first,
            across.first,
            (1.0 - down.part) * (1.0 - across.part),
        ),
        (down.first, across.second, (1.0 - down.part) * across.part),
        (down.second, across.first, down.part * (1.0 - across.part)),
        (down.second, across.second, down.part * across.part),
    ];
    let mut sum = [0.0; 4];
    for (row, column, part) in four {
        for (sum, &of) in sum.iter_mut().zip(picture(row, column)) {
            *sum += f32::from(of) * part;
        }
    }
    sum
}

/// The folder of the cars' models: that of the player's own pictures of them.
pub fn models_dir(config: Option<&Path>, hd: bool) -> Option<PathBuf> {
    config
        .filter(|_| hd)
        .map(|config| config.with_file_name("hd"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadrally_gamedata::VIEW_ROWS;

    fn track() -> Arc<Track3d> {
        Arc::new(Track3d {
            number: 1,
            reversed: false,
            palette: [[0; 3]; 256],
            kinds: Vec::new(),
            size: [0; 2],
            faces: Vec::new(),
            signs: Vec::new(),
            shadows: Vec::new(),
            road: Vec::new(),
        })
    }

    /// A frame of a race that took so many seconds without a wait for the screen.
    fn took(since: f64) -> pace::Took {
        pace::Took {
            since,
            ..pace::Took::default()
        }
    }

    /// Each race has the size that the last one left, whether the game goes back to a menu between them or
    /// begins one again; within it the size stays.
    #[test]
    fn a_race_has_the_size_the_last_one_left() {
        let mut race3d = Race3d::new(None, 800);
        let first = track();
        race3d.pass(true);
        race3d.race_on(&first, 1600);
        (0..400).for_each(|_| race3d.pace.add(took(0.020), 1.0 / 60.0));
        race3d.race_on(&first, 1600);
        assert_eq!((race3d.rows(), race3d.next_rows()), (800, 640));
        let again = track();
        race3d.race_on(&again, 1600);
        assert_eq!((race3d.rows(), race3d.next_rows()), (640, 640));
        race3d.pass(false);
        assert_eq!((race3d.rows(), race3d.next_rows()), (640, 640));
    }

    /// A picture saved of a small frame has the boards as sharp as the screen has them: all of a letter's
    /// edge, and not what a third fewer pixels leave of it. One of a large frame is as large, and each has
    /// the same shape, whatever its frame.
    #[test]
    fn a_saved_picture_has_its_shape_and_sharp_boards_at_every_size() {
        // The widest race's, whose rows are a fifth higher than its columns are wide.
        let mut boards = BoardsPicture::default();
        (boards.width, boards.height) = (1696, 800);
        boards.pixels = vec![[0; 4]; 1696 * 800];
        // Every other column of it is white.
        let whites = boards.pixels.iter_mut().skip(1).step_by(2);
        whites.for_each(|pixel| *pixel = [255; 4]);
        for rows in VIEW_ROWS {
            let size = [rows * 1696 / 960, rows];
            let [columns, rows] = size.map(|side| side as usize);
            let bytes = vec![100; rows * columns * 4];
            let frame = Pixels {
                size,
                left: 0,
                bytes: &bytes,
                row: columns * 4,
            };
            // In the middle of F1's fade the frame is as dark as SDL lays it, and the boards have been
            // painted so.
            for (light, under) in [(255, 100), (51, 20)] {
                let photo = with_boards((&frame, light), &boards);
                if rows > 960 {
                    assert_eq!(photo.size, (size[0], size[1]));
                    // Here a board's column is wider than the picture's: in its middle it is all there.
                    let row = &photo.rgba.as_chunks::<4>().0[2120 * 300..][..2120];
                    for shade in [under, 255] {
                        assert!(row.contains(&[shade, shade, shade, 255]), "{shade}");
                    }
                    continue;
                }
                assert_eq!(photo.size, (1696, 960), "{rows}");
                assert_eq!(
                    photo.rgba[1696 * 4 * 300 + 1600 * 4..][..8],
                    [under, under, under, 255, 255, 255, 255, 255],
                    "{rows}"
                );
            }
        }
    }

    /// V, and a pause before the camera is there: the race stands, and the flight is seen all the same, to
    /// its end above.
    #[test]
    fn a_flight_in_a_pause_gets_on_the_screen() {
        let (mut race3d, painting) = (Race3d::new(None, 800), Arc::new(()));
        assert!(!race3d.changes());
        race3d.drawn = Arc::downgrade(&painting);
        for _ in 0..2 {
            race3d.is_new = true;
            assert!(race3d.changes(), "another frame");
            assert!(!race3d.changes(), "the same");
        }
        race3d.drawn = Weak::new();
        assert!(race3d.changes(), "the picture from above again");
        assert!(!race3d.changes());
    }

    /// A picture that the player saves takes long, and the camera's flight in a pause has no race to work
    /// on: neither says anything of it, nor does the frame after one, which has its time in it.
    #[test]
    fn only_a_race_s_own_frames_are_weighed() {
        let (mut race3d, painting) = (Race3d::new(None, 800), Arc::new(()));
        race3d.drawn = Arc::downgrade(&painting);
        race3d.took.back = 0.001;
        for (saved, stands) in [(false, true), (false, false), (true, false), (false, false)] {
            (race3d.took.saved, race3d.took.stands) = (saved, stands);
            race3d.weigh((0.024, 0.0), 1.0 / 60.0);
        }
        assert_eq!(race3d.pace, Pace::new(800));
        race3d.weigh((0.024, 0.0), 1.0 / 60.0);
        assert_ne!(race3d.pace, Pace::new(800));
    }

    /// With the view in 3D kept from the last start, a chip that fails would else be started again with
    /// every frame of the menus, each time in a thread of its own.
    #[test]
    fn a_chip_that_failed_is_left_alone_until_the_next_race() {
        let mut race3d = Race3d::new(None, 800);
        race3d.pass(true);
        race3d.fail(&"a test");
        assert_eq!(race3d.prepare(&mut Game::test_scene(), true, 1600), None);
        assert!(matches!(race3d.chip, Chip::Unknown) && !race3d.is_coming());
        for in_race in [false, false] {
            race3d.pass(in_race);
            assert!(race3d.failed);
        }
        race3d.pass(true);
        assert!(!race3d.failed, "the next race tries again");
    }
}
