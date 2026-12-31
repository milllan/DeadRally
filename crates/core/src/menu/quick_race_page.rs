//! The page of DeadRally's Quick Race ([`super::quick_race`]), of the kind of the personal best's:
//! left of the circuit's snapshot the car, which Up and Down choose, right of it the race, and
//! under them who takes part. After a race it has how that ended: the player's place, and
//! everybody's time and best lap in the order they came home.

use super::Menu;
use super::personal_best::time_text;
use super::practice_page::{HEADINGS_Y, LAPS_COLUMN};
use crate::canvas::{Canvas, at};
use crate::race::{End, Standing};
use crate::rivals::Meeting;

/// The table's headings' line, its columns and widths, and its rows.
const TABLE_Y: usize = 302;
const COLUMNS: [(usize, usize, &[u8]); 5] = [
    (40, 66, b"PLACE"),
    (112, 150, b"DRIVER"),
    (268, 130, b"CAR"),
    (404, 97, b"TIME"),
    (507, 97, b"BEST LAP"),
];
const ROWS: usize = 29;
const ROW_STEP: usize = 22;
/// The words in the two columns with words, from their left.
const WORDS: usize = 12;
/// The lines right of the snapshot, and the place there after a race.
const RACE_LINES: [usize; 3] = [207, 229, 251];
const PLACE_Y: usize = 212;
/// The keys in boxes under the table: another race, a cup, the way back.
const KEYS_Y: usize = 440;
const KEYS: [(usize, usize); 3] = [(40, 190), (236, 222), (464, 140)];

/// How a car's race ended, as the table has it.
pub(super) fn end_text(end: End) -> Vec<u8> {
    match end {
        End::Home(time) => time_text(Some(time.map(|part| part as u32))),
        End::LapsDown(1) => b"+1 LAP".to_vec(),
        End::LapsDown(laps) => format!("+{laps} LAPS").into_bytes(),
        End::Wrecked => b"WRECKED".to_vec(),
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
        if let Some(standing) = result.get(player) {
            let place = ordinal(standing.place);
            let big = &self.graphics.big_a;
            big.draw(canvas, place, at(middle - big.width(place) / 2, PLACE_Y));
        } else {
            let laps = format!("{} LAPS", super::preview::LAPS[meeting.race]);
            let opponents: &[u8] = if self.races_smart_ones() {
                b"SMART OPPONENTS"
            } else {
                b"THREE OPPONENTS"
            };
            let lines = [laps.as_bytes(), b"WITH WEAPONS", opponents];
            for (text, y) in lines.into_iter().zip(RACE_LINES) {
                medium.draw(canvas, text, at(middle - medium.width(text) / 2, y));
            }
        }

        let headings = COLUMNS.map(|(x, width, text)| (x, width, text.to_vec()));
        self.draw_headings(canvas, &headings, TABLE_Y);
        let cars = &menu.texts.hall_of_fame.cars;
        // On the grid's places before a race, in the order they came home after it.
        let mut rows: Vec<(usize, Option<&Standing>)> = (0..grid.len())
            .map(|slot| (slot, result.get(slot)))
            .collect();
        rows.sort_by_key(|(_, standing)| standing.map(|standing| standing.place));
        for (row, (slot, standing)) in rows.into_iter().enumerate() {
            let y = TABLE_Y + ROWS + ROW_STEP * row;
            let driver = &grid[slot];
            let mut name = driver.name.clone();
            if slot == player {
                name.extend(b" <");
            }
            let car = cars[driver.car].to_ascii_uppercase();
            let place = standing.map_or(Vec::new(), |standing| ordinal(standing.place).to_vec());
            let best = standing.and_then(|standing| standing.best);
            let best = best.map(|time| time.map(|part| part as u32));
            let texts = [
                place,
                name,
                car,
                standing.map_or(time_text(None), |standing| end_text(standing.end)),
                time_text(best),
            ];
            for (column, (text, (x, width, _))) in texts.into_iter().zip(COLUMNS).enumerate() {
                let pen = match column {
                    1 | 2 => x + WORDS,
                    _ => x + width / 2 - medium.width(&text) / 2,
                };
                medium.draw(canvas, &text, at(pen, y));
            }
        }

        let enter: &[u8] = if result.is_empty() {
            b"ENTER: RACE"
        } else {
            b"ENTER: RACE AGAIN"
        };
        let keys = KEYS
            .into_iter()
            .zip([enter, b"C: CUP OF FOUR RACES", b"ESC: BACK"]);
        let keys: Vec<_> = keys.map(|((x, w), text)| (x, w, text.to_vec())).collect();
        self.draw_headings(canvas, &keys, KEYS_Y);
    }
}
