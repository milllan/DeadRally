//! Practice laps nobody plays: DeadRally's own driver alone on a circuit as a practice has it
//! ([`crate::race::practice`]), to measure the medals' times (`deadrally-headless medals`).

use deadrally_gamedata::assets::Assets;

use super::{LONGEST, PLAYER_LEVEL, Pilot, Place, Watch, done, place};
use crate::audio::Sound;
use crate::campaign::Rand;
use crate::keys::Keys;
use crate::race::laps::hundredths;
pub use crate::race::smart::Hand;
use crate::race::{Driver, PracticeStart, Race, START_FRAME, Session};

/// Laps to drive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alone {
    /// The circuit, 0 to 17, or [`ARENA`].
    pub circuit: usize,
    /// The car, and its engine's and tires' upgrades.
    pub car: usize,
    pub upgrades: [i32; 2],
    /// How it drives, or none for a plain driver ([`Pilot::Simple`]).
    pub hand: Option<Hand>,
    pub laps: usize,
    pub seed: u32,
}

/// A lap driven: its time in hundredths as the player would read it, the ticks at a wall, and what
/// was left of the turbo in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lap {
    pub time: u32,
    pub at_walls: u32,
    pub turbo: i32,
}

/// Drives `alone` and tells its laps, the first from a standing start; `each` sees the car after
/// every tick, and its picture (320x200) with its palette. Fewer laps than asked for when it does
/// not come round.
///
/// # Panics
///
/// If the track does not decode ([`Assets::load`] does not look at it).
pub fn alone(
    assets: &Assets,
    alone: &Alone,
    mut each: impl FnMut(Place, &[u8], &[[u8; 3]; 256]),
) -> Vec<Lap> {
    let [engine, tires] = alone.upgrades;
    let driver = Driver {
        name: b"PLAYER".to_vec(),
        car: alone.car,
        level: PLAYER_LEVEL,
        rank: 20,
        engine,
        tires,
        armour: 0,
        damage: 0,
        rocket: 0,
        mines: 0,
        spikes: false,
        colour: [63; 3],
    };
    let setup = crate::race::Setup {
        practice: Some(PracticeStart::default()),
        weapons: false,
        // Never come to.
        laps: i32::MAX,
        race: 0,
        // Nobody looks: what takes most of the drawing is left out, as with F4 and F5.
        session: Session {
            pictures: false,
            shadows: false,
            ..Session::default()
        },
        ..super::setup(assets, alone.circuit, 0)
    };
    let mut rand = Rand::new(alone.seed);
    let pictures = deadrally_gamedata::car_pictures::CarPictures::default();
    let race = Race::new(&assets.race, &pictures, setup, vec![driver], &mut rand);
    let mut race = race.unwrap_or_else(|error| panic!("{error}"));
    race.watch = Some(Box::new(Watch {
        pilots: vec![alone.hand.map_or(Pilot::Simple, |_| Pilot::Good)],
        even: true,
        shots: vec![0],
        hits: vec![0],
    }));
    let Some(smart) = race.smart.as_mut() else {
        return Vec::new();
    };
    if let Some(hand) = alone.hand {
        smart.alone(&race.track, hand, &race.cars[0]);
    }
    let (mut sound, mut keys) = (Sound::default(), Keys::default());
    race.begin(&mut sound, (0, 0), &mut keys, &mut rand);
    sound = Sound::default();
    let mut laps = Vec::new();
    let (mut at_walls, mut turbo, mut ticks) = (0, 0, 0);
    while laps.len() < alone.laps && ticks < LONGEST && !done(&race.cars[0]) {
        race.tick(1, &mut sound, &mut keys, &mut rand);
        if race.clock.frame <= START_FRAME {
            continue;
        }
        ticks += 1;
        let car = &race.cars[0];
        at_walls += u32::from(car.wall != 0);
        each(place(car), &race.screen, &race.shown.0);
        let left = car.handling.turbo / 1024;
        for lap in race.take_laps() {
            laps.push(Lap {
                time: hundredths(lap.time) as u32,
                at_walls: std::mem::take(&mut at_walls),
                turbo,
            });
        }
        turbo = left;
    }
    laps
}
