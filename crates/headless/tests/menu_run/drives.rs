//! Whole races with the computer at the wheel and the HD picture on ([`deadrally_core::drives`]):
//! two of them here, and `deadrally-headless drives` drives every circuit.

use deadrally_core::Game;
use deadrally_core::drives::{Drive, Driven, Fault, Moment, Shown, Viewer};
use deadrally_core::trials::Rules;
use deadrally_gamedata::Sky;

use super::*;

const PRACTICE: Drive = Drive {
    circuit: dr_cfg::ARENA,
    car: 3,
    rules: None,
    sky: Sky::Night,
    slick: false,
    seed: 1,
    keys: true,
    ticks: 3_500,
};

/// Shows a drive as the frontend does. From tick `blank` on it shows nothing.
#[derive(Default)]
struct Screen {
    rgba: Vec<u8>,
    size: (u32, u32),
    blank: Option<u32>,
    /// The frames that had the player's car, and those of the original's picture.
    with_car: u32,
    original: u32,
}

impl Viewer for Screen {
    fn show(&mut self, game: &mut Game, moment: &Moment) -> Result<Shown<'_>, String> {
        game.draw_between(moment.fraction);
        let frame = game.frame();
        self.size = (frame.width, frame.height);
        let bytes = self.size.0 as usize * self.size.1 as usize * 4;
        self.rgba.resize(bytes, 0);
        frame.write_rgba(&mut self.rgba);
        if self.blank.is_some_and(|from| moment.tick >= from) {
            self.rgba.fill(0);
        }
        self.original += u32::from(moment.original);
        if let Some([x, y]) = moment.car_in_hd(game) {
            let inside = (0.0..1536.0).contains(&x) && (0.0..800.0).contains(&y);
            if !inside {
                return Err(format!("the car is at {x}, {y}"));
            }
            self.with_car += 1;
        }
        Ok(Shown {
            size: self.size,
            rgba: &self.rgba,
        })
    }
}

fn assets() -> Assets {
    Assets::load(&located().validation).unwrap_or_else(|error| panic!("{error}"))
}

fn driven(drive: &Drive) -> (Driven, Screen) {
    let course = drive
        .course(assets())
        .unwrap_or_else(|fault| panic!("{fault}"));
    let mut screen = Screen::default();
    let driven = drive.show(assets(), &course, &mut screen);
    (driven.unwrap_or_else(|fault| panic!("{fault}")), screen)
}

/// A player who presses every key that changes the look, pauses, reads the help and starts a practice
/// again drives the race they would have driven without the HD picture, and always sees it.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_race_is_the_same_and_shows_whatever_is_pressed() {
    let race = Drive {
        circuit: 4,
        car: 1,
        rules: Some(Rules::MineRun),
        sky: Sky::Rain,
        slick: true,
        ticks: 2_900,
        ..PRACTICE
    };
    std::thread::scope(|scope| {
        for drive in [PRACTICE, race] {
            scope.spawn(move || {
                let (driven, screen) = driven(&drive);
                assert_eq!(driven.ticks, drive.ticks, "{driven:?}");
                assert!(!driven.whole, "left on the way: {driven:?}");
                assert!(screen.with_car > 1_200, "{} frames", screen.with_car);
                assert!(
                    screen.original > 50,
                    "{} of the original's",
                    screen.original
                );
            });
        }
    });
}

/// What the drives are for: a frame with nothing on it and a race that goes another way are found, at
/// their tick.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA)"]
fn a_drive_finds_a_black_frame_and_another_race() {
    let drive = Drive {
        ticks: 600,
        ..PRACTICE
    };
    let mut course = drive
        .course(assets())
        .unwrap_or_else(|fault| panic!("{fault}"));
    let mut screen = Screen {
        blank: Some(450),
        ..Screen::default()
    };
    let fault: Fault = drive.show(assets(), &course, &mut screen).unwrap_err();
    assert!((450..456).contains(&fault.tick), "{fault}");
    course[499] ^= 1;
    let fault = drive.show(assets(), &course, &mut Screen::default());
    assert_eq!(fault.unwrap_err().tick, 500);
}
