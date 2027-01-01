//! The way into a drive's race, through the menus as a player goes, and the race under way: its keys,
//! and what its trace says.

use deadrally_gamedata::Sky;
use deadrally_gamedata::assets::Assets;

use super::script::{self, Act, Look, SCRIPT};
use super::{Drive, Fault};
use crate::menu::quick_race::RULES;
use crate::{Game, InputEvent, Key};

/// The race's columns on a 16:10 screen.
const COLUMNS: u32 = 384;
/// From Enter on the page to the race, at most.
const LOADING: u32 = 600;
/// Once the script is over a key closes the box at the race's end, every so many ticks.
const CLOSES: u32 = 150;

/// A race under way.
pub(super) struct Way<'a> {
    pub(super) game: Game,
    drive: &'a Drive,
    /// The ticks since it began.
    pub(super) ticks: u32,
    /// Whether the original's picture shows.
    pub(super) original: bool,
}

impl<'a> Way<'a> {
    /// The game at the race's first tick, with the computer at the wheel; with an `hd` picture or
    /// without.
    pub(super) fn start(
        drive: &'a Drive,
        assets: Assets,
        hd: bool,
        prepare: impl FnOnce(&mut Game),
    ) -> Result<Way<'a>, Fault> {
        let order = &assets.menu.texts.hall_of_fame.circuit_order;
        let page = order
            .iter()
            .position(|&circuit| usize::from(circuit) == drive.circuit);
        let page = page.unwrap_or(order.len());
        let config = assets.menu.default_config.clone();
        let mut game = Game::with_seed(assets, config, drive.seed);
        game.set_wide_race(Some(COLUMNS));
        game.set_hd_race(true);
        game.set_free_races(true);
        game.set_hd_help(true);
        if drive.rules.is_some() {
            game.set_smart_opponents(true);
        }
        let mut picture = game.hd_picture();
        (picture.slick, picture.sky, picture.smooth_motion) = (drive.slick, drive.sky, true);
        // What a game has that nobody has changed.
        (picture.shake, picture.map, picture.lap_times) = (true, true, true);
        picture.look_ahead = deadrally_gamedata::LOOK_AHEAD_USUAL;
        game.set_hd_picture(picture);
        game.quick_start();
        press(&mut game, Key::Escape);
        run(&mut game, 200);
        let steps = |game: &mut Game, key: Key, times: usize| {
            for _ in 0..times {
                press(game, key);
                run(game, 3);
            }
        };
        if let Some(rules) = drive.rules {
            for (key, wait) in [(Key::Down, 5), (Key::Enter, 60)] {
                press(&mut game, key);
                run(&mut game, wait);
            }
            let rules = RULES.iter().position(|&other| other == rules);
            steps(&mut game, Key::R, rules.unwrap_or(0));
            let sky = Sky::ALL.iter().position(|&sky| sky == drive.sky);
            steps(&mut game, Key::S, sky.unwrap_or(0));
        } else {
            for key in [Key::Enter, Key::Up, Key::Up, Key::Enter] {
                press(&mut game, key);
                run(&mut game, 10);
            }
            run(&mut game, 120);
        }
        steps(&mut game, Key::Right, page);
        steps(&mut game, Key::Down, drive.car);
        // The race that starts now goes by this.
        game.set_hd_race(hd);
        prepare(&mut game);
        press(&mut game, Key::Enter);
        for _ in 0..LOADING {
            run(&mut game, 1);
            if game.race_trace().is_some() {
                game.drive_player();
                return Ok(Way {
                    game,
                    drive,
                    ticks: 0,
                    original: false,
                });
            }
        }
        Err(Fault {
            tick: 0,
            frame: 0,
            what: "no race".to_owned(),
        })
    }

    /// The keys and switches due before the next tick; without an `hd` picture only those the race
    /// itself sees.
    pub(super) fn press_due(&mut self, hd: bool) {
        if let Some(since) = self.ticks.checked_sub(script::OVER) {
            self.hold(Key::Enter, self.ticks - since % CLOSES, 5);
        }
        if !self.drive.keys {
            return;
        }
        let practice = self.drive.rules.is_none();
        for &(at, act) in SCRIPT {
            match act {
                Act::Key(key, held) => self.hold(key, at, held),
                // Escape leaves a practice.
                Act::InRace(key, held) if !practice => self.hold(key, at, held),
                Act::InHd(key, held) if hd => self.hold(key, at, held),
                Act::Look(look) if hd && at == self.ticks => {
                    if look == Look::Original {
                        self.original = !self.original;
                        self.game.show_original(self.original);
                    } else {
                        self.game
                            .set_hd_picture(look.turned(self.game.hd_picture()));
                    }
                }
                _ => {}
            }
        }
    }

    /// `key` goes down at tick `at` and up again after `held`, if that is now.
    fn hold(&mut self, key: Key, at: u32, held: u32) {
        if self.ticks == at || self.ticks == at + held {
            let pressed = self.ticks == at;
            self.game.input(InputEvent::Key { key, pressed });
        }
    }

    /// After a tick: what the race is now, or none once it is over.
    pub(super) fn after_tick(&mut self, unheard: &mut Vec<i16>) -> Option<String> {
        self.ticks += 1;
        unheard.clear();
        self.game.take_audio(unheard);
        // Over, the others of a Quick Race still drive home unseen.
        self.game.race_trace().filter(|_| self.game.is_racing())
    }
}

fn press(game: &mut Game, key: Key) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
}

fn run(game: &mut Game, ticks: u32) {
    let mut unheard = Vec::new();
    for _ in 0..ticks {
        game.tick();
        unheard.clear();
        game.take_audio(&mut unheard);
    }
}

/// What the race's trace says of the player's car, the last on the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Player {
    pub(super) at: [f64; 2],
    pub(super) lap: i32,
    pub(super) home: bool,
    pub(super) wrecked: bool,
}

impl Player {
    pub(super) fn of(trace: &str) -> Option<Player> {
        let car = trace.rsplit(" | ").next()?;
        let find = |tag: &str| {
            car.split(' ').find_map(|word| {
                let rest = word.strip_prefix(tag)?;
                rest.starts_with(|c: char| c == '-' || c.is_ascii_hexdigit())
                    .then_some(rest)
            })
        };
        let place = |tag: &str| {
            let bits = u32::from_str_radix(find(tag)?, 16).ok()?;
            Some(f64::from(f32::from_bits(bits)))
        };
        let number = |tag: &str| find(tag)?.parse::<i32>().ok();
        Some(Player {
            at: [place("x")?, place("y")?],
            lap: number("l")?,
            home: number("f")? != 0,
            wrecked: number("dm")? <= 0,
        })
    }
}

/// A number for a trace (FNV-1a), so that a whole race's fit beside each other.
pub(super) fn hashed(trace: &str) -> u64 {
    trace.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    })
}
