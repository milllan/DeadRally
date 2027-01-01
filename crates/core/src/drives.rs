//! Whole races with the computer at the wheel, shown as the app shows them
//! (docs/design/2026-12-31-drives-design.md): from the menus' page into the race, a frame each time
//! the screen has one, with one late now and then, and the keys a player presses on the way. Who
//! shows the frames is the caller's choice ([`Viewer`]), so every way to show a race is driven by the
//! same drive; what is wrong with a frame, or with the race under it, ends the drive with a [`Fault`].

mod script;
mod way;

use deadrally_gamedata::Sky;
use deadrally_gamedata::assets::Assets;

use self::way::{Player, Way, hashed};
use crate::Game;
use crate::host::Pacer;
use crate::trials::Rules;

/// What an HD picture has for each of the original's pixels.
const SCALE: f64 = 4.0;
/// A screen of 60 Hz; and how often a frame comes late, and after how many of its times: a little,
/// so that the race runs several ticks at once, and so much that it leaves some out.
const FRAME: u64 = 16_666_667;
const LATE: [(u64, u64); 3] = [(61, 2), (397, 5), (1_499, 30)];
/// Further than this in a tick a car has not driven.
const PUT: f64 = 40.0;

/// A race to drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drive {
    /// 0 to 17, or the Arena ([`deadrally_gamedata::dr_cfg::ARENA`]), where there is only a practice.
    pub circuit: usize,
    pub car: usize,
    /// A Quick Race by these rules, or a practice.
    pub rules: Option<Rules>,
    pub sky: Sky,
    pub slick: bool,
    pub seed: u32,
    /// Whether the player presses keys on the way.
    pub keys: bool,
    /// A practice is left after so many ticks; so is a race, and then it has not been driven whole
    /// ([`Driven::whole`]).
    pub ticks: u32,
}

/// A frame to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The ticks of the race so far, and those since the frame before.
    pub tick: u32,
    pub ran: u32,
    /// How far it is from the last tick to the next.
    pub fraction: f64,
    /// Whether the race moves: not in its intro, under a box, in the help or at its end.
    pub moves: bool,
    /// Whether the player has asked for the original's picture (F11).
    pub original: bool,
    /// Where on the track the middle of the player's car is then, in the original's pixels, and
    /// whether it is a wreck.
    pub car: Option<[f64; 2]>,
    pub wrecked: bool,
}

impl Moment {
    /// Where the HD picture `game` has painted for it has the middle of the player's car, while the race
    /// moves in that picture.
    #[must_use]
    pub fn car_in_hd(&self, game: &Game) -> Option<[f64; 2]> {
        // Under the original's it is not painted.
        let car = self.car.filter(|_| !self.original)?;
        let (x, y) = game.hd_race_view()?;
        let left = f64::from(game.track_view()?.left);
        Some([
            car[0] * SCALE - f64::from(x) + left,
            car[1] * SCALE - f64::from(y),
        ])
    }
}

/// A frame as shown, in RGBA8.
#[derive(Clone, Copy, Debug)]
pub struct Shown<'a> {
    pub size: (u32, u32),
    pub rgba: &'a [u8],
}

/// Who shows a drive's frames.
pub trait Viewer {
    /// The game as it is before the race loads, for what else it is to have.
    fn prepare(&mut self, _game: &mut Game) {}

    /// Runs a tick of the race, for who wants to know how long that takes.
    fn tick(&mut self, game: &mut Game) {
        game.tick();
    }

    /// Shows the race as it is at `moment`.
    ///
    /// # Errors
    ///
    /// What is wrong with it.
    fn show(&mut self, game: &mut Game, moment: &Moment) -> Result<Shown<'_>, String>;
}

/// The race tick by tick, as far as it went.
pub type Course = Vec<u64>;

/// How a drive that had no fault went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Driven {
    pub ticks: u32,
    pub frames: u32,
    /// Whether the race was over by itself, the box at its end closed, before the ticks ran out.
    pub whole: bool,
    /// The lap the player's car was in at last, and whether it came home or was a wreck.
    pub lap: i32,
    pub home: bool,
    pub wrecked: bool,
}

/// What is wrong, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub tick: u32,
    pub frame: u32,
    pub what: String,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "tick {}, frame {}: {}", self.tick, self.frame, self.what)
    }
}

/// How many times [`FRAME`] frame `number` takes.
fn frames_late(number: u64) -> u64 {
    let late = LATE.iter().filter(|(every, _)| number % every == every - 1);
    late.map(|&(_, times)| times).max().unwrap_or(1)
}

impl Drive {
    /// The race as it is without the HD picture and without a frame shown.
    ///
    /// # Errors
    ///
    /// If it does not start.
    pub fn course(&self, assets: Assets) -> Result<Course, Fault> {
        let mut way = Way::start(self, assets, false, |_| {})?;
        let (mut course, mut unheard) = (Course::new(), Vec::new());
        while way.ticks < self.ticks {
            way.press_due(false);
            way.game.tick();
            let Some(trace) = way.after_tick(&mut unheard) else {
                break;
            };
            course.push(hashed(&trace));
        }
        Ok(course)
    }

    /// Drives the race with `viewer` for its frames, `course` what it has to be.
    ///
    /// # Errors
    ///
    /// The first thing that is wrong: another race than `course`, a frame of another size than those
    /// before it or all of one colour while there is something to see, or what the viewer says.
    pub fn show(
        &self,
        assets: Assets,
        course: &Course,
        viewer: &mut impl Viewer,
    ) -> Result<Driven, Fault> {
        let mut way = Way::start(self, assets, true, |game| viewer.prepare(game))?;
        let (mut driven, mut unheard) = (Driven::default(), Vec::new());
        let mut pacer = Pacer::new();
        // The original's picture has another size.
        let mut sizes = [None; 2];
        let mut places = [None; 2];
        while way.ticks < self.ticks {
            let late = frames_late(u64::from(driven.frames));
            let ran = pacer.advance(FRAME * late).min(self.ticks - way.ticks);
            for _ in 0..ran {
                way.press_due(true);
                viewer.tick(&mut way.game);
                let trace = way.after_tick(&mut unheard);
                driven.ticks = way.ticks;
                let is = trace.as_deref().map(hashed);
                if is != course.get(way.ticks as usize - 1).copied() {
                    return Err(driven.fault("another race than without the picture".to_owned()));
                }
                let Some(player) = trace.as_deref().and_then(Player::of) else {
                    driven.whole = true;
                    return Ok(driven);
                };
                (driven.lap, driven.home, driven.wrecked) =
                    (player.lap, player.home, player.wrecked);
                places = [places[1].or(Some(player.at)), Some(player.at)];
            }
            driven.frames += 1;
            let fraction = pacer.fraction();
            let moment = Moment {
                tick: way.ticks,
                ran,
                fraction,
                moves: way.game.track_view().is_some(),
                original: way.original,
                car: between(places, fraction),
                wrecked: driven.wrecked,
            };
            let shown = viewer.show(&mut way.game, &moment);
            let shown = shown.map_err(|what| driven.fault(what))?;
            let size = sizes[usize::from(way.original)].get_or_insert(shown.size);
            if *size != shown.size {
                return Err(driven.fault(format!("a frame of {:?}, not {size:?}", shown.size)));
            }
            if shown.rgba.len() != shown.size.0 as usize * shown.size.1 as usize * 4 {
                return Err(driven.fault(format!("{} bytes", shown.rgba.len())));
            }
            let pixels = shown.rgba.as_chunks::<4>().0;
            let blank = pixels.iter().all(|pixel| pixel == &pixels[0]);
            if blank && (moment.moves || !is_faded(&way.game)) {
                return Err(driven.fault(format!("all of it is {:?}", pixels.first())));
            }
        }
        Ok(driven)
    }
}

impl Driven {
    fn fault(&self, what: String) -> Fault {
        Fault {
            tick: self.ticks,
            frame: self.frames,
            what,
        }
    }
}

/// Where the player's car shows `fraction` of the way to the next tick: a race shows each tick a tick
/// late. Put back on the grid it is at the nearer tick's, as in the HD picture.
fn between([from, to]: [Option<[f64; 2]>; 2], fraction: f64) -> Option<[f64; 2]> {
    let (from, to) = (from?, to?);
    let step = [to[0] - from[0], to[1] - from[1]];
    if step[0].abs().max(step[1].abs()) > PUT {
        return Some(if fraction < 0.5 { from } else { to });
    }
    Some([0, 1].map(|k| from[k] + step[k] * fraction))
}

/// Whether the screen has faded out as far as there is nothing left to see on it: the race's start and
/// end and the help's pages do.
fn is_faded(game: &Game) -> bool {
    let palette = game.frame().palette;
    palette.iter().flatten().all(|&part| part < 8)
}
