//! `again`: one race after another in the same view, as in an evening's play, and how much memory there
//! is after each.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::drives::{Asked, Seen, assets};
use crate::screen::Screen;
use crate::{Common, memory};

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
    let mut all = Vec::new();
    for (at, drive) in asked.drives().into_iter().enumerate() {
        let course = drive.course(load()).map_err(|fault| fault.to_string())?;
        let mut seen = Seen::new(&mut screen, at as u32, asked.view, None);
        let driven = drive.show(load(), &course, &mut seen);
        let now = memory::now();
        let end = driven.map_or_else(|fault| format!("FAULT {fault}"), |_| String::new());
        println!(
            "race {:>3}: {:>7.1} MB, chip {:>7.1} MB {end}",
            at + 1,
            now.own,
            now.chip
        );
        all.push(now);
    }
    // The first races have the looks of every kind made, and the pictures of all there is.
    let (half, last) = all.split_at(all.len() / 2);
    let most = |of: &[memory::Memory], part: fn(&memory::Memory) -> f64| {
        of.iter().map(part).fold(0.0, f64::max)
    };
    let grown = |part| most(last, part) - most(half, part);
    let (own, chip) = (grown(|memory| memory.own), grown(|memory| memory.chip));
    println!("the second half of the races has {own:.1} MB more at most, the chip {chip:.1} MB");
    let grows = own > 40.0 || chip > 20.0;
    Ok(ExitCode::from(u8::from(grows)))
}
