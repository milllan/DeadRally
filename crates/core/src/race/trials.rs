//! Races nobody plays (DeadRally's, docs/design/2026-12-30-smart-opponents-design.md): every car
//! driven by the game, the player's too, to measure and compare how the opponents drive
//! (`deadrally-headless races`). The field is one the game's own sign-up gives a player of that
//! rank, and the race the game's own, picture and all: the same trial is the same race each time.

use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::car_pictures::CarPictures;
use deadrally_gamedata::dr_cfg::ARENA;

use crate::audio::Sound;
use crate::campaign::{Campaign, Rand, SignUp};
use crate::keys::Keys;
use crate::menu::preview::ARENA_TRACK;

use super::driving::{Car, LEFT, RIGHT, TURBO};
use super::raster::ftol;
use super::smart::Smart;
use super::{Driver, Outcome, Race, Session, Setup};

pub use super::Rules;

/// The laps of the easy, medium and hard race.
const LAPS: [i32; 3] = [4, 5, 6];
/// The level the player's car is set up for (0x4330A5).
const PLAYER_LEVEL: usize = 3;
/// A race nobody finishes is given up after these ticks (seven minutes).
const LONGEST: u32 = 30_000;
/// A car slower than this share of its engine is held up, once it has had time to start.
const HELD_UP: f64 = 0.2;
const STARTING: u32 = 100;
/// And one no further than this from where it was has got nowhere, whatever its speed.
const NOWHERE: f32 = 100.0;

mod alone;
mod cup;
mod quick;
mod season;

pub use alone::{Alone, Hand, Lap, alone};
pub use cup::{Cupped, cup};
pub use quick::quick;
pub use season::{Round, season};

/// Who drives a car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pilot {
    /// The original's opponents' driving.
    Original,
    /// DeadRally's, each as well as its place in the ranking has it.
    Smart,
    /// DeadRally's at its best, and one that only follows the road: for the player's car.
    Good,
    Simple,
}

/// A race to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trial {
    /// The circuit, 0 to 17: the second half are the first turned round.
    pub circuit: usize,
    pub seed: u32,
    /// The game's difficulty, 0 to 2, and the easy, medium or hard race.
    pub difficulty: usize,
    pub race: usize,
    /// The player's place in the ranking, 1 to 20, whose car and upgrades they have.
    pub rank: usize,
    pub player: Pilot,
    pub opponents: Pilot,
    /// Nobody's engine is changed for being ahead of the player or behind (`Race::balance`), as it
    /// never is with DeadRally's opponents.
    pub even: bool,
    /// By which rules it is won, and whether the road is wet.
    pub rules: Rules,
    pub wet: bool,
}

/// How a car's race went. Times are in ticks of 14 ms.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    pub player: bool,
    /// Its driver's place in the ranking, its car (0 to 5) and its engine's power.
    pub rank: usize,
    pub car: usize,
    pub engine: f32,
    pub place: i32,
    /// Each lap's time.
    pub laps: Vec<u32>,
    /// How far behind the first car at the end; none for a wreck.
    pub behind: Option<u32>,
    /// The ticks it raced, those at a wall and those it hardly moved.
    pub raced: u32,
    pub at_walls: u32,
    pub held_up: u32,
    /// Those with a wheel in a puddle, and the longest it took to get away from where it was.
    pub in_puddles: u32,
    pub longest_held_up: u32,
    /// The ticks it was at another car.
    pub at_cars: u32,
    /// The damage at the end in percent: 100 is a wreck.
    pub damage: i32,
    /// Whether its health ran out by itself, as the last car standing's rules have it.
    pub worn: bool,
    /// The health it lost by itself, in percent.
    pub wear: f64,
    pub shots: u32,
    pub hits: u32,
    /// The mines it dropped.
    pub mines: i32,
    pub turbo: u32,
    /// How often its steering went from one side straight to the other.
    pub twitches: u32,
}

/// Where a car is in a tick, for drawing its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub speed: f32,
    pub keys: u32,
}

/// What a race that is a trial has beyond a race: who drives which car, and what cannot be seen
/// from outside of the race's step.
#[derive(Clone, Debug)]
pub(super) struct Watch {
    pub(super) pilots: Vec<Pilot>,
    pub(super) even: bool,
    pub(super) shots: Vec<u32>,
    pub(super) hits: Vec<u32>,
}

impl Watch {
    /// The car in place `slot` has fired, or not, `before` its bar and the others' health before.
    pub(super) fn fired(&mut self, slot: usize, before: (i32, i32), after: (i32, i32)) {
        self.shots[slot] += u32::from(after.0 < before.0);
        self.hits[slot] += u32::from(after.1 < before.1);
    }
}

impl Race {
    /// The race under way goes on with the player's car driven by [`Pilot::Good`], and the others as
    /// before; not where no way leads round the track.
    pub(crate) fn drive_player(&mut self) {
        let others = if self.smart.is_some() {
            Pilot::Smart
        } else {
            let (track, cars, drivers) = (&self.track, &self.cars, &self.drivers);
            let water = self.water.as_deref();
            self.smart = Smart::new(track, cars, drivers, water, &mut Rand::new(0));
            Pilot::Original
        };
        let Some(smart) = &mut self.smart else {
            return;
        };
        smart.at_its_best(self.player, &self.cars[self.player]);
        let cars = self.cars.len();
        let mut pilots = vec![others; cars];
        pilots[self.player] = Pilot::Good;
        self.watch = Some(Box::new(Watch {
            pilots,
            even: others == Pilot::Smart,
            shots: vec![0; cars],
            hits: vec![0; cars],
        }));
    }
}

/// What the guns' step of the car in place `slot` changes: its bar, and the health of all.
pub(super) fn gun_state(cars: &[Car], slot: usize) -> (i32, i32) {
    let health = cars.iter().map(|car| car.handling.damage).sum();
    (cars[slot].handling.weapons_bar, health)
}

/// The cars of a race in their places on the grid, the player's among them, and whether there is
/// money to pick up.
struct Field {
    drivers: Vec<Driver>,
    player: usize,
    money: bool,
}

/// The field for `trial` as a new game's sign-up fills the race the player has entered, the
/// player with the car of the driver whose place they take; and the player's place on the grid.
fn field(assets: &Assets, trial: &Trial, campaign: &mut Campaign) -> Field {
    let texts = &assets.menu.texts;
    campaign.init_drivers(&texts.campaign.cars, &texts.campaign.driver_names);
    campaign.player_mut().set_name(b"Player");
    if let Some(&other) = campaign.drivers[..19].get(trial.rank.max(1) - 1) {
        let player = campaign.player_mut();
        player.car = other.car;
        player.engine = other.engine;
        player.tires = other.tires;
        player.armour = other.armour;
        player.points = other.points;
        campaign.rank_drivers();
    }
    let order = &texts.hall_of_fame.circuit_order;
    let me = campaign.player_index;
    let mut sign_up = SignUp::new(&mut campaign.rand, order, &mut campaign.last_circuits, me);
    sign_up.enter(trial.race, me);
    sign_up.fill_at_once(&mut campaign.rand, &campaign.drivers);
    sign_up.sort_entrants();
    campaign.set_up_racers(&sign_up.entrants[trial.race]);
    Field {
        drivers: grid(assets, campaign, trial.difficulty),
        player: campaign.player_racer(),
        money: true,
    }
}

/// The campaign's racers as the race has them, but for the Adversary, who is in none of these.
fn grid(assets: &Assets, campaign: &Campaign, difficulty: usize) -> Vec<Driver> {
    let me = campaign.player_index;
    let drivers = campaign.racers.iter().map(|racer| {
        let record = &campaign.drivers[racer.driver];
        Driver {
            name: record.name().to_ascii_uppercase(),
            car: record.car.clamp(0, 5) as usize,
            level: if racer.driver == me {
                PLAYER_LEVEL
            } else {
                difficulty
            },
            rank: record.rank,
            engine: record.engine,
            tires: record.tires,
            armour: record.armour,
            damage: record.damage,
            rocket: racer.rocket,
            mines: racer.mines,
            spikes: racer.spikes != 0,
            colour: assets.menu.car_colours.0[record.colour.clamp(0, 255) as usize],
        }
    });
    drivers.collect()
}

/// Runs `trial` and reports each car's drive, in their places on the grid; `each` sees the cars
/// after every tick of the race, and its picture (320x200) with its palette.
///
/// # Panics
///
/// If the track does not decode ([`Assets::load`] does not look at it).
pub fn run(
    assets: &Assets,
    trial: &Trial,
    each: impl FnMut(&[Place], &[u8], &[[u8; 3]; 256]),
) -> Vec<Drive> {
    // Each circuit another field.
    let mut campaign = Campaign::new(18 * trial.seed + trial.circuit as u32);
    let field = field(assets, trial, &mut campaign);
    drive(assets, trial, field, &mut campaign.rand, each).1
}

/// The set-up of a race nobody plays on `circuit`, with DeadRally's own driving at hand.
fn setup(assets: &Assets, circuit: usize, race: usize) -> Setup {
    let texts = &assets.menu.texts;
    let (track, reversed) = if circuit == ARENA {
        (ARENA_TRACK, false)
    } else {
        (circuit % 9 + 1, circuit > 8)
    };
    Setup {
        helpers: crate::share::Helping::default(),
        track,
        reversed,
        spare_ramps: None,
        race,
        laps: LAPS[race],
        player: 0,
        weapons: true,
        pause_lines: Vec::new(),
        race_over_lines: Vec::new(),
        paused_lines: Vec::new(),
        welcome_lines: None,
        help: texts.help.clone(),
        help_hd_keys: false,
        controls: [0; 8],
        pads: [0; 7],
        still: false,
        pickup_money: 0,
        money: true,
        lap_record: [0; 3],
        last_lap_timed: true,
        race_record: None,
        wide: None,
        hd: false,
        smooth: false,
        look_ahead: 0,
        slick: false,
        shake: false,
        map: false,
        sky: deadrally_gamedata::Sky::Day,
        own_sky: false,
        panel: deadrally_gamedata::RacePanel::New,
        session: Session::default(),
        smart: true,
        practice: None,
        lap_times: None,
        contract: None,
        rules: Rules::Laps,
        wet: false,
    }
}

/// Runs the race of `trial` with this field.
fn drive(
    assets: &Assets,
    trial: &Trial,
    field: Field,
    rand: &mut Rand,
    mut each: impl FnMut(&[Place], &[u8], &[[u8; 3]; 256]),
) -> (Race, Vec<Drive>) {
    let Field {
        drivers,
        player,
        money,
    } = field;
    let mut drives: Vec<Drive> = drivers
        .iter()
        .enumerate()
        .map(|(slot, driver)| Drive {
            player: slot == player,
            rank: driver.rank as usize,
            car: driver.car,
            ..Drive::default()
        })
        .collect();
    let setup = Setup {
        player,
        money,
        smart: [trial.opponents, trial.player] != [Pilot::Original; 2],
        rules: trial.rules,
        wet: trial.wet,
        ..setup(assets, trial.circuit, trial.race)
    };
    let pictures = CarPictures::default();
    let race = Race::new(&assets.race, &pictures, setup, drivers, rand);
    let mut race = race.unwrap_or_else(|error| panic!("{error}"));
    let cars = race.cars.len();
    if let Some(smart) = race.smart.as_mut().filter(|_| trial.player == Pilot::Good) {
        smart.at_its_best(player, &race.cars[player]);
    }
    let mut pilots = vec![trial.opponents; cars];
    pilots[player] = trial.player;
    race.watch = Some(Box::new(Watch {
        pilots,
        even: trial.even || trial.opponents == Pilot::Smart,
        shots: vec![0; cars],
        hits: vec![0; cars],
    }));
    let (mut sound, mut keys) = (Sound::default(), Keys::default());
    race.begin(&mut sound, (0, 0), &mut keys, rand);
    // Nobody listens: without its sounds none of them wait to be heard.
    sound = Sound::default();
    let mut ways: Vec<Way> = race.cars.iter().map(Way::new).collect();
    for (drive, car) in drives.iter_mut().zip(&race.cars) {
        drive.engine = car.handling.engine_backup;
        drive.mines = car.handling.mines;
    }
    let mut ticks = 0;
    while ticks < LONGEST && !race.cars.iter().all(done) {
        let outcome = race.tick(1, &mut sound, &mut keys, rand);
        debug_assert_eq!(outcome, Outcome::Racing);
        // The race goes on until every car is home, not only the player's.
        race.over_ticks = 0;
        if race.clock.frame <= super::START_FRAME {
            continue;
        }
        ticks += 1;
        let zones = race.track.info.zones;
        for ((car, way), drive) in race.cars.iter().zip(&mut ways).zip(&mut drives) {
            way.follow(car, zones, ticks, drive);
            if !done(car) {
                drive.wear = f64::from(race.rules.wear) / 1024.0;
            }
        }
        let places: Vec<Place> = race.cars.iter().map(place).collect();
        each(&places, &race.screen, &race.shown.0);
    }
    let watch = race.watch.as_ref().expect("set above");
    let first = race.cars.iter().position(|car| car.place == 1);
    for (slot, (car, drive)) in race.cars.iter().zip(&mut drives).enumerate() {
        drive.place = car.place;
        let health = f64::from(car.handling.damage) / 1024.0;
        drive.damage = 100 - ftol(health.ceil());
        drive.worn = race.rules.worn.contains(&slot);
        drive.mines -= car.handling.mines;
        (drive.shots, drive.hits) = (watch.shots[slot], watch.hits[slot]);
        let (way, leader) = (&ways[slot], first.map(|first| &ways[first]));
        drive.behind = leader.filter(|_| car.finished).and_then(|leader| {
            let there = leader.reached.get(way.reached.len() - 1)?;
            Some(way.reached.last()?.saturating_sub(*there))
        });
    }
    (race, drives)
}

fn done(car: &Car) -> bool {
    car.finished || car.handling.damage <= 0
}

fn place(car: &Car) -> Place {
    Place {
        x: car.x,
        y: car.y,
        angle: car.angle,
        speed: car.speed,
        keys: car.keys[0],
    }
}

/// How a car comes round: the tick it reached each zone at, all laps on end.
struct Way {
    reached: Vec<u32>,
    at: (i32, i32),
    lap_from: u32,
    /// The side it steered to last, and how long ago.
    side: (u32, u32),
    /// Where it last got to, and how long ago.
    got_to: (f32, f32),
    held_up: u32,
}

impl Way {
    fn new(car: &Car) -> Way {
        Way {
            reached: vec![0],
            at: (car.lap, car.zone),
            lap_from: 0,
            side: (0, 0),
            got_to: (car.x, car.y),
            held_up: 0,
        }
    }

    fn follow(&mut self, car: &Car, zones: i32, tick: u32, drive: &mut Drive) {
        let at = (car.lap, car.zone);
        let over = car.finished && drive.laps.len() + 1 == car.lap as usize;
        if at != self.at || over {
            if over || at.0 > self.at.0 {
                drive.laps.push(tick - self.lap_from);
                self.lap_from = tick;
                self.reached.resize(drive.laps.len() * zones as usize, tick);
                self.reached.push(tick);
            } else if at.1 > self.at.1 {
                self.reached.push(tick);
            }
            self.at = at;
        }
        if done(car) {
            return;
        }
        drive.raced += 1;
        drive.at_walls += u32::from(car.wall != 0);
        drive.at_cars += u32::from(car.knocks != [0, 0]);
        let slow = f64::from(car.speed) < HELD_UP * f64::from(car.handling.engine);
        let held_up = slow && tick > STARTING;
        drive.held_up += u32::from(held_up);
        let (x, y) = (car.x - self.got_to.0, 1.2 * (car.y - self.got_to.1));
        if x * x + y * y > NOWHERE * NOWHERE || tick <= STARTING {
            (self.got_to, self.held_up) = ((car.x, car.y), 0);
        }
        self.held_up += 1;
        drive.longest_held_up = drive.longest_held_up.max(self.held_up);
        drive.in_puddles += u32::from(car.in_puddle.contains(&true));
        let keys = car.keys[0];
        drive.turbo += u32::from(keys & TURBO != 0 && car.handling.turbo > 0);
        let side = keys & (LEFT | RIGHT);
        self.side.1 += 1;
        if side == LEFT || side == RIGHT {
            drive.twitches += u32::from(side != self.side.0 && self.side.1 <= 3);
            self.side = (side, 0);
        }
    }
}
