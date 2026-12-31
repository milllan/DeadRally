//! Which medal the practice offers for today (docs/design/2026-12-31-today-design.md): one not won
//! yet, a step up from what the player has with that car or on that circuit. The same day, the same
//! laps and the same drive before it give the same one.

use deadrally_gamedata::dr_cfg::ARENA;
use deadrally_gamedata::practice::AS_SOLD;

use super::{Goals, Medal, ROOM, room};

/// How far a lap may be from a medal that is within reach, in the unit of [`ROOM`]: what is between
/// silver and gold, 5 to 12 % of a lap by the track.
const REACH: u32 = ROOM[1] - ROOM[0];

/// A medal to drive for, on a circuit or the Arena with a car as it is sold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drive {
    pub circuit: usize,
    pub car: usize,
    pub medal: Medal,
}

/// The one for `day`, any number that is another each day, from the best laps of the cars as sold by
/// circuit and car. Not at the place of the drive before, unless there is no other; none when every
/// gold is won.
pub fn drive_for(
    day: u32,
    laps: impl Fn(usize, usize) -> Option<[u32; 3]>,
    before: Option<(usize, usize)>,
) -> Option<Drive> {
    let rooms = |car: usize| {
        let laps = (0..=ARENA).filter_map(|circuit| Some(room(circuit, car, laps(circuit, car)?)));
        let mut rooms: Vec<u32> = laps.collect();
        rooms.sort_unstable();
        rooms
    };
    // The middle of the player's laps with each car, of two the slower.
    let usual: [Option<u32>; AS_SOLD] = std::array::from_fn(|car| {
        let rooms = rooms(car);
        rooms.get(rooms.len() / 2).copied()
    });
    let mut steps: Vec<(u32, Drive)> = (0..=ARENA)
        .flat_map(|circuit| (0..AS_SOLD).map(move |car| (circuit, car)))
        .filter_map(|place| step(place, &laps, usual[place.1]))
        .collect();
    if steps.len() > 1 {
        steps.retain(|(_, drive)| Some((drive.circuit, drive.car)) != before);
    }
    let nearest = steps.iter().map(|&(missing, _)| missing).min()?;
    steps.retain(|&(missing, _)| missing <= nearest.max(REACH));
    let at = shuffled(day) % steps.len() as u64;
    Some(steps[at as usize].1)
}

/// The next medal at a place, and how much a lap as the player can be expected to drive there is too
/// slow for it, in the unit of [`ROOM`]; none where there is no next one or nothing to go by.
fn step(
    (circuit, car): (usize, usize),
    laps: &impl Fn(usize, usize) -> Option<[u32; 3]>,
    usual: Option<u32>,
) -> Option<(u32, Drive)> {
    let medal = |car: usize| Goals::of(circuit, car, 0, 0).won(laps(circuit, car)?);
    let own = laps(circuit, car).map(|lap| room(circuit, car, lap));
    let next = match medal(car) {
        Some(Medal::Gold) => return None,
        Some(Medal::Silver) => Medal::Gold,
        Some(Medal::Bronze) => Medal::Silver,
        // Who usually drives silver in it is not sent for a bronze to a circuit new to them; and
        // nobody for a gold where they have no medal yet.
        None if own.is_none() && usual.is_some_and(|usual| usual <= ROOM[1]) => Medal::Silver,
        None => Medal::Bronze,
    };
    let expected = own.into_iter().chain(usual).min();
    let missing = match expected {
        // A clean lap in the slowest car wins it.
        _ if car == 0 && next == Medal::Bronze => 0,
        Some(expected) => expected.saturating_sub(ROOM[next.place()]),
        // A car never driven: on a circuit known from the next one, cheaper or dearer.
        None => {
            let beside = [
                car.checked_sub(1),
                Some(car + 1).filter(|&car| car < AS_SOLD),
            ];
            beside.into_iter().flatten().find_map(medal)?;
            0
        }
    };
    let drive = Drive {
        circuit,
        car,
        medal: next,
    };
    Some((missing, drive))
}

/// `day` as a number that has nothing to do with the next day's (SplitMix64).
fn shuffled(day: u32) -> u64 {
    let mixed = u64::from(day)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Laps = [[Option<[u32; 3]>; AS_SOLD]; ARENA + 1];

    const NAMES: [&str; AS_SOLD] = [
        "Vagabond",
        "Dervish",
        "Sentinel",
        "Shrieker",
        "Wraith",
        "Deliverator",
    ];

    /// The lap that takes `room` percent of the circuit's room.
    fn lap(circuit: usize, car: usize, room: u32) -> Option<[u32; 3]> {
        let track = super::super::Track::of(circuit);
        let fastest = u32::from(track.fastest[car][0][0]);
        Some([0, 0, fastest + fastest * track.plain * room / 100_000])
    }

    /// Three players: one who has never practised; one with laps in the four cheaper cars on two of
    /// three circuits, from a gold to none; and one with every gold but eight.
    fn player(kind: usize) -> Laps {
        std::array::from_fn(|circuit| {
            std::array::from_fn(|car| {
                let place = circuit * AS_SOLD + car;
                let roll = shuffled(place as u32);
                let more = (roll >> 8) as u32;
                let room = match kind {
                    1 if car < 4 && !roll.is_multiple_of(3) => 15 + more % 110 + 10 * car as u32,
                    2 if place % 14 != 5 => 20,
                    2 if circuit > 4 => 30 + more % 40,
                    _ => return None,
                };
                lap(circuit, car, room)
            })
        })
    }

    fn drive(laps: &Laps, day: u32, before: Option<Drive>) -> Option<Drive> {
        let before = before.map(|drive| (drive.circuit, drive.car));
        drive_for(day, |circuit, car| laps[circuit][car], before)
    }

    /// A drive out of reach, or yesterday's again, is one nobody comes back for. Sixty days in a row
    /// of three players; with `--nocapture` it prints them.
    #[test]
    fn sixty_days_are_within_reach_of_a_new_player_and_of_a_good_one() {
        for (kind, name) in ["new", "half way", "nearly all won"]
            .into_iter()
            .enumerate()
        {
            let mut laps = player(kind);
            let mut before: Option<Drive> = None;
            println!("\n{name}");
            for day in 0..60 {
                let drive = drive(&laps, day, before).expect("golds are missing");
                let Drive {
                    circuit,
                    car,
                    medal,
                } = drive;
                let has = |car: usize| Goals::of(circuit, car, 0, 0).won(laps[circuit][car]?);
                let had = has(car);
                assert!(had < Some(medal), "{drive:?} is won");
                assert!(medal < Medal::Gold || had == Some(Medal::Silver));
                if laps[circuit][car].is_some() && had.is_none() {
                    assert_eq!(
                        medal,
                        Medal::Bronze,
                        "{drive:?} after a lap too slow for that"
                    );
                }
                if !laps.iter().any(|laps| laps[car].is_some()) && car > 0 {
                    assert_eq!(medal, Medal::Bronze, "{drive:?} in a new car");
                    let next = [car - 1, (car + 1).min(AS_SOLD - 1)];
                    assert!(next.into_iter().any(|car| has(car).is_some()));
                }
                assert_ne!(
                    before.map(|drive| (drive.circuit, drive.car)),
                    Some((circuit, car)),
                    "another one than the day before"
                );
                // The first wins every one, the second each other one, the last one in ten.
                let wins = day % [1, 2, 10][kind] == 0;
                println!(
                    "{:2} | {:9} | {:11} | {:6} | {:6} | {}",
                    day + 1,
                    if circuit == ARENA {
                        "Arena".to_owned()
                    } else {
                        format!("circuit {}", circuit + 1)
                    },
                    NAMES[car],
                    had.map_or("none", Medal::name),
                    medal.name(),
                    if wins { "won" } else { "" }
                );
                if wins {
                    // Somewhere between this medal's time and the next one's.
                    let better = shuffled(day + 100) as u32 % [15, 30, 45][medal.place()];
                    laps[circuit][car] = lap(circuit, car, ROOM[medal.place()] - 1 - better);
                }
                before = Some(drive);
            }
        }
    }

    /// Who has every gold is left in peace; the last one missing comes again until it is won.
    #[test]
    fn the_last_gold_comes_again_and_after_it_nothing() {
        let mut laps: Laps =
            std::array::from_fn(|circuit| std::array::from_fn(|car| lap(circuit, car, 20)));
        assert_eq!(drive(&laps, 7, None), None);
        laps[4][3] = lap(4, 3, 50);
        let last = Some(Drive {
            circuit: 4,
            car: 3,
            medal: Medal::Gold,
        });
        for day in 0..5 {
            assert_eq!(drive(&laps, day, last), last);
        }
    }

    /// One lap that went wrong in the dearest car is no reason to send a beginner back into it.
    #[test]
    fn a_lap_far_off_is_not_built_upon() {
        let mut laps = Laps::default();
        laps[2][5] = lap(2, 5, 400);
        for day in 0..60 {
            let drive = drive(&laps, day, None).unwrap();
            assert_eq!((drive.car, drive.medal), (0, Medal::Bronze));
        }
    }
}
