//! DeadRally's cup in the menus (docs/design/2026-12-31-cup-design.md, its rules in [`crate::cup`]):
//! C on the Quick Race's page leads to the cup's own ([`super::cup_page`]), there to the Four Seasons
//! Cup, whose races have a sky each, and back. From there one
//! key starts each of the four races, which are Quick Races as any other ([`super::quick_race`]),
//! and the page has the table between them and the winner at the end.

use deadrally_gamedata::cups::{CupKind, CupsWon};

use super::draw::Focus;
use super::driver_now::DriverNow;
use super::personal_best::{Arrow, STEP_SOUND};
use super::quick_race::Step;
use super::{CHOOSE_SOUND, Menu, Question, State};
use crate::audio::FULL_VOLUME;
use crate::canvas::at;
use crate::cup::Cup;
use crate::keys;
use crate::race::{End, Standing};

/// The player's place on the grid of every Quick Race ([`crate::rivals`]).
pub(super) const PLAYER: usize = 3;
const LEAVE_TEXT: &[u8] = b"Leave the Cup?";
/// The question's popup, as the exit's, and the middle of its text.
const POPUP: (usize, usize, usize, usize) = (170, 200, 300, 80);
const LEAVE_AT: (usize, usize) = (320, 208);

#[derive(Clone, Debug, Default)]
pub(super) struct CupGame {
    /// Whether the page is the cup's.
    pub(super) shows: bool,
    /// The cup to come, under way or over, once the page has been seen.
    pub(super) cup: Option<Cup>,
    /// Who drives in it, from its first race on: the same to its end, whoever is the player then.
    pub(super) driver: Option<DriverNow>,
    /// How its last race ended.
    pub(super) last: Vec<Standing>,
    /// Whether the player has given up the race the others are bringing to its end.
    given_up: bool,
    /// The cups won by their kind, and those the host should write.
    won: [CupsWon; 2],
    changed: Option<CupKind>,
}

impl CupGame {
    /// Whether it has begun and is not over: another car cannot be chosen, and leaving loses it.
    pub(super) fn under_way(&self) -> bool {
        self.driver.is_some() && !self.over()
    }

    pub(super) fn over(&self) -> bool {
        self.cup.as_ref().is_some_and(Cup::over)
    }

    pub(super) fn player_won(&self) -> bool {
        let over = self.cup.as_ref().filter(|cup| cup.over());
        over.is_some_and(|cup| cup.table()[0] == PLAYER)
    }

    /// Which kind it is.
    pub(super) fn kind(&self) -> CupKind {
        if self.cup.as_ref().is_some_and(|cup| cup.seasons) {
            CupKind::FourSeasons
        } else {
            CupKind::Ordinary
        }
    }

    /// Those won of its kind.
    pub(super) fn won(&self) -> &CupsWon {
        &self.won[self.kind() as usize]
    }

    /// Those of both kinds won with `car`.
    pub(super) fn all_won(&self, car: usize) -> u32 {
        self.won.iter().map(|won| won.0[car]).sum()
    }

    /// The circuit of its next race, if the page is the cup's.
    pub(super) fn circuit(&self) -> Option<usize> {
        let cup = self.cup.as_ref().filter(|_| self.shows)?;
        cup.circuits.get(cup.raced()).copied()
    }
}

/// `standings` with the player, who has given up, last, and those behind them a place better.
fn behind_all(standings: &mut [Standing]) {
    let place = standings[PLAYER].place;
    for standing in standings.iter_mut().filter(|other| other.place > place) {
        standing.place -= 1;
    }
    let last = standings.len() as i32;
    let player = &mut standings[PLAYER];
    (player.place, player.end) = (last, End::GaveUp);
}

impl Menu {
    /// The cups of a kind won with each car, as the host found them.
    pub(crate) fn set_cups_won(&mut self, kind: CupKind, won: CupsWon) {
        self.cup.won[kind as usize] = won;
    }

    /// Their kind and its file, when one has been won since the last call.
    pub(crate) fn take_cups_won(&mut self) -> Option<(CupKind, Vec<u8>)> {
        let kind = self.cup.changed.take()?;
        Some((kind, self.cup.won[kind as usize].to_bytes()))
    }

    /// Who the Quick Race's page is of: in a cup the driver it began with.
    pub(super) fn quick_race_driver(&self) -> DriverNow {
        let of_the_cup = self.cup.driver.clone().filter(|_| self.cup.shows);
        of_the_cup.unwrap_or_else(|| self.driver_now())
    }

    /// Another cup to come, of the same kind on other circuits than the last.
    fn next_cup(&mut self) {
        let order = &self.assets.menu.texts.hall_of_fame.circuit_order;
        let rand = self
            .quick_race
            .rand(self.campaign.rand.state() ^ self.ticks);
        let mut cup = Cup::new(rand, order, self.cup.cup.as_ref());
        cup.seasons = self.cup.kind() == CupKind::FourSeasons;
        self.cup.cup = Some(cup);
        self.cup.driver = None;
        self.cup.last.clear();
    }

    /// C on the page: from the single race's to the cup's, from there to the Four Seasons Cup's, and
    /// to the single race's again.
    pub(super) fn turn_to_cup(&mut self) -> State {
        self.leave_cup_over();
        self.sound(STEP_SOUND);
        let was_ordinary = self.cup.shows && self.cup.kind() == CupKind::Ordinary;
        let leaves = self.cup.shows && !was_ordinary;
        self.cup.shows = !leaves;
        if self.cup.cup.is_none() {
            self.next_cup();
        }
        if let Some(cup) = &mut self.cup.cup {
            cup.seasons = was_ordinary;
        }
        self.turn_page()
    }

    /// The page as it is now, at once, with its driver's colour: a winner's may have shown.
    fn turn_page(&mut self) -> State {
        self.show_quick_race_page();
        for entries in [64..96, 176..183] {
            self.palette.show_composed(entries);
        }
        State::QuickRace(Step::Choose)
    }

    /// With the page left, a cup that is over makes place for the next, and its winner's music for the
    /// menus'.
    pub(super) fn leave_cup_over(&mut self) {
        if !self.cup.over() {
            return;
        }
        if self.cup.player_won() {
            self.menu_sound_back(self.quick_race.music_order);
        }
        self.next_cup();
    }

    /// A key on the cup's page.
    pub(super) fn cup_choose(&mut self) -> State {
        self.age_arrow();
        let under_way = self.cup.under_way();
        let choose = State::QuickRace(Step::Choose);
        match self.keys.take() {
            keys::C if !under_way => self.turn_to_cup(),
            key @ (keys::UP | keys::PAD_UP | keys::DOWN | keys::PAD_DOWN)
                if self.cup.driver.is_none() =>
            {
                let down = matches!(key, keys::DOWN | keys::PAD_DOWN);
                self.step_quick_car(down);
                self.sound(STEP_SOUND);
                let mut screen = std::mem::take(&mut self.screen);
                self.draw_cup_page(&mut screen);
                self.screen = screen;
                self.light_arrow(if down { Arrow::Down } else { Arrow::Up });
                choose
            }
            keys::ENTER | keys::SPACE | 0x9C => {
                if self.cup.over() {
                    self.leave_cup_over();
                    self.sound(CHOOSE_SOUND);
                    return self.turn_page();
                }
                self.sound(CHOOSE_SOUND);
                let driver = self.quick_race_driver();
                self.cup.driver = Some(driver);
                let k = self.fade_from_here();
                State::QuickRace(Step::ToBlack { k })
            }
            keys::ESCAPE if under_way => self.ask_to_leave_cup(),
            keys::ESCAPE => {
                self.compose_quick_race_page();
                State::QuickRace(Step::Out { step: 0 })
            }
            _ => choose,
        }
    }

    /// The question over the page, "no" selected.
    fn ask_to_leave_cup(&mut self) -> State {
        let (x, y, width, height) = POPUP;
        self.graphics
            .popup(&mut self.screen, x, y, width, height, Focus::Focused);
        let small = &self.graphics.small[0];
        let (middle, y) = LEAVE_AT;
        let left = middle - small.width(LEAVE_TEXT) / 2;
        small.draw(&mut self.screen, LEAVE_TEXT, at(left, y));
        self.yes_no_open(Question::LeaveCup, false)
    }

    /// "Yes" ends the cup, and the page has the next one.
    pub(super) fn leave_cup_answer(&mut self, answer: Option<bool>) -> State {
        if answer == Some(true) {
            self.next_cup();
        }
        // Enter held on the answer does not start a race.
        self.keys.end_go_on();
        self.turn_page()
    }

    /// The player has left a race of the cup before its end: whether it goes on without them. Home
    /// or a wreck they had their place already.
    pub(super) fn gives_up_in_cup(&mut self, standings: &[Standing]) -> bool {
        self.cup.given_up = self.cup.shows && standings[PLAYER].end == End::Driving;
        self.cup.shows
    }

    /// A race of the cup is over for all.
    pub(super) fn cup_race_over(&mut self, mut standings: Vec<Standing>) {
        if std::mem::take(&mut self.cup.given_up) {
            behind_all(&mut standings);
        }
        if let Some(cup) = &mut self.cup.cup {
            cup.race_over(std::array::from_fn(|slot| standings[slot].place));
        }
        self.cup.last = standings;
        if self.cup.player_won() {
            let kind = self.cup.kind();
            self.cup.won[kind as usize].won(self.quick_race.car);
            self.cup.changed = Some(kind);
        }
    }

    /// The winner's music, the one of the original's own end, once the menus' sound is back.
    pub(super) fn play_for_the_winner(&mut self) {
        if self.cup.shows && self.cup.player_won() {
            let volume = self.config.music_volume().min(FULL_VOLUME);
            self.sound.play_music(&self.assets.intro_music, 0, volume);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Who gives up is last, behind a wreck too, and everybody else keeps their order.
    #[test]
    fn giving_up_is_the_last_place() {
        let standing = |place, end| Standing {
            place,
            end,
            best: None,
        };
        let mut standings = [
            standing(1, End::Home([1, 2, 3])),
            standing(4, End::Wrecked),
            standing(2, End::Home([1, 3, 3])),
            standing(3, End::Wrecked),
        ];
        behind_all(&mut standings);
        assert_eq!(standings.map(|standing| standing.place), [1, 3, 2, 4]);
        assert_eq!(standings[PLAYER].end, End::GaveUp);
    }
}
