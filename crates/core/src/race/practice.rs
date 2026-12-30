//! A practice race (DeadRally's, docs/design/2026-12-28-practice-design.md): the player alone,
//! without damage or pick-ups, lap after lap until they leave. Each lap ends with its time and
//! the gap to the best before it, and Backspace puts the car back on the grid at once. The best
//! practice lap drives along as a ghost ([`super::ghost`]), and the gap to it shows at a few places
//! within the lap too.

use deadrally_gamedata::drive::Drive;
use deadrally_gamedata::image::Palette;

use crate::audio::Sound;
use crate::keys::Keys;

use super::buffer::Buffer;
use super::driving::{Car, FULL_BAR};
use super::ghost::{self, Ghost};
use super::hd::{GAP_ROW, TIME_ROW, WITHIN_ROW};
use super::hud::HudImages;
use super::laps::{LAP_SHOWN, Laps, Time, hundredths, time};
use super::pedestrians::Pedestrians;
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
    /// That lap's ghost, whether it shows, and how.
    ghost: Option<Ghost>,
    ghost_shows: bool,
    look: ghost::Look,
    /// The lap under way, and the circuit's zones.
    drive: ghost::Lap,
    zones: i32,
    /// What the player was told last, and the ticks it still shows.
    told: Option<Told>,
    shown: i32,
    /// The laps driven that have not been asked for yet.
    laps: Vec<Driven>,
}

/// What a practice tells the player at the top of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Told {
    Lap(LapEnd),
    /// The gap to the ghost's lap within the lap, in hundredths.
    Within(i32),
    /// Whether the ghost shows from now on.
    Ghost(bool),
}

impl Told {
    pub(super) fn ghost(on: bool) -> &'static str {
        if on { "GHOST ON" } else { "GHOST OFF" }
    }
}

/// What shows of a lap as it ends: its time, and how many hundredths it is off the best before
/// it, if there was one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LapEnd {
    time: Time,
    gap: Option<i32>,
}

/// The colours of a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Faster,
    Slower,
    Same,
}

impl LapEnd {
    pub(super) fn time(self) -> String {
        let [minutes, seconds, hundredths] = self.time;
        format!("LAP {minutes}:{seconds:02}.{hundredths:02}")
    }

    pub(super) fn gap(self) -> Option<(String, Tone)> {
        self.gap.map(gap_text)
    }
}

/// A gap as it is written, and its colour.
pub(super) fn gap_text(gap: i32) -> (String, Tone) {
    let (sign, tone) = match gap {
        ..0 => ("-", Tone::Faster),
        0 => ("", Tone::Same),
        1.. => ("+", Tone::Slower),
    };
    let gap = gap.abs();
    (format!("{sign}{}.{:02}", gap / 100, gap % 100), tone)
}

/// How far a lap of `time` is off one of `best`, none without one. A damaged file's best can be
/// any number.
fn gap(time: Time, best: Time) -> Option<i32> {
    (best != [0; 3]).then(|| hundredths(time).saturating_sub(hundredths(best)))
}

/// The signs the big digits lack, in their style: 8 columns a row, each an entry of the greys, `e`
/// (14) the lightest; 0 is clear.
const MINUS: [&[u8; 8]; 10] = [
    b"00000000",
    b"00000000",
    b"00000000",
    b"00000000",
    b"0cccc600",
    b"0bbbb600",
    b"05555500",
    b"00000000",
    b"00000000",
    b"00000000",
];
const PLUS: [&[u8; 8]; 10] = [
    b"00000000",
    b"00000000",
    b"00dd6000",
    b"00dd6000",
    b"dddddd60",
    b"cccccc60",
    b"55bb6550",
    b"00bb6000",
    b"00555000",
    b"00000000",
];
const POINT: [&[u8; 8]; 10] = [
    b"00000000",
    b"00000000",
    b"00000000",
    b"00000000",
    b"00000000",
    b"00000000",
    b"00000000",
    b"00bb6000",
    b"00aa6000",
    b"00555000",
];
/// How light each of the greys from 5 to 14 is in the ramps of green and red, which have 8.
const LIGHT: [u8; 10] = [0, 1, 1, 2, 3, 4, 4, 5, 5, 5];

impl LapEnd {
    /// Its time in the small font and its gap in the big digits, in the middle of the original's
    /// view from column `left`.
    fn draw(self, buffer: &mut Buffer, images: &HudImages, left: i32) {
        const BIG: (usize, usize) = (8, 10);
        let layout = buffer.layout();
        let middle = (left + layout.width as i32) / 2;
        write_small(buffer, images, (&self.time(), Tone::Same), (left, TIME_ROW));
        let Some((gap, tone)) = self.gap() else {
            return;
        };
        let first = middle - (BIG.0 * gap.len() / 2) as i32;
        for (x, letter) in (first..).step_by(BIG.0).zip(gap.bytes()) {
            let glyph: Vec<u8> = match letter {
                b'-' => sign(&MINUS),
                b'+' => sign(&PLUS),
                b'.' => sign(&POINT),
                digit => {
                    let start = BIG.0 * BIG.1 * usize::from(digit - b'0');
                    let glyph = images.big_digits.get(start..start + BIG.0 * BIG.1);
                    glyph.unwrap_or(&[]).to_vec()
                }
            };
            outlined(buffer, &coloured(&glyph, tone), BIG, layout.at(x, GAP_ROW));
        }
    }
}

/// A letter's greys in the colour of `tone`.
fn coloured(glyph: &[u8], tone: Tone) -> Vec<u8> {
    let first = match tone {
        Tone::Faster => Some(64),
        Tone::Slower => Some(72),
        Tone::Same => None,
    };
    let coloured = glyph.iter().map(|&grey| match (first, grey) {
        (Some(first), 5..=14) => first + LIGHT[usize::from(grey - 5)],
        _ => grey,
    });
    coloured.collect()
}

/// `text` in the small font, in the middle of the original's view from column `left`.
fn write_small(
    buffer: &mut Buffer,
    images: &HudImages,
    (text, tone): (&str, Tone),
    (left, row): (i32, i32),
) {
    const SMALL: (usize, usize) = (6, 6);
    let layout = buffer.layout();
    let glyphs = text.bytes().map(|letter| {
        let start = SMALL.0 * SMALL.1 * usize::from(letter - b' ');
        images.small_font.get(start..start + SMALL.0 * SMALL.1)
    });
    let first = (left + layout.width as i32) / 2 - (SMALL.0 * text.len() / 2) as i32;
    for (x, glyph) in (first..).step_by(SMALL.0).zip(glyphs) {
        let glyph = coloured(glyph.unwrap_or(&[]), tone);
        outlined(buffer, &glyph, SMALL, layout.at(x, row));
    }
}

/// A letter at `at` with a dark line round it, so that it reads on a light track too.
fn outlined(buffer: &mut Buffer, glyph: &[u8], (width, height): (usize, usize), at: i64) {
    const DARK: u8 = 4;
    let under: Vec<u8> = glyph
        .iter()
        .map(|&pixel| if pixel == 0 { 0 } else { DARK })
        .collect();
    let row = buffer.layout().stride as i64;
    for beside in [-1, 1, -row, row] {
        buffer.draw(&under, width, height, at + beside);
    }
    buffer.draw(glyph, width, height, at);
}

fn sign(rows: &[&[u8; 8]; 10]) -> Vec<u8> {
    let pixels = rows.iter().flat_map(|row| row.iter());
    let entry = |&digit: &u8| char::from(digit).to_digit(16).unwrap_or(0) as u8;
    pixels.map(entry).collect()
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
            ghost: drive.map(|drive| Ghost::new(start.lap, drive)),
            ghost_shows: start.ghost,
            look: ghost::Look::new(palette),
            drive: ghost::Lap::default(),
            zones,
            told: None,
            shown: 0,
            laps: Vec::new(),
        }
    }

    /// How the ghost shows the entries of the player's car.
    pub(super) fn ghost_shades(&self) -> [u8; 256] {
        self.look.shades
    }

    fn tell(&mut self, told: Told, shown: i32) {
        (self.told, self.shown) = (Some(told), shown);
    }

    /// Hides the ghost or brings it back, and says so where nothing else shows.
    fn turn_ghost(&mut self) {
        self.ghost_shows = !self.ghost_shows;
        if self.shown <= 0 || matches!(self.told, Some(Told::Ghost(_))) {
            self.tell(Told::Ghost(self.ghost_shows), GAP_SHOWN);
        }
    }

    /// The lap under way is given up, and what was told of it.
    fn start_again(&mut self) {
        (self.told, self.shown) = (None, 0);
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
            self.tell(Told::Within(gap), GAP_SHOWN);
        }
    }

    /// A lap of `ticks` is over, `car` at the line. It is told against the ghost's lap, as the
    /// gaps within it were, and against the best there is while there is no ghost.
    fn lap_over(&mut self, car: &Car, ticks: i32) {
        self.drive.at(ticks, car);
        let drive = self.drive.finish();
        let time = time(ticks);
        let against = self.ghost.as_ref().map_or(self.best, |ghost| ghost.time);
        let gap_to = |best| gap(time, best);
        let ended = LapEnd {
            time,
            gap: gap_to(against),
        };
        self.tell(Told::Lap(ended), LAP_SHOWN);
        let better = |best| gap_to(best).is_none_or(|gap| gap < 0);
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

    /// What the player was told last over the track's view, which starts at column `left`, and
    /// `between` ticks fewer left of it.
    pub(super) fn draw(
        &mut self,
        buffer: &mut Buffer,
        images: &HudImages,
        left: i32,
        between: i32,
    ) {
        let Some(told) = self.told.filter(|_| self.shown > 0) else {
            return;
        };
        if let Some(hd) = &mut buffer.hd {
            hd.tell(told);
        }
        match told {
            Told::Lap(ended) => ended.draw(buffer, images, left),
            Told::Within(gap) => {
                let (gap, tone) = gap_text(gap);
                write_small(buffer, images, (&gap, tone), (left, WITHIN_ROW));
            }
            Told::Ghost(on) => {
                let text = (Told::ghost(on), Tone::Same);
                write_small(buffer, images, text, (left, TIME_ROW));
            }
        }
        self.shown -= between;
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
pub(super) mod tests {
    use super::super::buffer::Layout;
    use super::super::hd;
    use super::*;

    /// A lap's end as the HD picture's tests want it.
    pub(in crate::race) fn ended(time: Time, gap: Option<i32>) -> LapEnd {
        LapEnd { time, gap }
    }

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
        match practice.told {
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
            practice.told = None;
            let laps = Laps {
                lap_clock: tick,
                ..Laps::default()
            };
            practice.check(lap, &mut car, &laps);
            gaps.extend(practice.told.map(|told| match told {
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
        practice.tell(Told::Within(17), GAP_SHOWN);
        practice.turn_ghost();
        assert_eq!(practice.told, Some(Told::Within(17)));
        practice.start_again();
        practice.turn_ghost();
        assert_eq!(practice.told, Some(Told::Ghost(true)));
    }

    /// Within the lap the gap shows for a second and a half, small and in the same colours.
    #[test]
    fn a_gap_within_the_lap_is_small_and_short() {
        for (gap, ramp) in [(-52, 64..72), (52, 72..80)] {
            let mut practice = practice([0; 3]);
            practice.tell(Told::Within(gap), GAP_SHOWN);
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
