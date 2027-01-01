//! A short hunt on the developer's real game data. Needs a graphics chip or Mesa's lavapipe, as the tests
//! of `crates/view3d` do.

use std::process::Command;

fn hunt(args: &[&str]) -> (bool, String) {
    let out = std::env::temp_dir().join(format!("hunt3d-{}-{}", args[0], std::process::id()));
    let run = Command::new(env!("CARGO_BIN_EXE_hunt3d"))
        .args(args)
        .arg("--any")
        .arg("--out")
        .arg(&out)
        .env("SDL_NO_SIGNAL_HANDLERS", "1")
        .output()
        .unwrap();
    // Its pictures have the original's art.
    std::fs::remove_dir_all(&out).unwrap();
    let said = [run.stdout, run.stderr].concat();
    (run.status.success(), String::from_utf8(said).unwrap())
}

/// A race driven and a game played with V pressed on the way: both are what they are without the 3D view,
/// it shows, and a frame drawn afresh is the one on the screen.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA) and a graphics chip or lavapipe"]
fn a_race_and_a_game_are_the_same_with_the_3d_view() {
    // One in frames of fewer rows than the screen has, one in frames of more.
    for (args, rows, views) in [
        (
            &[
                "drives",
                "--from",
                "20",
                "--count",
                "1",
                "--ticks",
                "900",
                "--closely",
                "100",
            ][..],
            800,
            &["tilted", "high"][..],
        ),
        (
            &[
                "monkey",
                "--seed",
                "9",
                "--ticks",
                "6000",
                "--closely",
                "100",
            ],
            1200,
            &["tilted"],
        ),
    ] {
        let (fine, said) = hunt(args);
        assert!(fine, "{args:?}: {said}");
        for view in views {
            let shows = format!("frames in 3D, {view}, ");
            assert!(said.contains(&shows), "{args:?}, {view}: {said}");
        }
        let compared = format!("  frames of {rows} rows compared");
        let compared = said.lines().find_map(|line| line.strip_suffix(&compared));
        let compared = compared.map_or(0, |count| count.trim().parse::<u32>().unwrap());
        assert!(compared >= 3, "{args:?}: {compared} compared, {said}");
        assert!(!said.contains("is another afresh:"), "{args:?}: {said}");
    }
}
