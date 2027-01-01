//! `deadrally-headless monkey` on the developer's real game data: that a fault it finds can be found
//! again, and that a short run finds none.

use std::path::Path;
use std::process::Command;

/// What the monkey says of these seeds.
fn monkey(out: &Path, args: &[&str]) -> (bool, String) {
    let run = Command::new(env!("CARGO_BIN_EXE_deadrally-headless"))
        .arg("monkey")
        .arg("--data")
        .arg(std::env::var_os("DEADRALLY_DATA").expect("DEADRALLY_DATA names the game data"))
        .arg("--out")
        .arg(out)
        .args(args)
        .output()
        .unwrap();
    let said = [run.stdout, run.stderr].concat();
    (run.status.success(), String::from_utf8(said).unwrap())
}

/// Were a run another each time, the seed of a fault would be worth nothing. One of the four is
/// played again without HD and one without help for its pictures, and none has a fault.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn the_same_seeds_are_the_same_runs() {
    let out = tempfile::tempdir().unwrap();
    let args = ["--seed", "33", "--seeds", "4", "--ticks", "9000"];
    let [once, again] = ["1", "4"].map(|jobs| {
        let args = [&args[..], &["--jobs", jobs]].concat();
        monkey(out.path(), &args)
    });
    assert!(once.0, "{}", once.1);
    assert!(once.1.contains("36000  ticks\n"), "{}", once.1);
    assert_eq!(once, again);
}
