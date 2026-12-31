//! The medals of DeadRally's practice (docs/design/2026-12-30-medals-design.md): a gold, a silver
//! and a bronze time for each circuit and the Arena with each car as it is upgraded, from the
//! fastest laps DeadRally's own driver finds in that car ([`laps`], driven once by
//! `deadrally-headless medals` and kept in the source).

mod laps;
pub mod today;

use deadrally_gamedata::dr_cfg::ARENA;
use deadrally_gamedata::save_game::in_hundredths;

pub use laps::TRACKS;

/// A track as DeadRally's driver found it. A circuit and the same one turned round take as long, so
/// they have one entry.
#[derive(Debug)]
pub struct Track {
    /// How much longer than the fastest lap one of a plain driver takes, in thousandths: along the
    /// road's middle, without the turbo. It is the room there is to drive better in: a seventh
    /// of a lap on some tracks, a third on others.
    pub plain: u32,
    /// The fastest lap in hundredths, by car, engine and tires.
    pub fastest: [&'static [&'static [u16]]; 6],
}

impl Track {
    /// The track of `circuit`, or of the Arena: the second half's circuits are the first's turned
    /// round.
    pub fn of(circuit: usize) -> &'static Track {
        let ways = TRACKS.len() - 1;
        &TRACKS[if circuit == ARENA {
            ways
        } else {
            circuit % ways
        }]
    }
}

/// How much of a circuit's room a lap may take for gold, silver and bronze, in percent.
const ROOM: [u32; 3] = [25, 60, 110];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}

impl Medal {
    pub const ALL: [Medal; 3] = [Medal::Gold, Medal::Silver, Medal::Bronze];

    /// Its place in [`Medal::ALL`].
    pub fn place(self) -> usize {
        match self {
            Medal::Gold => 0,
            Medal::Silver => 1,
            Medal::Bronze => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Medal::Gold => "GOLD",
            Medal::Silver => "SILVER",
            Medal::Bronze => "BRONZE",
        }
    }
}

/// How much of the circuit's room, in percent, a lap of `time` takes with `car` as it is sold.
fn room(circuit: usize, car: usize, time: [u32; 3]) -> u32 {
    let Track { plain, fastest } = Track::of(circuit);
    let fastest = u64::from(fastest[car][0][0]);
    let slower = u64::from(in_hundredths(time)).saturating_sub(fastest);
    // Rounded up: a hundredth over a medal's time is not within its room.
    let room = (slower * 100_000).div_ceil(fastest * u64::from(*plain));
    room.min(u64::from(u32::MAX)) as u32
}

/// The times for gold, silver and bronze in hundredths: a lap as fast wins it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Goals([u32; 3]);

impl Goals {
    /// For `car` with its `engine` and `tires` upgrades (0 as it is sold) on `circuit` or the Arena.
    pub fn of(circuit: usize, car: usize, engine: i32, tires: i32) -> Goals {
        // A saved game made by hand can have more upgrades than the car takes.
        let level = |level: i32, most: usize| (level.max(0) as usize).min(most - 1);
        let Track { plain, fastest } = Track::of(circuit);
        let engines = fastest[car];
        let tired = engines[level(engine, engines.len())];
        let fastest = u32::from(tired[level(tires, tired.len())]);
        Goals(ROOM.map(|room| fastest + fastest * plain * room / 100_000))
    }

    pub fn time(self, medal: Medal) -> [u32; 3] {
        let time = self.0[medal.place()];
        [time / 6000, time / 100 % 60, time % 100]
    }

    /// The medal a lap of `time` is worth; `[0; 3]` is no lap.
    pub fn won(self, time: [u32; 3]) -> Option<Medal> {
        let time = in_hundredths(time);
        let place = self.0.iter().position(|&goal| (1..=goal).contains(&time))?;
        Some(Medal::ALL[place])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A medal must be worth something: three times apart, gold slower than the driver's own lap
    /// and bronze within a plain one's reach, for every car on every circuit.
    #[test]
    fn every_car_has_three_times_on_every_circuit() {
        for at in 0..=ARENA {
            let circuit = Track::of(at);
            assert!(
                (80..400).contains(&circuit.plain),
                "{at}: {}",
                circuit.plain
            );
            for (car, engines) in circuit.fastest.iter().enumerate() {
                for (engine, tires) in engines.iter().enumerate() {
                    for (tire, &fastest) in tires.iter().enumerate() {
                        let goals = Goals::of(at, car, engine as i32, tire as i32);
                        let [gold, silver, bronze] = goals.0;
                        let fastest = u32::from(fastest);
                        assert!(500 < fastest && fastest < gold, "{at} {car}");
                        assert!(gold + 10 < silver && silver + 10 < bronze, "{at} {car}");
                        let plain = fastest * (1000 + circuit.plain) / 1000;
                        assert!(silver < plain && plain < bronze, "{at} {car}");
                    }
                }
            }
        }
    }

    /// A player who has bought an upgrade has a faster car, and the times know it; one too many, as
    /// a saved game made by hand can have, is the last there is.
    #[test]
    fn an_upgrade_never_makes_a_medal_easier() {
        for at in 0..=ARENA {
            let circuit = Track::of(at);
            for (car, engines) in circuit.fastest.iter().enumerate() {
                let gold = |engine: usize, tires: usize| {
                    Goals::of(at, car, engine as i32, tires as i32).0[0]
                };
                let (last, tired) = (engines.len() - 1, engines[0].len() - 1);
                assert!(gold(last, tired) < gold(0, 0));
                for engine in 0..=last {
                    for tires in 0..=tired {
                        assert!(gold(engine + 1, tires) <= gold(engine, tires));
                        assert!(gold(engine, tires + 1) <= gold(engine, tires));
                    }
                }
                assert_eq!(gold(last + 3, tired + 3), gold(last, tired));
            }
        }
    }

    #[test]
    fn a_lap_as_fast_as_the_time_shown_wins_the_medal() {
        let goals = Goals::of(3, 1, 0, 0);
        for medal in Medal::ALL {
            let time = goals.time(medal);
            assert_eq!(goals.won(time), Some(medal));
            let slower = in_hundredths(time) + 1;
            let slower = goals.won([0, 0, slower]);
            assert!(slower < Some(medal), "{slower:?} after {medal:?}");
        }
        assert_eq!(goals.won([0; 3]), None, "no lap");
    }
}
