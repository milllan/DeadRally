//! The right side of the cup's page ([`super::cup_page`]): the results' panel with its trophy, over it
//! the four races, and once those are over the winner at its foot.

use deadrally_gamedata::image::Image;

use super::Menu;
use super::cup::PLAYER;
use super::forecast::{self, large_name, road};
use super::personal_best::crop;
use super::quick_race_page::ordinal;
use crate::canvas::{Canvas, at};
use crate::cup::{Cup, RACES, points};
use crate::rivals::Meeting;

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
/// The middle of the small box under the number, where a race's sky is.
const SKY: (usize, usize) = (15, 59);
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
    /// The panel as `cup` stands.
    pub(super) fn draw_cup_panel(&self, canvas: &mut Canvas, cup: &Cup) {
        let panel = &self.assets.menu.results.panel;
        if self.cup.player_won() {
            canvas.draw(&golden(panel), at(PANEL.0, PANEL.1), true);
        } else {
            canvas.draw(panel, at(PANEL.0, PANEL.1), true);
        }
        if cup.over() {
            self.draw_cup_winner(canvas, cup);
        } else {
            self.draw_cup_races(canvas, cup);
        }
    }

    fn draw_panel_title(&self, canvas: &mut Canvas, text: &[u8]) {
        let small = &self.graphics.small[0];
        let left = PANEL_MIDDLE - small.width(text) / 2;
        small.draw(canvas, text, at(left, PANEL_TITLE_Y));
    }

    /// The four races over the trophy: each circuit, its sky where it has one of its own, the player's
    /// place and points once it is over, and which is next.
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
                None => match cup.sky(race) {
                    Some(sky) => (large_name(sky), String::from_utf8_lossy(road(sky)).into()),
                    None if race == cup.raced() => (&b"Next"[..], String::new()),
                    None => (&b""[..], String::new()),
                },
            };
            if let Some(sky) = cup.sky(race) {
                forecast::draw(canvas, sky, (NUMBER.0 + SKY.0, y + SKY.1));
            }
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
