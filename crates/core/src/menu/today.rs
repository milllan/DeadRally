//! Today's drive (docs/design/2026-12-31-today-design.md): the one medal the practice offers for the
//! day ([`crate::medals::today`]), on the practice's page and marked on the one with all medals,
//! where T goes to it. It is chosen as the practice opens and stays until another day; once won, the
//! pages say that and no more. The host tells the day and keeps the drive.

use deadrally_gamedata::practice::AS_SOLD;
use deadrally_gamedata::today::TodaysDrive;

use super::Menu;
use super::medals_page::Place;
use super::personal_best::{STEP_SOUND, time_text};
use super::practice::Step;
use super::practice_page::Ride;
use crate::canvas::{Canvas, at};
use crate::medals::Medal;
use crate::medals::today::drive_for;

/// On the practice's page: the box left of the title, and the line under it with the columns and rows
/// it has.
const BOX: (usize, usize, usize) = (40, 90, 186);
const LINE: (usize, usize) = (42, 114);
const LINE_SIZE: (usize, usize) = (260, 14);
/// The mark on a plate: how far its lines go to each side of the middle, dark and in them light.
const MARK: [usize; 10] = [1, 2, 3, 4, 5, 5, 4, 3, 2, 1];
const EDGE: u8 = 1;
const SHINE: u8 = 15;

#[derive(Clone, Debug, Default)]
pub(super) struct Today {
    /// The host's number for the day; none while it has told none, and then there is no drive.
    day: Option<u32>,
    drive: Option<TodaysDrive>,
    /// Whether the host should write it.
    changed: bool,
}

/// The day's drive as the pages have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ForToday {
    pub(super) place: Place,
    pub(super) medal: Medal,
    pub(super) done: bool,
}

impl Menu {
    pub(crate) fn set_today(&mut self, day: Option<u32>) {
        self.practice.today.day = day;
    }

    pub(crate) fn set_todays_drive(&mut self, drive: Option<TodaysDrive>) {
        self.practice.today.drive = drive;
    }

    /// The day's drive as its file, when it has been chosen since the last call.
    pub(crate) fn take_todays_drive(&mut self) -> Option<Vec<u8>> {
        let today = &mut self.practice.today;
        let drive = today.drive.filter(|_| std::mem::take(&mut today.changed));
        drive.map(TodaysDrive::to_bytes)
    }

    /// As the practice opens: a drive for the day, if that has none yet.
    pub(super) fn choose_todays_drive(&mut self) {
        let Some(day) = self.practice.today.day else {
            return;
        };
        let before = self.practice.today.drive;
        if before.is_some_and(|drive| drive.day == day) {
            return;
        }
        let best = &self.practice.best;
        let lap = |circuit: usize, car: usize| best.lap(circuit, AS_SOLD + car);
        let drive = drive_for(day, lap, before.map(|drive| (drive.circuit, drive.car)));
        if let Some(drive) = drive {
            self.practice.today.drive = Some(TodaysDrive {
                day,
                circuit: drive.circuit,
                car: drive.car,
                medal: drive.medal.place(),
            });
            self.practice.today.changed = true;
        }
    }

    /// The day's drive, and whether its medal is won; none without a day, or with every gold won.
    pub(super) fn for_today(&self) -> Option<ForToday> {
        self.practice.today.day?;
        let drive = self.practice.today.drive?;
        self.all_golds().1?;
        let page = (0..self.medal_rows()).find(|&page| self.page_circuit(page) == drive.circuit)?;
        let (place, medal) = ((page, drive.car), Medal::ALL[drive.medal]);
        Some(ForToday {
            place,
            medal,
            done: self.medal_at(place) >= Some(medal),
        })
    }

    /// The place T goes to from `place`: the day's, if it is another and still to be won.
    pub(super) fn todays_place(&self, place: Option<Place>) -> Option<Place> {
        let today = self.for_today().filter(|today| !today.done)?;
        (place != Some(today.place)).then_some(today.place)
    }

    /// The place on the practice's page, if its car is one as it is sold.
    fn practice_place(&self) -> Option<Place> {
        let (car, own) = self.practice_car();
        (!own).then_some((self.practice.page, car))
    }

    /// T on the practice's page.
    pub(super) fn go_to_todays_drive(&mut self) -> Step {
        if let Some((page, car)) = self.todays_place(self.practice_place()) {
            (self.practice.page, self.practice.ride) = (page, Ride::AsSold(car));
            self.sound(STEP_SOUND);
            self.show_practice_page();
        }
        Step::Choose
    }

    /// The day's drive on the practice's page of `circuit`, which may be drawn before it is the
    /// practice's own.
    pub(super) fn draw_today(&self, canvas: &mut Canvas, circuit: usize) {
        let Some(today) = self.for_today() else {
            return;
        };
        let line_at = at(LINE.0, LINE.1);
        let (width, height) = LINE_SIZE;
        canvas.restore(&self.graphics.background, line_at, width, height);
        let there = self.page_circuit(today.place.0) == circuit
            && self.practice_car() == (today.place.1, false);
        let name = today.medal.name();
        let (heading, line) = if today.done {
            ("TODAY'S DRIVE: DONE", Vec::new())
        } else if there {
            let time = self.medal_lap(today.place).1.time(today.medal);
            let line = [name.as_bytes(), b" IN ", &time_text(Some(time))].concat();
            ("TODAY'S DRIVE", line)
        } else {
            let place = self.place_name(today.place);
            let line = [name.as_bytes(), b", ", &place].concat();
            ("T: TODAY'S DRIVE", line)
        };
        self.draw_heading(canvas, heading.as_bytes(), BOX);
        self.graphics.medium.draw(canvas, &line, line_at);
    }
}

/// The day's mark in the middle of a plate `width` x `height` at (`x`, `y`): a diamond.
pub(super) fn draw_mark(
    canvas: &mut Canvas,
    (x, y): (usize, usize),
    (width, height): (usize, usize),
) {
    let (middle, top) = (x + width / 2, y + (height - MARK.len()) / 2);
    for (line, half) in MARK.into_iter().enumerate() {
        canvas.fill(at(middle - half, top + line), 2 * half, 1, EDGE);
        if half > 1 && (1..MARK.len() - 1).contains(&line) {
            canvas.fill(at(middle - half + 1, top + line), 2 * half - 2, 1, SHINE);
        }
    }
}
