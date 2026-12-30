//! DeadRally's practice (docs/design/2026-12-28-practice-design.md), from the Start Racing menu
//! of an HD game that is on: a page for each circuit and the Arena, as the personal best's, and
//! from it a race alone ([`crate::race`]) that leads back to it. The campaign knows nothing of
//! it: the race has its own random numbers and switches, and leaves only its best laps.

use deadrally_gamedata::practice::PracticeBest;

use super::personal_best::Pages;
use super::results::{FADE_IN_STEPS, OUT_STEPS};
use super::{CHOOSE_SOUND, Menu, START_MENU, State, Submenu};
use crate::campaign::Rand;
use crate::canvas::{Canvas, at};
use crate::keys;
use crate::race::{Driver, Outcome, PracticeStart, Race, Session, Setup};

/// The menu's row, above the last, so that the others stay where they are.
const ROW_TEXT: &[u8] = b"Practice";
pub(super) const PRACTICE_ROW: usize = START_MENU.rows - 1;
/// The level the player's car is set up for (0x4330A5).
const PLAYER_LEVEL: usize = 3;
/// The boxes beside the snapshot, the car's on its left and the best practice lap's on its
/// right: their columns, their headings' row and what stands under it, 24 lines down.
const BOXES: [(usize, usize); 2] = [(40, 160), (440, 160)];
const BOXES_Y: usize = 214;
const UNDER: usize = 28;
/// The page comes back after a race in so many waits, 4 % each.
const BACK_STEPS: u32 = 25;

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
    /// The page shown last.
    page: usize,
    /// The best laps, and whether the host should write them.
    pub(super) best: PracticeBest,
    changed: bool,
    /// The race's random numbers, and what the last practice left of its switches.
    rand: Rand,
    session: Option<Session>,
    /// Whether the ghost shows, as the last practice left it.
    ghost: bool,
    /// The menus' music's order as the race started.
    music_order: usize,
}

impl Default for Practice {
    fn default() -> Practice {
        Practice {
            page: 0,
            best: PracticeBest::default(),
            changed: false,
            rand: Rand::new(0),
            session: None,
            ghost: true,
            music_order: 0,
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
        self.has_hd_extras() && self.campaign.started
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
                match self.page_key(self.practice.page, Pages::Practice) {
                    Ok(page) => {
                        self.practice.page = page;
                        Step::Choose
                    }
                    Err(keys::ESCAPE) => {
                        self.compose_palette();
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
                self.palette.fade(4 * i64::from(step + 1));
                if step + 1 < BACK_STEPS {
                    Step::Back { step: step + 1 }
                } else {
                    self.keys.take();
                    Step::Choose
                }
            }
        })
    }

    /// The page drawn and shown under the palette as it is, the keys pressed before let go of.
    fn show_practice_page(&mut self) {
        self.keys.take();
        self.keys.take();
        let mut screen = std::mem::take(&mut self.screen);
        self.draw_page_screen(&mut screen, self.practice.page, Pages::Practice);
        self.screen = screen;
        self.shown = self.screen.clone();
        self.compose_palette();
    }

    /// What a practice page of `circuit` has beside the snapshot: the player's car, and its best
    /// practice lap.
    pub(super) fn draw_practice_boxes(&self, canvas: &mut Canvas, circuit: usize) {
        let car = self.player_car();
        let name = self.assets.menu.texts.hall_of_fame.cars[car].to_ascii_uppercase();
        let lap = super::personal_best::time_text(self.practice.best.lap(circuit, car));
        let boxes = [(&b"YOUR CAR:"[..], name), (b"PRACTICE LAP:", lap)];
        let medium = &self.graphics.medium;
        for ((x, width), (heading, text)) in BOXES.into_iter().zip(boxes) {
            self.draw_heading(canvas, heading, (x, BOXES_Y, width));
            let half = medium.width(&text) / 2;
            medium.draw(canvas, &text, at(x + width / 2 - half, BOXES_Y + UNDER));
        }
    }

    fn player_car(&self) -> usize {
        self.campaign.player().car.clamp(0, 5) as usize
    }

    /// The race on the page's circuit, the music's place in the menus kept; without its data (as
    /// in the tests) the page again.
    fn start_practice(&mut self) -> Step {
        self.practice.music_order = self.sound.music_order();
        let circuit = self.page_circuit(self.practice.page);
        let record = self.campaign.player();
        let car = self.player_car();
        let lap = self.practice.best.lap(circuit, car);
        let personal = self.campaign.personal_best.lap(circuit, car);
        let best = [personal, lap].into_iter().flatten().min();
        let time = |lap: Option<[u32; 3]>| lap.unwrap_or_default().map(|part| part as i32);
        let driver = Driver {
            colour: self.assets.menu.copper.0[record.colour.clamp(0, 255) as usize],
            name: record.name().to_ascii_uppercase(),
            car,
            level: PLAYER_LEVEL,
            rank: record.rank,
            engine: record.engine,
            tires: record.tires,
            armour: record.armour,
            damage: 0,
            rocket: 0,
            mines: 0,
            spikes: false,
        };
        let setup = Setup {
            practice: Some(PracticeStart {
                best: time(best),
                lap: time(lap),
                drive: self.practice.best.drive(circuit, car).cloned(),
                ghost: self.practice.ghost,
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
        race.begin(&mut self.sound, volumes, &mut self.keys, rand);
        self.race = Some(race);
        Step::Race { ticks: 0 }
    }

    /// A tick of the race: its laps kept, and the page again once the player leaves.
    fn practice_race(&mut self, ticks: u32) -> Step {
        let Some(race) = self.race.as_mut() else {
            return self.practice_over();
        };
        let outcome = race.tick(&mut self.sound, &mut self.keys, &mut self.practice.rand);
        race.present(self.shown.pixels_mut(), self.original);
        self.palette.show(race.shown(), 100);
        let laps = race.take_laps();
        if outcome == Outcome::Racing {
            if !laps.is_empty() {
                let circuit = self.page_circuit(self.practice.page);
                let car = self.player_car();
                for lap in laps {
                    let time = lap.time.map(|part| part as u32);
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

    /// The menus' sound back where it was, and the page coming in.
    fn practice_over(&mut self) -> Step {
        self.menu_sound_back(self.practice.music_order);
        self.show_practice_page();
        self.palette.fade(0);
        Step::Back { step: 0 }
    }
}
