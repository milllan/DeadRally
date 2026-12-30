//! What a practice race tells over the HD race's track (DeadRally's,
//! [`super::super::practice`]): at a lap's end its time, and under it the gap to the best, and
//! within a lap the gap alone, in the middle of the view's top, wherever the status bar leaves off.

use super::super::practice::{LapEnd, Told, Tone, gap_text};
use super::letters::{GAP, Ink, LAP, Size, WITHIN};
use super::moment::Piece;
use super::{Hd, TIMES};

/// Their first rows, in the original's pixels.
pub(in crate::race) const TIME_ROW: i32 = 8;
pub(in crate::race) const GAP_ROW: i32 = 17;
pub(in crate::race) const WITHIN_ROW: i32 = 18;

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
    /// What a practice tells for the race's next frame.
    pub(in crate::race) fn tell(&mut self, told: Told) {
        self.next.pieces.push(Piece::Told(told));
    }

    pub(super) fn show_told(&mut self, told: Told) {
        match told {
            Told::Lap(ended) => self.show_lap_end(ended),
            Told::Within(gap) => {
                let (gap, tone) = gap_text(gap);
                self.write_in_the_middle(&gap, WITHIN_ROW, WITHIN, ink(tone));
            }
            Told::Ghost(on) => {
                self.write_in_the_middle(Told::ghost(on), TIME_ROW, LAP, Ink::WHITE);
            }
        }
    }

    fn show_lap_end(&mut self, ended: LapEnd) {
        let time = ended.time();
        self.write_in_the_middle(&time, TIME_ROW, LAP, Ink::WHITE);
        if let Some((gap, tone)) = ended.gap() {
            self.write_in_the_middle(&gap, GAP_ROW, GAP, ink(tone));
        }
    }

    fn write_in_the_middle(&mut self, text: &str, row: i32, size: &Size, ink: Ink) {
        let middle = (self.left + self.width as i32) / 2;
        let at = (middle - size.cell * text.len() as i32 / 2, row * TIMES);
        let picture = &mut self.picture;
        self.letters.write(picture, text.as_bytes(), at, size, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::intro::HUD;
    use super::super::super::practice::tests::ended;
    use super::super::SCALE;
    use super::super::tests::{all_of, alone, bar, car, hd, shown};
    use super::*;

    /// A frame with the end of a lap `gap` off the best, the bar `left` columns in; where of the
    /// picture it is not the track.
    fn inked(hd: &mut Hd, gap: Option<i32>, left: i32) -> Vec<(usize, usize, u8)> {
        all_of(hd, 99);
        hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, left);
        hd.tell(Told::Lap(ended([0, 24, 31], gap)));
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
}
