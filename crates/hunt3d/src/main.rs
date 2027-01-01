//! Looks for faults in the 3D view (docs/design/2027-01-01-3d-hunt-design.md): `drives` has whole races
//! driven with it on, `monkey` presses keys at random with V among them, and `again` has one race after
//! another in the same view and tells how much memory that has. What draws is the app's own
//! [`deadrally::race3d`], on a window nobody sees, and each frame is looked at as the screen has it
//! ([`watch`]), some of them closely ([`sight`]).
#![forbid(unsafe_code)]

mod again;
mod drives;
mod memory;
mod monkey;
mod screen;
mod sight;
mod thumb;
mod told;
mod walls;
mod watch;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage:
  hunt3d drives [--any] [--models DIR] [--out DIR] [--pictures N] [--closely N] [--data PATH] [--circuit N] [--rules laps|knockout|mines|last|practice] [--sky NAME] [--view NAME] [--from N] [--count N] [--ticks N] [--no-keys]
  hunt3d monkey [--any] [--models DIR] [--out DIR] [--pictures N] [--closely N] [what `deadrally-headless monkey` takes]
  hunt3d again [--any] [--models DIR] [--data PATH] [--count N] [--ticks N]";

/// What every command takes.
#[derive(Clone, Debug)]
pub struct Common {
    /// Also on a program that pretends to be a chip.
    any: bool,
    models: Option<PathBuf>,
    /// Where pictures go of what is odd, so many of each kind, and of moments picked at random.
    out: PathBuf,
    pictures: u32,
    /// One in so many frames is looked at closely, which takes as long as some ten others; none for 0.
    closely: u32,
}

/// Takes what is [`Common`] out of `args`.
fn common(args: Vec<OsString>) -> Result<(Common, Vec<OsString>), String> {
    let mut common = Common {
        any: false,
        models: None,
        out: PathBuf::from("captures/hunt3d"),
        pictures: 3,
        closely: 300,
    };
    let mut rest = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let name = arg.to_string_lossy().into_owned();
        let mut value = || args.next().ok_or(format!("{name} needs a value"));
        let number = |value: OsString| {
            let number = value.to_string_lossy().parse::<u32>();
            number.map_err(|_| format!("{name}: not a number"))
        };
        match name.as_str() {
            "--any" => common.any = true,
            "--models" => common.models = Some(value()?.into()),
            "--out" => common.out = value()?.into(),
            "--pictures" => common.pictures = number(value()?)?,
            "--closely" => common.closely = number(value()?)?,
            _ => rest.push(arg),
        }
    }
    std::fs::create_dir_all(&common.out)
        .map_err(|error| format!("{}: {error}", common.out.display()))?;
    Ok((common, rest))
}

fn run() -> Result<ExitCode, String> {
    let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.is_empty() {
        return Err(USAGE.to_owned());
    }
    let command = args.remove(0);
    let (common, args) = common(args)?;
    match command.to_string_lossy().as_ref() {
        "drives" => drives::main(&common, &args),
        "monkey" => monkey::main(common, args),
        "again" => again::main(&common, &args),
        _ => Err(USAGE.to_owned()),
    }
}

fn main() -> ExitCode {
    run().unwrap_or_else(|message| {
        eprintln!("error: {message}");
        ExitCode::FAILURE
    })
}
