//! What DeadRally tells the player at the top of the track's view, in the middle, in both pictures
//! ([`super::hd`] has the other): at a lap's end its time and the gap to the best before it, in a
//! practice ([`super::practice`]) and in a race ([`super::lap_times`]), what else a practice says
//! there, and at a race's start who its opponents are when they are not the original's.

use std::rc::Rc;

use super::buffer::Buffer;
use super::hd::{GAP_ROW, MEDAL_ROWS, TIME_ROW, WITHIN_ROW};
use super::hud::HudImages;
use super::laps::{Time, hundredths};
use super::semaphore;
use crate::medals::Medal;

/// What the player is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Told {
    Lap(LapEnd),
    /// In a practice, the gap to the ghost's lap within the lap, in hundredths.
    Within(i32),
    /// And whether the ghost shows from now on.
    Ghost(bool),
    /// As a race starts, that DeadRally's own opponents drive in it.
    Smart,
    /// What the race's rules say ([`super::rules`]).
    Rules(Rc<[Line]>),
}

/// A line of what the rules say: in larger letters in the HD picture when `big`, whose rows and the
/// original's it starts at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) text: String,
    pub(super) row: i32,
    pub(super) big: bool,
    pub(super) tone: Tone,
}

impl Told {
    pub(super) fn ghost(on: bool) -> &'static str {
        if on { "GHOST ON" } else { "GHOST OFF" }
    }

    pub(super) const SMART: &'static str = "SMART OPPONENTS";

    /// The column its lines stand round in a picture `times` the original's size, its letters and
    /// its larger ones `cells` wide, of whose view `middle` is the middle and `right` the end: the
    /// middle, or as far left of it as the widest line needs to end before the start's lights and
    /// the end's flag, which come over it. A lap's end and what a practice says are narrow enough.
    pub(super) fn column(&self, (middle, right): (i32, i32), cells: (i32, i32), times: i32) -> i32 {
        let wide = |text: &str, cell: i32| cell * text.len() as i32;
        let widest = match self {
            Told::Smart => wide(Told::SMART, cells.0),
            Told::Rules(lines) => {
                let cell = |line: &Line| if line.big { cells.1 } else { cells.0 };
                let wide = lines.iter().map(|line| wide(&line.text, cell(line)));
                wide.max().unwrap_or(0)
            }
            Told::Lap(_) | Told::Within(_) | Told::Ghost(_) => return middle,
        };
        // And the dark edge of its last letter.
        let end = right - (semaphore::WIDTH as i32 + 2) * times;
        middle.min(end - widest / 2)
    }
}

/// What shows of a lap as it ends: its time, and how many hundredths it is off the best before
/// it, if there was one; and in a practice the medal it wins, if the player had no better one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LapEnd {
    pub(super) time: Time,
    pub(super) gap: Option<i32>,
    pub(super) medal: Option<Medal>,
}

/// The colours of a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Faster,
    Slower,
    Same,
}

impl LapEnd {
    /// A lap of `time` against one of `best`, `[0; 3]` without one.
    pub(super) fn new(time: Time, best: Time) -> LapEnd {
        let gap = gap(time, best);
        LapEnd {
            time,
            gap,
            medal: None,
        }
    }

    /// Whether it is the first lap or better than the best.
    pub(super) fn is_best(self) -> bool {
        self.gap.is_none_or(|gap| gap < 0)
    }

    pub(super) fn time(self) -> String {
        let [minutes, seconds, hundredths] = self.time;
        format!("LAP {minutes}:{seconds:02}.{hundredths:02}")
    }

    pub(super) fn gap(self) -> Option<(String, Tone)> {
        self.gap.map(gap_text)
    }

    /// The word on its medal and its row: under the gap, or in its place where there is none.
    pub(super) fn medal(self) -> Option<(String, i32)> {
        let row = MEDAL_ROWS[usize::from(self.gap.is_some())];
        self.medal
            .map(|medal| (format!("{} MEDAL", medal.name()), row))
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
pub(super) fn gap(time: Time, best: Time) -> Option<i32> {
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
    /// Its time and its medal in the small font and its gap in the big digits, round the column
    /// `middle`.
    fn draw(self, buffer: &mut Buffer, images: &HudImages, middle: i32) {
        let layout = buffer.layout();
        let time = (&*self.time(), Tone::Same);
        write_small(buffer, images, time, (middle, TIME_ROW));
        if let Some((medal, row)) = self.medal() {
            write_small(buffer, images, (&medal, Tone::Same), (middle, row));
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

/// The letters of the small font, and the big digits.
const SMALL: (usize, usize) = (6, 6);
const BIG: (usize, usize) = (8, 10);

/// `text` in the small font, round the column `middle`.
fn write_small(
    buffer: &mut Buffer,
    images: &HudImages,
    (text, tone): (&str, Tone),
    (middle, row): (i32, i32),
) {
    let layout = buffer.layout();
    let glyphs = text.bytes().map(|letter| {
        let start = SMALL.0 * SMALL.1 * usize::from(letter - b' ');
        images.small_font.get(start..start + SMALL.0 * SMALL.1)
    });
    let first = middle - (SMALL.0 * text.len() / 2) as i32;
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

/// A rectangle of a picture: its left, its top, and where it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Area {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) foot: i32,
}

impl Area {
    /// Whether they have a pixel in common; an empty one has none.
    pub(super) fn meets(self, other: Area) -> bool {
        self.left.max(other.left) < self.right.min(other.right)
            && self.top.max(other.top) < self.foot.min(other.foot)
    }
}

impl Told {
    /// Where a lap's end is written, with the line round it, in a picture `times` the original's
    /// size, its letters `cell` wide round the column `middle`: its time is the wider of its lines.
    /// What only a practice tells has nothing to make way for.
    pub(super) fn area(&self, cell: i32, middle: i32, times: i32) -> Option<Area> {
        let Told::Lap(ended) = self else {
            return None;
        };
        let half = cell * ended.time().len() as i32 / 2 + times;
        Some(Area {
            left: middle - half,
            top: (TIME_ROW - 1) * times,
            right: middle + half,
            foot: (GAP_ROW + BIG.1 as i32 + 1) * times,
        })
    }
}

/// What the player was told last, and the ticks it still shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Teller {
    told: Option<Told>,
    shown: i32,
}

impl Teller {
    pub(super) fn tell(&mut self, told: Told, shown: i32) {
        (self.told, self.shown) = (Some(told), shown);
    }

    /// What shows now.
    pub(super) fn telling(&self) -> Option<Told> {
        self.told.clone().filter(|_| self.shown > 0)
    }

    /// `between` ticks go by in which something else has its place.
    pub(super) fn wait(&mut self, between: i32) {
        self.shown = (self.shown - between).max(0);
    }

    /// It over the track's view, which starts at column `left`, and `between` ticks fewer left of
    /// it; but not over the original's own `notes` on the track.
    pub(super) fn draw(
        &mut self,
        buffer: &mut Buffer,
        images: &HudImages,
        (left, between): (i32, i32),
        notes: &[Area],
    ) {
        let Some(told) = self.telling() else {
            return;
        };
        self.shown -= between;
        if let Some(hd) = &mut buffer.hd {
            hd.tell(told.clone());
        }
        let right = buffer.layout().width as i32;
        let small = SMALL.0 as i32;
        let middle = told.column(((left + right) / 2, right), (small, small), 1);
        let area = told.area(small, middle, 1);
        if area.is_some_and(|area| notes.iter().any(|note| area.meets(*note))) {
            return;
        }
        match told {
            Told::Lap(ended) => ended.draw(buffer, images, middle),
            Told::Within(gap) => {
                let (gap, tone) = gap_text(gap);
                write_small(buffer, images, (&gap, tone), (middle, WITHIN_ROW));
            }
            Told::Ghost(on) => {
                let text = (Told::ghost(on), Tone::Same);
                write_small(buffer, images, text, (middle, TIME_ROW));
            }
            Told::Smart => {
                let text = (Told::SMART, Tone::Same);
                write_small(buffer, images, text, (middle, TIME_ROW));
            }
            Told::Rules(lines) => {
                for line in &*lines {
                    write_small(buffer, images, (&line.text, line.tone), (middle, line.row));
                }
            }
        }
    }
}
