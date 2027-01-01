//! The app's side of the 3D view: its own [`Race3d`], called for every frame in the order in which the
//! app's loop does, on a screen that is a window of SDL's dummy driver. What is on it is read back as it
//! would be seen.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use deadrally::race3d::Race3d;
use deadrally_core::Game;
use deadrally_core::host::ShownFrame;
use deadrally_core::world::{BoardsPicture, Ready};
use deadrally_gamedata::{Camera, VIEW_ROWS};
use deadrally_headless::monkey::{Fault, Look};
use deadrally_view3d::{Adapters, View};
use sdl3::pixels::{Color, PixelFormat};
use sdl3::rect::Rect;
use sdl3::render::{BlendMode, FRect, ScaleMode, TextureCreator, WindowCanvas};
use sdl3::video::WindowContext;

use crate::Common;
use crate::sight::{self, Sight};
use crate::told::Told;
use crate::watch::{BARE, MOST_COLUMNS, Now, ROWS, USUAL, Watch};

/// So long the view may take to be there, on a busy computer without a chip.
const NEVER: Duration = Duration::from_secs(240);
/// One frame in so many is kept as a picture of a moment picked at random, and one in so many is saved as a
/// player would.
const PICKED: u32 = 701;
const SAVED: u32 = 700;

type Sdl = (WindowCanvas, &'static TextureCreator<WindowContext>);

thread_local! {
    /// The one window of a process.
    static WINDOW: RefCell<Option<Sdl>> = const { RefCell::new(None) };
}

fn open() -> Result<Sdl, Box<dyn std::error::Error>> {
    sdl3::hint::set("SDL_VIDEO_DRIVER", "dummy");
    sdl3::hint::set("SDL_RENDER_DRIVER", "software");
    let sdl = sdl3::init()?;
    let window = sdl.video()?.window("hunt3d", MOST_COLUMNS, ROWS);
    let canvas = window.build()?.into_canvas();
    let creator = Box::leak(Box::new(canvas.texture_creator()));
    // It ends with the process.
    std::mem::forget(sdl);
    Ok((canvas, creator))
}

pub struct Screen {
    sdl: Option<Sdl>,
    pub race3d: Race3d<'static>,
    shown: ShownFrame,
    /// What is on it, as far as the race's shape goes, and the boards there.
    pixels: Vec<u8>,
    size: [u32; 2],
    /// That shape, as the game gives it.
    aspect: (u32, u32),
    boards: BoardsPicture,
    pub watch: Watch,
    sight: Option<Sight>,
    pub told: Told,
    closely: u32,
    /// For how many frames the view has been coming, and after how many of them the race stands until it is
    /// there: it is made at a thread's own pace, and a tool's race is faster than a player's.
    coming: u32,
    patience: u32,
    chance: u32,
    asked: bool,
    /// What the work on a frame is said to have taken, in seconds: so little or so much that the next race has
    /// frames of another size.
    work: f64,
}

impl Screen {
    pub fn new(common: &Common, name: String, seed: u32) -> Result<Screen, String> {
        let sdl = WINDOW.take().map_or_else(open, Ok);
        let sdl = sdl.map_err(|error| format!("no window: {error}"))?;
        let models = common.models.clone();
        let adapters = if common.any {
            Adapters::Any
        } else {
            Adapters::Chips
        };
        let mut race3d = Race3d::new(
            models.clone(),
            VIEW_ROWS[seed as usize / 2 % VIEW_ROWS.len()],
        );
        if common.any {
            race3d.take_any_adapter();
        }
        Ok(Screen {
            sdl: Some(sdl),
            race3d,
            shown: ShownFrame::default(),
            pixels: vec![0; (USUAL[0] * USUAL[1] * 4) as usize],
            size: USUAL,
            aspect: (16, 10),
            boards: BoardsPicture::default(),
            watch: Watch::default(),
            sight: (common.closely > 0).then(|| Sight::new(adapters, models)),
            told: Told::new(name, &common.out, common.pictures),
            closely: common.closely,
            coming: 0,
            patience: seed.wrapping_mul(2_654_435_761) >> 27,
            chance: seed | 1,
            asked: false,
            work: if seed.is_multiple_of(2) { 0.001 } else { 0.020 },
        })
    }

    /// One in `count`, by the screen's own numbers.
    fn one_in(&mut self, count: u32) -> bool {
        self.chance = self
            .chance
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.chance >> 8).is_multiple_of(count)
    }

    fn prepare(&mut self, game: &mut Game, wanted: bool) -> Result<(), Fault> {
        let problem = self.race3d.prepare(game, wanted, VIEW_ROWS[0]);
        problem.map_or(Ok(()), |lines| Err(failed(lines)))
    }

    /// The frame of `look`, as the app's loop has it. Whether it is in 3D.
    pub fn show(&mut self, game: &mut Game, look: &Look) -> Result<bool, Fault> {
        let wanted = self.race3d.wants(look.camera) && !look.original;
        self.prepare(game, wanted)?;
        self.coming = if self.race3d.is_coming() {
            self.coming + 1
        } else {
            0
        };
        if self.coming > self.patience {
            let start = Instant::now();
            if game.world_ready() == Some(Ready::Now) {
                self.told.count("times the view was waited for");
            }
            while self.race3d.is_coming() && game.world_ready() == Some(Ready::Now) {
                if start.elapsed() > NEVER {
                    return Err(Fault::new("the view is never there", ""));
                }
                std::thread::sleep(Duration::from_millis(1));
                self.prepare(game, wanted)?;
            }
        }
        game.draw_between(look.fraction);
        let (canvas, creator) = self.sdl.as_mut().expect("there from the start");
        let problem = self.race3d.draw(game, creator, (look.moment, look.camera));
        if let Some(lines) = problem {
            return Err(failed(lines));
        }
        let changed = self.shown.change(&game.frame()) | self.race3d.changes();
        let shows = self.race3d.shows();
        self.aspect = game.frame().aspect;
        let (across, down) = self.aspect;
        let size = [(ROWS * across / down.max(1)).clamp(1, MOST_COLUMNS), ROWS];
        if size != self.size {
            (self.size, self.told.size) = (size, size);
            self.pixels.resize((size[0] * size[1] * 4) as usize, 0);
        }
        if changed {
            self.told.last.clone_from(&self.pixels);
        }
        if changed && shows {
            let sdl = |error: sdl3::Error| Fault::new("SDL fails", &error.to_string());
            let [r, g, b] = BARE;
            canvas.set_draw_color(Color::RGB(r, g, b));
            canvas.clear();
            let target = FRect::new(0.0, 0.0, size[0] as f32, size[1] as f32);
            self.race3d.lay(canvas, target).map_err(sdl)?;
            read_back(canvas, size, &mut self.pixels).map_err(sdl)?;
        }
        if !shows {
            let asked = std::mem::take(&mut self.asked);
            self.race3d.take_photo();
            if asked {
                self.told.count("pictures asked for as the view went");
            }
            self.look_from_above(game, look, changed);
            return Ok(false);
        }
        // How long this computer waits for the chip has no part in it.
        self.race3d.took.waited = 0.0;
        self.race3d.weigh((self.work, 0.0), 1.0 / 60.0);
        self.look(game, look)?;
        Ok(true)
    }

    /// The picture from above is on the screen: a small copy of it is enough, and only near a flight.
    fn look_from_above(&mut self, game: &Game, look: &Look, changed: bool) {
        if !changed || game.track_view().is_none() || look.original {
            return;
        }
        let frame = game.frame();
        let of = [frame.width as usize, frame.height as usize];
        let mut rgba = vec![0; of[0] * of[1] * 4];
        frame.write_rgba(&mut rgba);
        let (from, to) = (rgba.as_chunks::<4>().0, self.pixels.as_chunks_mut::<4>().0);
        let [width, height] = self.size.map(|side| side as usize);
        for (y, row) in to.chunks_mut(width).enumerate() {
            let line = y * of[1] / height * of[0];
            for (x, pixel) in row.iter_mut().enumerate() {
                *pixel = from[line + x * of[0] / width];
            }
        }
        self.watch
            .look_from_above(look.moment, look.tick, &self.pixels, &mut self.told);
    }

    /// Looks at the frame on the screen.
    fn look(&mut self, game: &mut Game, look: &Look) -> Result<(), Fault> {
        if let Some(boards) = game.world_boards() {
            boards.write(&mut self.boards);
        }
        let from = self.race3d.seen_from();
        let view = self
            .race3d
            .view()
            .ok_or_else(|| Fault::new("no view", ""))?;
        let stand = view.stand().ok_or_else(|| Fault::new("no camera", ""))?;
        let changing = view.is_changing();
        let shown = game.world().ok_or_else(|| Fault::new("no world", ""))?;
        let world = shown.world;
        let now = Now {
            tick: look.tick,
            moment: look.moment,
            world,
            stand,
            from,
            changing,
            light: shown.light,
            screen: &self.pixels,
            size: self.size,
            boards: &self.boards,
        };
        self.watch.frame(&now, &mut self.told)?;
        let kind = match (from, changing) {
            (View::Above, _) => "above",
            (_, true) => "flying",
            (View::Tilted, _) => "tilted",
            (View::High, _) => "high",
            (View::Chase, _) => "chase",
            (View::Bonnet, _) => "bonnet",
        };
        let still = if game.track_view().is_none() {
            "-still"
        } else {
            ""
        };
        let sky = world.weather.sky.name();
        self.told
            .count(&format!("frames in 3D of {} rows", self.race3d.rows()));
        self.told
            .count(&format!("frames in 3D, {kind}{still}, {sky}"));
        if let Some(photo) = self.race3d.take_photo() {
            self.judge_photo(&photo, look.tick);
        }
        if self.closely > 0 && self.one_in(self.closely) {
            self.look_closely(game, look, stand)?;
        }
        if self.one_in(PICKED) {
            let name = format!("picked-{}-{kind}{still}-{sky}", look.tick);
            self.told.picture(&name, (&self.pixels, self.size));
        }
        if self.one_in(SAVED) {
            self.race3d.ask_for_photo();
            self.asked = true;
        }
        Ok(())
    }

    fn look_closely(
        &mut self,
        game: &Game,
        look: &Look,
        stand: deadrally_view3d::Stand,
    ) -> Result<(), Fault> {
        let (Some(sight), Some(shown)) = (&mut self.sight, game.world()) else {
            return Ok(());
        };
        let rows = self.race3d.rows();
        let (across, down) = game.frame().aspect;
        let size = [rows * across / down, rows];
        let frame = sight::Frame {
            tick: look.tick,
            from: self.race3d.seen_from(),
            stand,
            size,
            on: self.size,
            screen: &self.pixels,
            boards: &self.boards,
        };
        self.watch.walls(&shown.world.track);
        let Some((_, walls)) = &self.watch.walls else {
            return Ok(());
        };
        let Some(view) = self.race3d.view() else {
            return Ok(());
        };
        let (canvas, creator) = self.sdl.as_mut().expect("there from the start");
        let (on, light) = (self.size, (shown.light * 255.0 + 0.5) as u8);
        let laid = |rgba: &[u8]| {
            let laid = lay_alone((canvas, creator), (rgba, size, light), on);
            laid.map_err(|error| Fault::new("SDL fails", &error.to_string()))
        };
        sight.look((game, view, walls), &frame, laid, &mut self.told)
    }

    /// A picture the player saves is what the screen has.
    fn judge_photo(&mut self, photo: &deadrally::race3d::Photo, tick: u32) {
        self.asked = false;
        self.told.count("pictures saved");
        // It is as large as the frame, if that is larger than this screen.
        let rows = self.race3d.rows().max(ROWS);
        let (across, down) = self.aspect;
        if photo.size != (rows * across / down, rows) {
            let text = format!("{:?}", photo.size);
            self.told
                .odd("a saved picture of another size", (tick, &text), None);
            return;
        }
        let (saved, seen) = (
            photo.rgba.as_chunks::<4>().0,
            self.pixels.as_chunks::<4>().0,
        );
        let of = [photo.size.0, photo.size.1].map(|side| side as usize);
        let [width, height] = self.size.map(|side| side as usize);
        let pairs = seen.iter().enumerate().step_by(7).map(|(at, pixel)| {
            let (x, y) = (at % width * of[0] / width, at / width * of[1] / height);
            (&saved[y * of[0] + x], pixel)
        });
        let all = pairs.len();
        let off = pairs
            .filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 48))
            .count();
        let share = off as f32 / all as f32;
        self.told
            .most("part of a saved picture that is another", share);
        if share > 0.02 {
            let text = format!("{:.1} % of it", share * 100.0);
            let at = (tick, &text[..]);
            let told = &mut self.told;
            if told.odd("a saved picture is another", at, Some(&self.pixels)) {
                let name = format!("a-saved-picture-is-another-{tick}-it");
                told.picture(&name, (&photo.rgba, photo.size.into()));
            }
        }
    }

    pub fn step(&mut self, from: Camera, to: Camera) {
        if self.race3d.view().is_some_and(|view| view.is_changing()) {
            self.told.count("V in a flight");
        }
        self.race3d.step(from, to);
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        WINDOW.set(self.sdl.take());
    }
}

/// What is on the screen, as far as `size` goes.
fn read_back(canvas: &WindowCanvas, size: [u32; 2], to: &mut [u8]) -> Result<(), sdl3::Error> {
    let read = canvas.read_pixels(Rect::new(0, 0, size[0], size[1]))?;
    let read = read.convert_format(PixelFormat::RGBA32)?;
    let row = read.pitch() as usize;
    read.with_lock(|bytes| {
        let rows = to.chunks_mut(size[0] as usize * 4).zip(bytes.chunks(row));
        rows.for_each(|(to, from)| to.copy_from_slice(&from[..to.len()]));
    });
    Ok(())
}

/// A frame of `size` on a screen of `on`, made larger and with so much of its light as the app's own is
/// ([`Race3d::lay`]).
fn lay_alone(
    (canvas, creator): (&mut WindowCanvas, &TextureCreator<WindowContext>),
    (rgba, size, light): (&[u8], [u32; 2], u8),
    on: [u32; 2],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut texture = creator.create_texture_static(PixelFormat::RGBA32, size[0], size[1])?;
    texture.set_blend_mode(BlendMode::None);
    texture.set_scale_mode(ScaleMode::Linear);
    texture.set_color_mod(light, light, light);
    texture.update(None, rgba, size[0] as usize * 4)?;
    canvas.clear();
    canvas.copy(
        &texture,
        None,
        Some(FRect::new(0.0, 0.0, on[0] as f32, on[1] as f32)),
    )?;
    let mut pixels = vec![0; (on[0] * on[1] * 4) as usize];
    read_back(canvas, on, &mut pixels)?;
    Ok(pixels)
}

fn failed(lines: [&str; 2]) -> Fault {
    Fault::new("the 3D view fails", &lines.join(", "))
}
