//! The page of DeadRally's Quick Race ([`super::quick_race`]), of the kind of the personal best's:
//! left of the circuit's snapshot the car, which Up and Down choose, right of it the race, and
//! under them who takes part and what the race's rules are. After a race it has how that ended: the
//! player's place, and everybody's time and best lap in the order they came home.

use super::Menu;
use super::personal_best::time_text;
use super::practice_page::{HEADINGS_Y, LAPS_COLUMN};
use crate::canvas::{Canvas, at};
use crate::race::{End, Rules, Standing};
use crate::rivals::Meeting;

/// The table's headings' line, its columns and widths after a race, and its rows.
const TABLE_Y: usize = 302;
const COLUMNS: [(usize, usize, &[u8]); 5] = [
    (40, 66, b"PLACE"),
    (112, 150, b"DRIVER"),
    (268, 130, b"CAR"),
    (404, 97, b"TIME"),
    (507, 97, b"BEST LAP"),
];
/// Before it: who takes part, and right of them what the race's rules are.
const FIELD: [(usize, usize); 2] = [(40, 150), (196, 130)];
const RULES: (usize, usize) = (332, 272);
const ROWS: usize = 29;
const ROW_STEP: usize = 22;
/// The words in the columns with words, from their left.
const WORDS: usize = 12;
/// The lines right of the snapshot, and the place there after a race.
const RACE_LINES: [usize; 4] = [207, 229, 251, 273];
const PLACE_Y: usize = 212;
/// After it the rules, the sky, and the word on who won.
const RULES_AFTER_Y: usize = 244;
const SKY_AFTER_Y: usize = 262;
const WORD_Y: usize = 280;
/// The keys in two rows of boxes under the table, as on the cup's page and as wide as the columns
/// before a race: another race and the way back; other rules, another sky, a cup.
const KEYS_Y: [usize; 2] = [430, 453];
const RACE_KEYS: [(usize, usize); 2] = [(40, 286), RULES];
const CHOICE_KEYS: [(usize, usize); 3] = [FIELD[0], FIELD[1], RULES];

/// The name of a race's rules, and what they are for who has never raced by them.
fn rules_text(rules: Rules) -> (&'static [u8], &'static [&'static [u8]]) {
    match rules {
        Rules::Laps => (b"ORDINARY RACE", &[b"FIRST HOME WINS"]),
        Rules::Knockout => (
            b"KNOCKOUT",
            &[
                b"THE LAST CAR IS OUT EACH LAP",
                b"FROM LAP 2 UNTIL ONE IS LEFT",
            ],
        ),
        Rules::MineRun => (
            b"MINE RUN",
            &[b"DROP MINES IN THEIR WAY", b"FIRST HOME WINS"],
        ),
        Rules::LastStanding => (
            b"LAST CAR STANDING",
            &[
                b"WRECK THEM, OR OUTLAST THEM",
                b"AFTER A MINUTE HEALTH DRAINS",
            ],
        ),
    }
}

/// And of a wet road.
const WET: &[u8] = b"WET ROAD: MISS THE PUDDLES";

/// How a car's race ended, as the table has it.
pub(super) fn end_text(end: End) -> Vec<u8> {
    match end {
        End::Home(time) => time_text(Some(time.map(|part| part as u32))),
        End::LapsDown(1) => b"+1 LAP".to_vec(),
        End::LapsDown(laps) => format!("+{laps} LAPS").into_bytes(),
        End::Wrecked => b"WRECKED".to_vec(),
        End::Out(lap) => format!("OUT, LAP {lap}").into_bytes(),
        End::GaveUp => b"GAVE UP".to_vec(),
        End::Driving => time_text(None),
    }
}

pub(super) fn ordinal(place: i32) -> &'static [u8] {
    match place {
        1 => b"1ST",
        2 => b"2ND",
        3 => b"3RD",
        _ => b"4TH",
    }
}

impl Menu {
    pub(super) fn draw_quick_race_boxes(&self, canvas: &mut Canvas) {
        let car = self.quick_race.car;
        let meeting = Meeting::of(car);
        let now = self.driver_now();
        let menu = &self.assets.menu;
        let (grid, player) = meeting.grid(menu, (now.name, [0; 3]), car);
        self.draw_page_car(canvas, b"YOUR CAR:", car);

        let result = &self.quick_race.result;
        let (x, width) = LAPS_COLUMN;
        let middle = x + width / 2;
        let heading: &[u8] = if result.is_empty() {
            b"THE RACE:"
        } else {
            b"YOU CAME:"
        };
        self.draw_heading(canvas, heading, (x, HEADINGS_Y, width));
        let medium = &self.graphics.medium;
        let sky = self.quick_forecast();
        let centred = |canvas: &mut Canvas, text: &[u8], y: usize| {
            medium.draw(canvas, text, at(middle - medium.width(text) / 2, y));
        };
        let rules = self.quick_race.rules;
        let (name, how) = rules_text(rules);
        let cars = &menu.texts.hall_of_fame.cars;
        let row = |canvas: &mut Canvas, slot: usize, y: usize, columns: [usize; 2]| {
            let driver = &grid[slot];
            let mut name = driver.name.clone();
            if slot == player {
                name.extend(b" <");
            }
            let car = cars[driver.car].to_ascii_uppercase();
            for (text, x) in [name, car].iter().zip(columns) {
                medium.draw(canvas, text, at(x + WORDS, y));
            }
        };
        let rows = (TABLE_Y + ROWS..).step_by(ROW_STEP);
        if let Some(standing) = result.get(player) {
            let place = ordinal(standing.place);
            let big = &self.graphics.big_a;
            big.draw(canvas, place, at(middle - big.width(place) / 2, PLACE_Y));
            if rules != Rules::Laps {
                centred(canvas, name, RULES_AFTER_Y);
            }
            centred(canvas, &sky, SKY_AFTER_Y);
            if let Some(word) = self.quick_race.word {
                centred(canvas, &word.text(|slot| grid[slot].name.clone()), WORD_Y);
            }
            let headings = COLUMNS.map(|(x, width, text)| (x, width, text.to_vec()));
            self.draw_headings(canvas, &headings, TABLE_Y);
            // In the order they came home.
            let mut home: Vec<(usize, &Standing)> = result.iter().enumerate().collect();
            home.sort_by_key(|(_, standing)| standing.place);
            let [place, name, car, time, best] = COLUMNS;
            for ((slot, standing), y) in home.into_iter().zip(rows) {
                row(canvas, slot, y, [name.0, car.0]);
                let lap = standing.best.map(|time| time.map(|part| part as u32));
                let texts = [
                    (place, ordinal(standing.place).to_vec()),
                    (time, end_text(standing.end)),
                    (best, time_text(lap)),
                ];
                for ((x, width, _), text) in texts {
                    let pen = x + width / 2 - medium.width(&text) / 2;
                    medium.draw(canvas, &text, at(pen, y));
                }
            }
        } else {
            let laps = super::preview::LAPS[meeting.race];
            let laps = match rules {
                Rules::Laps | Rules::MineRun => format!("{laps} LAPS"),
                Rules::Knockout => format!("UP TO {} LAPS", grid.len()),
                Rules::LastStanding => "NO FINISH LINE".to_owned(),
            };
            let weapons: &[u8] = match rules {
                Rules::MineRun => b"SIX MINES, NO GUNS",
                Rules::LastStanding => b"GUNS, TWO MINES",
                _ if self.quick_race.sky.is_wet() => b"GUNS, TWO MINES",
                _ => b"WITH WEAPONS",
            };
            let opponents: &[u8] = if self.races_smart_ones() {
                b"SMART OPPONENTS"
            } else {
                b"THREE OPPONENTS"
            };
            let lines = [laps.as_bytes(), weapons, opponents, &sky[..]];
            for (text, y) in lines.into_iter().zip(RACE_LINES) {
                centred(canvas, text, y);
            }
            let [driver, car] = FIELD;
            let headings = [(driver, &b"DRIVER"[..]), (car, b"CAR"), (RULES, name)];
            let headings = headings.map(|((x, width), text)| (x, width, text.to_vec()));
            self.draw_headings(canvas, &headings, TABLE_Y);
            for (slot, y) in (0..grid.len()).zip(rows.clone()) {
                row(canvas, slot, y, [driver.0, car.0]);
            }
            let wet = self.quick_race.sky.is_wet().then_some(WET);
            for (text, y) in how.iter().copied().chain(wet).zip(rows) {
                medium.draw(canvas, text, at(RULES.0 + WORDS, y));
            }
        }

        let enter: &[u8] = if result.is_empty() {
            b"ENTER: RACE"
        } else {
            b"ENTER: RACE AGAIN"
        };
        let mut row = |places: &[(usize, usize)], texts: &[&[u8]], y: usize| {
            let keys = places.iter().zip(texts);
            let keys: Vec<_> = keys.map(|(&(x, w), text)| (x, w, text.to_vec())).collect();
            self.draw_headings(canvas, &keys, y);
        };
        row(&RACE_KEYS, &[enter, b"ESC: BACK"], KEYS_Y[0]);
        let choices: [&[u8]; 3] = [
            b"R: OTHER RULES",
            b"S: OTHER SKY",
            b"C: CUP OF ORDINARY RACES",
        ];
        row(&CHOICE_KEYS, &choices, KEYS_Y[1]);
    }
}
