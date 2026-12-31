//! The lap times of a race of the campaign (DeadRally's,
//! docs/design/2026-12-30-lap-times-design.md): as the player ends a lap, its time and the gap to
//! the best before it show as in a practice ([`super::practice`]). The best is the game's personal
//! best lap on the circuit with the car, then the race's own once that is better.

use super::buffer::Buffer;
use super::hud::HudImages;
use super::laps::{LAP_SHOWN, Time, time};
use super::told::{Area, LapEnd, Teller, Told};

#[derive(Debug)]
pub(super) struct LapTimes {
    /// `[0; 3]` without one.
    best: Time,
    teller: Teller,
}

impl LapTimes {
    pub(super) fn new(best: Time) -> LapTimes {
        LapTimes {
            best,
            teller: Teller::default(),
        }
    }

    /// The player's lap of `ticks` is over.
    pub(super) fn lap_over(&mut self, ticks: i32) {
        let ended = LapEnd::new(time(ticks), self.best);
        self.teller.tell(Told::Lap(ended), LAP_SHOWN);
        if ended.is_best() {
            self.best = ended.time;
        }
    }

    /// Whether a lap's end shows.
    pub(super) fn tells(&self) -> bool {
        self.teller.telling().is_some()
    }

    /// `between` ticks go by in which something else has its place.
    pub(super) fn wait(&mut self, between: i32) {
        self.teller.wait(between);
    }

    /// The last lap's end over the track's view, which starts at column `left`, `between` ticks
    /// after the last frame; but not over the original's own `notes` on the track.
    pub(super) fn draw(
        &mut self,
        buffer: &mut Buffer,
        images: &HudImages,
        (left, between): (i32, i32),
        notes: &[Area],
    ) {
        self.teller.draw(buffer, images, (left, between), notes);
    }
}

#[cfg(test)]
mod tests {
    use super::super::buffer::Layout;
    use super::super::hd::TIME_ROW;
    use super::super::told::Tone;
    use super::*;

    /// The race's own best takes over from the player's once it is better, so that a lap is green
    /// only when it is the best there has been; and the first lap ever has a time alone.
    #[test]
    fn a_lap_is_told_against_the_player_s_best_then_the_race_s() {
        let laps = [70 * 25, 70 * 23, 70 * 24];
        for (best, gaps) in [
            ([0, 24, 0], [Some(100), Some(-100), Some(100)]),
            ([0; 3], [None, Some(-200), Some(100)]),
        ] {
            let mut lap_times = LapTimes::new(best);
            let told = laps.map(|ticks| {
                lap_times.lap_over(ticks);
                lap_times.teller.telling()
            });
            for ((told, ticks), gap) in told.into_iter().zip(laps).zip(gaps) {
                let time = time(ticks);
                let medal = None;
                assert_eq!(told, Some(Told::Lap(LapEnd { time, gap, medal })));
            }
        }
        let ended = LapEnd::new([0, 23, 0], [0, 24, 0]);
        assert_eq!(ended.gap(), Some(("-1.00".to_owned(), Tone::Faster)));
    }

    /// What a pick-up gave is the original's to write: where it floats through the lap's end, that
    /// is not there; it is back once the way is free, and gone when its ticks are over.
    #[test]
    fn it_makes_way_for_a_note_of_the_original_s() {
        let images = HudImages::plain(9, 14);
        let note = |left: i32, top: i32| Area {
            left,
            top,
            right: left + 24,
            foot: top + 6,
        };
        let mut lap_times = LapTimes::new([0, 24, 0]);
        lap_times.lap_over(70 * 25);
        // The view's middle is column 192, and the time 66 columns wide.
        let mut shows = |notes: &[Area]| {
            let mut buffer = Buffer::new(Layout::ORIGINAL);
            lap_times.draw(&mut buffer, &images, (64, 21), notes);
            buffer.picture().iter().any(|&pixel| pixel != 0)
        };
        let empty = Area {
            right: 180,
            ..note(180, 12)
        };
        for (notes, shown) in [
            (vec![], true),
            (vec![note(180, 12)], false),
            (vec![note(20, 100), note(136, TIME_ROW)], false),
            (vec![note(180, 26)], false),
            (vec![note(130, 12), note(228, 12), note(180, 29)], true),
            (vec![empty], true),
        ] {
            assert_eq!(shows(&notes), shown, "{notes:?}");
        }
        let left = (0..20).take_while(|_| shows(&[])).count();
        assert_eq!(left, 4, "210 ticks in all");
    }
}
