//! A practice race (DeadRally's, docs/design/2026-12-28-practice-design.md): the player alone,
//! without damage or pick-ups, lap after lap until they leave. Each lap ends with its time and
//! the gap to the best before it, and Backspace puts the car back on the grid at once.

use crate::audio::Sound;
use crate::keys::Keys;

use super::buffer::Buffer;
use super::driving::{Car, FULL_BAR};
use super::hd::{GAP_ROW, TIME_ROW};
use super::hud::HudImages;
use super::laps::{LAP_SHOWN, Laps, Time, hundredths, time};
use super::pedestrians::Pedestrians;
use super::{
    CHANNELS, Clock, ENGINE_CHANNEL, ENGINE_PITCH, ENGINE_SOUND, FULL, FULL_MASK, Lead, Race, Stage,
};

/// Backspace's scancode.
pub(super) const RETRY_KEY: u8 = 0x0E;
/// The countdown's frame a retry goes on from: the second light's first, 60 ticks before the
/// cars may drive.
const RETRY_FRAME: i32 = 131;
/// The most laps counted: the board has room for two digits.
const MOST_LAPS: i32 = 99;

/// What a practice race has beyond a race.
#[derive(Debug)]
pub(super) struct Practice {
    /// What stands on the track as the race starts, and its clocks.
    cars: Vec<Car>,
    people: Pedestrians,
    clock: Clock,
    /// The best lap, `[0; 3]` without one.
    best: Time,
    /// The last lap's end, and the ticks it still shows.
    ended: Option<LapEnd>,
    shown: i32,
    /// The laps driven that have not been asked for yet.
    laps: Vec<Time>,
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
        self.gap.map(|gap| {
            let (sign, tone) = match gap {
                ..0 => ("-", Tone::Faster),
                0 => ("", Tone::Same),
                1.. => ("+", Tone::Slower),
            };
            let gap = gap.abs();
            (format!("{sign}{}.{:02}", gap / 100, gap % 100), tone)
        })
    }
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
        const SMALL: (usize, usize) = (6, 6);
        const BIG: (usize, usize) = (8, 10);
        let layout = buffer.layout();
        let middle = (left + layout.width as i32) / 2;
        let time = self.time().into_bytes();
        let glyphs = time.iter().map(|&letter| {
            let start = SMALL.0 * SMALL.1 * usize::from(letter - b' ');
            images.small_font.get(start..start + SMALL.0 * SMALL.1)
        });
        let first = middle - (SMALL.0 * time.len() / 2) as i32;
        for (x, glyph) in (first..).step_by(SMALL.0).zip(glyphs) {
            outlined(buffer, glyph.unwrap_or(&[]), SMALL, layout.at(x, TIME_ROW));
        }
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
            let first = match tone {
                Tone::Faster => Some(64),
                Tone::Slower => Some(72),
                Tone::Same => None,
            };
            let coloured = glyph.iter().map(|&grey| match (first, grey) {
                (Some(first), 5..=14) => first + LIGHT[usize::from(grey - 5)],
                _ => grey,
            });
            let glyph: Vec<u8> = coloured.collect();
            outlined(buffer, &glyph, BIG, layout.at(x, GAP_ROW));
        }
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
    pub(super) fn new(best: Time, cars: &[Car], people: &Pedestrians, clock: Clock) -> Practice {
        Practice {
            cars: cars.to_vec(),
            people: people.clone(),
            clock,
            best,
            ended: None,
            shown: 0,
            laps: Vec::new(),
        }
    }

    /// After the zones' check of a tick that `car` began on lap `lap`: a lap done is told
    /// against the best, and the next one starts with the turbo full.
    pub(super) fn check(&mut self, lap: i32, car: &mut Car, laps: &Laps) {
        if car.lap == lap {
            return;
        }
        car.lap = car.lap.min(MOST_LAPS);
        car.handling.turbo = FULL_BAR;
        let time = time(laps.last_lap);
        let known = self.best != [0; 3];
        // A damaged file's best can be any number.
        let gap = hundredths(time).saturating_sub(hundredths(self.best));
        self.ended = Some(LapEnd {
            time,
            gap: known.then_some(gap),
        });
        self.shown = LAP_SHOWN;
        if !known || gap < 0 {
            self.best = time;
        }
        self.laps.push(time);
    }

    /// The last lap's end over the track's view, which starts at column `left`, and `between`
    /// ticks fewer left of it.
    pub(super) fn draw(
        &mut self,
        buffer: &mut Buffer,
        images: &HudImages,
        left: i32,
        between: i32,
    ) {
        let Some(ended) = self.ended.filter(|_| self.shown > 0) else {
            return;
        };
        if let Some(hd) = &mut buffer.hd {
            hd.lap_end(ended);
        }
        ended.draw(buffer, images, left);
        self.shown -= between;
    }
}

impl Race {
    /// The laps of a practice race driven since the last call.
    pub(crate) fn take_laps(&mut self) -> Vec<Time> {
        let practice = self.practice.as_mut();
        practice.map_or_else(Vec::new, |practice| std::mem::take(&mut practice.laps))
    }

    /// Whether the player asks to start again: Backspace, unless one of their controls is; each
    /// press counts once.
    pub(super) fn retry_asked(&self, keys: &mut Keys) -> bool {
        let asked = keys.held(RETRY_KEY) && !self.controls.contains(&u32::from(RETRY_KEY));
        if asked {
            keys.release(RETRY_KEY);
        }
        asked
    }

    /// The race from the end of its countdown again: all but the track's picture and the race's
    /// switches as it was on the grid, and its frame drawn.
    pub(super) fn retry(&mut self, sound: &mut Sound) {
        let Some(practice) = &mut self.practice else {
            return;
        };
        practice.ended = None;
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

    fn practice(best: Time) -> Practice {
        Practice {
            cars: Vec::new(),
            people: Pedestrians::default(),
            clock: Clock::default(),
            best,
            ended: None,
            shown: 0,
            laps: Vec::new(),
        }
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
        practice.ended.expect("a lap")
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
