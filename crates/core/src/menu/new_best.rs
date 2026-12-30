//! DeadRally's personal best of the game as a race ends (docs/design/2026-10-13-personal-best-design.md)
//! and, in an HD game, the word on the results when that made it better
//! (docs/design/2026-12-30-lap-times-design.md): beside the race's time and its best lap, by how
//! much. A first time has nothing to be better than, and the results say nothing of it.

use super::Menu;
use crate::canvas::{Canvas, at};

/// The word is in the medium font under its time, its right edge the longest time's, this far under
/// the row's line; and how far the rows over it go up for it, into the gap over the race's heading.
const RIGHT: usize = 611;
const DOWN: usize = 14;
const ROOM: usize = 7;

/// How much better the last race's whole time and its best lap were than the player's best before
/// it, in hundredths; none where they were not, or there was none, or the game is not an HD one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Gains {
    race: Option<i32>,
    lap: Option<i32>,
}

/// How many hundredths `time` is better than the best `before` it.
fn gain(time: [i32; 3], before: Option<[u32; 3]>) -> Option<i32> {
    // A damaged file's best can be any number; the sums wrap.
    let total = super::results::clock_total;
    let before = total(before?.map(|part| part as i32));
    let time = total(time);
    (0 < time && time < before).then(|| before - time)
}

impl Gains {
    /// How far up the statistics' rows of the race are, down to its time, and that of its best lap.
    pub(super) fn rows_up(self) -> [usize; 2] {
        let room = |gain: Option<i32>| if gain.is_some() { ROOM } else { 0 };
        [room(self.race) + room(self.lap), room(self.lap)]
    }
}

impl Menu {
    /// The race's best lap and, driven to its end, the race's time, each kept when it is the
    /// player's first or better, whatever the records; and by how much, which only now is known.
    pub(super) fn keep_personal_best(&mut self) {
        let race = self.campaign.entered_race.unwrap_or(0);
        let circuit = self.records_circuit(race);
        let car = self.campaign.player().car.clamp(0, 5) as usize;
        let (lap, time) = (self.outcome.best_lap, self.outcome.race_time);
        let (laps, whole) = (self.outcome.laps, self.outcome.whole);
        let says = self.has_hd_extras();
        let best = &mut self.campaign.personal_best;
        self.gains = Gains::default();
        if says {
            self.gains.lap = gain(lap, best.lap(circuit, car));
        }
        best.keep_lap(circuit, car, lap.map(|part| part as u32));
        if whole {
            if says {
                self.gains.race = gain(time, best.race(circuit, laps, car));
            }
            best.keep_race(circuit, laps, car, time.map(|part| part as u32));
        }
    }

    /// The word on the statistics after a race, under its time and its best lap, whose rows are on
    /// these lines.
    pub(super) fn draw_new_bests(&self, canvas: &mut Canvas, lines: [usize; 2]) {
        let medium = &self.graphics.medium;
        for (gain, y) in [self.gains.race, self.gains.lap].into_iter().zip(lines) {
            if let Some(gain) = gain {
                let text = format!("NEW BEST -{}.{:02}", gain / 100, gain % 100);
                let pen = RIGHT.saturating_sub(medium.width(text.as_bytes()));
                medium.draw(canvas, text.as_bytes(), at(pen, y + DOWN));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a better time is told, by what the two times shown differ. A first one is no gain; nor
    /// is a race left without a lap, however bad the best was; and a damaged file's best leaves the
    /// results standing.
    #[test]
    fn a_gain_is_what_a_better_time_takes_off_the_best_before_it() {
        assert_eq!(gain([0, 31, 7], Some([0, 31, 45])), Some(38));
        assert_eq!(gain([1, 59, 98], Some([2, 0, 3])), Some(5));
        assert_eq!(gain([0, 31, 45], Some([0, 31, 45])), None);
        assert_eq!(gain([0, 31, 46], Some([0, 31, 45])), None);
        assert_eq!(gain([0, 31, 7], None), None);
        assert_eq!(gain([0, 0, 0], Some([0, 31, 45])), None);
        for best in [0x7FFF_FFFFu32, 0x8000_0000, u32::MAX] {
            let _ = gain([0, 31, 7], Some([best / 6000, best / 100 % 60, best % 100]));
        }
    }
}
