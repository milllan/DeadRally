//! How large the 3D view's frames are: as large as the computer keeps up with, found out from race to
//! race and kept in the config file. Within a race the size does not change.

use deadrally_gamedata::VIEW_ROWS;

/// The work on a frame, in seconds, that leaves a computer's other programs and a slower moment some
/// room before the next one of a screen of 60 Hz; and how many of so many frames may take longer, five
/// seconds of them.
const LIMIT: f64 = 0.012;
const MAY: u32 = 15;
const WEIGHED: u32 = 300;
/// A race is easy if all but one of so many of its frames took no longer than this. The next size has
/// 1.44 or 1.56 times as many pixels, so that it takes at most 11 ms where this one takes 7: a computer
/// that goes up does not have to come down again, unless it gets slower.
const EASY: f64 = 0.007;
const BUT: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// The rows of this race's frames, and of the next one's.
    rows: u32,
    next: u32,
    /// The last frames, and how many of them took too long; whether they were too many at any time.
    frames: u32,
    late: u32,
    too_slow: bool,
    /// All of the race's, and how many of them were not easy.
    all: u32,
    hard: u32,
}

impl Pace {
    /// The first race has so many rows.
    pub fn new(rows: u32) -> Pace {
        Pace {
            rows,
            next: rows,
            frames: 0,
            late: 0,
            too_slow: false,
            all: 0,
            hard: 0,
        }
    }

    /// A frame took so many seconds of work.
    pub fn add(&mut self, work: f64) {
        self.all += 1;
        self.hard += u32::from(work > EASY);
        self.frames += 1;
        self.late += u32::from(work > LIMIT);
        if self.frames == WEIGHED {
            if self.late > MAY {
                // At once, for the player may end the game in the middle of a race that stutters.
                self.too_slow = true;
                self.next = self.size(1);
            }
            (self.frames, self.late) = (0, 0);
        }
    }

    /// Another race begins, or this one has ended; a race of a few seconds says nothing.
    pub fn end_race(&mut self) {
        if !self.too_slow && self.all >= WEIGHED && self.hard * BUT <= self.all {
            self.next = self.size(-1);
        }
        *self = Pace {
            rows: self.rows,
            ..Pace::new(self.next)
        };
    }

    pub fn begin_race(&mut self) {
        self.end_race();
        self.rows = self.next;
    }

    /// So many sizes smaller than this race's, as far as there are any.
    fn size(&self, smaller: isize) -> u32 {
        let now = VIEW_ROWS.iter().position(|&rows| rows == self.rows);
        let to = now.unwrap_or(0).saturating_add_signed(smaller);
        VIEW_ROWS[to.min(VIEW_ROWS.len() - 1)]
    }

    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// What is kept for the next start.
    pub fn next(&self) -> u32 {
        self.next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A race of so many frames, of which one in `one_in` takes `slow`, the others `usual`.
    fn race(pace: &mut Pace, frames: u32, usual: f64, (one_in, slow): (u32, f64)) {
        pace.begin_race();
        for frame in 1..=frames {
            pace.add(if frame % one_in == 0 { slow } else { usual });
        }
    }

    /// A computer that stutters has one size less in the next race, down to the smallest, and not before:
    /// a picture that changes while one drives is worse than either.
    #[test]
    fn a_slow_race_has_the_next_one_smaller() {
        let mut pace = Pace::new(960);
        for (now, next) in [(960, 800), (800, 640), (640, 640)] {
            race(&mut pace, 1000, 0.010, (10, LIMIT * 1.1));
            assert_eq!((pace.rows(), pace.next()), (now, next));
        }
        // A moment alone is none, nor is it easy.
        let mut pace = Pace::new(800);
        race(&mut pace, 1000, LIMIT, (40, 1.0));
        pace.end_race();
        assert_eq!(pace.next(), 800);
    }

    /// A fast one goes up by one size once the race is over, and a race that was left at once counts as
    /// little as the end that the game gives each more than once.
    #[test]
    fn an_easy_race_has_the_next_one_larger() {
        let mut pace = Pace::new(640);
        for (now, next) in [(640, 800), (800, 960), (960, 960)] {
            race(&mut pace, 1000, EASY, (21, LIMIT));
            assert_eq!(pace.rows(), now);
            pace.end_race();
            pace.end_race();
            assert_eq!((pace.rows(), pace.next()), (now, next));
        }
        let mut pace = Pace::new(800);
        race(&mut pace, WEIGHED - 1, 0.001, (1000, 1.0));
        race(&mut pace, 1000, 0.001, (19, EASY * 1.1));
        pace.end_race();
        assert_eq!(pace.next(), 800, "left at once, and hard too often");
    }

    /// Up, and there it takes as much longer as it has more pixels: it stays, and does not go to and fro.
    #[test]
    fn what_was_easy_is_not_too_slow_when_it_is_larger() {
        for [larger, smaller] in VIEW_ROWS.array_windows().copied() {
            let more = f64::from(larger * larger) / f64::from(smaller * smaller);
            let mut pace = Pace::new(smaller);
            race(&mut pace, 1000, EASY, (1000, 1.0));
            race(&mut pace, 1000, EASY * more, (1000, 1.0));
            pace.end_race();
            assert_eq!(pace.next(), larger);
        }
    }
}
