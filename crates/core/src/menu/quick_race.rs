//! DeadRally's Quick Race (docs/design/2026-12-31-quick-race-design.md), from the main menu of an HD
//! game, where the original has its multiplayer, which nobody can choose: a page for the circuit,
//! the car and the rules ([`super::quick_race_page`]), and from it a race with guns, damage and pick-ups
//! against three drivers whose cars fit ([`crate::rivals`]). It comes back to the page, which then
//! has how the race ended, and Enter there races again. As with the practice the campaign knows
//! nothing of it.

use deadrally_gamedata::Sky;

use super::draw::MAIN_MENU;
use super::forecast::Forecast;
use super::personal_best::Pages;
use super::practice::BACK_STEPS;
use super::rematch::{Rival, Word};
use super::{CHOOSE_SOUND, FADE_IN_STEPS, FADE_OUT_STEPS, Menu, QUICK_RACE_ROW, State};
use crate::campaign::Rand;
use crate::keys;
use crate::race::{Outcome, Race, Rules, Session, Setup, Standing};
use crate::rivals::Meeting;

const ROW_TEXT: &[u8] = b"Quick Race";
/// The rules a race can have, in the order R steps through them.
pub(crate) const RULES: [Rules; 4] = [
    Rules::Laps,
    Rules::Knockout,
    Rules::MineRun,
    Rules::LastStanding,
];
/// A lap record nobody beats, so that no lap is called one: none is kept.
const NO_RECORD: [i32; 3] = [0, 0, 1];
/// What a pick-up's note needs to be written at all; there is no money.
const NOTES: i32 = 1;
/// How many ticks the race goes on for in one of ours once it is over for the player, and how many
/// of ours at most: a whole race given up at its start takes some 100.
const UNSEEN: u32 = 100;
const LONGEST: u32 = 250;

/// Its waits: the menu out and the page in, the choice, the page out to the menu, which comes in,
/// or to black before the race; the race's ticks so far; the others' way home; and the page back in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    MenuOut { step: u32 },
    In { step: u32 },
    Choose,
    Out { step: u32 },
    MenuIn { step: u32 },
    ToBlack { k: i32 },
    Race { ticks: u32 },
    OthersHome { ticks: u32 },
    Back { step: u32 },
}

#[derive(Clone, Debug, Default)]
pub(super) struct QuickRace {
    /// The page and the car, as chosen last since the start.
    pub(super) page: usize,
    pub(super) car: usize,
    /// By which rules it is.
    pub(super) rules: Rules,
    /// Under which sky, and which the last race had.
    pub(super) sky: Forecast,
    pub(super) raced_under: Option<Sky>,
    /// How the last race with these ended, in the places on the grid.
    pub(super) result: Vec<Standing>,
    /// Who is to be beaten since a race lost, and what the page says of them after the last one.
    pub(super) rival: Option<Rival>,
    pub(super) word: Option<Word>,
    /// Its random numbers and switches, which go on from race to race.
    pub(super) rand: Option<Rand>,
    session: Option<Session>,
    pub(super) music_order: usize,
}

impl QuickRace {
    /// Its random numbers, from `seed` on the first time.
    pub(super) fn rand(&mut self, seed: u32) -> &mut Rand {
        self.rand.get_or_insert(Rand::new(seed))
    }
}

impl Menu {
    /// Whether the main menu has its row.
    pub(super) fn offers_quick_race(&self) -> bool {
        self.has_hd_extras() && self.free_races
    }

    /// The main menu's row for it, under the one that goes on with the last game.
    pub(super) fn quick_race_row(&self) -> Option<usize> {
        let row = QUICK_RACE_ROW + usize::from(self.continues());
        self.offers_quick_race().then_some(row)
    }

    /// The row's text, or the original's.
    pub(super) fn name_quick_race(&mut self, quick: bool) {
        let text = if quick {
            ROW_TEXT.to_vec()
        } else {
            self.assets.menu.texts.menus[MAIN_MENU.text][QUICK_RACE_ROW].clone()
        };
        self.graphics.set_row(MAIN_MENU.text, QUICK_RACE_ROW, text);
    }

    /// The row chosen.
    pub(super) fn open_quick_race(&mut self) -> State {
        self.compose_palette();
        State::QuickRace(Step::MenuOut { step: 0 })
    }

    pub(super) fn quick_race_tick(&mut self, step: Step) -> State {
        State::QuickRace(match step {
            Step::MenuOut { step } => {
                if step % 2 == 1 {
                    self.update_cursor_main();
                }
                self.palette.fade_market(100 - 4 * i64::from(step));
                if step + 1 < FADE_OUT_STEPS {
                    Step::MenuOut { step: step + 1 }
                } else {
                    self.show_quick_race_page();
                    Step::In { step: 0 }
                }
            }
            Step::In { step } => {
                self.palette.fade_market(4 * i64::from(step + 1));
                if step + 1 < FADE_IN_STEPS {
                    Step::In { step: step + 1 }
                } else {
                    Step::Choose
                }
            }
            Step::Choose => {
                self.palette.after_wait();
                if self.cup.shows {
                    return self.cup_choose();
                }
                match self.page_key(self.quick_race.page, Pages::QuickRace) {
                    Ok(page) => {
                        self.quick_race.page = page;
                        Step::Choose
                    }
                    Err(keys::C) => return self.turn_to_cup(),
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
                self.palette.fade_market(100 - 4 * i64::from(step));
                if step + 1 < FADE_OUT_STEPS {
                    Step::Out { step: step + 1 }
                } else {
                    self.leave_cup_over();
                    self.show_main_menu();
                    Step::MenuIn { step: 0 }
                }
            }
            Step::MenuIn { step } => {
                if step % 2 == 1 {
                    self.update_cursor_main();
                }
                self.palette.fade_market(4 * i64::from(step + 1));
                if step + 1 < FADE_IN_STEPS {
                    Step::MenuIn { step: step + 1 }
                } else {
                    self.keys.take();
                    return State::Main { second: false };
                }
            }
            Step::ToBlack { k } => match self.fade_step(k) {
                Some(k) => Step::ToBlack { k },
                None => self.start_quick_race(),
            },
            Step::Race { ticks } => self.quick_race_race(ticks),
            Step::OthersHome { ticks } => self.others_home(ticks),
            Step::Back { step } => {
                self.palette.fade(4 * i64::from(step + 1));
                if step + 1 < BACK_STEPS {
                    Step::Back { step: step + 1 }
                } else {
                    // What closed the race's box, or abandoned it, does not start the next.
                    self.keys.take();
                    self.keys.end_go_on();
                    Step::Choose
                }
            }
        })
    }

    /// The page shown under the palette as it is, the keys pressed before let go of.
    pub(super) fn show_quick_race_page(&mut self) {
        self.keys.take();
        self.keys.take();
        let mut screen = std::mem::take(&mut self.screen);
        if self.cup.shows {
            self.draw_cup_page(&mut screen);
            self.lit_arrow = None;
        } else {
            self.draw_page_screen(&mut screen, self.quick_race.page, Pages::QuickRace);
        }
        self.screen = screen;
        self.shown = self.screen.clone();
        self.compose_quick_race_page();
    }

    /// The main menu under the palette as it is.
    fn show_main_menu(&mut self) {
        self.keys.take();
        self.keys.end_escape();
        self.screen.copy_all(&self.graphics.background);
        self.draw_main();
        self.graphics
            .panel_frame(&mut self.screen, 0, 371, 639, 109);
        self.write_foot(None);
        self.shown = self.screen.clone();
        self.compose_palette();
    }

    /// Another car, Up or Down on the page.
    pub(super) fn step_quick_car(&mut self, down: bool) {
        let cars = self.assets.menu.texts.hall_of_fame.cars.len();
        let step = if down { 1 } else { cars - 1 };
        self.quick_race.car = (self.quick_race.car + step) % cars;
        // What the page has of the last race was another car's.
        self.quick_race.result.clear();
    }

    /// Other rules, R on the page.
    pub(super) fn step_rules(&mut self) {
        let now = RULES
            .iter()
            .position(|&rules| rules == self.quick_race.rules);
        let next = now.map_or(0, |now| (now + 1) % RULES.len());
        self.quick_race.rules = RULES[next];
        // What the page has of the last race was one by others.
        self.quick_race.result.clear();
    }

    /// The race on the page's circuit, or the cup's next; without its data (as in the tests) the page
    /// again.
    fn start_quick_race(&mut self) -> Step {
        self.quick_race.music_order = self.sound.music_order();
        self.quick_race.result = Vec::new();
        let car = self.quick_race.car;
        let meeting = Meeting::of(car);
        let now = self.quick_race_driver();
        let menu = &self.assets.menu;
        let player = (now.name, menu.copper.0[now.colour]);
        let (drivers, player) = meeting.grid(menu, player, car);
        let circuit = self.cup.circuit();
        let circuit = circuit.unwrap_or_else(|| self.page_circuit(self.quick_race.page));
        let laps = super::preview::LAPS[meeting.race];
        let own_sky = self.sky_of_quick_race();
        let setup = Setup {
            race: meeting.race,
            player,
            weapons: true,
            smart: self.races_smart_ones(),
            // A cup is one of ordinary races.
            rules: if self.cup.shows {
                Rules::Laps
            } else {
                self.quick_race.rules
            },
            sky: own_sky.unwrap_or(self.picture.sky),
            own_sky: own_sky.is_some(),
            // The race is wet or dry to its end, whatever the player makes of its look.
            wet: own_sky.is_some_and(Sky::is_wet),
            pickup_money: NOTES,
            money: false,
            lap_record: NO_RECORD,
            lap_times: self.picture.lap_times.then_some([0; 3]),
            session: self
                .quick_race
                .session
                .unwrap_or(self.campaign.race_session),
            ..self.race_setup(circuit, laps)
        };
        // Another race each time, by when the player starts the first or first sees a cup.
        let seed = self.campaign.rand.state() ^ self.ticks;
        let rand = self.quick_race.rand(seed);
        let archives = &self.assets.race;
        let Ok(mut race) = Race::new(archives, &self.car_pictures, setup, drivers, rand) else {
            return self.quick_race_over();
        };
        let volumes = (self.config.music_volume(), self.config.effects_volume());
        race.prepare_world(self.prepares_world);
        race.begin(&mut self.sound, volumes, &mut self.keys, rand);
        self.race = Some(race);
        Step::Race { ticks: 0 }
    }

    /// A tick of the race; over it goes on for the others, and abandoned it leads back to
    /// the page at once, but in a cup, whose table needs their places.
    fn quick_race_race(&mut self, ticks: u32) -> Step {
        let pace = self.race_pace();
        let (Some(race), Some(rand)) = (&mut self.race, &mut self.quick_race.rand) else {
            return self.quick_race_over();
        };
        let before = race.timer();
        let outcome = race.tick(pace, &mut self.sound, &mut self.keys, rand);
        self.sound.pass_over(race.timer().wrapping_sub(before) - 1);
        race.present(self.shown.pixels_mut(), self.original);
        self.palette.show(race.shown(), 100);
        match outcome {
            Outcome::Racing => return Step::Race { ticks: ticks + 1 },
            Outcome::Over => self.quick_race.session = Some(race.session()),
            Outcome::Aborted => {
                self.quick_race.session = Some(race.session());
                let standings = race.standings();
                if !self.gives_up_in_cup(&standings) {
                    self.race = None;
                    return self.quick_race_over();
                }
            }
        }
        self.palette.fade(0);
        Step::OthersHome { ticks: 0 }
    }

    /// The screen is black, and those still on their way come home or are wrecked.
    fn others_home(&mut self, ticks: u32) -> Step {
        let (Some(race), Some(rand)) = (&mut self.race, &mut self.quick_race.rand) else {
            return self.quick_race_over();
        };
        if !race.run_on(UNSEEN, rand) && ticks < LONGEST {
            return Step::OthersHome { ticks: ticks + 1 };
        }
        let standings = race.standings();
        self.race = None;
        if self.cup.shows {
            self.cup_race_over(standings);
        } else {
            self.meet_again(&standings);
            self.quick_race.result = standings;
        }
        self.quick_race_over()
    }

    /// The menus' sound back where it was, and the page coming in.
    fn quick_race_over(&mut self) -> Step {
        self.menu_sound_back(self.quick_race.music_order);
        self.play_for_the_winner();
        self.show_quick_race_page();
        self.palette.fade(0);
        Step::Back { step: 0 }
    }
}
