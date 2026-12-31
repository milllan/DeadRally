//! DeadRally's page with all medals (docs/design/2026-12-31-medals-page-design.md): M on the
//! practice's page leads to it and Escape back there. The arrows move a frame over the circuits and
//! the six cars as they are sold, Enter drives the place it is on as the practice's page does, and N
//! goes to the nearest gold still missing, T to today's drive ([`super::today`]). What it shows is drawn in [`super::medals_table`].

use deadrally_gamedata::practice::AS_SOLD;

use super::golds::{Golds, golds};
use super::personal_best::STEP_SOUND;
use super::practice::Step;
use super::practice_page::Ride;
use super::{CHOOSE_SOUND, Menu};
use crate::keys;
use crate::medals::{Goals, Medal};

/// A circuit's page, as the practice counts them, and a car.
pub(super) type Place = (usize, usize);

#[derive(Clone, Debug, Default)]
pub(super) struct MedalsPage {
    /// Whether it is in the place of the practice's page.
    pub(super) shows: bool,
    /// Where the frame is.
    pub(super) at: Place,
    /// What the practice's page had, for the way back.
    from: (usize, Ride),
    /// Whether the place driven from here had its gold before, and whether that was won just now.
    had_gold: bool,
    pub(super) just_won: bool,
}

impl Menu {
    /// How many circuits there are, with the Arena.
    pub(super) fn medal_rows(&self) -> usize {
        self.assets.menu.texts.hall_of_fame.circuit_order.len() + 1
    }

    fn medal_cars(&self) -> usize {
        self.assets.menu.texts.hall_of_fame.cars.len()
    }

    /// The best lap at a place, and the times there.
    pub(super) fn medal_lap(&self, (page, car): Place) -> (Option<[u32; 3]>, Goals) {
        let circuit = self.page_circuit(page);
        let lap = self.practice.best.lap(circuit, AS_SOLD + car);
        (lap, Goals::of(circuit, car, 0, 0))
    }

    pub(super) fn medal_at(&self, place: Place) -> Option<Medal> {
        let (lap, goals) = self.medal_lap(place);
        goals.won(lap?)
    }

    /// How the golds stand with all cars; the nearest one's place, and what is missing there.
    pub(super) fn all_golds(&self) -> (Golds, Option<(Place, Option<u32>)>) {
        let cars = self.medal_cars();
        let place = |at: usize| (at / cars, at % cars);
        let all = (0..self.medal_rows() * cars).map(|at| self.medal_lap(place(at)));
        let golds = golds(all);
        let nearest = golds.nearest.map(|(at, missing)| (place(at), missing));
        (golds, nearest)
    }

    /// M on the practice's page: the frame is on what that shows, and for the player's own car on the
    /// same one as it is sold.
    pub(super) fn open_medals(&mut self) -> Step {
        let (page, ride) = (self.practice.page, self.practice.ride);
        self.practice.medals = MedalsPage {
            shows: true,
            at: (page, self.practice_car().0),
            from: (page, ride),
            ..MedalsPage::default()
        };
        self.sound(STEP_SOUND);
        self.show_practice_page();
        Step::Choose
    }

    /// A key on the page.
    pub(super) fn medals_choose(&mut self) -> Step {
        let (rows, cars) = (self.medal_rows(), self.medal_cars());
        let (page, car) = self.practice.medals.at;
        let to = match self.keys.take() {
            keys::UP | keys::PAD_UP => ((page + rows - 1) % rows, car),
            keys::DOWN | keys::PAD_DOWN => ((page + 1) % rows, car),
            keys::LEFT | keys::PAD_LEFT => (page, (car + cars - 1) % cars),
            keys::RIGHT | keys::PAD_RIGHT => (page, (car + 1) % cars),
            keys::N => match self.all_golds().1 {
                Some((nearest, _)) if nearest != (page, car) => nearest,
                _ => return Step::Choose,
            },
            keys::T => match self.todays_place(Some((page, car))) {
                Some(todays) => todays,
                None => return Step::Choose,
            },
            keys::ENTER | keys::SPACE | 0x9C => {
                self.practice.medals.had_gold = self.medal_at((page, car)) == Some(Medal::Gold);
                (self.practice.page, self.practice.ride) = (page, Ride::AsSold(car));
                self.sound(CHOOSE_SOUND);
                return Step::ToBlack {
                    k: self.fade_from_here(),
                };
            }
            keys::ESCAPE => {
                self.practice.medals.shows = false;
                (self.practice.page, self.practice.ride) = self.practice.medals.from;
                self.sound(STEP_SOUND);
                self.show_practice_page();
                self.keys.end_escape();
                return Step::Choose;
            }
            _ => return Step::Choose,
        };
        self.practice.medals.at = to;
        self.practice.medals.just_won = false;
        self.sound(STEP_SOUND);
        let mut screen = std::mem::take(&mut self.screen);
        self.draw_medals_page(&mut screen);
        self.screen = screen;
        self.shown = self.screen.clone();
        Step::Choose
    }

    /// Back from the practice of a place: when that has won its gold the frame goes to the nearest
    /// one still missing, so that Enter drives it.
    pub(super) fn after_medal_drive(&mut self) {
        let medals = &self.practice.medals;
        let (at, had_gold) = (medals.at, medals.had_gold);
        let won = !had_gold && self.medal_at(at) == Some(Medal::Gold);
        self.practice.medals.just_won = won;
        if let (true, Some((nearest, _))) = (won, self.all_golds().1) {
            self.practice.medals.at = nearest;
        }
    }
}
