//! `monkey`: `deadrally-headless monkey` with the 3D view on ([`deadrally_headless::monkey::Eye`]). SDL
//! wants all its calls from one thread, so a process has one job; the more of them, the more hands.

use std::ffi::OsString;
use std::process::ExitCode;

use deadrally_core::Game;
use deadrally_gamedata::Camera;
use deadrally_headless::monkey::{self, Eye, Fault, Look, Opens, Tally};

use crate::Common;
use crate::screen::Screen;

struct Player(Screen);

impl Eye for Player {
    fn step(&mut self, from: Camera, to: Camera) {
        self.0.step(from, to);
    }

    fn show(&mut self, game: &mut Game, look: &Look) -> Result<bool, Fault> {
        self.0.show(game, look)
    }

    fn take_tally(&mut self) -> Tally {
        std::mem::take(&mut self.0.told.tally)
    }
}

pub fn main(common: Common, mut args: Vec<OsString>) -> Result<ExitCode, String> {
    if args.iter().any(|arg| arg == "--jobs") {
        return Err("a process has one job: start several".to_owned());
    }
    args.extend(["--out".into(), common.out.clone().into()]);
    // Without a window nothing can begin.
    let opens: Opens = Box::new(move |seed, start| {
        let name = match start {
            0 => format!("seed-{seed}"),
            _ => format!("seed-{seed}-start-{}", start + 1),
        };
        let screen = Screen::new(&common, name, seed.wrapping_add(start));
        Box::new(Player(screen.unwrap_or_else(|error| panic!("{error}"))))
    });
    monkey::main(&args, Some(opens))
}
