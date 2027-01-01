//! DeadRally's practice (docs/design/2026-12-28-practice-design.md), from the Start Racing menu
//! of an HD game: a page for each circuit and the Arena, as the personal best's
//! ([`super::practice_page`]), and from it a race alone ([`crate::race`]) that leads back to it; or
//! from the sign-up ([`super::warm_up`]) and back there. The campaign knows nothing of
//! it: the race has its own random numbers and switches, and leaves only its best laps.

use deadrally_gamedata::practice::PracticeBest;

use super::medals_page::MedalsPage;
use super::personal_best::Pages;
use super::practice_page::{LastLaps, Ride};
use super::results::{FADE_IN_STEPS, OUT_STEPS};
use super::today::Today;
use super::warm_up::Waiting;
use super::{CHOOSE_SOUND, Menu, START_MENU, State, Submenu};
use crate::campaign::Rand;
use crate::keys;
use crate::race::{Driver, Outcome, PracticeStart, Race, Session, Setup};

/// The menu's row, above the last, so that the others stay where they are.
const ROW_TEXT: &[u8] = b"Practice";
pub(super) const PRACTICE_ROW: usize = START_MENU.rows - 1;
/// The level the player's car is set up for (0x4330A5).
const PLAYER_LEVEL: usize = 3;
/// The page, or the sign-up, comes back after a race in so many waits, 4 % each.
pub(super) const BACK_STEPS: u32 = 25;

/// The practice's waits: the menu out and a page in, the choice, the page out to the menu or to
/// black before the race, the race's ticks so far, and the page back in after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    MenuOut { step: u32 },
    In { step: u32 },
    Choose,
    Out { step: u32 },
    ToBlack { k: i32 },
    Race { ticks: u32 },
    Back { step: u32 },
}

#[derive(Clone, Debug)]
pub(super) struct Practice {
    /// The page shown last, or the sign-up's circuit's, and the car.
    pub(super) page: usize,
    pub(super) ride: Ride,
    /// The last laps, the best ones, and whether the host should write those.
    pub(super) last: LastLaps,
    pub(super) best: PracticeBest,
    changed: bool,
    /// The race's random numbers, and what the last practice left of its switches.
    pub(super) rand: Rand,
    session: Option<Session>,
    /// Whether the ghost shows, as the last practice left it.
    ghost: bool,
    /// The menus' music's order as the race started.
    music_order: usize,
    /// The sign-up the practice was opened from, if it was.
    pub(super) waiting: Option<Waiting>,
    /// The page with all medals, which can be in the place of its own.
    pub(super) medals: MedalsPage,
    /// The drive offered for the day.
    pub(super) today: Today,
}

impl Default for Practice {
    fn default() -> Practice {
        Practice {
            page: 0,
            ride: Ride::default(),
            last: LastLaps::default(),
            best: PracticeBest::default(),
            changed: false,
            rand: Rand::new(0),
            session: None,
            ghost: true,
            music_order: 0,
            waiting: None,
            medals: MedalsPage::default(),
            today: Today::default(),
        }
    }
}

impl Menu {
    /// Gives the Start Racing menu the practice's row while there is one to choose, and the
    /// opponents' while the player can choose those, above its last row; and takes them away
    /// otherwise: the menu is then the original's.
    pub(super) fn fit_start_menu(&mut self) {
        let practice = self.has_practice();
        let extra = usize::from(practice) + usize::from(self.chooses_opponents());
        let start = &mut self.submenus[Submenu::Start.table()];
        let rows = START_MENU.rows + extra;
        let last = self.graphics.row(start.text, start.rows - 1).to_vec();
        let higher = start.row_height * extra;
        start.rows = rows;
        start.y = START_MENU.y - higher;
        start.height = START_MENU.height + higher;
        start.active[PRACTICE_ROW..rows].fill(true);
        start.selected = start.selected.min(rows - 1);
        let text = start.text;
        self.graphics.set_row(text, rows - 1, last);
        if practice {
            self.graphics.set_row(text, PRACTICE_ROW, ROW_TEXT.to_vec());
        }
        self.write_opponents();
    }

    /// Whether there is a practice to choose.
    pub(super) fn has_practice(&self) -> bool {
        self.has_hd_extras() && (self.campaign.started || self.free_races)
    }

    /// The best practice laps' file, when a lap has been kept since the last call.
    pub(crate) fn take_practice_best(&mut self) -> Option<Vec<u8>> {
        std::mem::take(&mut self.practice.changed).then(|| self.practice.best.to_bytes())
    }

    pub(crate) fn set_practice_best(&mut self, best: PracticeBest) {
        self.practice.best = best;
    }

    /// The menu's row: out as for the statistics.
    pub(super) fn open_practice(&mut self) -> State {
        self.choose_todays_drive();
        self.compose_palette();
        State::Practice(Step::MenuOut {
            step: OUT_STEPS - 1,
        })
    }

    pub(super) fn practice_tick(&mut self, step: Step) -> State {
        State::Practice(match step {
            Step::MenuOut { step } => {
                if step % 2 == 1 {
                    self.update_cursor_start();
                }
                self.palette.fade_market(2 * i64::from(step));
                if step > 0 {
                    Step::MenuOut { step: step - 1 }
                } else {
                    self.show_practice_page();
                    Step::In { step: 0 }
                }
            }
            Step::In { step } => {
                self.palette.fade_market(2 * i64::from(step));
                if step + 1 < FADE_IN_STEPS {
                    Step::In { step: step + 1 }
                } else {
                    Step::Choose
                }
            }
            Step::Choose => {
                self.palette.after_wait();
                if self.practice.medals.shows {
                    return State::Practice(self.medals_choose());
                }
                match self.page_key(self.practice.page, Pages::Practice) {
                    Ok(page) => {
                        self.practice.page = page;
                        Step::Choose
                    }
                    Err(keys::M) => self.open_medals(),
                    Err(keys::T) => self.go_to_todays_drive(),
                    Err(keys::ESCAPE) => {
                        self.compose_for_driver();
                        Step::Out { step: 0 }
                    }
                    Err(_) => {
                        self.sound(CHOOSE_SOUND);
                        Step::ToBlack {
                            k: self.fade_from_here(),
                        }
                    }
                }
            }
            Step::Out { step } => {
                self.palette.fade_market(100 - 2 * i64::from(step));
                if step + 1 == OUT_STEPS {
                    return self.start_menu_in();
                }
                Step::Out { step: step + 1 }
            }
            Step::ToBlack { k } => match self.fade_step(k) {
                Some(k) => Step::ToBlack { k },
                None => self.start_practice(),
            },
            Step::Race { ticks } => self.practice_race(ticks),
            Step::Back { step } => {
                let percent = 4 * i64::from(step + 1);
                if self.practice.waiting.is_some() {
                    self.fade_sign_up(percent);
                } else {
                    self.palette.fade(percent);
                }
                if step + 1 < BACK_STEPS {
                    Step::Back { step: step + 1 }
                } else if let Some(sign_up) = self.sign_up_again() {
                    return sign_up;
                } else {
                    self.keys.take();
                    self.keys.end_escape();
                    Step::Choose
                }
            }
        })
    }

    /// The page drawn and shown under the palette as it is, the keys pressed before let go of.
    pub(super) fn show_practice_page(&mut self) {
        self.keys.take();
        self.keys.take();
        let mut screen = std::mem::take(&mut self.screen);
        if self.practice.medals.shows {
            self.draw_medals_page(&mut screen);
            self.lit_arrow = None;
        } else {
            self.draw_page_screen(&mut screen, self.practice.page, Pages::Practice);
        }
        self.screen = screen;
        self.shown = self.screen.clone();
        self.compose_for_driver();
    }

    /// The race on the page's circuit, the music's place in the menus kept; without its data (as
    /// in the tests) the page again.
    fn start_practice(&mut self) -> Step {
        self.practice.music_order = self.sound.music_order();
        let circuit = self.page_circuit(self.practice.page);
        let record = self.campaign.player();
        let (car, own) = self.practice_car();
        let kept = self.practice_laps_car();
        let lap = self.practice.best.lap(circuit, kept);
        // The game's was driven in the player's own car.
        let personal = self.campaign.personal_best.lap(circuit, car);
        let best = [personal.filter(|_| own), lap].into_iter().flatten().min();
        let upgrade = |level: i32| if own { level } else { 0 };
        let time = |lap: Option<[u32; 3]>| lap.unwrap_or_default().map(|part| part as i32);
        let now = self.driver_now();
        let driver = Driver {
            colour: self.assets.menu.copper.0[now.colour],
            name: now.name,
            car,
            level: PLAYER_LEVEL,
            rank: now.rank,
            engine: upgrade(record.engine),
            tires: upgrade(record.tires),
            armour: upgrade(record.armour),
            damage: 0,
            rocket: 0,
            mines: 0,
            spikes: false,
        };
        let setup = Setup {
            practice: Some(PracticeStart {
                best: time(best),
                lap: time(lap),
                drive: self.practice.best.drive(circuit, kept).cloned(),
                ghost: self.practice.ghost,
                goals: self.practice_goals(circuit),
            }),
            session: self.practice.session.unwrap_or(self.campaign.race_session),
            // Never come to.
            ..self.race_setup(circuit, i32::MAX)
        };
        self.practice.rand = self.campaign.rand.clone();
        let rand = &mut self.practice.rand;
        let archives = &self.assets.race;
        let Ok(mut race) = Race::new(archives, &self.car_pictures, setup, vec![driver], rand)
        else {
            return self.practice_over();
        };
        let volumes = (self.config.music_volume(), self.config.effects_volume());
        race.prepare_world(self.prepares_world);
        race.begin(&mut self.sound, volumes, &mut self.keys, rand);
        self.race = Some(race);
        Step::Race { ticks: 0 }
    }

    /// A tick of the race: its laps kept, and the page again once the player leaves.
    fn practice_race(&mut self, ticks: u32) -> Step {
        let Some(race) = self.race.as_mut() else {
            return self.practice_over();
        };
        let outcome = race.tick(1, &mut self.sound, &mut self.keys, &mut self.practice.rand);
        race.present(self.shown.pixels_mut(), self.original);
        self.palette.show(race.shown(), 100);
        let laps = race.take_laps();
        if outcome == Outcome::Racing {
            if !laps.is_empty() {
                let circuit = self.page_circuit(self.practice.page);
                let car = self.practice_laps_car();
                for lap in laps {
                    let time = lap.time.map(|part| part as u32);
                    self.practice.last.add(circuit, car, time);
                    let best = &mut self.practice.best;
                    self.practice.changed |= best.keep_lap(circuit, car, time, lap.drive);
                }
            }
            return Step::Race { ticks: ticks + 1 };
        }
        self.practice.session = Some(race.session());
        self.practice.ghost = race.ghost_shows();
        self.race = None;
        self.practice_over()
    }

    /// The menus' sound back where it was, and the page coming in, or the sign-up.
    fn practice_over(&mut self) -> Step {
        if self.practice.waiting.is_some() {
            self.show_sign_up_again();
            return Step::Back { step: 0 };
        }
        self.menu_sound_back(self.practice.music_order);
        if self.practice.medals.shows {
            self.after_medal_drive();
        }
        self.show_practice_page();
        self.palette.fade(0);
        Step::Back { step: 0 }
    }
}
