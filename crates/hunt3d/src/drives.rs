//! `drives`: the whole races of `deadrally-headless drives` ([`deadrally_core::drives`]), shown in 3D by
//! the app's own means, V pressed at any moment. Each is driven three times: without the HD picture, for
//! the race it has to be; and with the 3D view, beside one with the picture from above alone, for what
//! that has to be in every frame that has it.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use deadrally_core::drives::{Drive, Moment, Shown, Viewer};
use deadrally_core::trials::Rules;
use deadrally_core::{Game, InputEvent, Key, TICK_NANOS};
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::dr_cfg::ARENA;
use deadrally_gamedata::{Camera, Sky};
use deadrally_headless::locate_data;
use deadrally_headless::monkey::{Look, Tally};

use crate::Common;
use crate::screen::Screen;
use crate::watch::USUAL;

const RACES: [Option<Rules>; 5] = [
    Some(Rules::Laps),
    Some(Rules::Knockout),
    Some(Rules::MineRun),
    Some(Rules::LastStanding),
    None,
];
/// V comes after so many frames at most; and now and then again at once, in the flight.
const STAYS: u32 = 500;
const OTHER_IS_OVER: &str = "the other is over";

#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub data: Option<PathBuf>,
    circuit: Option<usize>,
    rules: Option<Option<Rules>>,
    sky: Option<Sky>,
    /// Only this view, and no V.
    pub view: Option<Camera>,
    from: u32,
    pub count: Option<u32>,
    pub ticks: Option<u32>,
    no_keys: bool,
}

impl Asked {
    pub fn parse(&mut self, args: &[OsString]) -> Result<(), String> {
        let mut args = args.iter().map(|arg| arg.to_string_lossy().into_owned());
        while let Some(name) = args.next() {
            if name == "--no-keys" {
                self.no_keys = true;
                continue;
            }
            let value = args.next().ok_or(format!("{name} needs a value"))?;
            let number = || {
                value
                    .parse::<u32>()
                    .map_err(|_| format!("{name}: not a number"))
            };
            match name.as_str() {
                "--data" => self.data = Some(value.into()),
                "--circuit" => {
                    let number = number()? as usize;
                    let known = (1..=ARENA + 1).contains(&number);
                    self.circuit = Some(known.then(|| number - 1).ok_or("--circuit: 1 to 19")?);
                }
                "--rules" => {
                    self.rules = Some(match value.as_str() {
                        "laps" => RACES[0],
                        "knockout" => RACES[1],
                        "mines" => RACES[2],
                        "last" => RACES[3],
                        "practice" => None,
                        _ => return Err("--rules: laps, knockout, mines, last or practice".into()),
                    });
                }
                "--sky" => self.sky = Some(Sky::named(&value).ok_or("--sky: no such sky")?),
                "--view" => {
                    self.view = Some(Camera::named(&value).ok_or("--view: no such view")?);
                }
                "--from" => self.from = number()?,
                "--count" => self.count = Some(number()?),
                "--ticks" => self.ticks = Some(number()?),
                _ => return Err(format!("no option {name}")),
            }
        }
        Ok(())
    }

    /// Every circuit by every rule and as a practice, over and over, the car, the sky and the look others
    /// each time: the `from`th on.
    pub fn drives(&self) -> Vec<Drive> {
        let one = |at: u32| {
            // The five steps through the circuits and the rules have no common part.
            let place = at as usize;
            let circuit = self.circuit.unwrap_or(place % (ARENA + 1));
            let rules = self.rules.unwrap_or(RACES[place % RACES.len()]);
            let rules = rules.filter(|_| circuit != ARENA);
            Drive {
                circuit,
                car: (place + place / 6) % 6,
                rules,
                sky: self
                    .sky
                    .unwrap_or(Sky::ALL[(place + place / 4) % Sky::ALL.len()]),
                slick: !place.is_multiple_of(3),
                seed: at + 1,
                keys: !self.no_keys && place % 4 != 3,
                ticks: self
                    .ticks
                    .unwrap_or(if rules.is_some() { 20_000 } else { 5_000 }),
            }
        };
        let count = self.count.unwrap_or(95);
        (self.from..self.from + count).map(one).collect()
    }
}

/// Reads the game's data, each time it is asked.
pub fn assets(data: Option<&Path>) -> Result<impl Fn() -> Assets + Sync, String> {
    let located = locate_data(data)?;
    let load = move || Assets::load(&located.validation).map_err(|error| error.to_string());
    load()?;
    Ok(move || load().expect("loaded before"))
}

/// The drive shown from above, each frame handed on to who has the same one with the 3D view.
struct Above {
    rgba: Vec<u8>,
    to: SyncSender<Vec<u8>>,
}

fn write<'a>(game: &Game, rgba: &'a mut Vec<u8>) -> Shown<'a> {
    let frame = game.frame();
    rgba.resize(frame.width as usize * frame.height as usize * 4, 0);
    frame.write_rgba(rgba);
    Shown {
        size: (frame.width, frame.height),
        rgba,
    }
}

impl Viewer for Above {
    fn show(&mut self, game: &mut Game, moment: &Moment) -> Result<Shown<'_>, String> {
        game.draw_between(moment.fraction);
        write(game, &mut self.rgba);
        // The other one has come to its end, or has a fault.
        let told = self.to.send(self.rgba.clone());
        told.map_err(|_| OTHER_IS_OVER.to_owned())?;
        Ok(write(game, &mut self.rgba))
    }
}

/// The columns of the track's picture beside the status bar, one of the original's pixels wide, in frames of
/// the usual size.
const BESIDE_BAR: std::ops::Range<usize> = 256..260;

/// Whether a picture from above is the one it has to be. The painter's light on a wall goes by blocks from
/// where the wall's row begins to be painted, which is the status bar's side where that stays from the last
/// frame: after it has been painted anew, for whatever reason, a few pixels are a shade off, and the edge of a
/// roof in the columns beside it may be more. Painted anew without the 3D view they are the very same.
fn is_same(one: &[u8], other: &[u8]) -> Result<bool, String> {
    if one == other {
        return Ok(true);
    }
    let pairs = one.as_chunks::<4>().0.iter().zip(other.as_chunks::<4>().0);
    let (mut off, mut most, mut beside, mut elsewhere) = (0, 0, 0, 0);
    for (at, (one, other)) in pairs.enumerate() {
        let far = (0..3).map(|k| one[k].abs_diff(other[k])).max().unwrap_or(0);
        (off, most) = (off + u32::from(far > 0), most.max(far));
        if BESIDE_BAR.contains(&(at % USUAL[0] as usize)) {
            beside += u32::from(far > 2);
        } else {
            elsewhere = elsewhere.max(far);
        }
    }
    if one.len() == other.len() && off < 400 && elsewhere <= 2 && beside < 24 {
        return Ok(false);
    }
    Err(format!("{off} pixels are others, by {most} at most"))
}

/// The drive as the app shows it with V pressed on the way.
pub struct Seen<'s> {
    screen: &'s mut Screen,
    camera: Camera,
    fixed: bool,
    /// What each frame from above has to be, if that is known.
    above: Option<Receiver<Vec<u8>>>,
    frame: usize,
    /// The frames until V, and the numbers that say so.
    next: u32,
    chance: u32,
    rgba: Vec<u8>,
    /// The one that the first frame from above that is another has to be.
    another: Option<Vec<u8>>,
}

impl<'s> Seen<'s> {
    pub fn new(
        screen: &'s mut Screen,
        seed: u32,
        view: Option<Camera>,
        above: Option<Receiver<Vec<u8>>>,
    ) -> Seen<'s> {
        let mut camera = view.unwrap_or_default();
        for _ in 0..if view.is_some() {
            0
        } else {
            seed % Camera::ALL.len() as u32
        } {
            camera = camera.next();
        }
        Seen {
            screen,
            camera,
            fixed: view.is_some(),
            above,
            frame: 0,
            next: 20 + seed.wrapping_mul(97) % 300,
            chance: seed.wrapping_mul(7_919) | 1,
            rgba: Vec::new(),
            another: None,
        }
    }

    fn below(&mut self, count: u32) -> u32 {
        self.chance = self
            .chance
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.chance >> 8) % count
    }

    /// V, as the app has it, when it is time.
    fn press(&mut self, game: &mut Game) {
        self.next = self.next.saturating_sub(1);
        let track = game.track_view().filter(|_| game.is_racing());
        if self.fixed || self.next > 0 || track.is_none_or(|track| track.world.is_none()) {
            return;
        }
        let to = self.camera.next();
        let mut picture = game.hd_picture();
        picture.camera = to;
        game.set_hd_picture(picture);
        self.screen.step(self.camera, to);
        self.camera = to;
        for pressed in [true, false] {
            game.input(InputEvent::Key {
                key: Key::V,
                pressed,
            });
        }
        self.next = match self.below(4) {
            // In the flight.
            0 => 1 + self.below(50),
            _ => 30 + self.below(STAYS),
        };
    }
}

impl Viewer for Seen<'_> {
    fn prepare(&mut self, game: &mut Game) {
        let mut picture = game.hd_picture();
        picture.camera = self.camera;
        game.set_hd_picture(picture);
    }

    fn show(&mut self, game: &mut Game, moment: &Moment) -> Result<Shown<'_>, String> {
        let time = (f64::from(moment.tick) + moment.fraction) * TICK_NANOS as f64;
        let look = Look {
            moment: time as u64,
            fraction: moment.fraction,
            tick: moment.tick,
            camera: self.camera,
            original: moment.original,
        };
        let shows = self.screen.show(game, &look);
        // As in the app a key comes when the frame is drawn, and not after a tick that is not.
        self.press(game);
        let at = self.frame;
        self.frame += 1;
        let shows = shows.map_err(|fault| fault.to_string())?;
        let above = self.above.as_ref().map(Receiver::recv);
        let above = above
            .transpose()
            .map_err(|_| "the drive from above has a fault".to_owned())?;
        if shows {
            return Ok(Shown {
                size: (USUAL[0], 800),
                // The size is another than that from above, which the drive would take for a fault.
                rgba: &self.screen.pixels()[..USUAL[0] as usize * 800 * 4],
            });
        }
        let shown = write(game, &mut self.rgba);
        if let Some(above) = above {
            match is_same(shown.rgba, &above) {
                Ok(same) => {
                    let what = if same {
                        "the same"
                    } else {
                        "a shade off in some pixels"
                    };
                    self.screen
                        .told
                        .count(&format!("frames from above that are {what}"));
                }
                Err(how) => {
                    self.another = Some(above);
                    return Err(format!(
                        "frame {at} from above is another than without the 3D view: {how}"
                    ));
                }
            }
        }
        Ok(shown)
    }
}

fn told(drive: &Drive) -> String {
    let rules = ["laps", "knockout", "mines", "last", "practice"];
    let at = RACES.iter().position(|&rules| rules == drive.rules);
    format!(
        "drive-{}-circuit-{}-{}-{}",
        drive.seed - 1,
        drive.circuit + 1,
        rules[at.unwrap_or(4)],
        drive.sky.name()
    )
}

pub fn main(common: &Common, args: &[OsString]) -> Result<ExitCode, String> {
    let mut asked = Asked::default();
    asked.parse(args)?;
    let load = assets(asked.data.as_deref())?;
    let mut tally = Tally::new();
    let (mut faults, mut ticks) = (0, 0u64);
    let drives = asked.drives();
    for drive in &drives {
        let name = told(drive);
        let mut screen = Screen::new(common, name.clone(), drive.seed)?;
        let found = drive.course(load()).and_then(|course| {
            let (to, from) = sync_channel(4);
            std::thread::scope(|scope| {
                let (course, load) = (&course, &load);
                let other = scope.spawn(move || {
                    let mut above = Above {
                        rgba: Vec::new(),
                        to,
                    };
                    drive.show(load(), course, &mut above)
                });
                let mut seen = Seen::new(&mut screen, drive.seed, asked.view, Some(from));
                let driven = drive.show(load(), course, &mut seen);
                if let Some(above) = seen.another.take() {
                    // Both, to be looked at.
                    let size = [USUAL[0], 800];
                    let path = |end: &str| common.out.join(format!("{name}-another-{end}.png"));
                    let _ = crate::told::save(&path("after-3d"), &seen.rgba, size);
                    let _ = crate::told::save(&path("without"), &above, size);
                }
                drop(seen);
                let other = other.join().expect("it gives its faults back");
                match other {
                    Err(fault) if fault.what != OTHER_IS_OVER => Err(fault),
                    _ => driven,
                }
            })
        });
        match found {
            Ok(driven) => {
                ticks += u64::from(driven.ticks);
                println!(
                    "{name}: {} ticks, {} frames, whole {}",
                    driven.ticks, driven.frames, driven.whole
                );
            }
            Err(fault) => {
                faults += 1;
                println!("FAULT --from {} --count 1: {name}: {fault}", drive.seed - 1);
                let (told, pixels) = (&screen.told, screen.pixels());
                told.picture(&format!("fault-{}", fault.tick), (pixels, told.size));
            }
        }
        add(&mut tally, std::mem::take(&mut screen.told.tally));
    }
    for (what, count) in &tally {
        println!("{count:>12}  {what}");
    }
    println!(
        "{faults} of {} drives with a fault, {ticks} ticks",
        drives.len()
    );
    Ok(ExitCode::from(u8::from(faults > 0)))
}

fn add(all: &mut BTreeMap<String, u64>, more: Tally) {
    for (what, count) in more {
        let sum = all.entry(what.clone()).or_default();
        *sum = if what.starts_with("longest") {
            count.max(*sum)
        } else {
            *sum + count
        };
    }
}
