//! `again`: one race after another in the same view, as in an evening's play, and how much memory there
//! is after each.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::drives::{Asked, Seen, assets};
use crate::screen::Screen;
use crate::{Common, memory};

/// Of so many races the memory is judged.
const ENOUGH: usize = 20;

pub fn main(common: &Common, args: &[OsString]) -> Result<ExitCode, String> {
    let mut asked = Asked::default();
    (asked.count, asked.ticks) = (Some(50), Some(1_500));
    asked.parse(args)?;
    let load = assets(asked.data.as_deref())?;
    // Another view beside it would be counted too.
    let common = Common {
        closely: 0,
        out: PathBuf::from(&common.out),
        ..common.clone()
    };
    let mut screen = Screen::new(&common, "again".to_owned(), 1)?;
    let (mut all, mut faults) = (Vec::new(), 0);
    for (at, drive) in asked.drives().into_iter().enumerate() {
        let course = drive.course(load()).map_err(|fault| fault.to_string())?;
        let mut seen = Seen::new(&mut screen, at as u32, asked.view, None);
        let driven = drive.show(load(), &course, &mut seen);
        let now = memory::now();
        faults += u32::from(driven.is_err());
        let end = driven.map_or_else(|fault| format!("FAULT {fault}"), |_| String::new());
        println!(
            "race {:>3}: {:>7.1} MB, chip {:>7.1} MB {end}",
            at + 1,
            now.own,
            now.chip
        );
        all.push(now);
        // The view may be gone until a race is over in the app's way.
        if faults > 0 {
            break;
        }
    }
    // The first races have the looks of every kind made, and the pictures of all there is.
    let (half, last) = all.split_at(all.len() / 2);
    let most = |of: &[memory::Memory], part: fn(&memory::Memory) -> f64| {
        of.iter().map(part).fold(0.0, f64::max)
    };
    let grown = |part| most(last, part) - most(half, part);
    let (own, chip) = (grown(|memory| memory.own), grown(|memory| memory.chip));
    println!("the second half of the races has {own:.1} MB more at most, the chip {chip:.1} MB");
    // A few races are not enough for that.
    let grows = all.len() >= ENOUGH && (own > 40.0 || chip > 20.0);
    println!("{faults} of {} races with a fault", last.len() + half.len());
    Ok(ExitCode::from(u8::from(grows || faults > 0)))
}
