//! What the player is told over the HD race's track (DeadRally's, [`super::super::told`]): at a
//! lap's end its time, and under it the gap to the best and the medal it wins, and within a practice's lap the gap alone,
//! in the middle of the view's top, wherever the status bar leaves off.

use super::super::told::{Area, LapEnd, Told, Tone, gap_text};
use super::letters::{GAP, Ink, LAP, SMALL, Size, WITHIN};
use super::moment::Piece;
use super::{Hd, TIMES};

/// Their first rows, in the original's pixels.
pub(in crate::race) const TIME_ROW: i32 = 8;
pub(in crate::race) const GAP_ROW: i32 = 17;
pub(in crate::race) const WITHIN_ROW: i32 = 18;
/// A medal's without a gap over it, and with one.
pub(in crate::race) const MEDAL_ROWS: [i32; 2] = [18, 31];

fn ink(tone: Tone) -> Ink {
    // The turbo bar's green and red, and the light of each at the top.
    let (top, foot) = match tone {
        Tone::Faster => (70.0, 68.4),
        Tone::Slower => (77.6, 76.0),
        Tone::Same => (Ink::WHITE.top, Ink::WHITE.foot),
    };
    Ink {
        top,
        foot,
        ..Ink::WHITE
    }
}

impl Hd {
    /// What the player is told for the race's next frame.
    pub(in crate::race) fn tell(&mut self, told: Told) {
        self.next.pieces.push(Piece::Told(told));
    }

    /// It, but not over a note of the original's on the track among the frame's `pieces`.
    pub(super) fn show_told(&mut self, told: &Told, pieces: &[Piece]) {
        let area = told.area(LAP.cell, self.middle(), TIMES);
        let mut notes = pieces.iter().filter_map(|piece| match piece {
            Piece::Note(text, at, _) => {
                let (left, top) = self.in_picture(*at);
                Some(Area {
                    left,
                    top,
                    right: left + SMALL.cell * text.len() as i32,
                    foot: top + SMALL.cell,
                })
            }
            _ => None,
        });
        if area.is_some_and(|area| notes.any(|note| area.meets(note))) {
            return;
        }
        match told {
            Told::Lap(ended) => self.show_lap_end(*ended),
            Told::Within(gap) => {
                let (gap, tone) = gap_text(*gap);
                self.write_in_the_middle(&gap, WITHIN_ROW, WITHIN, ink(tone));
            }
            Told::Ghost(on) => {
                self.write_in_the_middle(Told::ghost(*on), TIME_ROW, LAP, Ink::WHITE);
            }
            Told::Smart => self.write_in_the_middle(Told::SMART, TIME_ROW, LAP, Ink::WHITE),
            Told::Rules(lines) => {
                for line in &**lines {
                    let size = if line.big { GAP } else { LAP };
                    self.write_in_the_middle(&line.text, line.row, size, ink(line.tone));
                }
            }
        }
    }

    fn show_lap_end(&mut self, ended: LapEnd) {
        let time = ended.time();
        self.write_in_the_middle(&time, TIME_ROW, LAP, Ink::WHITE);
        if let Some((gap, tone)) = ended.gap() {
            self.write_in_the_middle(&gap, GAP_ROW, GAP, ink(tone));
        }
        if let Some((medal, row)) = ended.medal() {
            self.write_in_the_middle(&medal, row, LAP, Ink::WHITE);
        }
    }

    fn middle(&self) -> i32 {
        (self.left + self.width as i32) / 2
    }

    fn write_in_the_middle(&mut self, text: &str, row: i32, size: &Size, ink: Ink) {
        let at = (
            self.middle() - size.cell * text.len() as i32 / 2,
            row * TIMES,
        );
        let picture = &mut self.picture;
        self.letters.write(picture, text.as_bytes(), at, size, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::intro::HUD;
    use super::super::SCALE;
    use super::super::tests::{all_of, alone, bar, car, hd, shown};
    use super::*;

    /// A frame with the end of a lap `gap` off the best, the bar `left` columns in; where of the
    /// picture it is not the track.
    fn inked(hd: &mut Hd, gap: Option<i32>, left: i32) -> Vec<(usize, usize, u8)> {
        all_of(hd, 99);
        hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, left);
        let time = [0, 24, 31];
        hd.tell(Told::Lap(LapEnd {
            time,
            gap,
            medal: None,
        }));
        if left == HUD as i32 {
            hd.status_bar(alone(), bar(&alone()));
        } else {
            hd.small_board(shown().instruments, vec![4; 64 * 32]);
        }
        hd.show(None);
        let width = hd.width;
        let pixels = hd.picture.pixels.iter().enumerate();
        pixels
            .map(|(at, &pixel)| (at % width, at / width, pixel))
            .filter(|&(x, _, pixel)| x >= HUD * SCALE && pixel != 99)
            .collect()
    }

    /// The lap's end stands where the original's picture has it: in the middle between the
    /// status bar, or the small board's side when it is away, and the right side; and it is
    /// green or red.
    #[test]
    fn it_stands_in_the_middle_of_the_view_in_its_colour() {
        for (columns, left) in [(320, 64), (384, 64), (384, 0)] {
            for (gap, ramp) in [(-42, 64..72), (37, 72..80)] {
                let mut hd = hd(columns);
                let inked = inked(&mut hd, Some(gap), left);
                let (first, last) = (
                    inked.iter().map(|at| at.0).min().unwrap(),
                    inked.iter().map(|at| at.0).max().unwrap(),
                );
                let middle = (left as usize + columns) * SCALE / 2;
                assert!(
                    (first + last).abs_diff(2 * middle) < 40,
                    "{first} to {last}"
                );
                let rows = |rows: std::ops::Range<i32>| {
                    let rows = rows.start as usize * SCALE..rows.end as usize * SCALE;
                    inked.iter().filter(move |at| rows.contains(&at.1))
                };
                assert!(rows(0..TIME_ROW - 2).chain(rows(30..200)).next().is_none());
                let coloured = |rows: &mut dyn Iterator<Item = &(usize, usize, u8)>| {
                    rows.filter(|at| ramp.contains(&at.2)).count()
                };
                assert_eq!(coloured(&mut rows(TIME_ROW..GAP_ROW - 3)), 0);
                assert!(coloured(&mut rows(GAP_ROW..GAP_ROW + 11)) > 1_000, "{gap}");
            }
        }
    }

    /// The first lap ever has a time and nothing under it.
    #[test]
    fn a_first_lap_has_only_its_time() {
        let mut hd = hd(384);
        let inked = inked(&mut hd, None, 64);
        assert!(inked.len() > 1_000);
        let foot = (GAP_ROW as usize - 1) * SCALE;
        assert!(inked.iter().all(|at| at.1 < foot));
    }

    /// A note of the original's on the track is not written over in this picture either, whose view
    /// can have it elsewhere than the original's.
    #[test]
    fn it_makes_way_for_a_note_on_the_track() {
        let shows = |note: (i32, i32)| {
            let mut hd = hd(384);
            all_of(&mut hd, 99);
            hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, 64);
            hd.show(None);
            let (x, y) = hd.view().expect("the race moves");
            hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, 64);
            // The view's own columns, from the status bar on.
            hd.note(
                b"$500".to_vec(),
                (x + note.0 * TIMES, y + note.1 * TIMES),
                100,
            );
            let time = [0, 24, 31];
            hd.tell(Told::Lap(LapEnd {
                time,
                gap: Some(37),
                medal: None,
            }));
            hd.show(None);
            let red = |pixel: &&u8| (72..80).contains(*pixel);
            hd.picture.pixels.iter().filter(red).count() > 1_000
        };
        // The view is 320 of the original's pixels wide, its middle at 160.
        for at in [(150, 10), (100, 6), (195, 25)] {
            assert!(!shows(at), "{at:?}");
        }
        for at in [(90, 10), (204, 10), (150, 30), (150, 100)] {
            assert!(shows(at), "{at:?}");
        }
    }
}
