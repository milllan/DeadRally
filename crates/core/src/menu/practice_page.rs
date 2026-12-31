//! What DeadRally's practice page (docs/design/2026-12-28-practice-design.md) has beside the
//! circuit's snapshot: on its left the car, the player's own or one of the six as it is sold, which
//! Up and Down choose; on its right the best practice lap on the circuit with that car and the last
//! ones of this start; and under all three the medal that lap is worth and the times for each
//! ([`crate::medals`]).

use std::collections::{BTreeMap, VecDeque};

use deadrally_gamedata::practice::AS_SOLD;

use super::Menu;
use super::personal_best::{Arrow, crop, time_text};
use crate::canvas::{Canvas, at};
use crate::medals::{Goals, Medal};

/// The two boxes' columns and their headings' line.
const CAR_COLUMN: (usize, usize) = (40, 160);
pub(super) const LAPS_COLUMN: (usize, usize) = (440, 160);
pub(super) const HEADINGS_Y: usize = 176;
/// The car as in the shop's box, its name's strip over its picture (96 x 16 and 96 x 64); right of
/// it, as beside the snapshot, a strip with the arrows, up over down.
const CAR: (usize, usize) = (64, 203);
const CAR_WIDTH: usize = 96;
const NAME_LINES: usize = 16;
/// The strip's grid over the arrows and under them, from the snapshot's arrows' own first and last
/// lines; and the arrows' buttons in the licence's (`FACEARR1`).
const GRID_LINES: usize = 24;
const BUTTON: (usize, usize) = (26, 16);
/// The laps' lines: the best's, the last ones' first and how far they are apart; from the column's
/// left the words, the times' right edge and the mark of the best of them.
const BEST_Y: usize = 203;
const LAST_Y: usize = 223;
const LAP_STEP: usize = 15;
const WORDS: usize = 12;
const TIMES_RIGHT: usize = 136;
const MARK: usize = 142;
/// The medals' headings' line, their columns and widths, and what is under them: the player's own as
/// wide as the table's cars, the three times over its times.
const MEDALS_Y: usize = 302;
const MEDALS: [(usize, usize); 4] = [(40, 132), (186, 135), (327, 135), (468, 136)];
const UNDER: usize = 26;
/// How many laps show.
const LAST_LAPS: usize = 5;

/// The car a practice is driven in: the player's own with its upgrades, or one as it is sold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Ride {
    #[default]
    Own,
    AsSold(usize),
}

impl Ride {
    /// The next one down, or up: the player's own if they have one, then the six by their price,
    /// and round again.
    fn step(self, down: bool, owns: bool) -> Ride {
        let own = usize::from(owns);
        let count = AS_SOLD + own;
        let place = match self {
            Ride::Own => 0,
            Ride::AsSold(car) => car + own,
        };
        let place = (place + if down { 1 } else { count - 1 }) % count;
        place.checked_sub(own).map_or(Ride::Own, Ride::AsSold)
    }
}

/// The last laps of this start by circuit and car as [`PracticeBest`] counts them, the last first.
///
/// [`PracticeBest`]: deadrally_gamedata::practice::PracticeBest
#[derive(Clone, Debug, Default)]
pub(super) struct LastLaps(BTreeMap<(usize, usize), VecDeque<[u32; 3]>>);

impl LastLaps {
    pub(super) fn add(&mut self, circuit: usize, car: usize, time: [u32; 3]) {
        let laps = self.0.entry((circuit, car)).or_default();
        laps.push_front(time);
        laps.truncate(LAST_LAPS);
    }

    /// The laps, and whether each is the best of them; of two as good the one driven first.
    fn of(&self, circuit: usize, car: usize) -> impl Iterator<Item = ([u32; 3], bool)> {
        let laps = self.0.get(&(circuit, car)).into_iter().flatten().copied();
        let first_best = |&(at, lap): &(usize, [u32; 3])| (lap, std::cmp::Reverse(at));
        let best = laps.clone().enumerate().min_by_key(first_best);
        laps.enumerate()
            .map(move |(at, lap)| (lap, best.is_some_and(|best| best.0 == at)))
    }
}

impl Menu {
    /// The player's own car.
    pub(super) fn player_car(&self) -> usize {
        self.campaign.player().car.clamp(0, 5) as usize
    }

    /// Which car the page has, and whether it is the player's own. Without a game they have none, and
    /// the first car as it is sold is in its place.
    pub(super) fn practice_car(&self) -> (usize, bool) {
        match self.practice.ride {
            Ride::Own if !self.campaign.started => (0, false),
            Ride::Own => (self.player_car(), true),
            Ride::AsSold(car) => (car, false),
        }
    }

    /// The car as the practice's laps are kept by.
    pub(super) fn practice_laps_car(&self) -> usize {
        match self.practice_car() {
            (car, true) => car,
            (car, false) => AS_SOLD + car,
        }
    }

    /// Up and Down on the page: another car.
    pub(super) fn step_ride(&mut self, down: bool) {
        let owns = self.campaign.started;
        self.practice.ride = self.practice.ride.step(down, owns);
    }

    /// The medals' times on `circuit` with the page's car, the player's own as it is upgraded now.
    pub(super) fn practice_goals(&self, circuit: usize) -> Goals {
        let (car, own) = self.practice_car();
        let player = self.campaign.player();
        let [engine, tires] = if own {
            [player.engine, player.tires]
        } else {
            [0, 0]
        };
        Goals::of(circuit, car, engine, tires)
    }

    /// The medal of the best lap on `circuit`, and the times for all three.
    fn draw_medals(&self, canvas: &mut Canvas, circuit: usize) {
        let goals = self.practice_goals(circuit);
        let best = self.practice.best.lap(circuit, self.practice_laps_car());
        let own = best.and_then(|lap| goals.won(lap));
        let own = own.map_or("NONE", Medal::name).as_bytes().to_vec();
        let mut columns = vec![(b"YOUR MEDAL:".to_vec(), own)];
        columns.extend(Medal::ALL.map(|medal| {
            let heading = format!("{}:", medal.name()).into_bytes();
            (heading, time_text(Some(goals.time(medal))))
        }));
        let places = MEDALS.into_iter().zip(columns);
        let (headings, under): (Vec<_>, Vec<_>) = places
            .map(|((x, width), (heading, under))| ((x, width, heading), (x + width / 2, under)))
            .unzip();
        self.draw_headings(canvas, &headings, MEDALS_Y);
        let medium = &self.graphics.medium;
        for (middle, text) in under {
            let pen = middle - medium.width(&text) / 2;
            medium.draw(canvas, &text, at(pen, MEDALS_Y + UNDER));
        }
    }

    /// The page's boxes beside the snapshot of `circuit`, and the medals under them.
    pub(super) fn draw_practice_boxes(&self, canvas: &mut Canvas, circuit: usize) {
        let (car, own) = self.practice_car();
        let heading = if own {
            &b"YOUR CAR:"[..]
        } else {
            b"CAR AS SOLD:"
        };
        self.draw_page_car(canvas, heading, car);
        self.draw_medals(canvas, circuit);
        self.draw_today(canvas, circuit);

        let (x, width) = LAPS_COLUMN;
        self.draw_heading(canvas, b"PRACTICE LAPS:", (x, HEADINGS_Y, width));
        let medium = &self.graphics.medium;
        let mut row = |word: &[u8], y: usize, time: Option<[u32; 3]>, marked: bool| {
            medium.draw(canvas, word, at(x + WORDS, y));
            let text = time_text(time);
            let pen = (x + TIMES_RIGHT).saturating_sub(medium.width(&text));
            medium.draw(canvas, &text, at(pen, y));
            if marked {
                medium.draw(canvas, b"<", at(x + MARK, y));
            }
        };
        let kept = self.practice_laps_car();
        row(
            b"BEST",
            BEST_Y,
            self.practice.best.lap(circuit, kept),
            false,
        );
        for (place, (lap, best)) in self.practice.last.of(circuit, kept).enumerate() {
            let word = if place == 0 { &b"LAST"[..] } else { b"" };
            row(word, LAST_Y + LAP_STEP * place, Some(lap), best);
        }
    }

    /// The box left of the snapshot with `car` in it, the arrows beside it.
    pub(super) fn draw_page_car(&self, canvas: &mut Canvas, heading: &[u8], car: usize) {
        let (x, width) = CAR_COLUMN;
        self.draw_heading(canvas, heading, (x, HEADINGS_Y, width));
        let menu = &self.assets.menu;
        let (x, y) = CAR;
        canvas.draw(&menu.car_names[car], at(x, y), false);
        canvas.draw(&menu.side_cars[car], at(x, y + NAME_LINES), false);
        self.draw_car_arrows(canvas, None);
    }

    /// The strip beside the car, the arrow `lit` lit.
    pub(super) fn draw_car_arrows(&self, canvas: &mut Canvas, lit: Option<Arrow>) {
        let menu = &self.assets.menu;
        let beside = &menu.arrows[0];
        let (width, height) = (beside.width as usize, beside.height as usize);
        let button = |frame: usize, arrow: Arrow| {
            let frame = frame + if lit == Some(arrow) { 2 } else { 0 };
            let (from, lines) = BUTTON;
            crop(&menu.face_arrows[frame], from, 0, width, lines)
        };
        let parts = [
            crop(beside, 0, 0, width, GRID_LINES),
            button(0, Arrow::Up),
            button(1, Arrow::Down),
            crop(beside, 0, height - GRID_LINES, width, GRID_LINES),
        ];
        let mut y = CAR.1;
        for part in &parts {
            canvas.draw(part, at(CAR.0 + CAR_WIDTH, y), false);
            y += part.height as usize;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first car of the page is the player's own, whichever way they come round.
    #[test]
    fn up_and_down_go_through_all_seven_cars() {
        let mut ride = Ride::default();
        let mut down = Vec::new();
        for _ in 0..7 {
            ride = ride.step(true, true);
            down.push(ride);
        }
        let sold: Vec<_> = (0..6).map(Ride::AsSold).chain([Ride::Own]).collect();
        assert_eq!(down, sold);
        assert_eq!(Ride::Own.step(false, true), Ride::AsSold(5));
        assert_eq!(Ride::AsSold(0).step(false, true), Ride::Own);
    }

    /// Without a game there are the six, and the place of the player's own is the first's: every key
    /// shows another car.
    #[test]
    fn without_a_game_there_are_the_six_as_sold() {
        assert_eq!(Ride::Own.step(true, false), Ride::AsSold(1));
        assert_eq!(Ride::Own.step(false, false), Ride::AsSold(5));
        assert_eq!(Ride::AsSold(5).step(true, false), Ride::AsSold(0));
        assert_eq!(Ride::AsSold(0).step(false, false), Ride::AsSold(5));
    }

    /// The five last laps of a circuit with a car, no other's among them, and one of them marked:
    /// a sixth lap takes the place of the first, though that was the best.
    #[test]
    fn the_last_five_laps_show_with_the_best_of_them_marked() {
        let mut laps = LastLaps::default();
        let shown = |laps: &LastLaps, car| laps.of(3, car).collect::<Vec<_>>();
        for hundredths in [10, 40, 30, 30, 50] {
            laps.add(3, 1, [0, 24, hundredths]);
        }
        laps.add(3, AS_SOLD + 1, [1, 2, 3]);
        laps.add(4, 1, [0, 9, 9]);
        let lap = |hundredths, best| ([0, 24, hundredths], best);
        let five = [50, 30, 30, 40, 10].map(|hundredths| lap(hundredths, hundredths == 10));
        assert_eq!(shown(&laps, 1), five);
        laps.add(3, 1, [0, 24, 60]);
        let five = [
            (60, false),
            (50, false),
            (30, false),
            (30, true),
            (40, false),
        ];
        assert_eq!(shown(&laps, 1), five.map(|(lap_, best)| lap(lap_, best)));
        assert_eq!(shown(&laps, AS_SOLD + 1), [([1, 2, 3], true)]);
        assert_eq!(shown(&laps, 2), []);
    }
}
