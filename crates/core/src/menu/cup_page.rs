//! The page of DeadRally's cup ([`super::cup`]), put together as the original's results are: on the
//! right their panel with its trophy, on the left what there is to know. Before the cup the car,
//! which Up and Down choose, the cups won with each car and who takes part; after a race that race
//! and the cup's table. The four circuits lie over the trophy, each with the player's place there,
//! until the last race is over: then it is the winner's, of gold if that is the player.

use deadrally_gamedata::image::Image;

use super::Menu;
use super::cup::PLAYER;
use super::palette::PLACE_RAMPS;
use super::personal_best::crop;
use super::quick_race_page::{end_text, ordinal};
use crate::canvas::{Canvas, at};
use crate::cup::{Cup, RACES, points};
use crate::race::End;
use crate::rivals::Meeting;

const TITLE: &[u8] = b"CUP";
const TITLE_Y: usize = 92;
/// The left part's columns and its middle, and the box with its headline.
const LEFT: usize = 40;
const RIGHT: usize = 340;
const MIDDLE: usize = (LEFT + RIGHT) / 2;
const HEADLINE_Y: usize = 132;
/// The headings' lines, how far under them the first row is, and the rows from each other.
const FIRST_Y: usize = 176;
const SECOND_Y: usize = 286;
const FIELD_Y: usize = 302;
const ROWS: usize = 26;
const ROW_STEP: usize = 18;
/// The cups won, right of the car: their column, and the cars closer together.
const WON: (usize, usize) = (210, 130);
const WON_STEP: usize = 15;
const WON_MARGIN: usize = 4;
/// The columns of who takes part, of the last race and of the cup.
const FIELD: [(usize, usize); 2] = [(40, 154), (200, 140)];
const LAST_RACE: [(usize, usize); 3] = [(40, 148), (194, 80), (280, 60)];
const TABLE: [(usize, usize); 2] = [(40, 234), (280, 60)];
const WORDS: usize = 8;
/// The lines under the tables, and the keys' two lines of boxes.
const NOTES_Y: usize = 388;
const NOTE_STEP: usize = 13;
const KEYS_Y: [usize; 2] = [430, 453];
const HALVES: [(usize, usize); 2] = [(40, 147), (193, 147)];

/// The results' panel, its title's line and its middle (0x42B74C, 0x429401).
const PANEL: (usize, usize) = (354, 84);
const PANEL_TITLE_Y: usize = 86;
const PANEL_MIDDLE: usize = 490;
/// A race's row on it, as far apart as the results' places (0x424420): the place's box's three
/// parts, the circuit's snapshot on the one for a face, without the end of its picture.
const RACES_TOP: usize = 114;
const RACES_STEP: usize = 85;
const NUMBER: (usize, usize) = (360, 31);
const SNAPSHOT: (usize, usize) = (391, 128);
const SNAPSHOT_ROWS: [std::ops::Range<usize>; 2] = [0..71, 95..98];
const PLACE: (usize, usize) = (519, 101);
const PLACE_Y: usize = 11;
const POINTS_Y: usize = 57;
const BIG_Y: usize = 7;
const NEXT_BORDER: (usize, usize, usize, usize) = (355, 5, 270, 84);
/// The winner's box at the trophy's foot, where the results have the fourth place, and what is in
/// it from its corner: the number, the face, the car and the name.
const WINNER: (usize, usize) = (389, 369);
const WINNER_NUMBER: (usize, usize) = (12, 7);
const WINNER_FACE: (usize, usize) = (33, 3);
const WINNER_CAR: (usize, usize) = (101, 0);
const WINNER_NAME: (usize, usize) = (106, 57);
const WINNER_BORDER: (usize, usize) = (6, 6);

/// The trophy's part of the panel, and its blues' ramp in the menus' palette; for each of them the
/// gold in its place, none for the wall behind it.
const TROPHY: std::ops::Range<usize> = 26..360;
const BLUES: usize = 34;
const GOLDS: [Option<u8>; 14] = [
    None,
    None,
    None,
    None,
    Some(233),
    Some(238),
    Some(243),
    Some(244),
    Some(250),
    Some(250),
    Some(251),
    Some(251),
    Some(253),
    Some(255),
];

/// The results' `panel` with its trophy of gold.
fn golden(panel: &Image) -> Image {
    let width = panel.width as usize;
    let mut pixels = panel.pixels.clone();
    for row in pixels.chunks_mut(width).take(TROPHY.end).skip(TROPHY.start) {
        for pixel in row {
            let blue = usize::from(*pixel).checked_sub(BLUES);
            let gold = blue.and_then(|blue| GOLDS.get(blue).copied().flatten());
            *pixel = gold.unwrap_or(*pixel);
        }
    }
    Image::new(panel.width, panel.height, pixels)
}

impl Menu {
    /// The menus' palette for the page: the player's colour, and the winner's on their car.
    pub(super) fn compose_quick_race_page(&mut self) {
        let menu = &self.assets.menu;
        let mut colour = menu.copper.0[self.quick_race_driver().colour];
        let over = self.cup.cup.as_ref().filter(|cup| cup.over());
        let winner = over.map(|cup| cup.table()[0]).filter(|_| self.cup.shows);
        if let Some(face) = winner.and_then(|slot| Meeting::of(self.quick_race.car).face(slot)) {
            colour = menu.car_colours.0[face];
        }
        self.palette.set_colour(colour);
        self.palette.compose();
        if winner.is_some() {
            self.palette.set_place_ramp(PLACE_RAMPS[0], colour);
        }
    }

    /// The whole page as the cup stands.
    pub(super) fn draw_cup_page(&self, canvas: &mut Canvas) {
        let Some(cup) = &self.cup.cup else {
            return;
        };
        let results = &self.assets.menu.results;
        canvas.copy_all(&self.graphics.background);
        let title = &self.graphics.title;
        title.draw(canvas, TITLE, at(MIDDLE - title.width(TITLE) / 2, TITLE_Y));
        if self.cup.player_won() {
            canvas.draw(&golden(&results.panel), at(PANEL.0, PANEL.1), true);
        } else {
            canvas.draw(&results.panel, at(PANEL.0, PANEL.1), true);
        }
        self.draw_headline(canvas, &self.cup_headline(cup));
        if self.cup.driver.is_none() {
            self.draw_cup_choice(canvas);
        } else {
            self.draw_cup_tables(canvas, cup);
        }
        if cup.over() {
            self.draw_cup_winner(canvas, cup);
        } else {
            self.draw_cup_races(canvas, cup);
        }
        let next = format!("ENTER: RACE {} OF {RACES}", cup.raced() + 1).into_bytes();
        let (enter, others): (&[u8], &[&[u8]]) = if cup.over() {
            (b"ENTER: ANOTHER CUP", &[b"C: ONE RACE", b"ESC: BACK"])
        } else if self.cup.under_way() {
            (&next, &[b"ESC: LEAVE THE CUP"])
        } else {
            (b"ENTER: START THE CUP", &[b"C: ONE RACE", b"ESC: BACK"])
        };
        let whole = [(LEFT, RIGHT - LEFT)];
        let places = if others.len() == 1 {
            &whole[..]
        } else {
            &HALVES
        };
        self.draw_heading(canvas, enter, (LEFT, KEYS_Y[0], RIGHT - LEFT));
        for (text, &(x, width)) in others.iter().zip(places) {
            self.draw_heading(canvas, text, (x, KEYS_Y[1], width));
        }
    }

    /// What there is to say in a word: how the player came in the last race, or who has won.
    fn cup_headline(&self, cup: &Cup) -> Vec<u8> {
        if self.cup.player_won() {
            return b"You win the Cup".to_vec();
        }
        if cup.over() {
            let mut name = self.cup_name(cup.table()[0]).to_ascii_lowercase();
            for word in name.split_mut(|&letter| letter == b' ') {
                word[..1].make_ascii_uppercase();
            }
            return [&name[..], b" wins"].concat();
        }
        let player = self.cup.last.get(PLAYER);
        player.map_or(b"Four Races".to_vec(), |standing| {
            if standing.end == End::GaveUp {
                return b"You gave up".to_vec();
            }
            let place = ordinal(standing.place).to_ascii_lowercase();
            [b"You came ", &place[..]].concat()
        })
    }

    /// The name of a rival, or the player's.
    fn cup_name(&self, slot: usize) -> Vec<u8> {
        let names = &self.assets.menu.texts.campaign.driver_names;
        let face = Meeting::of(self.quick_race.car).face(slot);
        face.map_or_else(|| self.quick_race_driver().name, |face| names[face].clone())
    }

    /// The title box as wide as the left part, with `text`.
    fn draw_headline(&self, canvas: &mut Canvas, text: &[u8]) {
        const END: usize = 3;
        let bar = &self.assets.menu.records_bar;
        let (x, width, lines) = super::personal_best::TITLE_BOX;
        let most = RIGHT - LEFT - END;
        canvas.draw(&crop(bar, x, 0, most, lines), at(LEFT, HEADLINE_Y), true);
        let end = crop(bar, x + width - END, 0, END, lines);
        canvas.draw(&end, at(LEFT + most, HEADLINE_Y), true);
        let big = &self.graphics.big_a;
        let left = MIDDLE.saturating_sub(big.width(text) / 2);
        big.draw(canvas, text, at(left, HEADLINE_Y + 4));
    }

    /// Before the cup: the car, the cups won with each, and who takes part.
    fn draw_cup_choice(&self, canvas: &mut Canvas) {
        let chosen = self.quick_race.car;
        self.draw_page_car(canvas, b"YOUR CAR:", chosen);
        let (x, width) = WON;
        self.draw_heading(canvas, b"CUPS WON:", (x, FIRST_Y, width));
        let medium = &self.graphics.medium;
        let cars = &self.assets.menu.texts.hall_of_fame.cars;
        for (car, name) in cars.iter().enumerate() {
            let y = FIRST_Y + ROWS + WON_STEP * car;
            let name = name.to_ascii_uppercase();
            medium.draw(canvas, &name, at(x + WON_MARGIN, y));
            let won = self.cup.won.0[car].to_string().into_bytes();
            let left = x + width - WON_MARGIN - medium.width(&won);
            medium.draw(canvas, &won, at(left, y));
        }
        let headings = FIELD.into_iter().zip([&b"DRIVER"[..], b"CAR"]);
        let headings: Vec<_> = headings
            .map(|((x, w), text)| (x, w, text.to_vec()))
            .collect();
        self.draw_headings(canvas, &headings, FIELD_Y);
        let menu = &self.assets.menu;
        let driver = (self.quick_race_driver().name, [0; 3]);
        let (grid, _) = Meeting::of(chosen).grid(menu, driver, chosen);
        for (slot, driver) in grid.iter().enumerate() {
            let y = FIELD_Y + ROWS + ROW_STEP * slot;
            let mut name = driver.name.clone();
            if slot == PLAYER {
                name.extend(b" <");
            }
            let car = cars[driver.car].to_ascii_uppercase();
            for ((x, _), text) in FIELD.into_iter().zip([name, car]) {
                medium.draw(canvas, &text, at(x + WORDS, y));
            }
        }
    }

    /// After a race: that race, the cup's table, and what else there is to say.
    fn draw_cup_tables(&self, canvas: &mut Canvas, cup: &Cup) {
        let Some(last) = cup.raced().checked_sub(1) else {
            return;
        };
        let medium = &self.graphics.medium;
        let row = |canvas: &mut Canvas, y: usize, place: usize, slot: usize| {
            let mut name = format!("{}. ", place + 1).into_bytes();
            name.extend(self.cup_name(slot).to_ascii_uppercase());
            if slot == PLAYER {
                name.extend(b" <");
            }
            medium.draw(canvas, &name, at(LEFT + WORDS, y));
        };
        let number = |canvas: &mut Canvas, text: &[u8], (x, width): (usize, usize), y: usize| {
            medium.draw(canvas, text, at(x + (width - medium.width(text)) / 2, y));
        };
        let circuit = &self.assets.menu.texts.hall_of_fame.circuits[cup.circuits[last]];
        let texts = [
            circuit.to_ascii_uppercase(),
            b"TIME".into(),
            b"POINTS".into(),
        ];
        let headings: Vec<_> = LAST_RACE.into_iter().zip(texts).collect();
        let headings: Vec<_> = headings
            .into_iter()
            .map(|((x, w), text)| (x, w, text))
            .collect();
        self.draw_headings(canvas, &headings, FIRST_Y);
        for (slot, standing) in self.cup.last.iter().enumerate() {
            let place = standing.place as usize - 1;
            let y = FIRST_Y + ROWS + ROW_STEP * place;
            row(canvas, y, place, slot);
            number(canvas, &end_text(standing.end), LAST_RACE[1], y);
            let points = format!("+{}", points(standing.place));
            number(canvas, points.as_bytes(), LAST_RACE[2], y);
        }

        let heading = if cup.over() {
            b"THE CUP".to_vec()
        } else {
            format!("CUP AFTER {} OF {RACES}", cup.raced()).into_bytes()
        };
        let headings = [(TABLE[0], heading), (TABLE[1], b"POINTS".to_vec())];
        let headings = headings.map(|((x, w), text)| (x, w, text));
        self.draw_headings(canvas, &headings, SECOND_Y);
        let table = cup.table();
        for (place, &slot) in table.iter().enumerate() {
            let y = SECOND_Y + ROWS + ROW_STEP * place;
            row(canvas, y, place, slot);
            number(canvas, cup.points(slot).to_string().as_bytes(), TABLE[1], y);
        }

        let mut notes = Vec::new();
        if table
            .windows(2)
            .any(|two| cup.points(two[0]) == cup.points(two[1]))
        {
            notes.push("EQUAL: THE LAST RACE DECIDES".to_owned());
        }
        if self.cup.player_won() {
            let won = &self.cup.won;
            let with_it = won.0[self.quick_race.car];
            notes.push(format!("CUPS WON WITH THIS CAR: {with_it}"));
            notes.push(match won.cars() {
                6 => "A CUP WON WITH EVERY CAR".to_owned(),
                cars => format!("CARS WITH A CUP: {cars} OF 6"),
            });
        }
        for (line, note) in notes.iter().enumerate() {
            let left = MIDDLE - medium.width(note.as_bytes()) / 2;
            medium.draw(
                canvas,
                note.as_bytes(),
                at(left, NOTES_Y + NOTE_STEP * line),
            );
        }
    }

    fn draw_panel_title(&self, canvas: &mut Canvas, text: &[u8]) {
        let small = &self.graphics.small[0];
        let left = PANEL_MIDDLE - small.width(text) / 2;
        small.draw(canvas, text, at(left, PANEL_TITLE_Y));
    }

    /// The four races over the trophy: each circuit, the player's place and points once it is over,
    /// and which is next.
    fn draw_cup_races(&self, canvas: &mut Canvas, cup: &Cup) {
        let menu = &self.assets.menu;
        let laps = super::preview::LAPS[Meeting::of(self.quick_race.car).race];
        self.draw_panel_title(canvas, format!("{RACES} Races of {laps} Laps").as_bytes());
        let (big, medium) = (&self.graphics.big_a, &self.graphics.medium);
        let placing = &menu.results.placing;
        let (width, height) = (placing.width as usize, placing.height as usize);
        let number_box = crop(placing, 0, 0, NUMBER.1, height);
        let place_box = crop(placing, width - PLACE.1, 0, PLACE.1, height);
        for (race, &circuit) in cup.circuits.iter().enumerate() {
            let y = RACES_TOP + RACES_STEP * race;
            canvas.draw(&number_box, at(NUMBER.0, y), true);
            canvas.draw(&place_box, at(PLACE.0, y), true);
            let mut line = y;
            for rows in SNAPSHOT_ROWS {
                let lines = rows.len();
                canvas.draw_rows(&menu.snapshots[circuit], rows, at(SNAPSHOT.0, line), false);
                line += lines;
            }
            let centred = |text: &[u8], width: usize, (x, wide): (usize, usize)| {
                x + wide.saturating_sub(width) / 2 + usize::from(text.is_empty())
            };
            let number = (race + 1).to_string().into_bytes();
            let left = centred(&number, big.width(&number), NUMBER);
            big.draw(canvas, &number, at(left, y + BIG_Y));
            let (text, under) = match cup.place(race, PLAYER) {
                Some(place) => {
                    let points = match points(place) {
                        1 => "1 POINT".to_owned(),
                        points => format!("{points} POINTS"),
                    };
                    (ordinal(place), points)
                }
                None if race == cup.raced() => (&b"Next"[..], String::new()),
                None => (&b""[..], String::new()),
            };
            let left = centred(text, big.width(text), PLACE);
            big.draw(canvas, text, at(left, y + PLACE_Y));
            let left = centred(under.as_bytes(), medium.width(under.as_bytes()), PLACE);
            medium.draw(canvas, under.as_bytes(), at(left, y + POINTS_Y));
            if race == cup.raced() {
                let (x, up, width, height) = NEXT_BORDER;
                self.border(canvas, x, y - up, width, height);
            }
        }
    }

    /// The winner at the trophy's foot, with their face and car as on the results.
    fn draw_cup_winner(&self, canvas: &mut Canvas, cup: &Cup) {
        let menu = &self.assets.menu;
        let winner = cup.table()[0];
        self.draw_panel_title(canvas, b"The Winner");
        let (x, y) = WINNER;
        let within = |(right, down): (usize, usize)| at(x + right, y + down);
        let placing = &menu.results.placing;
        canvas.draw(placing, at(x, y), true);
        self.graphics
            .big_a
            .draw(canvas, b"1", within(WINNER_NUMBER));
        let meeting = Meeting::of(self.quick_race.car);
        let face = meeting.face(winner);
        let face = face.unwrap_or_else(|| self.quick_race_driver().face);
        if let Some(face) = menu.faces.get(face) {
            canvas.draw(face, within(WINNER_FACE), false);
        }
        let car = meeting.car(winner).unwrap_or(self.quick_race.car);
        // Of each car the picture in the first place's colours.
        let each = menu.results.cars.len() / menu.texts.hall_of_fame.cars.len();
        if let Some(car) = menu.results.cars.get(car * each) {
            canvas.draw(car, within(WINNER_CAR), false);
        }
        let name = self.cup_name(winner).to_ascii_uppercase();
        self.graphics
            .medium
            .draw(canvas, &name, within(WINNER_NAME));
        let (across, down) = WINNER_BORDER;
        let (width, height) = (placing.width as usize, placing.height as usize);
        self.border(
            canvas,
            x - across,
            y - down,
            width + 2 * across,
            height + 2 * down,
        );
    }
}
