//! Whole races with the computer at the wheel, shown as the app shows them
//! (docs/design/2026-12-31-drives-design.md): from the menus' page into the race, a frame each time
//! the screen has one, with one late now and then, and the keys a player presses on the way. Who
//! shows the frames is the caller's choice ([`Viewer`]), so every way to show a race is driven by the
//! same drive; what is wrong with a frame, or with the race under it, ends the drive with a [`Fault`].

mod script;

use deadrally_gamedata::Sky;
use deadrally_gamedata::assets::Assets;

use self::script::{Act, Look, SCRIPT};
use crate::host::Pacer;
use crate::trials::Rules;
use crate::{Game, InputEvent, Key};

/// The race's columns on a 16:10 screen, and what an HD picture has for each of its pixels.
const COLUMNS: u32 = 384;
const SCALE: f64 = 4.0;
/// A screen of 60 Hz; and how often a frame comes late, and after how many of its times: a little,
/// so that the race runs several ticks at once, and so much that it leaves some out.
const FRAME: u64 = 16_666_667;
const LATE: [(u64, u64); 3] = [(61, 2), (397, 5), (1_499, 30)];
/// Further than this in a tick a car has not driven.
const PUT: f64 = 40.0;
/// From Enter on the page to the race, at most.
const LOADING: u32 = 600;
/// Once the script is over a key closes the box at the race's end, every so many ticks.
const CLOSES: u32 = 150;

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
    /// It is left after so many ticks, if it is not over.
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

fn press(game: &mut Game, key: Key) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
}

fn run(game: &mut Game, ticks: u32) {
    let mut unheard = Vec::new();
    for _ in 0..ticks {
        game.tick();
        unheard.clear();
        game.take_audio(&mut unheard);
    }
}

/// What the race's trace says of the player's car, the last on the grid.
struct Player {
    at: [f64; 2],
    lap: i32,
    home: bool,
    wrecked: bool,
}

impl Player {
    fn of(trace: &str) -> Option<Player> {
        let car = trace.rsplit(" | ").next()?;
        let find = |tag: &str| {
            car.split(' ').find_map(|word| {
                let rest = word.strip_prefix(tag)?;
                rest.starts_with(|c: char| c == '-' || c.is_ascii_hexdigit())
                    .then_some(rest)
            })
        };
        let place = |tag: &str| {
            let bits = u32::from_str_radix(find(tag)?, 16).ok()?;
            Some(f64::from(f32::from_bits(bits)))
        };
        let number = |tag: &str| find(tag)?.parse::<i32>().ok();
        Some(Player {
            at: [place("x")?, place("y")?],
            lap: number("l")?,
            home: number("f")? != 0,
            wrecked: number("dm")? <= 0,
        })
    }
}

/// A number for a trace (FNV-1a), so that a whole race's fit beside each other.
fn hashed(trace: &str) -> u64 {
    trace.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    })
}

/// How many times [`FRAME`] frame `number` takes.
fn frames_late(number: u64) -> u64 {
    let late = LATE.iter().filter(|(every, _)| number % every == every - 1);
    late.map(|&(_, times)| times).max().unwrap_or(1)
}

/// A race under way.
struct Way<'a> {
    game: Game,
    drive: &'a Drive,
    ticks: u32,
    original: bool,
}

impl Way<'_> {
    /// The keys and switches due before the next tick; without an `hd` picture only those the race
    /// itself sees.
    fn press_due(&mut self, hd: bool) {
        if !self.drive.keys {
            return;
        }
        let practice = self.drive.rules.is_none();
        for &(at, act) in SCRIPT {
            match act {
                Act::Key(key, held) => self.hold(key, at, held),
                // Escape leaves a practice.
                Act::InRace(key, held) if !practice => self.hold(key, at, held),
                Act::Look(look) if hd && at == self.ticks => {
                    if look == Look::Original {
                        self.original = !self.original;
                        self.game.show_original(self.original);
                    } else {
                        self.game
                            .set_hd_picture(look.turned(self.game.hd_picture()));
                    }
                }
                _ => {}
            }
        }
        if let Some(since) = self.ticks.checked_sub(script::OVER) {
            self.hold(Key::Enter, self.ticks - since % CLOSES, 5);
        }
    }

    /// `key` goes down at tick `at` and up again after `held`, if that is now.
    fn hold(&mut self, key: Key, at: u32, held: u32) {
        if self.ticks == at || self.ticks == at + held {
            let pressed = self.ticks == at;
            self.game.input(InputEvent::Key { key, pressed });
        }
    }

    /// After a tick: what the race is now, or none once it is over.
    fn after_tick(&mut self, unheard: &mut Vec<i16>) -> Option<String> {
        self.ticks += 1;
        unheard.clear();
        self.game.take_audio(unheard);
        // Over, the others of a Quick Race still drive home unseen.
        self.game.race_trace().filter(|_| self.game.is_racing())
    }
}

impl Drive {
    /// The game at the race's first tick, with the computer at the wheel; with an `hd` picture or
    /// without.
    fn start(
        &self,
        assets: Assets,
        hd: bool,
        prepare: impl FnOnce(&mut Game),
    ) -> Result<Way<'_>, Fault> {
        let order = &assets.menu.texts.hall_of_fame.circuit_order;
        let page = order
            .iter()
            .position(|&circuit| usize::from(circuit) == self.circuit);
        let page = page.unwrap_or(order.len());
        let config = assets.menu.default_config.clone();
        let mut game = Game::with_seed(assets, config, self.seed);
        game.set_wide_race(Some(COLUMNS));
        game.set_hd_race(true);
        game.set_free_races(true);
        if self.rules.is_some() {
            game.set_smart_opponents(true);
        }
        let mut picture = game.hd_picture();
        (picture.slick, picture.sky, picture.smooth_motion) = (self.slick, self.sky, true);
        // What a game has that nobody has changed.
        (picture.shake, picture.map, picture.lap_times) = (true, true, true);
        picture.look_ahead = deadrally_gamedata::LOOK_AHEAD_USUAL;
        game.set_hd_picture(picture);
        game.quick_start();
        press(&mut game, Key::Escape);
        run(&mut game, 200);
        let steps = |game: &mut Game, key: Key, times: usize| {
            for _ in 0..times {
                press(game, key);
                run(game, 3);
            }
        };
        if let Some(rules) = self.rules {
            for (key, wait) in [(Key::Down, 5), (Key::Enter, 60)] {
                press(&mut game, key);
                run(&mut game, wait);
            }
            let rules = [
                Rules::Laps,
                Rules::Knockout,
                Rules::MineRun,
                Rules::LastStanding,
            ]
            .iter()
            .position(|&other| other == rules);
            steps(&mut game, Key::R, rules.unwrap_or(0));
            let sky = Sky::ALL.iter().position(|&sky| sky == self.sky);
            steps(&mut game, Key::S, sky.unwrap_or(0));
        } else {
            for key in [Key::Enter, Key::Up, Key::Up, Key::Enter] {
                press(&mut game, key);
                run(&mut game, 10);
            }
            run(&mut game, 120);
        }
        steps(&mut game, Key::Right, page);
        steps(&mut game, Key::Down, self.car);
        // The race that starts now goes by this.
        game.set_hd_race(hd);
        prepare(&mut game);
        press(&mut game, Key::Enter);
        for _ in 0..LOADING {
            run(&mut game, 1);
            if game.race_trace().is_some() {
                game.drive_player();
                return Ok(Way {
                    game,
                    drive: self,
                    ticks: 0,
                    original: false,
                });
            }
        }
        Err(Fault {
            tick: 0,
            frame: 0,
            what: "no race".to_owned(),
        })
    }

    /// The race as it is without the HD picture and without a frame shown.
    ///
    /// # Errors
    ///
    /// If it does not start.
    pub fn course(&self, assets: Assets) -> Result<Course, Fault> {
        let mut way = self.start(assets, false, |_| {})?;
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
        let mut way = self.start(assets, true, |game| viewer.prepare(game))?;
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
                return Err(driven.fault(format!("all of it is {:?}", pixels[0])));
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
    if [0, 1]
        .iter()
        .any(|&k: &usize| (to[k] - from[k]).abs() > PUT)
    {
        return Some(if fraction < 0.5 { from } else { to });
    }
    Some([0, 1].map(|k| from[k] + (to[k] - from[k]) * fraction))
}

/// Whether the screen has faded out as far as there is nothing left to see on it: the race's start and
/// end and the help's pages do.
fn is_faded(game: &Game) -> bool {
    let palette = game.frame().palette;
    palette.iter().flatten().all(|&part| part < 8)
}
