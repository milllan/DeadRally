//! What a run starts from: campaigns as the game itself saves them, from none at all to one whose
//! player leads, in each of the cars; and the other files of somebody who has played for long.

use deadrally_gamedata::cups::CupsWon;
use deadrally_gamedata::dr_cfg::{ARENA, DrCfg, KEY_COUNT};
use deadrally_gamedata::practice::{AS_SOLD, PracticeBest};
use deadrally_gamedata::save_game::{AUTOSAVE_SLOT, NAME_BYTES, PersonalBest, SLOTS, SaveGame};
use deadrally_gamedata::text::CarSpec;

use super::Chance;
use super::act::{CONFIG, CUPS, FILES, PRACTICE};

const DRIVERS: usize = 20;
/// The mines' control, and the key that leaves a race.
const MINES: usize = 6;
const Y: u32 = 0x15;
/// The points of the others, the best first, as a campaign has them on the way.
const BEST: i32 = 180;

/// How far the player has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    None,
    Early,
    Middle,
    /// A race from the lead.
    Late,
    /// In the lead: the next race is the Adversary's.
    Last,
    /// Rich and with a long list of races, at the ends of what a saved game may hold.
    Rich,
}

impl Stage {
    pub const ALL: [Stage; 6] = [
        Stage::None,
        Stage::Early,
        Stage::Middle,
        Stage::Late,
        Stage::Last,
        Stage::Rich,
    ];
}

/// The automatic save of a game at `stage` with the player in `car`; none without a game.
pub fn save(stage: Stage, car: usize, specs: &[CarSpec], chance: &mut Chance) -> Option<Vec<u8>> {
    let mut some = |count: i32| chance.below(count as u32) as i32;
    let (place, points, money) = match stage {
        Stage::None => return None,
        Stage::Early => (19, some(8), some(3_000)),
        Stage::Middle => (10, 90, some(20_000) - 500),
        Stage::Late => (1, BEST - 1 - some(3), some(60_000)),
        Stage::Last => (0, BEST + 1 + some(5), some(60_000)),
        Stage::Rich => (0, BEST + 1, 9_990_000 + some(9_999)),
    };
    let races = [0, 3, 40, 90, 95, 9_990][stage as usize];
    let mut drivers = Vec::new();
    let mut before = i32::MAX;
    for index in 0..DRIVERS {
        let player = index == place;
        let mine = if player {
            points
        } else {
            BEST - 9 * index as i32
        };
        // The standings are kept in order.
        let mine = mine.min(before);
        before = mine;
        let car = if player { car } else { 5 - index * 6 / DRIVERS };
        // Who leads has a car to beat the Adversary with.
        let ready = player && stage == Stage::Last;
        let upgrades = specs[car].upgrades;
        let upgrades = upgrades.map(|most| if ready { most } else { some(most + 1) });
        let mut name = [0; 12];
        let text = if player {
            b"MONKEY".to_vec()
        } else {
            format!("DRIVER {index}").into_bytes()
        };
        name[..text.len()].copy_from_slice(&text);
        drivers.extend(name);
        let loan = if player && some(3) == 0 {
            [some(6), some(4)]
        } else {
            [-1, -1]
        };
        let numbers = [
            if player && !ready { some(100) } else { 0 },
            upgrades[0],
            upgrades[1],
            upgrades[2],
            car as i32,
            0,
            0,
            0,
            if player { 2 * some(60) } else { index as i32 },
            if player { money } else { some(100_000) },
            loan[0],
            loan[1],
            specs[car].price,
            index as i32,
            mine,
            index as i32 + 1,
            races / 2,
            races,
            some(5_000),
            some(100_000),
            if ready {
                8
            } else if player {
                some(9)
            } else {
                0
            },
            if ready { 1 } else { some(2) },
            if ready { 1 } else { some(2) },
            some(2),
        ];
        drivers.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
    }
    let mut name = [0; NAME_BYTES];
    name[..8].copy_from_slice(b"Autosave");
    let game = SaveGame {
        driver_id: place as u8,
        use_weapons: u8::from(some(8) > 0),
        difficulty: some(3) as u8,
        name,
        drivers,
    };
    let mut file = game.encode(some(255) as u8);
    file.extend(PersonalBest::default().to_bytes());
    file.extend(b"DRAS");
    // The wins in a row, the hitman's chance, no circuits offered yet and the border on the first
    // race, all on sale, whether the player led already, and no hints.
    let led = u8::from(stage == Stage::Last && some(2) == 0);
    file.extend([some(4) as u8, 5 + some(60) as u8, 255, 255, 255, 0]);
    file.extend([1, 1, 1, 1, led, 0, 0, 0, 0]);
    Some(file)
}

/// The game's files as `chance` has them: `auto` the automatic save, and in every other run slots,
/// some cut short, practice laps on many circuits, cups won, and a `dr.cfg` with controls on any key,
/// the letters DeadRally uses in a race too, and a long Hall of Fame.
pub fn files(
    auto: Option<Vec<u8>>,
    (specs, defaults): (&[CarSpec], &DrCfg),
    chance: &mut Chance,
) -> Vec<Option<Vec<u8>>> {
    let mut files = vec![None; FILES];
    files[AUTOSAVE_SLOT] = auto;
    if chance.below(2) == 0 {
        return files;
    }
    for file in &mut files[..SLOTS] {
        let stage = Stage::ALL[chance.below(6) as usize];
        let save = save(stage, chance.below(6) as usize, specs, chance);
        *file = save.map(|mut save| {
            if chance.below(3) == 0 {
                save.truncate(chance.below(save.len() as u32) as usize);
            }
            save
        });
    }
    let mut best = PracticeBest::default();
    for circuit in 0..=ARENA {
        for car in 0..2 * AS_SOLD {
            if chance.below(3) > 0 {
                let time = [0, 5 + chance.below(50), chance.below(100)];
                best.keep_lap(circuit, car, time, None);
            }
        }
    }
    files[PRACTICE] = Some(best.to_bytes());
    for file in &mut files[CUPS..CUPS + 2] {
        let cups = CupsWon(std::array::from_fn(|_| chance.below(3) * 60));
        *file = Some(cups.to_bytes());
    }
    let mut config = defaults.clone();
    for control in 0..KEY_COUNT {
        let key = 2 + chance.below(82);
        // With the mines on Y no race can be left, as in the original (issue #123).
        if chance.below(3) == 0 && (control, key) != (MINES, Y) {
            config.set_key(control, key);
        }
    }
    config.set_use_joystick(chance.below(2));
    for races in 0..chance.below(30) {
        config.add_to_hall_of_fame(b"SOMEBODY", 30 + races as i32, races % 3);
    }
    files[CONFIG] = Some(config.to_bytes());
    files
}
