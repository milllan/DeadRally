//! DeadRally's personal best (docs/design/2026-10-13-personal-best-design.md): the player's
//! best lap and best whole races of the game on every circuit with every car, after the
//! statistics of the Start Racing menu, a page for each circuit and the Arena. The practice
//! ([`super::practice_page`]) chooses its circuit and its car on the same pages.

use deadrally_gamedata::dr_cfg::{ARENA, ARENA_LAPS, RACE_LAPS};
use deadrally_gamedata::image::Image;

use super::Menu;
use crate::canvas::{Canvas, at};
use crate::keys;

/// The screen's title, centred on the lines of the records' "TRACK RECORDS" (`RECOTXT`, from
/// line 92), whose letters the title font has.
const TITLE: &[u8] = b"PERSONAL BEST";
const PRACTICE_TITLE: &[u8] = b"PRACTICE";
const QUICK_RACE_TITLE: &[u8] = b"QUICK RACE";
const TITLE_Y: usize = 92;
/// What a page clears: from line 128 to the bottom, where the menus' panel is not drawn.
const PAGE_TOP: usize = 128;
const PAGE_LINES: usize = 352;
/// The records bar (`RECOBAR`), drawn from line 132 on the records: its title box (columns
/// 226 to 605, lines 0 to 37), here centred; and its third heading box (lines 47 to 67), whose
/// borders (columns 491 to 493 and 603 to 605) and grid (eight columns from 494) make boxes of
/// any width.
const BAR_TOP: usize = 132;
pub(super) const TITLE_BOX: (usize, usize, usize) = (226, 380, 38);
const HEADING_LINES: (usize, usize) = (47, 21);
const HEADING_LEFT: usize = 491;
const HEADING_RIGHT: usize = 603;
const HEADING_TILE: usize = 494;
const BORDER: usize = 3;
const GRID: usize = 8;
/// The circuit's snapshot under its name, centred, with the records' arrows and border
/// around it as on the records (arrows 16 columns left of it and right after it, 14 lines
/// down; the border 25 columns left and 10 lines up, 178 x 117); an arrow pressed stays lit
/// for 8 waits.
const SNAPSHOT: (usize, usize) = (256, 184);
const ARROW_WAITS: u32 = 8;
/// The headings' boxes from line 302, their text 5 lines down; the columns: the car's from
/// column 40, 132 wide, and the times' from 186, 100 wide and 106 apart; the cars' rows from
/// line 330, 22 apart.
const HEADINGS_Y: usize = 302;
const ROWS: usize = 28;
const ROW_STEP: usize = 22;
/// The practice's page has the medals there, and the table under them, closer together.
pub(super) const PRACTICE_TABLE: (usize, usize, usize) = (349, 26, 16);
const HEADING_TEXT: usize = 5;
/// The columns they are in all together.
pub(super) const HEADINGS: (usize, usize) = (40, 604);
/// The line joining the heading boxes, as on the records bar: its colour on its line 57
/// between the first two boxes (column 345), 10 lines down the boxes.
const JOIN: (usize, usize) = (345, 57);
const JOIN_Y: usize = 10;
const CAR_COLUMN: (usize, usize) = (40, 132);
const TIME_COLUMNS: usize = 186;
const TIME_WIDTH: usize = 100;
const TIME_STEP: usize = 106;
/// The practice's key for the page with all medals, right of the title.
const MEDALS_KEY: &[u8] = b"M: ALL MEDALS";
const MEDALS_KEY_AT: (usize, usize, usize) = (472, 90, 132);
/// A time never driven.
const NONE: &[u8] = b"--:--.--";
/// Effect 26 sounds as Left or Right change the circuit, as on the records.
pub(super) const STEP_SOUND: u8 = 26;

/// What the pages are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pages {
    PersonalBest,
    Practice,
    QuickRace,
}

/// The pages' arrows: Left and Right beside the snapshot, and but on the personal best's Up and Down
/// beside the car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

impl Menu {
    /// The screen of page `index` of `pages`: the menus' background with the title and the
    /// page, the whole screen down to its bottom.
    pub(super) fn draw_page_screen(&mut self, canvas: &mut Canvas, index: usize, pages: Pages) {
        canvas.copy_all(&self.graphics.background);
        self.draw_title(canvas, pages);
        self.draw_page(canvas, index, pages);
        self.lit_arrow = None;
    }

    /// A key on page `index`: Left and Right step through the circuits and the Arena, the
    /// page drawn afresh, and where there is a car Up and Down through the cars; the page it shows,
    /// or the key when Enter, keypad Enter, Space or Escape leave.
    pub(super) fn page_key(&mut self, index: usize, pages: Pages) -> Result<usize, u8> {
        self.age_arrow();
        // The Quick Race has no Arena, whose start has room for two.
        let count = self.assets.menu.texts.hall_of_fame.circuit_order.len();
        let count = count + usize::from(pages != Pages::QuickRace);
        let cars = pages != Pages::PersonalBest;
        let (index, arrow) = match self.keys.take() {
            keys::LEFT | keys::PAD_LEFT => ((index + count - 1) % count, Arrow::Left),
            keys::RIGHT | keys::PAD_RIGHT => ((index + 1) % count, Arrow::Right),
            keys::UP | keys::PAD_UP if cars => (index, Arrow::Up),
            keys::DOWN | keys::PAD_DOWN if cars => (index, Arrow::Down),
            key @ (keys::ENTER | keys::SPACE | keys::ESCAPE | 0x9C) => return Err(key),
            keys::C if pages == Pages::QuickRace => return Err(keys::C),
            key @ (keys::M | keys::T) if pages == Pages::Practice => return Err(key),
            key @ (keys::R | keys::S) if pages == Pages::QuickRace => {
                if key == keys::R {
                    self.step_rules();
                    self.sound(STEP_SOUND);
                } else {
                    self.step_sky();
                }
                let mut screen = std::mem::take(&mut self.screen);
                self.draw_page(&mut screen, index, pages);
                self.screen = screen;
                self.shown = self.screen.clone();
                self.lit_arrow = None;
                return Ok(index);
            }
            keys::N if pages == Pages::Practice => {
                let Some(index) = self.next_gold(index) else {
                    return Ok(index);
                };
                self.sound(STEP_SOUND);
                let mut screen = std::mem::take(&mut self.screen);
                self.draw_page(&mut screen, index, pages);
                self.screen = screen;
                self.shown = self.screen.clone();
                self.lit_arrow = None;
                return Ok(index);
            }
            _ => return Ok(index),
        };
        match (arrow, pages) {
            (Arrow::Left | Arrow::Right, _) => {}
            (_, Pages::QuickRace) => self.step_quick_car(arrow == Arrow::Down),
            _ => self.step_ride(arrow == Arrow::Down),
        }
        // What the page has of the last race was another's.
        self.quick_race.result.clear();
        self.sound(STEP_SOUND);
        let mut screen = std::mem::take(&mut self.screen);
        self.draw_page(&mut screen, index, pages);
        self.screen = screen;
        self.light_arrow(arrow);
        Ok(index)
    }

    /// `arrow` lit on the page just drawn, and that shown.
    pub(super) fn light_arrow(&mut self, arrow: Arrow) {
        let mut screen = std::mem::take(&mut self.screen);
        self.draw_arrow(&mut screen, arrow, true);
        self.screen = screen;
        self.shown = self.screen.clone();
        self.lit_arrow = Some((arrow, 0));
    }

    /// A wait of the arrow that is lit, if one is; after the last it is dark again.
    pub(super) fn age_arrow(&mut self) {
        let Some((arrow, waits)) = self.lit_arrow else {
            return;
        };
        self.lit_arrow = Some((arrow, waits + 1));
        if waits + 1 >= ARROW_WAITS {
            let mut screen = std::mem::take(&mut self.screen);
            self.draw_arrow(&mut screen, arrow, false);
            self.screen = screen;
            self.shown = self.screen.clone();
            self.lit_arrow = None;
        }
    }

    /// The circuit of page `index`: the Hall of Fame's order, then the Arena.
    pub(super) fn page_circuit(&self, index: usize) -> usize {
        let order = &self.assets.menu.texts.hall_of_fame.circuit_order;
        order
            .get(index)
            .map_or(ARENA, |&circuit| usize::from(circuit))
    }

    pub(super) fn circuit_name(&self, index: usize) -> &[u8] {
        let texts = &self.assets.menu.texts;
        let circuit = texts.hall_of_fame.circuits.get(self.page_circuit(index));
        circuit.map_or_else(
            || super::hall_of_fame::arena_name(&texts.campaign.race_kinds[crate::campaign::ARENA]),
            Vec::as_slice,
        )
    }

    /// The title in DeadRally's title font, as "TRACK RECORDS" is lettered.
    fn draw_title(&self, canvas: &mut Canvas, pages: Pages) {
        let title = match pages {
            Pages::PersonalBest => TITLE,
            Pages::Practice => PRACTICE_TITLE,
            Pages::QuickRace => QUICK_RACE_TITLE,
        };
        let font = &self.graphics.title;
        let half = font.width(title) / 2;
        font.draw(canvas, title, at(320 - half, TITLE_Y));
    }

    /// `arrow` beside the snapshot, `lit` or dark (`TRARR1`'s frames: the left and right dark,
    /// then lit), or beside the practice's car.
    fn draw_arrow(&self, canvas: &mut Canvas, arrow: Arrow, lit: bool) {
        if let Arrow::Up | Arrow::Down = arrow {
            return self.draw_car_arrows(canvas, lit.then_some(arrow));
        }
        let right = arrow == Arrow::Right;
        let (x, y) = SNAPSHOT;
        let frame = usize::from(right) + 2 * usize::from(lit);
        let at_x = if right { x + 128 } else { x - 16 };
        canvas.draw(&self.assets.menu.arrows[frame], at(at_x, y + 14), false);
    }

    /// `headings` in their boxes, each its column, its width and its text, from line `y` and joined
    /// as on the records bar.
    pub(super) fn draw_headings(
        &self,
        canvas: &mut Canvas,
        headings: &[(usize, usize, Vec<u8>)],
        y: usize,
    ) {
        let bar = &self.assets.menu.records_bar;
        let join = bar.pixels[JOIN.1 * bar.width as usize + JOIN.0];
        for pair in headings.windows(2) {
            let (from, to) = (pair[0].0 + pair[0].1, pair[1].0);
            canvas.fill(at(from, y + JOIN_Y), to - from, 1, join);
        }
        for (x, width, text) in headings {
            self.draw_heading(canvas, text, (*x, y, *width));
        }
    }

    /// `text` centred in a heading box of the records bar's, `width` wide from (`x`, `y`).
    pub(super) fn draw_heading(
        &self,
        canvas: &mut Canvas,
        text: &[u8],
        (x, y, width): (usize, usize, usize),
    ) {
        let medium = &self.graphics.medium;
        let heading = heading_box(&self.assets.menu.records_bar, width);
        canvas.draw(&heading, at(x, y), true);
        let half = medium.width(text) / 2;
        medium.draw(canvas, text, at(x + width / 2 - half, y + HEADING_TEXT));
    }

    /// Page `index`: the circuit's name in the title box, the headings, and each car's best
    /// lap and races, car 5 down to car 0 as on the records; the practice's boxes on its own.
    fn draw_page(&self, canvas: &mut Canvas, index: usize, pages: Pages) {
        let menu = &self.assets.menu;
        let hall = &menu.texts.hall_of_fame;
        let circuit = self.page_circuit(index);
        canvas.copy_rows(&self.graphics.background, PAGE_TOP, PAGE_LINES);
        let bar = &menu.records_bar;
        let (box_x, box_width, box_lines) = TITLE_BOX;
        let title_box = crop(bar, box_x, 0, box_width, box_lines);
        canvas.draw(&title_box, at(320 - box_width / 2, BAR_TOP), true);
        let name = self.circuit_name(index);
        let width = self.graphics.big_a.width(name);
        self.graphics
            .big_a
            .draw(canvas, name, at(320 - width / 2, BAR_TOP + 4));
        let (x, y) = SNAPSHOT;
        self.draw_snapshot(canvas, circuit, (x, y));
        self.draw_arrow(canvas, Arrow::Left, false);
        self.draw_arrow(canvas, Arrow::Right, false);
        self.border(canvas, x - 25, y - 10, 178, 117);
        match pages {
            Pages::QuickRace => return self.draw_quick_race_boxes(canvas),
            Pages::Practice => {
                self.draw_practice_boxes(canvas, circuit);
                self.draw_heading(canvas, MEDALS_KEY, MEDALS_KEY_AT);
                if self.draw_golds(canvas, index) {
                    return;
                }
            }
            Pages::PersonalBest => {}
        }
        let laps: Vec<Option<i32>> = if circuit == ARENA {
            vec![None, Some(ARENA_LAPS)]
        } else {
            [None].into_iter().chain(RACE_LAPS.map(Some)).collect()
        };
        let mut headings = vec![(CAR_COLUMN.0, CAR_COLUMN.1, b"CAR".to_vec())];
        for (column, kind) in laps.iter().enumerate() {
            let text = match kind {
                None => b"LAP TIME:".to_vec(),
                Some(laps) => format!("{laps} LAPS:").into_bytes(),
            };
            headings.push((TIME_COLUMNS + TIME_STEP * column, TIME_WIDTH, text));
        }
        let medium = &self.graphics.medium;
        let (headings_y, rows, step) = match pages {
            Pages::Practice => PRACTICE_TABLE,
            _ => (HEADINGS_Y, ROWS, ROW_STEP),
        };
        self.draw_headings(canvas, &headings, headings_y);
        let best = &self.campaign.personal_best;
        for row in 0..6 {
            let car = 5 - row;
            let y = headings_y + rows + step * row;
            medium.draw(
                canvas,
                &hall.cars[car].to_ascii_uppercase(),
                at(CAR_COLUMN.0 + 6, y),
            );
            for (column, kind) in laps.iter().enumerate() {
                let time = match kind {
                    None => best.lap(circuit, car),
                    Some(laps) => best.race(circuit, *laps, car),
                };
                let text = time_text(time);
                let centre = TIME_COLUMNS + TIME_STEP * column + TIME_WIDTH / 2;
                let half = medium.width(&text) / 2;
                medium.draw(canvas, &text, at(centre - half, y));
            }
        }
    }
}

/// A best time as the pages show it.
pub(super) fn time_text(time: Option<[u32; 3]>) -> Vec<u8> {
    time.map_or(NONE.to_vec(), |[m, s, h]| {
        format!("{m:02}:{s:02}.{h:02}").into_bytes()
    })
}

/// `image`'s `width` x `height` from (`x`, `y`).
pub(super) fn crop(image: &Image, x: usize, y: usize, width: usize, height: usize) -> Image {
    let stride = image.width as usize;
    let pixels = (y..y + height)
        .flat_map(|row| image.pixels[row * stride + x..row * stride + x + width].to_vec())
        .collect();
    Image::new(width as u32, height as u32, pixels)
}

/// A heading box `width` wide made of the records bar's third: its borders, and its grid
/// repeated between them.
fn heading_box(bar: &Image, width: usize) -> Image {
    let stride = bar.width as usize;
    let (top, lines) = HEADING_LINES;
    let pixels = (top..top + lines)
        .flat_map(|row| {
            (0..width).map(move |column| {
                let from = if column < BORDER {
                    HEADING_LEFT + column
                } else if column >= width - BORDER {
                    HEADING_RIGHT + column - (width - BORDER)
                } else {
                    HEADING_TILE + (column - BORDER) % GRID
                };
                bar.pixels[row * stride + from]
            })
        })
        .collect();
    Image::new(width as u32, lines as u32, pixels)
}
