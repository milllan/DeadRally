//! A practice race (DeadRally's, docs/design/2026-12-28-practice-design.md): the player alone,
//! without damage or pick-ups, lap after lap until they leave. Each lap ends with its time and
//! the gap to the best before it, and Backspace puts the car back on the grid at once. The best
//! practice lap drives along as a ghost ([`super::ghost`]), and the gap to it shows at a few places
//! within the lap too.

use deadrally_gamedata::drive::Drive;
use deadrally_gamedata::image::Palette;

use crate::audio::Sound;
use crate::keys::Keys;
use crate::medals::Goals;

use super::buffer::Buffer;
use super::driving::{Car, FULL_BAR};
use super::ghost::{self, Ghost};
use super::hud::HudImages;
use super::laps::{LAP_SHOWN, Laps, Time, time};
use super::pedestrians::Pedestrians;
use super::told::{LapEnd, Teller, Told, gap};
use super::{
    CHANNELS, Clock, ENGINE_CHANNEL, ENGINE_PITCH, ENGINE_SOUND, FULL, FULL_MASK, Lead, Race, Stage,
};

/// Backspace's scancode, and G's.
pub(super) const RETRY_KEY: u8 = 0x0E;
pub(super) const GHOST_KEY: u8 = 0x22;
/// The countdown's frame a retry goes on from: the second light's first, 60 ticks before the
/// cars may drive.
const RETRY_FRAME: i32 = 131;
/// The most laps counted: the board has room for two digits.
const MOST_LAPS: i32 = 99;
/// The ticks a gap within the lap shows, and what the ghost's key has done.
const GAP_SHOWN: i32 = 105;

/// What a practice race starts with.
#[derive(Clone, Debug, Default)]
pub(crate) struct Start {
    /// The best lap there is, the game's personal best or the best practice lap, `[0; 3]` without
    /// one; and the best practice lap, the same, with its drive if that is known.
    pub(crate) best: Time,
    pub(crate) lap: Time,
    pub(crate) drive: Option<Drive>,
    /// Whether the ghost shows.
    pub(crate) ghost: bool,
    /// The times for the medals; which one the player has follows from `lap`.
    pub(crate) goals: Goals,
}

/// A lap driven, and its drive if it is the best practice lap now.
#[derive(Clone, Debug)]
pub(crate) struct Driven {
    pub(crate) time: Time,
    pub(crate) drive: Option<Drive>,
}

/// What a practice race has beyond a race.
#[derive(Debug)]
pub(super) struct Practice {
    /// What stands on the track as the race starts, and its clocks.
    cars: Vec<Car>,
    people: Pedestrians,
    clock: Clock,
    /// The best lap, and the best practice lap, `[0; 3]` without one.
    best: Time,
    lap: Time,
    goals: Goals,
    /// That lap's ghost, whether it shows, and how.
    ghost: Option<Ghost>,
    ghost_shows: bool,
    look: ghost::Look,
    /// The lap under way, and the circuit's zones.
    drive: ghost::Lap,
    zones: i32,
    /// What the player is told.
    teller: Teller,
    /// The laps driven that have not been asked for yet.
    laps: Vec<Driven>,
}

impl Practice {
    /// What stands on the track, `cars` and `people`, on a circuit of `zones` in `palette`.
    pub(super) fn new(
        start: Start,
        (cars, people, clock): (&[Car], &Pedestrians, Clock),
        zones: i32,
        palette: &Palette,
    ) -> Practice {
        let drive = start.drive.as_ref();
        Practice {
            cars: cars.to_vec(),
            people: people.clone(),
            clock,
            best: start.best,
            lap: start.lap,
            goals: start.goals,
            ghost: drive.map(|drive| Ghost::new(start.lap, drive)),
            ghost_shows: start.ghost,
            look: ghost::Look::new(palette),
            drive: ghost::Lap::default(),
            zones,
            teller: Teller::default(),
            laps: Vec::new(),
        }
    }

    /// How the ghost shows the entries of the player's car.
    pub(super) fn ghost_shades(&self) -> [u8; 256] {
        self.look.shades
    }

    /// Hides the ghost or brings it back, and says so where nothing else shows.
    fn turn_ghost(&mut self) {
        self.ghost_shows = !self.ghost_shows;
        if matches!(self.teller.telling(), None | Some(Told::Ghost(_))) {
            self.teller.tell(Told::Ghost(self.ghost_shows), GAP_SHOWN);
        }
    }

    /// The lap under way is given up, and what was told of it.
    fn start_again(&mut self) {
        self.teller = Teller::default();
        self.drive = ghost::Lap::default();
    }

    /// After the zones' check of a tick that `car` began on lap `lap`: a lap done is told
    /// against the best, and the next one starts with the turbo full; and at the places for it
    /// the gap to the ghost's lap is told.
    pub(super) fn check(&mut self, lap: i32, car: &mut Car, laps: &Laps) {
        if car.lap != lap {
            car.lap = car.lap.min(MOST_LAPS);
            car.handling.turbo = FULL_BAR;
            self.lap_over(car, laps.last_lap);
        }
        self.drive.at(laps.lap_clock, car);
        if let Some(mark) = self.drive.mark(laps.lap_clock, car, self.zones)
            && let Some(ghost) = &self.ghost
            && let Some(gap) = gap(time(laps.lap_clock), time(ghost.marks[mark].into()))
        {
            self.teller.tell(Told::Within(gap), GAP_SHOWN);
        }
    }

    /// A lap of `ticks` is over, `car` at the line. It is told against the ghost's lap, as the
    /// gaps within it were, and against the best there is while there is no ghost.
    fn lap_over(&mut self, car: &Car, ticks: i32) {
        self.drive.at(ticks, car);
        let drive = self.drive.finish();
        let time = time(ticks);
        let against = self.ghost.as_ref().map_or(self.best, |ghost| ghost.time);
        let won = |lap: Time| self.goals.won(lap.map(|part| part as u32));
        let ended = LapEnd {
            medal: won(time).filter(|&medal| Some(medal) > won(self.lap)),
            ..LapEnd::new(time, against)
        };
        self.teller.tell(Told::Lap(ended), LAP_SHOWN);
        let better = |best| LapEnd::new(time, best).is_best();
        if better(self.best) {
            self.best = time;
        }
        let drive = drive.filter(|_| better(self.lap));
        if better(self.lap) {
            self.lap = time;
            self.ghost = drive.as_ref().map(|drive| Ghost::new(time, drive));
        }
        self.laps.push(Driven { time, drive });
    }

    /// The ghost under the cars, `tick` ticks into the lap; `sprites` the player's car's, the view
    /// at `corner` of the track and from column `left`.
    pub(super) fn draw_ghost(
        &self,
        buffer: &mut Buffer,
        sprites: &[u8],
        tick: i32,
        (corner, left): ((i32, i32), i32),
    ) {
        let ghost = self.ghost.as_ref().filter(|_| self.ghost_shows);
        let Some((place, shows)) = ghost.and_then(|ghost| ghost.at(tick)) else {
            return;
        };
        if let Some(hd) = &mut buffer.hd {
            hd.ghost(place, shows, sprites);
        }
        let [x, y, angle] = place;
        let at = (x as i32 - corner.0 + left, y as i32 - corner.1);
        // This picture has no colours to fade it with.
        if shows >= 0.5 && buffer.layout().near(at, left, 20) {
            self.look.draw(buffer, sprites, at, angle);
        }
    }

    /// What the player is told over the track's view, which starts at column `left`, `between` ticks
    /// after the last frame.
    pub(super) fn draw(
        &mut self,
        buffer: &mut Buffer,
        images: &HudImages,
        left: i32,
        between: i32,
    ) {
        self.teller.draw(buffer, images, (left, between), &[]);
    }
}

impl Race {
    /// The laps of a practice race driven since the last call.
    pub(crate) fn take_laps(&mut self) -> Vec<Driven> {
        let practice = self.practice.as_mut();
        practice.map_or_else(Vec::new, |practice| std::mem::take(&mut practice.laps))
    }

    /// Whether the player asks to start again: Backspace, unless one of their controls is.
    pub(super) fn retry_asked(&self, keys: &mut Keys) -> bool {
        self.asked(RETRY_KEY, keys)
    }

    /// Whether `key`, no control of the player's, is pressed; each press counts once.
    pub(super) fn asked(&self, key: u8, keys: &mut Keys) -> bool {
        let asked = keys.held(key) && !self.controls.contains(&u32::from(key));
        if asked {
            keys.release(key);
        }
        asked
    }

    /// In a practice G hides the ghost or brings it back, and says so where nothing else shows.
    pub(super) fn ghost_key(&mut self, keys: &mut Keys) {
        if self.practice.is_none() || !self.asked(GHOST_KEY, keys) {
            return;
        }
        if let Some(practice) = &mut self.practice {
            practice.turn_ghost();
        }
    }

    /// Whether a practice's ghost shows, for the next one.
    pub(crate) fn ghost_shows(&self) -> bool {
        self.practice.as_ref().is_none_or(|own| own.ghost_shows)
    }

    /// The race from the end of its countdown again: all but the track's picture and the race's
    /// switches as it was on the grid, and its frame drawn.
    pub(super) fn retry(&mut self, sound: &mut Sound) {
        let Some(practice) = &mut self.practice else {
            return;
        };
        practice.start_again();
        self.cars.clone_from(&practice.cars);
        self.pedestrians.clone_from(&practice.people);
        self.clock = Clock {
            frame: RETRY_FRAME,
            ..practice.clock
        };
        self.semaphore.second_light();
        self.laps_state = Laps::default();
        self.lead = Lead::default();
        (self.samples, self.sampled) = ([0; 16], 0);
        (self.squeal, self.squealing, self.started) = (0, false, false);
        if let Some(hd) = &mut self.buffer.hd {
            hd.put_back();
        }
        // The intro may have been on its way: its palette and its volume to where they end.
        self.shown = self.palette.clone();
        sound.set_mask(FULL_MASK);
        for channel in 1..=CHANNELS {
            sound.stop_channel(channel);
        }
        let car = self.drivers[self.player].car as u8;
        sound.trigger_at(ENGINE_CHANNEL, ENGINE_SOUND + car, FULL, ENGINE_PITCH);
        self.stage = Stage::Loop { first: false };
        self.draw(sound);
        self.clock.tick();
    }
}

#[cfg(test)]
mod tests {
    use super::super::buffer::Layout;
    use super::super::hd::{self, GAP_ROW, WITHIN_ROW};
    use super::super::laps::hundredths;
    use super::super::told::Tone;
    use super::*;
    use crate::medals::Medal;

    /// A practice on a circuit of 20 zones, `best` the only lap known.
    fn practice(best: Time) -> Practice {
        let start = Start {
            best,
            ghost: true,
            ..Start::default()
        };
        let grid = (&[][..], &Pedestrians::default(), Clock::default());
        Practice::new(start, grid, 20, &Palette::BLACK)
    }

    /// `practice` told of a lap of `ticks`, the car's `lap`th.
    fn drive(practice: &mut Practice, car: &mut Car, lap: i32, ticks: i32) -> LapEnd {
        car.lap = lap + 1;
        car.handling.turbo = 5;
        let laps = Laps {
            last_lap: ticks,
            ..Laps::default()
        };
        practice.check(lap, car, &laps);
        match practice.teller.telling() {
            Some(Told::Lap(ended)) => ended,
            told => panic!("{told:?} at a lap's end"),
        }
    }

    /// The gap is to the best before the lap, whoever set it, and what shows adds up: the lap's
    /// time less the best's is the gap, green under it and red over it. The first lap ever has
    /// nothing to be compared with.
    #[test]
    fn a_lap_is_told_against_the_best_before_it() {
        let mut practice = practice([0; 3]);
        let mut car = hd::tests::car((5.0, 5.0), 0.0);
        let mut told = |lap: i32, ticks: i32| {
            let ended = drive(&mut practice, &mut car, lap, ticks);
            (ended.time(), ended.gap())
        };
        assert_eq!(told(1, 70 * 24 + 22), ("LAP 0:24.31".into(), None));
        let gap = |text: &str, tone| Some((text.to_owned(), tone));
        let slower = gap("+0.37", Tone::Slower);
        assert_eq!(told(2, 70 * 24 + 48), ("LAP 0:24.68".into(), slower));
        let faster = gap("-1.31", Tone::Faster);
        assert_eq!(told(3, 70 * 23), ("LAP 0:23.00".into(), faster));
        let same = gap("0.00", Tone::Same);
        assert_eq!(told(4, 70 * 23), ("LAP 0:23.00".into(), same));
        let far = gap("+42.00", Tone::Slower);
        assert_eq!(told(5, 70 * 65), ("LAP 1:05.00".into(), far));
        assert_eq!(practice.laps.len(), 5, "all handed on to be kept");
    }

    /// The files' bests can be damaged or edited: any number must leave the practice running.
    #[test]
    fn a_lap_against_a_damaged_best_is_told_too() {
        for best in [2_147_483_648u32, u32::MAX, 0x7FFF_FFFF, 1] {
            let best = [best / 6000, best / 100 % 60, best % 100].map(|part| part as i32);
            let mut practice = practice(best);
            let mut car = hd::tests::car((5.0, 5.0), 0.0);
            assert!(drive(&mut practice, &mut car, 1, 1400).gap().is_some());
        }
    }

    /// Every lap starts with the turbo full, whatever the last one used; and a tick in which no
    /// lap ends is none.
    #[test]
    fn a_lap_starts_with_the_turbo_full() {
        let mut practice = practice([0, 20, 0]);
        let mut car = hd::tests::car((5.0, 5.0), 0.0);
        drive(&mut practice, &mut car, 1, 1400);
        assert_eq!((car.lap, car.handling.turbo), (2, FULL_BAR));
        car.handling.turbo = 7;
        practice.check(2, &mut car, &Laps::default());
        assert_eq!((car.handling.turbo, practice.laps.len()), (7, 1));
    }

    /// A practice has no end, but the board has room for two digits only.
    #[test]
    fn the_count_of_laps_stops_at_99_and_the_laps_do_not() {
        let mut practice = practice([0; 3]);
        let mut car = hd::tests::car((5.0, 5.0), 0.0);
        for lap in 97..99 {
            drive(&mut practice, &mut car, lap, 1400);
        }
        for _ in 0..200 {
            drive(&mut practice, &mut car, 99, 1400);
            assert_eq!(car.lap, 99);
        }
        assert_eq!(practice.laps.len(), 202);
    }

    /// A lap of `ticks` driven tick by tick through the 20 zones, all as far apart, from lap `lap`
    /// on; the gaps told within it, and its end.
    fn drive_round(practice: &mut Practice, lap: i32, ticks: i32) -> (Vec<i32>, LapEnd) {
        let mut car = hd::tests::car((5.0, 5.0), 0.0);
        car.lap = lap;
        let mut gaps = Vec::new();
        for tick in 1..ticks {
            car.zone = 20 * tick / ticks;
            practice.teller = Teller::default();
            let laps = Laps {
                lap_clock: tick,
                ..Laps::default()
            };
            practice.check(lap, &mut car, &laps);
            gaps.extend(practice.teller.telling().map(|told| match told {
                Told::Within(gap) => gap,
                told => panic!("{told:?} within a lap"),
            }));
        }
        car.zone = 0;
        (gaps, drive(practice, &mut car, lap, ticks))
    }

    /// The gaps within a lap add up to the one at its end, since all are to the lap that drives
    /// along: also when the game's personal best is faster than any practice lap. Until there is a
    /// ghost there is nothing within the lap, and the end is told against the best there is.
    #[test]
    fn every_gap_is_to_the_ghost_s_lap() {
        let mut practice = practice([0, 15, 0]);
        let (gaps, end) = drive_round(&mut practice, 1, 70 * 20);
        assert_eq!((gaps, end.gap), (vec![], Some(500)));
        let (gaps, end) = drive_round(&mut practice, 2, 70 * 24);
        assert_eq!((gaps, end.gap), (vec![100, 200, 300], Some(400)));
        // Slower than the ghost, so that stays; and a faster one is the next.
        let (gaps, end) = drive_round(&mut practice, 3, 70 * 16);
        assert_eq!((gaps, end.gap), (vec![-100, -200, -300], Some(-400)));
        let (gaps, end) = drive_round(&mut practice, 4, 70 * 16);
        assert_eq!((gaps, end.gap), (vec![0; 3], Some(0)));
        let kept = practice.laps.iter().map(|lap| lap.drive.is_some());
        assert_eq!(kept.collect::<Vec<_>>(), [true, false, true, false]);
    }

    /// A time from a file without drives stays the best until it is beaten: a slower lap is no
    /// ghost, or the ghost would not be the lap the page shows.
    #[test]
    fn a_best_without_a_drive_has_no_ghost_until_it_is_beaten() {
        let mut practice = practice([0, 20, 0]);
        practice.lap = [0, 20, 0];
        assert_eq!(drive_round(&mut practice, 1, 70 * 24).1.gap, Some(400));
        assert!(practice.ghost.is_none());
        assert_eq!(drive_round(&mut practice, 2, 70 * 18).1.gap, Some(-200));
        assert_eq!(practice.ghost.map(|ghost| ghost.time), Some([0, 18, 0]));
    }

    /// A lap says the medal it wins, once: not the one the player had before the practice or has
    /// won in it, nor a lesser one.
    #[test]
    fn a_lap_tells_a_medal_the_player_did_not_have() {
        let goals = Goals::of(3, 1, 0, 0);
        let ticks = |medal| hundredths(goals.time(medal).map(|part| part as i32)) * 70 / 100;
        let [gold, silver, bronze] = Medal::ALL.map(ticks);
        let laps = [
            bronze + 70,
            bronze,
            silver,
            bronze,
            silver - 1,
            gold,
            gold - 70,
        ];
        let told = |lap: Time| {
            let mut practice = practice([0; 3]);
            (practice.goals, practice.lap) = (goals, lap);
            let mut car = hd::tests::car((5.0, 5.0), 0.0);
            laps.map(|ticks| drive(&mut practice, &mut car, 1, ticks).medal)
        };
        let [gold, silver, bronze] = Medal::ALL.map(Some);
        assert_eq!(told([0; 3]), [None, bronze, silver, None, None, gold, None]);
        let had = goals.time(Medal::Silver).map(|part| part as i32);
        assert_eq!(told(had), [None, None, None, None, None, gold, None]);
    }

    /// The word on the medal is under the gap, in its place without one, and clear of both lines
    /// over it.
    #[test]
    fn the_medal_stands_under_what_else_shows() {
        for (gap, row) in [(None, 18), (Some(-38), 31)] {
            let rows = |medal| {
                let mut practice = practice([0; 3]);
                let told = LapEnd {
                    medal,
                    ..LapEnd {
                        time: [0, 24, 31],
                        gap,
                        medal: None,
                    }
                };
                practice.teller.tell(Told::Lap(told), LAP_SHOWN);
                let mut buffer = Buffer::new(Layout::ORIGINAL);
                practice.draw(&mut buffer, &images(), 64, 1);
                let inked = |row: &[u8]| row.iter().any(|&pixel| pixel != 0);
                let picture = buffer.picture();
                let rows = picture.chunks(320).enumerate();
                rows.filter(|(_, pixels)| inked(pixels))
                    .map(|(row, _)| row)
                    .collect::<Vec<_>>()
            };
            let (with, without) = (rows(Some(Medal::Gold)), rows(None));
            let own: Vec<_> = with
                .into_iter()
                .filter(|row| !without.contains(row))
                .collect();
            assert_eq!(own, (row - 1..=row + 6).collect::<Vec<_>>(), "{gap:?}");
        }
    }

    fn images() -> HudImages {
        HudImages::plain(9, 14)
    }

    /// In the original's picture the lap's end shows for the 210 ticks of a lap's time, in the
    /// middle between the status bar, as far as it is in, and the right side, and nothing of it
    /// comes near the bar or the small board that stands in for it.
    #[test]
    fn the_lap_s_end_shows_for_210_ticks_in_the_middle_of_the_view() {
        for (columns, left) in [(320, 64), (320, 0), (384, 64), (384, 40), (560, 0)] {
            let mut practice = practice([0, 24, 0]);
            let mut car = hd::tests::car((5.0, 5.0), 0.0);
            drive(&mut practice, &mut car, 1, 70 * 24 + 48);
            let mut shown = 0;
            let mut painted = Vec::new();
            for _ in 0..200 {
                let mut buffer = Buffer::new(Layout::new(columns));
                practice.draw(&mut buffer, &images(), left, 2);
                let picture = buffer.picture();
                if picture.iter().any(|&pixel| pixel != 0) {
                    shown += 2;
                    painted = picture;
                }
            }
            assert_eq!(shown, 210);
            let inked = painted.iter().enumerate().filter(|(_, pixel)| **pixel != 0);
            let places: Vec<_> = inked.map(|(at, _)| (at % columns, at / columns)).collect();
            let (first, last) = (
                places.iter().map(|at| at.0).min().unwrap(),
                places.iter().map(|at| at.0).max().unwrap(),
            );
            let middle = (left as usize + columns) / 2;
            assert!(
                (first + last).abs_diff(2 * middle) <= 2,
                "{first} to {last}"
            );
            assert!(first > 64 + 16 && last < columns - 16);
            assert!(places.iter().all(|at| (7..28).contains(&at.1)));
        }
    }

    /// G answers over nothing but a time or a gap that shows; after a retry in the middle of one
    /// there is none.
    #[test]
    fn the_ghost_s_key_answers_after_a_retry() {
        let mut practice = practice([0; 3]);
        practice.teller.tell(Told::Within(17), GAP_SHOWN);
        practice.turn_ghost();
        assert_eq!(practice.teller.telling(), Some(Told::Within(17)));
        practice.start_again();
        practice.turn_ghost();
        assert_eq!(practice.teller.telling(), Some(Told::Ghost(true)));
    }

    /// Within the lap the gap shows for a second and a half, small and in the same colours.
    #[test]
    fn a_gap_within_the_lap_is_small_and_short() {
        for (gap, ramp) in [(-52, 64..72), (52, 72..80)] {
            let mut practice = practice([0; 3]);
            practice.teller.tell(Told::Within(gap), GAP_SHOWN);
            let shown = (0..200).take_while(|_| {
                let mut buffer = Buffer::new(Layout::ORIGINAL);
                practice.draw(&mut buffer, &images(), 64, 1);
                let picture = buffer.picture();
                let inked = (0..picture.len()).filter(|&at| picture[at] > 4);
                let inked: Vec<usize> = inked.collect();
                let rows = WITHIN_ROW as usize..WITHIN_ROW as usize + 6;
                assert!(inked.iter().all(|at| ramp.contains(&picture[*at])));
                assert!(inked.iter().all(|at| rows.contains(&(at / 320))));
                !inked.is_empty()
            });
            assert_eq!(shown.count(), 105);
        }
    }

    /// Green under the best and red over it, whatever the track's colours: the turbo bar's
    /// entries, which every track has so.
    #[test]
    fn the_gap_is_green_or_red() {
        for (ticks, ramp) in [(1400, 64..72), (1800, 72..80), (70 * 24, 5..15)] {
            let mut practice = practice([0, 24, 0]);
            let mut car = hd::tests::car((5.0, 5.0), 0.0);
            drive(&mut practice, &mut car, 1, ticks);
            let mut buffer = Buffer::new(Layout::ORIGINAL);
            practice.draw(&mut buffer, &images(), 64, 1);
            let rows = GAP_ROW as usize..GAP_ROW as usize + 10;
            let gap = buffer.picture()[rows.start * 320..rows.end * 320].to_vec();
            // But for the dark line round it.
            let inked: Vec<u8> = gap.into_iter().filter(|&pixel| pixel > 4).collect();
            assert!(inked.len() > 100);
            assert!(inked.iter().all(|pixel| ramp.contains(pixel)), "{ramp:?}");
        }
    }
}
