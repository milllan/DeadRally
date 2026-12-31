//! The HD race's status bar: what the original's shows ([`Shown`]), in the same places and
//! colours, drawn at this size. The boards are drawn once, with the bars full and with them
//! empty; of what changes only the part it is in is put together again.

use std::ops::Range;

use super::super::hud::{Board, Instruments, Shown, UnderTurbo};
use super::super::intro::HUD;
use super::SCALE;
use super::blank::{self, BOARD, BOARDS, CAR, LIT, NAMED, TIME, TURBO, WEAPONS, ramp};
use super::contract;
use super::dial::Dial;
use super::figures::{cross, damage, flag, lap, medal, mines, red_frame, time};
use super::letters::{Letters, at};
use super::picture::Picture;
use super::shapes::enlarged;

const WIDTH: usize = HUD * SCALE;
/// The rows of an opponent's strip.
const STRIP: usize = 9;

/// What moves on the bars between two ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Moving {
    pub(super) speed: f32,
    pub(super) turbo: f32,
    pub(super) weapons: f32,
}

impl Moving {
    pub(super) fn of(shown: &Instruments) -> Moving {
        let weapons = match shown.under_turbo {
            UnderTurbo::Weapons { left, .. } => left as f32,
            UnderTurbo::Time(_) => 0.0,
        };
        Moving {
            speed: shown.speed as f32,
            turbo: shown.turbo as f32,
            weapons,
        }
    }
}

/// Columns and rows of the bar.
type Part = (Range<usize>, Range<usize>);

/// The original's columns and rows `left` to `right` and `top` to `bottom`, in the bar's pixels.
fn part([left, top, right, bottom]: [usize; 4]) -> Part {
    (left * SCALE..right * SCALE, top * SCALE..bottom * SCALE)
}

#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    /// The boards with the bars full and the opponents' strips free, and the other way.
    full: Picture,
    empty: Picture,
    dial: Dial,
    /// The bar as it is, and what it shows.
    picture: Picture,
    shown: Shown,
    moving: Moving,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct StatusBar {
    /// The car's six pictures: the original's enlarged, or the player's own.
    cars: Vec<Picture>,
    /// The brightest entry of "DAMAGE" under it: red, or for two of the cars the driver's colour.
    lit: f32,
    drawn: Option<Box<Drawn>>,
    /// The rows changed so far while it is drawn.
    changed: Vec<Range<usize>>,
}

impl StatusBar {
    /// Takes the original's pictures of the car, and what shows in their place if the player has
    /// something.
    pub(super) fn set_cars(&mut self, pictures: &[u8], own: Option<Vec<Picture>>) {
        self.cars = own.unwrap_or_else(|| {
            let cars = pictures.chunks(CAR.0 * CAR.1).map(blank::car_alone);
            cars.map(|car| enlarged(&car, CAR.0)).collect()
        });
        self.lit = f32::from(pictures[LIT.1 * CAR.0 + LIT.0]);
    }

    /// The status bar showing `shown`, its bars as `moving` has them; and the rows that have
    /// changed since it was last drawn.
    pub(super) fn draw(
        &mut self,
        letters: &mut Letters,
        shown: &Shown,
        moving: Moving,
    ) -> (&Picture, Vec<Range<usize>>) {
        let known = self.drawn.take();
        let fresh = known.is_none();
        let mut drawn = known.unwrap_or_else(|| {
            let mut full = blank::full(letters, shown, self.lit);
            let empty = blank::empty(letters, shown, &full);
            let dial = Dial::new(&mut full, ramp(shown.boards[0].slot));
            Box::new(Drawn {
                picture: full.clone(),
                full,
                empty,
                dial,
                shown: shown.clone(),
                moving,
            })
        });
        if fresh || drawn.moving != moving || drawn.shown != *shown {
            self.bars(letters, &mut drawn, shown, moving, fresh);
            // The knockout has fewer laps once somebody is wrecked, which all boards say.
            let whole = fresh || drawn.shown.laps != shown.laps;
            self.player(letters, &mut drawn, shown, whole);
            for index in 1..shown.boards.len() {
                self.opponent(letters, &mut drawn, shown, index, whole);
            }
            drawn.moving = moving;
            drawn.shown.clone_from(shown);
        }
        let changed = std::mem::take(&mut self.changed);
        (&self.drawn.insert(drawn).picture, changed)
    }

    /// The gauge, the bars, and the mines or the time.
    fn bars(
        &mut self,
        letters: &mut Letters,
        drawn: &mut Drawn,
        shown: &Shown,
        moving: Moving,
        fresh: bool,
    ) {
        let was = drawn.moving;
        if fresh || was.speed != moving.speed {
            let from = if fresh { 0.0 } else { was.speed };
            drawn.dial.show(&mut drawn.picture, from, moving.speed);
            self.changed.push(Dial::ROWS);
        }
        if fresh || was.turbo != moving.turbo {
            self.bar(drawn, (TURBO, 6), moving.turbo);
        }
        let (now, then) = (&shown.instruments, &drawn.shown.instruments);
        if fresh || now.under_turbo != then.under_turbo || was.weapons != moving.weapons {
            self.restore(drawn, part([0, 41, HUD, 50]));
            match now.under_turbo {
                UnderTurbo::Weapons { mines: count, .. } => {
                    self.bar(drawn, (WEAPONS, 3), moving.weapons);
                    mines(&mut drawn.picture, count, 41);
                }
                UnderTurbo::Time(shown) => time(&mut drawn.picture, letters, shown, TIME),
            }
        }
    }

    /// A bar from row `row` lit up to `columns` of the original's.
    fn bar(&mut self, drawn: &mut Drawn, (row, rows): (usize, usize), columns: f32) {
        let end = (((4.0 + columns) * SCALE as f32).round() as usize).min(WIDTH);
        let rows = row * SCALE..(row + rows) * SCALE;
        drawn.picture.take_from(&drawn.full, (0..end, rows.clone()));
        drawn
            .picture
            .take_from(&drawn.empty, (end..WIDTH, rows.clone()));
        self.changed.push(rows);
    }

    /// `part` as it is without what changes.
    fn restore(&mut self, drawn: &mut Drawn, part: Part) {
        self.changed.push(part.1.clone());
        drawn.picture.take_from(&drawn.full, part);
    }

    /// The player's board under the bars.
    fn player(&mut self, letters: &mut Letters, drawn: &mut Drawn, shown: &Shown, fresh: bool) {
        let (now, then) = (&shown.boards[0], drawn.shown.boards[0].clone());
        let car = fresh || shown.car != drawn.shown.car;
        if !car && *now == then {
            return;
        }
        if car {
            // Beside and over its name, which stays.
            for [left, top, right, bottom] in [[4, 3, 60, NAMED.1], [NAMED.0, NAMED.1, 60, 19]] {
                if let Some(car) = self.cars.get(shown.car) {
                    let (from, size) = ((left, top), (right - left, bottom - top));
                    let part = [from, size].map(|(x, y)| (x * SCALE, y * SCALE));
                    let place = at(left as i32, 50 + top as i32);
                    drawn.full.paint_part((car, part[0], part[1]), place);
                }
            }
        }
        // The flag and the cross lie across all of it.
        let whole = car || *now != then && (crossed(now) || crossed(&then));
        if whole {
            self.restore(drawn, part([0, 50, HUD, BOARDS]));
        }
        if now.finished {
            flag(&mut drawn.picture, (4.0, 78.0));
        }
        if whole || now.lap != then.lap {
            // Without "of" after it, in the middle under "LAP:".
            let (column, end) = if shown.laps.is_some() {
                (2, 14)
            } else {
                (13, 28)
            };
            if !whole {
                self.restore(drawn, part([0, 89, end, 101]));
            }
            lap(&mut drawn.picture, letters, now.lap, column, 90);
        }
        if whole && let Some(laps) = shown.laps {
            lap(&mut drawn.picture, letters, laps, 21, 90);
        }
        // Only a race has places.
        if shown.laps.is_some() && (whole || now.medal != then.medal) {
            if !whole {
                self.restore(drawn, part([31, 72, HUD, BOARDS]));
            }
            medal(&mut drawn.picture, letters, now.medal, true, at(32, 72));
        }
        let per_cent = shown.instruments.damage;
        if whole || per_cent != drawn.shown.instruments.damage {
            if !whole {
                self.restore(drawn, part([0, 70, 31, 82]));
            }
            damage(&mut drawn.picture, letters, per_cent, 22, 71);
        }
        if now.crossed() {
            cross(&mut drawn.picture, 72.0);
        }
        if now.danger {
            red_frame(&mut drawn.picture, 72.0);
        }
    }

    fn opponent(
        &mut self,
        letters: &mut Letters,
        drawn: &mut Drawn,
        shown: &Shown,
        index: usize,
        fresh: bool,
    ) {
        let (now, then) = (&shown.boards[index], drawn.shown.boards[index].clone());
        let top = BOARDS + BOARD * (index - 1);
        if !fresh && *now == then {
            return;
        }
        let whole = fresh || crossed(now) || crossed(&then);
        if whole {
            self.restore(drawn, part([0, top, HUD, top + BOARD]));
        }
        let covered = shown.covered[index];
        if whole || covered != drawn.shown.covered[index] {
            let free = HUD - usize::try_from(covered).unwrap_or(0).min(HUD);
            self.restore(drawn, part([0, top, HUD, top + STRIP]));
            let rest = part([free, top, HUD, top + STRIP]);
            drawn.picture.take_from(&drawn.empty, rest);
        }
        let row = top as i32;
        if now.finished {
            flag(&mut drawn.picture, (4.0, top as f32 + 6.0));
        }
        if whole || now.lap != then.lap {
            if !whole {
                self.restore(drawn, part([0, top + 17, 14, top + 29]));
            }
            lap(&mut drawn.picture, letters, now.lap, 4, row + 18);
        }
        if whole && let Some(laps) = shown.laps {
            lap(&mut drawn.picture, letters, laps, 26, row + 18);
        }
        if whole || now.medal != then.medal {
            if !whole {
                self.restore(drawn, part([40, top + STRIP, HUD, top + BOARD]));
            }
            medal(
                &mut drawn.picture,
                letters,
                now.medal,
                false,
                at(40, row + 8),
            );
            if now.hunted && now.damage_bar > 0 {
                contract::draw(&mut drawn.picture, top, false);
            }
        }
        if now.crossed() {
            cross(&mut drawn.picture, top as f32);
            if now.hunted {
                contract::draw(&mut drawn.picture, top, true);
            }
        }
        if now.danger {
            red_frame(&mut drawn.picture, top as f32);
        }
    }
}

/// Whether a board has something across all of it: the finish's flag, the wreck's cross or the
/// frame of who is about to be out.
fn crossed(board: &Board) -> bool {
    board.finished || board.crossed() || board.danger
}

#[cfg(test)]
mod tests {
    use super::super::HEIGHT;
    use super::super::tests::{alone, shown};
    use super::*;

    /// The bar as `shown` has it, drawn at once.
    fn at_once(shown: &Shown) -> Picture {
        let mut bar = StatusBar::default();
        let moving = Moving::of(&shown.instruments);
        let (picture, changed) = bar.draw(&mut Letters::default(), shown, moving);
        assert!(!changed.is_empty());
        picture.clone()
    }

    /// Whatever changes, and in whatever order, the bar shows what one drawn at once does, and
    /// tells of every row that is not as it was: an old number left under a new one, or a cross
    /// that stays, would tell the player something else than the original's bar.
    #[test]
    fn a_changed_bar_is_the_whole_bar_drawn_at_once() {
        let mut seed = 5u32;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(214_013).wrapping_add(2_531_011);
            (seed >> 16) % below
        };
        let mut bar = StatusBar::default();
        let mut letters = Letters::default();
        let mut now = shown();
        now.boards[2].hunted = true;
        let mut before = at_once(&now);
        for step in 0..60 {
            match next(7) {
                0 => now.instruments.speed = next(163) as usize,
                1 => now.instruments.turbo = i64::from(next(58)),
                2 => {
                    now.instruments.under_turbo = UnderTurbo::Weapons {
                        left: i64::from(next(56)),
                        mines: next(9) as i32,
                    };
                }
                3 => {
                    now.instruments.damage = [0, 7, 38, 99, 100][next(5) as usize];
                    let left = (100 - now.instruments.damage) << 10;
                    now.boards[0].damage_bar = left;
                    now.car = 5 - (left as usize).div_ceil(20_480);
                }
                4 => {
                    let board = next(3) as usize + 1;
                    let damage = next(4) as i32 * 33 + 1;
                    now.boards[board].damage_bar = (100 - damage) << 10;
                    now.covered[board] = i64::from(damage) * 64 / 100;
                }
                5 => now.boards[next(4) as usize].medal = next(22) as usize,
                _ => {
                    let board = &mut now.boards[next(4) as usize];
                    board.lap = next(4) as i32 + 1;
                    board.finished = !board.finished;
                }
            }
            let moving = Moving::of(&now.instruments);
            let (picture, changed) = bar.draw(&mut letters, &now, moving);
            let whole = at_once(&now);
            let places = (0..HEIGHT * WIDTH).map(|at| ((at % WIDTH) as u16, (at / WIDTH) as u16));
            let wrong = places
                .into_iter()
                .find(|&at| picture.pixel(at) != whole.pixel(at));
            assert_eq!(wrong, None, "step {step}: {now:?}");
            if step > 0 {
                for y in 0..HEIGHT {
                    let row = |picture: &Picture| -> Vec<_> {
                        let pixels = (0..WIDTH as u16).map(|x| picture.pixel((x, y as u16)));
                        pixels.collect()
                    };
                    let told = changed.iter().any(|rows| rows.contains(&y));
                    assert!(told || row(&whole) == row(&before), "step {step} row {y}");
                }
            }
            before = whole;
        }
    }

    /// "DAMAGE" is red for four of the cars and in the driver's colour for the other two, as in
    /// the original's pictures of them, which are all that tells the one from the other.
    #[test]
    fn the_damage_s_label_has_the_colour_of_the_original_s() {
        for (slot, red) in (0..4).flat_map(|slot| [(slot, true), (slot, false)]) {
            let first = if red { 72 } else { 15 + 10 * slot as u8 };
            let mut pictures = vec![4; 6 * CAR.0 * CAR.1];
            pictures[LIT.1 * CAR.0 + LIT.0] = first + if red { 4 } else { 5 };
            let mut bar = StatusBar::default();
            bar.set_cars(&pictures, None);
            let mut now = shown();
            now.boards[0].slot = slot;
            let moving = Moving::of(&now.instruments);
            let picture = bar.draw(&mut Letters::default(), &now, moving).0;
            let (columns, rows) = part([3, 66, 34, 71]);
            let places = rows.flat_map(|y| columns.clone().map(move |x| (x as u16, y as u16)));
            let entries = places.map(|at| picture.pixel(at).0);
            // The rest is the board's greys.
            let coloured: Vec<u8> = entries.filter(|&entry| entry > 14).collect();
            assert!(coloured.len() > 500, "{slot} {red}: {}", coloured.len());
            let ramp = first..first + 10;
            assert!(coloured.iter().all(|entry| ramp.contains(entry)), "{slot}");
        }
    }

    /// Two states a player must tell apart look different, and where the original shows the
    /// one: the numbers 0 to 100, all four places, laps of one digit and two.
    #[test]
    fn every_number_place_and_lap_shows_and_is_its_own() {
        let part = |now: &Shown, area: [usize; 4]| -> Vec<_> {
            let picture = at_once(now);
            let (columns, rows) = super::part(area);
            let places = rows.flat_map(|y| columns.clone().map(move |x| (x as u16, y as u16)));
            places.map(|at| picture.pixel(at)).collect()
        };
        let differ = |mut parts: Vec<Vec<_>>| {
            let count = parts.len();
            parts.sort();
            parts.dedup();
            assert_eq!(parts.len(), count);
        };
        let mut now = shown();
        differ(
            [0, 1, 6, 8, 9, 10, 11, 38, 83, 99, 100]
                .map(|damage| {
                    now.instruments.damage = damage;
                    part(&now, [0, 70, 31, 82])
                })
                .to_vec(),
        );
        for (own, area) in [(0, [31, 72, 64, 104]), (1, [40, 113, 64, 136])] {
            differ(
                (0..22)
                    .map(|medal| {
                        now.boards[own].medal = medal;
                        part(&now, area)
                    })
                    .collect(),
            );
        }
        differ(
            [1, 2, 9, 10, 12, 99]
                .map(|lap| {
                    now.boards[0].lap = lap;
                    part(&now, [0, 89, 14, 101])
                })
                .to_vec(),
        );
    }

    /// A practice race has nobody else in it, no places and no last lap: its bar must not show a
    /// place, "of", or another driver's board, and the lap and the time as they change.
    #[test]
    fn a_practice_s_bar_shows_its_lap_and_time_and_nobody_else() {
        let mut bar = StatusBar::default();
        let mut letters = Letters::default();
        let mut now = alone();
        for (lap, time) in [(1, 0), (1, 71), (2, 3), (9, 5), (10, 5), (99, 41), (1, 0)] {
            now.boards[0].lap = lap;
            now.instruments.under_turbo = UnderTurbo::Time([0, time, 7]);
            let moving = Moving::of(&now.instruments);
            let picture = bar.draw(&mut letters, &now, moving).0;
            assert!(*picture == at_once(&now), "lap {lap}, {time}");
        }
        let of_race = |change: fn(&mut Shown)| {
            let mut race = alone();
            race.laps = Some(4);
            change(&mut race);
            at_once(&race)
        };
        let area = |picture: &Picture, area: [usize; 4]| -> Vec<_> {
            let (columns, rows) = part(area);
            let places = rows.flat_map(|y| columns.clone().map(move |x| (x as u16, y as u16)));
            places.map(|at| picture.pixel(at)).collect()
        };
        let practice = at_once(&alone());
        // Whatever the race's place is, the practice has it not.
        for change in [
            |race: &mut Shown| race.boards[0].medal = 0,
            |race: &mut Shown| {
                race.boards[0].medal = 7;
            },
        ] {
            let race = of_race(change);
            for place in [[34, 74, 60, 100], [11, 94, 22, 101], [2, 106, 62, 198]] {
                assert_ne!(area(&practice, place), area(&race, place), "{place:?}");
            }
        }
        // Under the player's board is one panel: each of its rows is of one colour all along.
        for y in 110 * SCALE..190 * SCALE {
            let row = (8 * SCALE..56 * SCALE).map(|x| practice.pixel((x as u16, y as u16)).0);
            let entries: std::collections::BTreeSet<u8> = row.collect();
            assert!(entries.len() <= 2, "row {y}: {entries:?}");
        }
    }

    /// The Arena's race has two cars: the boards of the other places are dark and no more.
    #[test]
    fn the_boards_of_places_without_a_car_are_dark() {
        let mut now = shown();
        now.boards.truncate(2);
        now.covered.truncate(2);
        let picture = at_once(&now);
        for y in 136 * SCALE..HEIGHT {
            for x in 0..WIDTH {
                // Mostly black, an entry that every track has so.
                let (under, _) = picture.pixel((x as u16, y as u16));
                assert_eq!(under, 4, "({x}, {y})");
            }
        }
    }
}
