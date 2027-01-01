//! The monkey's own frontend: it starts the game as the app does with HD and all of DeadRally's
//! settings on, keeps its files, does the acts, and checks the rules after every tick.

use std::collections::BTreeMap;
use std::sync::Arc;

use deadrally_core::host::{KeyList, Note, Viewport, letterbox, race_columns};
use deadrally_core::{
    AUDIO_CHANNELS, AUDIO_FRAMES_PER_TICK, Frame, Game, Helpers, InputEvent, Key, PadAxis,
    PadButton, TICK_NANOS,
};
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::car_pictures::CarPictures;
use deadrally_gamedata::cups::{CupKind, CupsWon};
use deadrally_gamedata::dr_cfg::DrCfg;
use deadrally_gamedata::practice::PracticeBest;
use deadrally_gamedata::save_game::{AUTOSAVE_SLOT, SLOTS};
use deadrally_gamedata::today::TodaysDrive;
use deadrally_gamedata::{GameSettings, HdPicture, LOOK_AHEAD_MOST, Validation};

use super::act::{Act, CONFIG, CUPS, Harm, PRACTICE, TODAY};
use super::campaigns::{self, Stage};
use super::eye::{Eye, Look, Opens};
use super::picture::{Closeness, Picture};
use super::rules::{self, Standing, fields};
use super::{Chance, Fault};

/// A race driven to its end by the computer takes less, the time under a box not counted.
const LONGEST_RACE: u32 = 30_000;
/// The way to the main menu with Escape takes less, the end's animation and all; and Escape goes
/// down so often on it.
const LONGEST_HOME: u32 = 12_000;
const ESCAPE_EVERY: u32 = 25;
/// So many saved games are loaded again in one run: each takes another start of the game.
const SAVES_CHECKED: u32 = 6;
/// The time from one frame of a film to the next: a screen of 60 Hz.
const FRAME: u64 = 16_666_667;

/// What each run starts from.
pub struct World {
    pub validation: Validation,
    pub pictures: CarPictures,
    /// Who shows the races besides the game itself.
    pub eyes: Option<Opens>,
}

/// How a run is played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    AsTheApp,
    /// The races that begin in these ticks without HD.
    WithoutHd(Vec<u32>),
    /// With nobody to help with the pictures, of which these frames are compared roughly.
    Alone(Vec<u32>),
    /// Without the eye: V steps nothing, and every frame is the picture from above; so are these.
    FromAbove(Vec<u32>),
}

/// The app's threads as one: it does the pieces from the last to the first.
#[derive(Debug)]
struct Backwards;

impl Helpers for Backwards {
    fn share(&self, pieces: usize, work: &(dyn Fn(usize) + Sync)) {
        (0..pieces).rev().for_each(work);
    }

    fn hands(&self) -> usize {
        4
    }
}

/// How often what came about, for the report.
pub type Tally = BTreeMap<String, u64>;

pub struct Host<'a> {
    world: &'a World,
    seed: u32,
    starts: u32,
    pub game: Game,
    pub tick: u32,
    /// The files, and the last whole one of each that was harmed.
    files: Vec<Option<Vec<u8>>>,
    whole: Vec<Option<Vec<u8>>>,
    picture: HdPicture,
    settings: GameSettings,
    smart: bool,
    original: bool,
    window: (u32, u32),
    day: u32,
    away: bool,
    held: Vec<Key>,
    /// The screen after the last tick ([`Game::screen_trace`]).
    pub screen: String,
    /// Since when Escape alone is pressed.
    pub home: Option<u32>,
    drives: bool,
    moving: u32,
    /// The columns of the race under way.
    columns: u32,
    /// The campaign after the last tick, and its drivers.
    trace: String,
    standing: Option<Standing>,
    saves_checked: u32,
    way: Way,
    /// The ticks in which a race began.
    pub began: Vec<u32>,
    /// A sum of the race and the campaign after each tick; and the tick and a sum of each frame, where
    /// those are compared.
    pub trail: Vec<u64>,
    pub pictures: Vec<Picture>,
    frames: u32,
    /// How many of the game's own there have been of a race that moves since the eye showed it. The first ones
    /// have some pixels a shade off, as every one has whose status bar is painted anew
    /// (`crates/hunt3d/src/drives.rs` looks at those).
    since_eye: u32,
    /// Who shows the races besides, and until when every frame of a screen is drawn.
    eye: Option<Box<dyn Eye>>,
    film: u32,
    /// What was wrong with the frame before a key.
    broken: Option<Fault>,
    /// The tick drawn last, and the part of the way to the next one.
    drawn: (u32, f64),
    pub tally: Tally,
    /// The screens passed and since when.
    pub screens: Vec<(u32, String)>,
    list: KeyList,
    note: Note,
    samples: Vec<i16>,
    rgba: Vec<u8>,
}

impl<'a> Host<'a> {
    /// The game started for the first time in the run of `seed`.
    pub fn new(world: &'a World, seed: u32, way: Way) -> Host<'a> {
        let mut chance = Chance::new(u64::from(seed) << 8);
        let assets = Assets::load(&world.validation).expect("the data has been read before");
        let stage = Stage::ALL[seed as usize / 6 % Stage::ALL.len()];
        let specs = &assets.menu.texts.campaign.cars;
        let best = stage == Stage::Last && super::is_calm(seed);
        let car = if best { 5 } else { seed as usize % 6 };
        let auto = campaigns::save(stage, car, specs, &mut chance);
        let known = (&specs[..], &assets.menu.default_config);
        let files = campaigns::files(auto, known, &mut chance);
        let sky = deadrally_gamedata::Sky::ALL[chance.below(4) as usize];
        let mut host = Host {
            world,
            seed,
            starts: 0,
            game: Game::test_scene(),
            tick: 0,
            whole: files.clone(),
            files,
            picture: HdPicture {
                slick: true,
                panel: deadrally_gamedata::RacePanel::Sharp,
                look_ahead: 2,
                smooth_motion: true,
                keys: true,
                lap_times: true,
                shake: true,
                map: true,
                sky,
                // The 3D view, V's, is drawn by the graphics chip.
                camera: deadrally_gamedata::Camera::Above,
            },
            settings: GameSettings {
                quick_screens: true,
                stakes: true,
                autosave: true,
                stereo: true,
                pause_unfocused: true,
                changing_sky: chance.below(2) == 0,
                quick_start: true,
            },
            smart: chance.below(4) > 0,
            original: false,
            window: (2560, 1600),
            day: 20_261_231,
            away: false,
            held: Vec::new(),
            screen: String::new(),
            home: None,
            drives: false,
            moving: 0,
            columns: 0,
            trace: String::new(),
            standing: None,
            saves_checked: 0,
            began: Vec::new(),
            way,
            trail: Vec::new(),
            pictures: Vec::new(),
            frames: 0,
            since_eye: u32::MAX,
            eye: None,
            film: 0,
            broken: None,
            drawn: (u32::MAX, 0.0),
            tally: Tally::new(),
            screens: Vec::new(),
            list: KeyList::default(),
            note: Note::default(),
            samples: Vec::new(),
            rgba: Vec::new(),
        };
        if world.eyes.is_some() {
            for _ in 0..seed / 4 % 4 {
                host.picture.camera = host.picture.camera.next();
            }
        }
        host.count(&format!("runs from {stage:?}"));
        host.start(assets);
        host
    }

    fn count(&mut self, what: &str) {
        *self.tally.entry(what.to_owned()).or_default() += 1;
    }

    /// As the app's `run`, in its order.
    fn start(&mut self, assets: Assets) {
        let file = |at: usize| self.files[at].as_deref();
        let config = file(CONFIG).and_then(DrCfg::parse);
        let config = config.unwrap_or_else(|| assets.menu.default_config.clone());
        let mut game = Game::with_seed(assets, config, self.seed.wrapping_add(self.starts));
        game.set_saved_games(self.files[..SLOTS].to_vec());
        game.set_hd_race(true);
        game.set_hd_picture(self.picture);
        game.set_smart_opponents(self.smart);
        game.set_free_races(true);
        // A page more to turn with a key would be another race for the keys after it.
        game.set_hd_help(!super::is_without_hd(self.seed));
        game.save_itself(self.files[AUTOSAVE_SLOT].clone());
        game.set_game_settings(self.settings);
        game.set_hit_sounds(true);
        game.set_car_pictures(self.world.pictures.clone());
        let best = file(PRACTICE).and_then(PracticeBest::parse);
        game.set_practice_best(best.unwrap_or_default());
        for (at, kind) in (CUPS..).zip(CupKind::ALL) {
            game.set_cups_won(kind, file(at).and_then(CupsWon::parse).unwrap_or_default());
        }
        game.set_todays_drive(file(TODAY).and_then(TodaysDrive::parse));
        game.set_today(Some(self.day));
        game.set_wide_race(Some(race_columns(self.window.0, self.window.1)));
        if !matches!(self.way, Way::Alone(_)) {
            game.set_helpers(Arc::new(Backwards));
        }
        game.sharpen_menus();
        let eyes = self.world.eyes.as_ref();
        self.keep_tally();
        self.eye = eyes
            .filter(|_| self.way == Way::AsTheApp)
            .map(|open| open(self.seed, self.starts));
        self.game = game;
        self.starts += 1;
        self.held.clear();
        self.screen.clear();
        (self.original, self.drives, self.moving) = (false, false, 0);
        self.trace.clear();
        self.standing = None;
    }

    /// Adds what the eye has counted.
    pub fn keep_tally(&mut self) {
        let counted = self.eye.as_mut().map(|eye| eye.take_tally());
        for (what, count) in counted.unwrap_or_default() {
            let all = self.tally.entry(what.clone()).or_default();
            *all = if what.starts_with("longest") {
                count.max(*all)
            } else {
                *all + count
            };
        }
    }

    fn restart(&mut self) {
        let assets = Assets::load(&self.world.validation).expect("read before");
        self.count("starts of the game");
        self.start(assets);
    }

    fn harm(&mut self, at: usize, harm: Harm) {
        if harm == Harm::Back {
            self.files[at].clone_from(&self.whole[at]);
            return;
        }
        let Some(file) = self.files[at].take() else {
            return;
        };
        self.whole[at] = Some(file.clone());
        self.count("files harmed");
        self.files[at] = match harm {
            Harm::Cut(left) => Some(file[..file.len() * usize::from(left) / 1000].to_vec()),
            Harm::Old => rules::older(at, &file),
            Harm::Gone | Harm::Back => None,
        };
    }

    pub fn apply(&mut self, act: Act) -> Result<(), Fault> {
        match act {
            // Only the way home counts until it is over.
            Act::Key { .. } | Act::Pad { .. } | Act::Away(_) | Act::Drive
                if self.home.is_some() => {}
            Act::Key { key, pressed } => self.key(key, pressed),
            Act::Pad { what, value } => self.pad(what, value),
            Act::Drive => {
                self.game.drive_player();
                self.drives = self.game.is_racing();
            }
            Act::Home => {
                self.let_go();
                self.pad(6, 0);
                self.away = false;
                self.home.get_or_insert(self.tick);
            }
            Act::Frame(hundredths) => return self.frame(f64::from(hundredths.min(99)) / 100.0),
            Act::Film(ticks) => self.film = self.film.max(self.tick + ticks),
            Act::Window(width, height) => {
                self.window = (width, height);
                let columns = race_columns(width, height);
                self.game.set_wide_race(Some(columns));
            }
            Act::Day(day) => {
                self.day = day;
                self.game.set_today(Some(day));
            }
            Act::Away(away) => self.away = away,
            Act::Start { settings, harm } => {
                self.turn(settings);
                if let Some((at, harm)) = harm {
                    self.harm(at, harm);
                }
                self.restart();
            }
        }
        Ok(())
    }

    /// The settings of these bits turned, as a player may with the config file.
    fn turn(&mut self, bits: u16) {
        let (picture, settings) = (&mut self.picture, &mut self.settings);
        let switches = [
            &mut picture.slick,
            &mut picture.smooth_motion,
            &mut picture.shake,
            &mut picture.map,
            &mut picture.lap_times,
            &mut picture.keys,
            &mut settings.quick_screens,
            &mut settings.stakes,
            &mut settings.autosave,
            &mut settings.stereo,
            &mut settings.pause_unfocused,
            &mut settings.changing_sky,
            &mut settings.quick_start,
            &mut self.smart,
        ];
        for (bit, switch) in switches.into_iter().enumerate() {
            *switch ^= bits & 1 << bit != 0;
        }
    }

    /// A key as the app has it: some it keeps for itself (its `switches`).
    fn key(&mut self, key: Key, pressed: bool) {
        self.held.retain(|&held| held != key);
        if pressed {
            self.held.push(key);
        }
        let mut picture = self.picture;
        match key {
            Key::F12 => {}
            Key::F6 | Key::F7 | Key::F8 | Key::F9 | Key::F10 | Key::F11 if !pressed => {}
            Key::F9 | Key::F11 => {
                self.original = !self.original;
                self.game.show_original(self.original);
            }
            Key::F6 => picture.keys = !picture.keys,
            Key::F7 => picture.slick = !picture.slick,
            Key::F8 => picture.panel = picture.panel.next(),
            Key::V if pressed && self.steps_view() => {
                // The app has drawn every tick before it takes a key.
                self.draw_for_key();
                let from = picture.camera;
                picture.camera = from.next();
                if let Some(eye) = &mut self.eye {
                    eye.step(from, picture.camera);
                }
                self.count("views gone to");
                self.game.input(InputEvent::Key { key, pressed });
            }
            Key::F10 => picture.look_ahead = (picture.look_ahead + 1) % (LOOK_AHEAD_MOST + 1),
            _ => self.game.input(InputEvent::Key { key, pressed }),
        }
        if picture != self.picture {
            self.picture = picture;
            self.game.set_hd_picture(picture);
        }
    }

    /// The eye shows the tick as it is, a frame of no account but for a fault in it; if it has not yet: a
    /// frame that goes back in time would end a flight.
    fn draw_for_key(&mut self) {
        if self.drawn.0 == self.tick {
            return;
        }
        self.drawn = (self.tick, 0.0);
        let look = self.look(0.0);
        if let Some(eye) = &mut self.eye
            && let Err(fault) = eye.show(&mut self.game, &look)
        {
            self.broken.get_or_insert(fault);
        }
    }

    fn look(&self, fraction: f64) -> Look {
        Look {
            moment: u64::from(self.tick) * TICK_NANOS + (fraction * TICK_NANOS as f64) as u64,
            fraction,
            tick: self.tick,
            camera: self.picture.camera,
            original: self.original,
        }
    }

    /// Whether V steps the view.
    fn steps_view(&self) -> bool {
        let track = self.game.track_view().filter(|_| self.game.is_racing());
        self.eye.is_some() && track.is_some_and(|track| track.world.is_some())
    }

    fn let_go(&mut self) {
        for key in std::mem::take(&mut self.held) {
            self.key(key, false);
        }
    }

    /// The gamepad: its buttons, its stick, and whether there is one. SDL lets go of all of one that is
    /// pulled out.
    fn pad(&mut self, what: u8, value: i16) {
        if what > 5 && value == 0 {
            for what in 0..6 {
                self.pad(what, 0);
            }
        }
        self.game.input(match what {
            0..4 => InputEvent::PadButton {
                button: PadButton::ALL[usize::from(what)],
                pressed: value != 0,
            },
            4 => InputEvent::PadAxis {
                axis: PadAxis::StickX,
                value,
            },
            5 => InputEvent::PadAxis {
                axis: PadAxis::StickY,
                value,
            },
            _ => InputEvent::PadConnected {
                connected: value != 0,
            },
        });
    }

    /// The frame so far after the last tick as the app draws it, whose size must be the window's.
    fn frame(&mut self, fraction: f64) -> Result<(), Fault> {
        self.frames += 1;
        // Nor does any other frame go back with an eye, or for the run it is compared with.
        let fraction = match self.drawn {
            (tick, at) if tick == self.tick && self.world.eyes.is_some() => fraction.max(at),
            _ => fraction,
        };
        self.drawn = (self.tick, fraction);
        let look = self.look(fraction);
        match &mut self.eye {
            Some(eye) => {
                if eye.show(&mut self.game, &look)? {
                    self.count("frames drawn in 3D");
                    self.since_eye = 0;
                    return Ok(());
                }
            }
            None => self.game.draw_between(fraction),
        }
        let frame = self.game.frame();
        let racing = self.game.is_racing().then_some(self.columns);
        let window = race_columns(self.window.0, self.window.1);
        rules::check_size(&frame, racing.unwrap_or(window), racing.is_some())?;
        let Frame {
            width,
            height,
            aspect,
            ..
        } = frame;
        self.rgba.resize(width as usize * height as usize * 4, 0);
        frame.write_rgba(&mut self.rgba);
        if self.game.track_view().is_some() || !self.game.is_racing() {
            self.since_eye = self.since_eye.saturating_add(1);
        }
        if super::is_alone(self.seed) || self.world.eyes.is_some() {
            // The first ones after the eye's, which in a pause are all until its end.
            let roughly = match &self.way {
                Way::Alone(frames) | Way::FromAbove(frames) => {
                    frames.binary_search(&self.frames).is_ok()
                }
                _ => self.since_eye <= 2,
            };
            let at = (self.frames, self.tick);
            let closeness = if roughly {
                let stands = self.game.track_view().is_none();
                Closeness::Roughly { stands }
            } else {
                Closeness::Exactly
            };
            let picture = Picture::new(at, &self.rgba, width as usize, closeness);
            self.pictures.push(picture);
        }
        // What the app lays over it.
        let view = letterbox(self.window.0, self.window.1, aspect);
        self.note.show(&[&format!("TICK {}", self.tick)]);
        let mut over = vec![self.note.shown().map(|(_, note)| note.place(view))];
        over.push(self.game.track_view().map(|track| {
            let on = |on: bool| if on { "ON" } else { "OFF" };
            let items = [
                format!("F7 SLICK {}", on(self.picture.slick)),
                format!("F8 PANEL {}", self.picture.panel.name()),
                format!("M MAP {}", on(self.picture.map)),
                format!("N {}", self.picture.sky.name()),
            ];
            self.list.picture(&items.map(|item| (item, false)));
            self.list.place(track, view)
        }));
        let inside = |over: Viewport| {
            over.x >= view.x
                && over.y >= view.y
                && over.x + over.width <= view.x + view.width
                && over.y + over.height <= view.y + view.height
        };
        if !over.iter().flatten().all(|&over| inside(over)) {
            let told = format!("{over:?} over {view:?}");
            return Err(Fault::new("a note outside the picture", &told));
        }
        self.count("frames drawn");
        Ok(())
    }

    /// Escape alone, but where it is no answer: Y leaves the box it opens in a race, the paint and an
    /// offer want Enter, as in the original, and the question before leaving a cup a yes.
    fn way_home(&mut self) -> Result<(), Fault> {
        let Some(since) = self.home else {
            return Ok(());
        };
        let took = self.tick - since;
        if self.screen.starts_with("Main") {
            self.home = None;
            self.count("ways home");
            let longest = self.tally.entry("longest way home, ticks".into());
            let longest = longest.or_default();
            *longest = u64::from(took).max(*longest);
            return Ok(());
        }
        if took > LONGEST_HOME {
            let at = rules::name(&self.screen);
            return Err(Fault::new(format!("no way home from {at}"), &self.screen));
        }
        let half = took % (2 * ESCAPE_EVERY) >= ESCAPE_EVERY;
        let key = match rules::name(&self.screen).as_str() {
            "CarPaint" | "YesNo Offer" => Key::Enter,
            "YesNo LeaveCup" if self.screen.ends_with("yes: true }") => Key::Enter,
            "YesNo LeaveCup" => Key::Y,
            _ if half && self.game.is_racing() => Key::Y,
            _ => Key::Escape,
        };
        match took % ESCAPE_EVERY {
            0 => self.key(key, true),
            2 => self.let_go(),
            _ => {}
        }
        Ok(())
    }

    /// A tick, as the app's loop has it, and all rules after it.
    pub fn tick(&mut self) -> Result<(), Fault> {
        self.broken.take().map_or(Ok(()), Err)?;
        self.way_home()?;
        self.game.input(InputEvent::Away {
            away: self.away && self.settings.pause_unfocused,
        });
        let columns = race_columns(self.window.0, self.window.1);
        let plain = matches!(&self.way, Way::WithoutHd(began) if began.contains(&self.tick));
        if plain {
            self.game.set_hd_race(false);
        }
        self.game.tick();
        if plain {
            self.game.set_hd_race(true);
        }
        self.samples.clear();
        self.game.take_audio(&mut self.samples);
        if self.samples.len() != AUDIO_FRAMES_PER_TICK * AUDIO_CHANNELS {
            let samples = self.samples.len().to_string();
            return Err(Fault::new("sound of a wrong length", &samples));
        }
        self.picture = self.game.hd_picture();
        self.settings = self.game.game_settings();
        self.smart = self.game.smart_opponents();
        self.game.take_sky_turned();
        self.race(columns)?;
        self.campaign()?;
        self.keep_files()?;
        self.tick += 1;
        if self.game.quit_requested() {
            self.restart();
        }
        self.film()
    }

    /// The frames that a screen has until the next tick, while they are all drawn.
    fn film(&mut self) -> Result<(), Fault> {
        let now = u64::from(self.tick) * TICK_NANOS;
        let mut due = now.next_multiple_of(FRAME);
        while self.tick <= self.film && due < now + TICK_NANOS {
            self.frame((due - now) as f64 / TICK_NANOS as f64)?;
            due += FRAME;
        }
        Ok(())
    }

    /// The race under way: it comes to its end.
    fn race(&mut self, columns: u32) -> Result<(), Fault> {
        let race = self.game.race_trace();
        self.trail.push(race.as_deref().map_or(0, rules::sum));
        let Some(race) = race else {
            if self.drives && self.screen.ends_with(" over") {
                self.count("races driven to their end");
            }
            (self.moving, self.drives, self.columns) = (0, false, 0);
            return Ok(());
        };
        if self.columns == 0 {
            self.columns = columns;
            self.began.push(self.tick);
            // As without HD, whose menus have fewer rows for a tick: the same row is chosen after it.
            if super::is_without_hd(self.seed) {
                self.game.set_hd_race(false);
                self.game.set_hd_race(true);
            }
            let cars = race.matches(" | ").count();
            let screen = self.game.screen_trace().unwrap_or_default();
            match rules::name(&screen).as_str() {
                "Race" if cars == 2 => self.count("race: the Adversary"),
                "Race" => self.count("race: campaign"),
                name if name.starts_with("Practice") => self.count("race: practice"),
                _ => {
                    let set = rules::set_to(&screen);
                    let parts = ["car", "rules", "sky", "cup"]
                        .into_iter()
                        .zip(set.split(", "));
                    for (part, set) in parts {
                        self.count(&format!("race: quick, {part} {set}"));
                    }
                }
            }
        }
        if self.drives {
            self.moving += u32::from(self.game.track_view().is_some());
        }
        let ends = !self.screen.starts_with("Practice");
        if self.moving > LONGEST_RACE && ends {
            let at = rules::name(&self.screen);
            return Err(Fault::new(format!("{at} runs for ever"), &race));
        }
        Ok(())
    }

    /// The campaign: what changed it in this tick was the screen before it.
    fn campaign(&mut self) -> Result<(), Fault> {
        let screen = self.game.screen_trace().unwrap_or_default();
        let (before, now) = (rules::name(&self.screen), rules::name(&screen));
        *self.tally.entry(format!("ticks on {now}")).or_default() += 1;
        self.screen = screen;
        if before != now {
            self.screens.push((self.tick, now.clone()));
        }
        let trace = self.game.campaign_trace().unwrap_or_default();
        if let Some(sum) = self.trail.last_mut() {
            *sum ^= rules::sum(&trace);
        }
        // Mostly nothing has changed.
        if trace != self.trace {
            let standing = Standing::of(&trace);
            if let (Some(was), Some(is)) = (&self.standing, &standing) {
                was.check(is, &before)?;
            }
            self.standing = standing;
            if rules::is_apart(&before) {
                let what = rules::difference(&self.trace, &trace);
                let rule = format!("{before} changes the campaign");
                return Err(Fault::new(rule, &what));
            }
            self.trace = trace;
        }
        Ok(())
    }

    /// What the game gives out to be written, each a whole file that says the same again.
    fn keep_files(&mut self) -> Result<(), Fault> {
        let same = |what: &str, bytes: &[u8], again: Option<Vec<u8>>| {
            if again.as_deref() == Some(bytes) {
                return Ok(());
            }
            let told = format!("{} bytes", bytes.len());
            Err(Fault::new(format!("{what} does not read back"), &told))
        };
        let mut written = 0u64;
        // Which file it is, and what is in it.
        let mut kept = |file: usize, bytes: &[u8]| {
            let add = |sum: u64, byte: u64| (sum ^ byte).wrapping_mul(0x100_0000_01B3);
            let start = add(add(written, file as u64 + 1), bytes.len() as u64);
            written = bytes.iter().map(|&byte| u64::from(byte)).fold(start, add);
        };
        if let Some(bytes) = self.game.take_config() {
            kept(CONFIG, &bytes);
            same("dr.cfg", &bytes, DrCfg::parse(&bytes).map(|c| c.to_bytes()))?;
            self.files[CONFIG] = Some(bytes);
        }
        if let Some(bytes) = self.game.take_practice_best() {
            let again = PracticeBest::parse(&bytes).map(|best| best.to_bytes());
            kept(PRACTICE, &bytes);
            same("practice.dat", &bytes, again)?;
            self.files[PRACTICE] = Some(bytes);
            self.count("practice laps kept");
        }
        if let Some((kind, bytes)) = self.game.take_cups_won() {
            kept(CUPS + kind as usize, &bytes);
            same(
                "cups.dat",
                &bytes,
                CupsWon::parse(&bytes).map(|c| c.to_bytes()),
            )?;
            self.files[CUPS + kind as usize] = Some(bytes);
            self.count("cups won");
        }
        if let Some(bytes) = self.game.take_todays_drive() {
            let again = TodaysDrive::parse(&bytes).map(TodaysDrive::to_bytes);
            kept(TODAY, &bytes);
            same("today.dat", &bytes, again)?;
            self.files[TODAY] = Some(bytes);
        }
        while let Some((slot, bytes)) = self.game.take_saved_game() {
            kept(slot, &bytes);
            self.count("games saved");
            if self.saves_checked < SAVES_CHECKED {
                self.saves_checked += 1;
                self.loads_again(slot, &bytes)?;
                self.count("saved games loaded again");
            }
            self.files[slot] = Some(bytes);
        }
        // Laps with their ghosts, cups and saved games are the same with the eye and without.
        if let Some(sum) = self.trail.last_mut().filter(|_| self.world.eyes.is_some()) {
            *sum ^= written;
        }
        Ok(())
    }

    /// The game just saved, loaded by another start of the game through its menus, is the one that
    /// goes on here.
    fn loads_again(&self, slot: usize, file: &[u8]) -> Result<(), Fault> {
        let mine = self.game.campaign_trace().unwrap_or_default();
        let assets = Assets::load(&self.world.validation).expect("read before");
        // Another difficulty than the saved game's, which has to bring its own.
        let difficulty = rules::difficulty(&mine).unwrap_or_default();
        let mut config = assets.menu.default_config.clone();
        config.set_difficulty((difficulty + 1) % 3);
        let mut game = Game::with_seed(assets, config, 1);
        game.quick_start();
        let auto = slot == AUTOSAVE_SLOT;
        let mut keys = vec![Key::Enter];
        if auto {
            game.save_itself(Some(file.to_vec()));
        } else {
            let mut slots = vec![None; SLOTS];
            slots[slot] = Some(file.to_vec());
            game.set_saved_games(slots);
            keys.extend([Key::Down, Key::Enter]);
            keys.extend(std::iter::repeat_n(Key::Down, slot));
            keys.extend([Key::Enter, Key::Enter]);
        }
        let mut keys = keys.into_iter();
        let mut key = Key::Escape;
        for tick in 0..3_000 {
            let screen = game.screen_trace().unwrap_or_default();
            if screen.starts_with("Shop") {
                break;
            }
            // Escape through the startup, then the way through the menus.
            let waits = matches!(
                rules::name(&screen).as_str(),
                "Main" | "Submenu" | "Confirm"
            );
            if tick % 8 == 0 && (screen.is_empty() || waits) {
                if waits {
                    key = keys.next().unwrap_or(Key::Escape);
                }
                game.input(InputEvent::Key { key, pressed: true });
                game.input(InputEvent::Key {
                    key,
                    pressed: false,
                });
            }
            game.tick();
        }
        let again = game.campaign_trace().unwrap_or_default();
        let other = rules::difficulty(&again);
        if other != Some(difficulty) {
            let told = format!("slot {slot}: {difficulty} then {other:?}");
            return Err(Fault::new(
                "a saved game loads with another difficulty",
                &told,
            ));
        }
        let (mine, again) = (fields(&mine), fields(&again));
        for (name, value) in &mine {
            if rules::is_saved(name, auto) && again.get(name) != Some(value) {
                let other = again.get(name).copied().unwrap_or_default();
                let what = rules::difference(value, other);
                let rule = format!("a saved game loads with another {name}");
                return Err(Fault::new(rule, &format!("slot {slot}: {what}")));
            }
        }
        Ok(())
    }
}
