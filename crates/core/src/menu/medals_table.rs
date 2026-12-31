//! What the page with all medals ([`super::medals_page`]) shows: on the left the table, a row for
//! each circuit and a column for each car, with the golds and the cups won with each under it; on
//! the right the place the frame is on, with its times, and the nearest gold still missing.

use deadrally_gamedata::image::Image;
use deadrally_gamedata::save_game::in_hundredths;

use super::Menu;
use super::golds::missing_text;
use super::medals_page::Place;
use super::personal_best::time_text;
use super::today::draw_mark;
use crate::canvas::{Canvas, at};
use crate::medals::Medal;

const TITLE: &[u8] = b"MEDALS";
const TODAY: &[u8] = b"TODAY'S DRIVE";
const GOLD_WON: &[u8] = b"GOLD WON!";
const TITLE_Y: usize = 92;
/// The table: the headings' line, the circuits' column and the first car's, how far apart the cars'
/// are and how many letters their headings have; the first row's line and how far apart the rows are;
/// and the lines of the two counts under them.
const HEADINGS_Y: usize = 84;
const NAMES: (usize, usize) = (40, 118);
const CARS_X: usize = 164;
const CAR_STEP: usize = 36;
const LETTERS: usize = 3;
const FIRST_ROW: usize = 109;
const ROW_STEP: usize = 17;
const GOLDS_Y: usize = 437;
const CUPS_Y: usize = 455;
const WORDS: usize = 2;
/// The right side's columns; its pictures' line, and the car's place right of the snapshot.
const RIGHT: (usize, usize) = (388, 228);
const PICTURES_Y: usize = 116;
const CAR_X: usize = 132;
const NAME_LINES: usize = 16;
const AS_SOLD: (usize, usize) = (180, 201);
/// Its headings' lines, its rows', and the keys'.
const TIMES_Y: usize = 222;
const TIMES_ROWS: usize = 248;
const BEST_Y: usize = 303;
const BEST_ROW: usize = 329;
const NEAREST_Y: usize = 368;
const NEAREST_ROW: usize = 394;
const KEYS_Y: [usize; 2] = [430, 453];
const HALF: usize = 112;
/// With a drive for today: the box for Enter, and Escape's beside it.
const ENTER_WIDTH: usize = 122;
const ESCAPE_WIDTH: usize = 104;
/// In its rows the plate, as wide as this, and the word right of it.
const PLATE_X: usize = 12;
const PLATE_WIDTH: usize = 22;
const WORD_X: usize = 42;

/// A plate in the table; the frames round the place chosen, outside of its plate, and in the
/// nearest gold's: a blue, which no medal has.
const PLATE: (usize, usize) = (33, 14);
const CHOSEN: u8 = 15;
const NEAREST: u8 = 150;

/// The entries of the menus' palette a plate has: its edge, and from its upper line down.
fn shades(medal: Option<Medal>) -> [u8; 5] {
    match medal {
        Some(Medal::Gold) => [241, 253, 251, 250, 248],
        Some(Medal::Silver) => [6, 15, 13, 11, 9],
        Some(Medal::Bronze) => [231, 248, 243, 241, 238],
        None => [4, 2, 2, 2, 3],
    }
}

/// The plate of `medal`, metal lit from above, or the dark one of none; `width` wide.
fn plate(medal: Option<Medal>, width: usize) -> Image {
    let [edge, shine, high, middle, low] = shades(medal);
    let mut pixels = Vec::with_capacity(width * PLATE.1);
    for line in 0..PLATE.1 {
        let shade = match line {
            0 => edge,
            1 => shine,
            2..=4 => high,
            5..=8 => middle,
            _ if line + 1 < PLATE.1 => low,
            _ => edge,
        };
        pixels.push(edge);
        pixels.resize((line + 1) * width - 1, shade);
        pixels.push(edge);
    }
    Image::new(width as u32, PLATE.1 as u32, pixels)
}

/// A frame of two lines within `width` x `height` from (`x`, `y`).
fn frame(canvas: &mut Canvas, (x, y): (usize, usize), (width, height): (usize, usize), colour: u8) {
    for y in [y, y + height - 2] {
        canvas.fill(at(x, y), width, 2, colour);
    }
    for x in [x, x + width - 2] {
        canvas.fill(at(x, y), 2, height, colour);
    }
}

/// The nearest gold's mark on a plate `width` wide at (`x`, `y`).
fn mark(canvas: &mut Canvas, (x, y): (usize, usize), width: usize) {
    frame(canvas, (x + 1, y + 1), (width - 2, PLATE.1 - 2), NEAREST);
}

impl Menu {
    pub(super) fn draw_medals_page(&self, canvas: &mut Canvas) {
        canvas.copy_all(&self.graphics.background);
        self.draw_medals_table(canvas);
        self.draw_medal_place(canvas);
        self.draw_nearest_gold(canvas);
    }

    fn draw_medals_table(&self, canvas: &mut Canvas) {
        let medium = &self.graphics.medium;
        let cars = &self.assets.menu.texts.hall_of_fame.cars;
        let (golds, nearest) = self.all_golds();
        let todays = self.todays_place(None);
        let count = format!("GOLD {}/{}", golds.won, golds.all);
        self.draw_heading(canvas, count.as_bytes(), (NAMES.0, HEADINGS_Y, NAMES.1));
        for page in 0..self.medal_rows() {
            let name = self.circuit_name(page).to_ascii_uppercase();
            let y = FIRST_ROW + ROW_STEP * page;
            medium.draw(canvas, &name, at(NAMES.0 + WORDS, y + 1));
        }
        for (text, y) in [(&b"GOLDS"[..], GOLDS_Y), (b"CUPS WON", CUPS_Y)] {
            medium.draw(canvas, text, at(NAMES.0 + WORDS, y));
        }
        for (car, name) in cars.iter().enumerate() {
            let x = CARS_X + CAR_STEP * car;
            let short = name[..name.len().min(LETTERS)].to_ascii_uppercase();
            self.draw_heading(canvas, &short, (x, HEADINGS_Y, PLATE.0));
            let mut golds = 0;
            for page in 0..self.medal_rows() {
                let y = FIRST_ROW + ROW_STEP * page;
                let medal = self.medal_at((page, car));
                golds += u32::from(medal == Some(Medal::Gold));
                canvas.draw(&plate(medal, PLATE.0), at(x, y), false);
                if nearest.is_some_and(|(place, _)| place == (page, car)) {
                    mark(canvas, (x, y), PLATE.0);
                }
                if todays == Some((page, car)) {
                    draw_mark(canvas, (x, y), PLATE);
                }
            }
            for (count, y) in [(golds, GOLDS_Y), (self.cup.all_won(car), CUPS_Y)] {
                let text = count.to_string().into_bytes();
                let pen = (x + PLATE.0 / 2).saturating_sub(medium.width(&text) / 2);
                medium.draw(canvas, &text, at(pen, y));
            }
        }
        let (page, car) = self.practice.medals.at;
        let corner = (CARS_X + CAR_STEP * car - 2, FIRST_ROW + ROW_STEP * page - 2);
        frame(canvas, corner, (PLATE.0 + 4, PLATE.1 + 4), CHOSEN);
    }

    /// The place chosen: its circuit and car, the times there, the best lap and what is missing.
    fn draw_medal_place(&self, canvas: &mut Canvas) {
        let place = self.practice.medals.at;
        let (page, car) = place;
        let (x, width) = RIGHT;
        let today = self.for_today();
        let today = today.filter(|today| !today.done && today.place == place);
        let title = if self.practice.medals.just_won {
            GOLD_WON
        } else if today.is_some() {
            TODAY
        } else {
            TITLE
        };
        let font = &self.graphics.title;
        let pen = x + width / 2 - font.width(title) / 2;
        font.draw(canvas, title, at(pen, TITLE_Y));
        let menu = &self.assets.menu;
        self.draw_snapshot(canvas, self.page_circuit(page), (x, PICTURES_Y));
        canvas.draw(&menu.car_names[car], at(x + CAR_X, PICTURES_Y), false);
        let under = at(x + CAR_X, PICTURES_Y + NAME_LINES);
        canvas.draw(&menu.side_cars[car], under, false);
        let medium = &self.graphics.medium;
        let (sold, half) = (b"AS SOLD", medium.width(b"AS SOLD") / 2);
        medium.draw(canvas, sold, at(x + AS_SOLD.0 - half, AS_SOLD.1));

        let (lap, goals) = self.medal_lap(place);
        let row = |canvas: &mut Canvas, medal: Option<Medal>, time: [u32; 3], y: usize| {
            canvas.draw(&plate(medal, PLATE_WIDTH), at(x + PLATE_X, y - 1), false);
            let word = medal.map_or("NO MEDAL", Medal::name);
            medium.draw(canvas, word.as_bytes(), at(x + WORD_X, y));
            let time = time_text(Some(time));
            let pen = x + width - PLATE_X - medium.width(&time);
            medium.draw(canvas, &time, at(pen, y));
        };
        self.draw_heading(canvas, b"TIMES TO BEAT:", (x, TIMES_Y, width));
        for (line, medal) in Medal::ALL.into_iter().enumerate() {
            let y = TIMES_ROWS + ROW_STEP * line;
            row(canvas, Some(medal), goals.time(medal), y);
            if today.is_some_and(|today| today.medal == medal) {
                draw_mark(canvas, (x + PLATE_X, y - 1), (PLATE_WIDTH, PLATE.1));
            }
        }
        self.draw_heading(canvas, b"YOUR BEST LAP:", (x, BEST_Y, width));
        let mut under = BEST_ROW;
        if let Some(lap) = lap {
            row(canvas, goals.won(lap), lap, under);
            under += ROW_STEP;
        }
        let missing = |medal| {
            let goal = in_hundredths(goals.time(medal));
            lap.map(|lap| in_hundredths(lap).saturating_sub(goal))
        };
        let text = match (missing(Medal::Gold), today.map(|today| today.medal)) {
            (Some(0), _) => b"THE GOLD IS YOURS".to_vec(),
            (Some(_), Some(medal)) => {
                let missing = missing(medal).unwrap_or(0);
                let (seconds, hundredths) = (missing / 100, missing % 100);
                format!("{seconds}.{hundredths:02} SECONDS TO {}", medal.name()).into_bytes()
            }
            (missing, _) => missing_text(missing),
        };
        self.draw_medal_line(canvas, &text, under);
    }

    /// The nearest gold still missing, and the keys.
    fn draw_nearest_gold(&self, canvas: &mut Canvas) {
        let (x, width) = RIGHT;
        let (_, nearest) = self.all_golds();
        let heading: &[u8] = if self.practice.medals.just_won && nearest.is_some() {
            b"ONE MORE GOLD:"
        } else {
            b"NEAREST GOLD:"
        };
        self.draw_heading(canvas, heading, (x, NEAREST_Y, width));
        if let Some((place, missing)) = nearest {
            let corner = (x + PLATE_X, NEAREST_ROW - 1);
            let plate = plate(self.medal_at(place), PLATE_WIDTH);
            canvas.draw(&plate, at(corner.0, corner.1), false);
            mark(canvas, corner, PLATE_WIDTH);
            let text = self.place_name(place);
            let medium = &self.graphics.medium;
            medium.draw(canvas, &text, at(x + WORD_X, NEAREST_ROW));
            self.draw_medal_line(canvas, &missing_text(missing), NEAREST_ROW + ROW_STEP);
        } else {
            self.draw_medal_line(canvas, b"NONE IS MISSING", NEAREST_ROW);
        }
        let [enter, others] = KEYS_Y;
        let mut key =
            |text: &[u8], left, y, width| self.draw_heading(canvas, text, (left, y, width));
        let end = x + width;
        key(b"N: NEAREST", x, others, HALF);
        let Some(today) = self.for_today() else {
            key(b"ENTER: DRIVE IT", x, enter, width);
            key(b"ESC: BACK", end - HALF, others, HALF);
            return;
        };
        key(b"ENTER: DRIVE", x, enter, ENTER_WIDTH);
        key(b"ESC: BACK", end - ESCAPE_WIDTH, enter, ESCAPE_WIDTH);
        let text: &[u8] = if today.done {
            b"TODAY: DONE"
        } else {
            b"T: TODAY"
        };
        key(text, end - HALF, others, HALF);
    }

    /// A place in a word: its circuit, and its car as the table has it.
    pub(super) fn place_name(&self, (page, car): Place) -> Vec<u8> {
        let car = &self.assets.menu.texts.hall_of_fame.cars[car];
        let short = &car[..car.len().min(LETTERS)];
        [self.circuit_name(page), b", ", short]
            .concat()
            .to_ascii_uppercase()
    }

    /// `text` in the middle of the right side.
    fn draw_medal_line(&self, canvas: &mut Canvas, text: &[u8], y: usize) {
        let medium = &self.graphics.medium;
        let middle = RIGHT.0 + RIGHT.1 / 2;
        medium.draw(canvas, text, at(middle - medium.width(text) / 2, y));
    }
}
