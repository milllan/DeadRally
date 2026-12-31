//! `medals`: drives every circuit alone with every car at each of its engine's and tires' upgrades
//! ([`deadrally_core::trials::alone`]) and writes the table the practice's medals come from,
//! `crates/core/src/medals/laps.rs`; and beside it, on the standard error, a line of CSV for each
//! car, to look at. With `--circuit N` only that circuit's lines.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use deadrally_core::trials::{self, Alone, Hand, Lap};
use deadrally_gamedata::assets::Assets;

use crate::races::in_parallel;

const CIRCUITS: usize = 19;
/// The tracks: nine driven both ways, and the Arena.
const WAYS: usize = 9;
const TRACKS: usize = 10;
/// What the driver tries: how fast through the bends, and how short a way. Each of these is the
/// fastest for some car somewhere.
const TRIES: [(f64, f64); 13] = [
    (1.0, 0.0),
    (1.15, 0.0),
    (0.9, 0.35),
    (1.0, 0.35),
    (1.15, 0.35),
    (1.4, 0.35),
    (0.9, 0.7),
    (1.0, 0.7),
    (1.15, 0.7),
    (1.4, 0.7),
    (1.7, 0.7),
    (1.15, 1.0),
    (1.4, 1.0),
];
/// And over the strips that speed a car up, which only the seventh track has.
const STRIPS_TRACK: usize = 6;
const OVER_STRIPS: [(f64, f64); 2] = [(1.4, 0.7), (1.4, 1.0)];
/// The laps of each try, the first from a standing start.
const LAPS: usize = 3;

/// A car on a circuit: the fastest lap that touched no wall, how it was driven, and the plain
/// driver's.
#[derive(Clone, Debug)]
struct Best {
    circuit: usize,
    car: usize,
    upgrades: [i32; 2],
    lap: Lap,
    hand: Hand,
    plain: u32,
}

pub fn main(args: &[OsString]) -> Result<ExitCode, String> {
    let (mut data, mut only) = (None, None);
    let mut args = args.iter().map(|arg| arg.to_string_lossy().into_owned());
    while let Some(name) = args.next() {
        let mut value = || args.next().ok_or(format!("{name} needs a value"));
        match name.as_str() {
            "--data" => data = Some(PathBuf::from(value()?)),
            "--circuit" => {
                let circuit = value()?.parse().ok();
                let circuit = circuit.filter(|circuit| (1..=CIRCUITS).contains(circuit));
                only = Some(circuit.ok_or(format!("--circuit: 1 to {CIRCUITS}"))? - 1);
            }
            _ => return Err(format!("medals has no option {name}")),
        }
    }
    let located = crate::locate_data(data.as_deref())?;
    let assets = Assets::load(&located.validation).map_err(|error| error.to_string())?;
    eprintln!("circuit,car,engine,tires,lap,walls,turbo,corners,short,strips,plain");
    let mut all = Vec::new();
    for circuit in only.map_or(0..CIRCUITS, |circuit| circuit..circuit + 1) {
        let mut places = Vec::new();
        for (car, spec) in assets.menu.texts.campaign.cars.iter().enumerate() {
            for engine in 0..=spec.upgrades[0] {
                places.extend((0..=spec.upgrades[1]).map(|tires| (circuit, car, [engine, tires])));
            }
        }
        let bests = in_parallel(&places, |&place| best(&assets, place));
        for (best, place) in bests.into_iter().zip(&places) {
            let best = best.ok_or(format!("no lap of circuit, car, upgrades {place:?}"))?;
            eprintln!("{}", row(&best));
            all.push(best);
        }
    }
    if only.is_none() {
        print!("{}", table(&all));
    }
    Ok(ExitCode::SUCCESS)
}

/// The track of `circuit`: the second nine are the first turned round.
fn track(circuit: usize) -> usize {
    if circuit < 2 * WAYS {
        circuit % WAYS
    } else {
        WAYS
    }
}

/// A clean lap before one that touched a wall, then the faster one.
fn clean(lap: &Lap) -> (bool, u32) {
    (lap.at_walls > 0, lap.time)
}

fn best(assets: &Assets, (circuit, car, upgrades): (usize, usize, [i32; 2])) -> Option<Best> {
    let drive = |hand: Option<Hand>| {
        let alone = Alone {
            circuit,
            car,
            upgrades,
            hand,
            laps: LAPS,
            seed: 1,
        };
        let laps = trials::alone(assets, &alone, |_, _, _| {});
        laps.into_iter().min_by_key(clean)
    };
    let plain = drive(None)?.time;
    let over = &OVER_STRIPS[..if track(circuit) == STRIPS_TRACK { 2 } else { 0 }];
    let tries = TRIES.iter().map(|&hand| (hand, false));
    let tries = tries.chain(over.iter().map(|&hand| (hand, true)));
    let laps = tries.filter_map(|((corners, short), strips)| {
        let hand = Hand {
            corners,
            short,
            strips,
        };
        Some((drive(Some(hand))?, hand))
    });
    let (lap, hand) = laps.min_by_key(|(lap, _)| clean(lap))?;
    Some(Best {
        circuit,
        car,
        upgrades,
        lap,
        hand,
        plain,
    })
}

fn row(best: &Best) -> String {
    let [engine, tires] = best.upgrades;
    format!(
        "{},{},{engine},{tires},{},{},{},{},{},{},{}",
        best.circuit + 1,
        best.car,
        best.lap.time,
        best.lap.at_walls,
        best.lap.turbo,
        best.hand.corners,
        best.hand.short,
        u8::from(best.hand.strips),
        best.plain,
    )
}

/// The table's start as the source has it.
const HEAD: &str = "\
//! The laps the practice's medals come from, written by `deadrally-headless medals`: do not edit,
//! make it anew.

use super::Track;

#[rustfmt::skip]
pub static TRACKS: [Track; 10] = [
";

/// The table: a track once for both ways round, which take as long; the faster is the one the
/// driver had more luck with.
fn table(bests: &[Best]) -> String {
    let mut text = HEAD.to_owned();
    for at in 0..TRACKS {
        let on: Vec<&Best> = bests
            .iter()
            .filter(|best| track(best.circuit) == at)
            .collect();
        // The middle one of all cars': in a few a plain driver ends at every wall.
        let mut plain: Vec<u32> = on
            .iter()
            .map(|best| 1000 * best.plain / best.lap.time - 1000)
            .collect();
        plain.sort_unstable();
        text += &format!(
            "    Track {{\n        plain: {},\n        fastest: [\n",
            plain[plain.len() / 2]
        );
        for car in 0..6 {
            let on: Vec<&&Best> = on.iter().filter(|best| best.car == car).collect();
            let most = |kind: usize| on.iter().map(|best| best.upgrades[kind]).max().unwrap_or(0);
            // No upgrade makes a medal easier, however the driver's luck was: the fastest lap with
            // these upgrades or lesser ones.
            let fastest = |engine: i32, tires: i32| {
                let within =
                    |best: &&&&Best| best.upgrades[0] <= engine && best.upgrades[1] <= tires;
                let laps = on.iter().filter(within).map(|best| best.lap.time);
                laps.min().unwrap_or(0).to_string()
            };
            let engines = (0..=most(0)).map(|engine| {
                let tires: Vec<String> =
                    (0..=most(1)).map(|tires| fastest(engine, tires)).collect();
                format!("&[{}]", tires.join(", "))
            });
            let engines: Vec<String> = engines.collect();
            text += &format!("            &[{}],\n", engines.join(", "));
        }
        text += "        ],\n    },\n";
    }
    text + "];\n"
}
