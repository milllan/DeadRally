//! An HD race in 3D on the screen ([`deadrally_view3d`]): when it shows is worked out anew for every
//! frame, from what the player wishes, whether this race can be shown so now, and whether the
//! graphics chip works. The chip is looked for on a thread of its own the first time it is wanted,
//! and the race's ground goes to it bit by bit; until all is there the picture from above stays, and
//! the race never waits. If anything goes wrong it is back at once, and the next race tries again.
//!
//! The view's frame and the boards over it are two pictures on SDL's side, laid over each other as the
//! overlay is.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Weak};
use std::time::Instant;

use deadrally_core::world::{Area, BoardsPicture, Ready, Rgba, Track3d};
use deadrally_core::{Game, TrackView};
use deadrally_gamedata::Camera;
use deadrally_view3d::{Adapters, Models, Pixels, Shape, View, View3d};
use sdl3::keyboard::Scancode;
use sdl3::pixels::PixelFormat;
use sdl3::rect::Rect;
use sdl3::render::{BlendMode, FRect, ScaleMode, Texture, TextureCreator, WindowCanvas};
use sdl3::video::WindowContext;

/// The rows of the view's frame, and of a smaller one for a computer that is too slow for it; it has as
/// many columns as its shape asks for.
const ROWS: [u32; 2] = [960, 800];
/// The work on a frame, in seconds, that leaves a computer's other programs and a slower moment some
/// room before the next one of a screen of 60 Hz; and how many of so many frames may take longer, five
/// seconds of them.
const LIMIT: f64 = 0.012;
const MAY: u32 = 15;
const WEIGHED: u32 = 300;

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
    chip: Chip,
    /// Whether there is a race that can show it, and whether something went wrong in that.
    in_race: bool,
    failed: bool,
    /// The view's frame and the boards on SDL's side, and those boards as they are there.
    frame: Option<(Texture<'a>, [u32; 2])>,
    boards: Option<Texture<'a>>,
    kept: BoardsPicture,
    /// The race's track, which is another one in each race; the rows of its frames, and how long those
    /// took.
    track: Weak<Track3d>,
    rows: u32,
    pace: Pace,
    /// Which painting of the world is in the frame and from where it is seen, and the moment of the
    /// last frame.
    drawn: Weak<()>,
    from: View,
    at: u64,
    /// The camera flies down from the picture from above, once there is a frame to begin with; and up
    /// to it again, which shows when it is there.
    comes: bool,
    goes: bool,
    /// The player wants a picture of the next one; and that.
    photo: bool,
    taken: Option<Photo>,
    /// How long the parts of the last frame took, in seconds.
    pub took: Took,
}

/// Whether the computer keeps up with the large frame: once it does not, it has the smaller one from the
/// next race on, until the game ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pace {
    frames: u32,
    late: u32,
    too_slow: bool,
}

impl Pace {
    /// A frame took so many seconds of work.
    fn add(&mut self, work: f64) {
        self.frames += 1;
        self.late += u32::from(work > LIMIT);
        if self.frames == WEIGHED {
            self.too_slow |= self.late > MAY;
            (self.frames, self.late) = (0, 0);
        }
    }

    fn rows(self) -> u32 {
        ROWS[usize::from(self.too_slow)]
    }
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
    /// Whether it was also made into a picture to save.
    pub saved: bool,
}

impl<'a> Race3d<'a> {
    pub fn new(models: Option<PathBuf>) -> Race3d<'a> {
        Race3d {
            models,
            chip: Chip::Unknown,
            in_race: false,
            failed: false,
            frame: None,
            boards: None,
            kept: BoardsPicture::default(),
            track: Weak::new(),
            rows: ROWS[0],
            pace: Pace::default(),
            drawn: Weak::new(),
            from: View::Above,
            at: 0,
            comes: false,
            goes: false,
            photo: false,
            taken: None,
            took: Took::default(),
        }
    }

    /// Whether `key` steps the view in the race that shows on `track`.
    pub fn has(key: Scancode, track: Option<TrackView>) -> bool {
        key == Scancode::V && track.is_some_and(|track| track.world.is_some())
    }

    /// Whether this computer cannot do it.
    pub fn is_out(&self) -> bool {
        matches!(self.chip, Chip::None)
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.chip, Chip::Ready(_))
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
    /// race give its world once they are. What to tell the player if that is not to be.
    pub fn prepare(&mut self, game: &mut Game, wanted: bool) -> Option<[&'static str; 2]> {
        let ready = game.world_ready();
        self.pass(ready.is_some());
        let wanted = wanted && !self.failed && !self.is_out();
        let mut problem = None;
        if wanted && matches!(ready, Some(Ready::Now | Ready::Soon)) {
            problem = self.start();
        } else {
            (self.comes, self.goes) = (false, false);
        }
        game.prepare_world(wanted);
        if let Some((track, _)) = game.world_ground() {
            self.race_on(track);
        }
        let whole = match (&mut self.chip, game.world_ground()) {
            (Chip::Ready(view), Some((track, ground))) if wanted => {
                view.take_ground(track, &ground)
            }
            _ => Ok(false),
        };
        let whole = whole.unwrap_or_else(|error| {
            problem = Some(self.fail(&error));
            false
        });
        game.show_world(whole);
        problem
    }

    /// Whether there is a race now that can show it: what went wrong in the last one is forgotten as it
    /// begins, and not before, or a chip that fails would be tried again and again in the menus.
    fn pass(&mut self, in_race: bool) {
        if in_race && !self.in_race {
            self.failed = false;
        }
        self.in_race = in_race;
    }

    /// The race is the one on this `track`. Within it the picture's size does not change.
    fn race_on(&mut self, track: &Arc<Track3d>) {
        if !std::ptr::eq(self.track.as_ptr(), Arc::as_ptr(track)) {
            self.track = Arc::downgrade(track);
            self.rows = self.pace.rows();
            (self.pace.frames, self.pace.late) = (0, 0);
        }
    }

    /// The frame drawn last took so many seconds of work in all.
    pub fn weigh(&mut self, work: f64) {
        // One of a pause is none, and one that is saved as a picture takes longer than the race does.
        if self.shows() && self.took.back > 0.0 && !self.took.saved {
            self.pace.add(work);
        }
    }

    /// The rows of the race's frames.
    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// Looks for the chip if nobody has yet, and whether that has been found.
    fn start(&mut self) -> Option<[&'static str; 2]> {
        if let Chip::Unknown = self.chip {
            let (tell, told) = channel();
            let models = self.models.clone();
            std::thread::spawn(move || {
                let (models, warnings) = models.as_deref().map(Models::load).unwrap_or_default();
                for warning in warnings {
                    eprintln!("warning: {warning}");
                }
                // Nobody listens once the game has ended.
                let _ = tell.send(View3d::new(Adapters::Chips, &models));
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
        let (Chip::Ready(view), Some(shown)) = (&mut self.chip, game.world()) else {
            return Ok(());
        };
        let (aspect, columns) = (game.frame().aspect, game.frame().width.max(1));
        let start = Instant::now();
        let from = match camera {
            _ if self.comes => View::Above,
            Camera::Above => View::Above,
            Camera::Tilted => View::Tilted,
            Camera::Chase => View::Chase,
            Camera::Bonnet => View::Bonnet,
        };
        // In a pause the world stands, and its frame with it: only the boards move, and the camera from
        // one view to another.
        let stands = std::ptr::eq(self.drawn.as_ptr(), Arc::as_ptr(&shown.world.painting))
            && self.from == from
            && !view.is_changing();
        let elapsed = moment.saturating_sub(std::mem::replace(&mut self.at, moment));
        let draws = !stands || self.photo;
        let size = [self.rows * aspect.0 / aspect.1, self.rows];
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
        self.took.draw = start.elapsed().as_secs_f64();

        // While the chip is at work on that.
        let start = Instant::now();
        let boards = game.world_boards();
        let changed = boards
            .map(|boards| boards.write(&mut self.kept))
            .unwrap_or_default();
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
                let taken = photo.then(|| with_boards(&pixels, kept));
                let across = size[0] - pixels.left;
                let place = Rect::new(pixels.left as i32, 0, across, size[1]);
                (texture.update(place, pixels.bytes, pixels.row), taken)
            })?;
            updated?;
            self.took.saved = taken.is_some();
            self.taken = taken;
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

/// The frame with the boards on it, as SDL lays them.
fn with_boards(frame: &Pixels, boards: &BoardsPicture) -> Photo {
    let [width, height] = frame.size.map(|side| side as usize);
    let left = frame.left as usize;
    // A place in the boards between two of their pixels, and how much of the second.
    let place = |at: usize, side: usize, boards: usize| {
        let at = ((at as f32 + 0.5) * boards as f32 / side as f32 - 0.5).max(0.0);
        let first = (at as usize).min(boards - 1);
        (first, (first + 1).min(boards - 1), at - first as f32)
    };
    let mut rgba = Vec::with_capacity(width * height * 4);
    for (y, line) in frame.bytes.chunks(frame.row).take(height).enumerate() {
        let (above, below, down) = place(y, height, boards.height);
        for x in 0..width {
            // What is left of it is under the status bar.
            let pixel = x
                .checked_sub(left)
                .map_or(&[0; 4][..], |x| &line[x * 4..][..4]);
            let (left, right, across) = place(x, width, boards.width);
            let four = [
                (above, left, (1.0 - down) * (1.0 - across)),
                (above, right, (1.0 - down) * across),
                (below, left, down * (1.0 - across)),
                (below, right, down * across),
            ];
            let part = |k: usize| -> f32 {
                let parts = four.iter().map(|&(row, column, part)| {
                    f32::from(boards.pixels[row * boards.width + column][k]) * part
                });
                parts.sum()
            };
            let there = part(3) / 255.0;
            for (k, &under) in pixel[..3].iter().enumerate() {
                rgba.push((f32::from(under) * (1.0 - there) + part(k) * there + 0.5) as u8);
            }
            rgba.push(255);
        }
    }
    Photo {
        rgba,
        size: (frame.size[0], frame.size[1]),
    }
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

    /// A computer that is too slow has the smaller frame from the next race on, and not before; a slow
    /// moment alone does not count.
    #[test]
    fn a_slow_race_has_the_next_one_in_a_smaller_frame() {
        let mut race3d = Race3d::new(None);
        let first = track();
        race3d.race_on(&first);
        for frame in 0..WEIGHED {
            race3d.pace.add(if frame < MAY { 1.0 } else { LIMIT });
        }
        let second = track();
        race3d.race_on(&second);
        assert_eq!(race3d.rows(), ROWS[0], "that was a moment");

        for _ in 0..WEIGHED {
            race3d.pace.add(LIMIT * 1.1);
        }
        race3d.race_on(&second);
        assert_eq!(race3d.rows(), ROWS[0], "still the same race");
        for work in [LIMIT / 2.0, LIMIT] {
            race3d.race_on(&track());
            assert_eq!(race3d.rows(), ROWS[1], "from here on");
            (0..WEIGHED).for_each(|_| race3d.pace.add(work));
        }
    }

    /// The end of one race and the start of the next are not one slow moment, and a picture that the
    /// player saves is none.
    #[test]
    fn only_a_race_s_own_frames_are_weighed() {
        let (mut race3d, painting) = (Race3d::new(None), Arc::new(()));
        race3d.drawn = Arc::downgrade(&painting);
        race3d.took.back = 0.001;
        for saved in [true, false] {
            race3d.took.saved = saved;
            race3d.weigh(LIMIT * 2.0);
        }
        assert_eq!((race3d.pace.frames, race3d.pace.late), (1, 1));
        race3d.race_on(&track());
        assert_eq!(race3d.pace, Pace::default());
    }

    /// With the view in 3D kept from the last start, a chip that fails would else be started again with
    /// every frame of the menus, each time in a thread of its own.
    #[test]
    fn a_chip_is_looked_for_in_a_race_alone_and_once() {
        let mut race3d = Race3d::new(None);
        assert_eq!(race3d.prepare(&mut Game::test_scene(), true), None);
        assert!(matches!(race3d.chip, Chip::Unknown), "no race yet");

        race3d.pass(true);
        race3d.fail(&"a test");
        for in_race in [true, false, false] {
            race3d.pass(in_race);
            assert!(race3d.failed);
        }
        race3d.pass(true);
        assert!(!race3d.failed, "the next race tries again");
    }
}
