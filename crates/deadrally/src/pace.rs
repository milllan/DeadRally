//! How large the 3D view's frames are: as large as the screen still gets them in time, found out from
//! race to race and kept in the config file. Within a race the size does not change. How it was measured
//! that the screen shows what is said here is in docs/design/2027-01-01-3d-speed-design.md, § 5.

use deadrally_gamedata::VIEW_ROWS;

/// So many frames say something: five seconds of them. Of the last so many half counts from then on, or a
/// long race would hide how it goes now.
const WEIGHED: u32 = 300;
const LATELY: u32 = 3600;
/// One frame in so many may come too late: one a second and a half, and it is hardly seen.
const MAY: u32 = 100;
/// A frame may stay for as many whole refreshes as go into this, in seconds; with a little to spare, as
/// the screen's rate may be told a little wrong.
const ENOUGH: f64 = 1.0 / 60.0;
const TO_SPARE: f64 = 1.004;
/// So much of a refresh a frame has to be behind to be too late for it. A present comes back a little
/// early or late.
const BEHIND: f64 = 0.8;
/// To wait that long for the screen, in seconds, is no matter of the frame: SDL gives up then, as nobody
/// sees the window. A present in one that is seen took 28 ms at most in 53,610 frames.
const UNSEEN: f64 = 0.050;
/// So many easy races in a row are wanted for a larger size once one was too much, and after the next that
/// was so many times as many; but never more than that.
const LONGER: u32 = 3;
const LONGEST: u32 = 9;
/// A window of any size shows the sizes up to this one; for a larger one it has to have as many rows.
const ANY_WINDOW: u32 = 960;

/// How long a frame took, in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Took {
    /// From the last one shown to this one.
    pub since: f64,
    /// How much of that the game waited for the screen.
    pub waited: f64,
    /// How much of it grows with the frame's pixels: the chip at work, and the way back from it.
    pub pixels: f64,
}

/// Counts the frames that come too late. One that takes longer than a refresh need not be: the last one
/// was shown early, and the next may be quick. So what each is behind the screen adds up, and once that is
/// a refresh this one went by without a new frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Lag {
    behind: f64,
    late: u32,
}

impl Lag {
    /// A frame took so many refreshes.
    fn add(&mut self, refreshes: f64) {
        self.behind = (self.behind + refreshes - 1.0).max(0.0);
        if self.behind >= BEHIND {
            (self.behind, self.late) = (0.0, self.late + 1);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// The rows of this race's frames, and of the next one's; and the most the window has use for.
    rows: u32,
    next: u32,
    most: u32,
    /// This race's frames, how many of them came too late, and how many would have with the next larger
    /// size.
    frames: u32,
    now: Lag,
    larger: Lag,
    /// How many races in a row were easy, and how many it takes for a larger size.
    easy: u32,
    wanted: u32,
}

impl Pace {
    /// The first race has so many rows.
    pub fn new(rows: u32) -> Pace {
        Pace {
            rows,
            next: rows,
            most: VIEW_ROWS[0],
            frames: 0,
            now: Lag::default(),
            larger: Lag::default(),
            easy: 0,
            wanted: 1,
        }
    }

    /// A frame has been shown that came right after another, on a screen with a `refresh` of so many
    /// seconds.
    pub fn add(&mut self, took: Took, refresh: f64) {
        let beat = beat(refresh);
        if took.waited >= UNSEEN {
            return self.pause();
        }
        self.now.add(took.since / beat);
        let more = f64::from(self.size(-1).pow(2)) / f64::from(self.rows.pow(2)) - 1.0;
        let own = took.since - took.waited;
        self.larger.add((own + took.pixels * more) / beat);
        self.frames += 1;
        if self.frames.is_multiple_of(WEIGHED) {
            // At once, for the player may end the game in the middle of a race that stutters.
            self.next = if self.is_late() {
                self.size(1)
            } else {
                self.rows
            };
        }
        if self.frames == LATELY {
            self.frames /= 2;
            for lag in [&mut self.now, &mut self.larger] {
                // Rounded up, 37 of 3600 are still too many, and 36 are not.
                lag.late = lag.late.div_ceil(2);
            }
        }
    }

    /// The next frame does not come right after the last one.
    pub fn pause(&mut self) {
        (self.now.behind, self.larger.behind) = (0.0, 0.0);
    }

    fn is_late(&self) -> bool {
        self.now.late * MAY > self.frames
    }

    /// Another race begins, or this one has ended; a race of a few seconds says nothing.
    pub fn end_race(&mut self) {
        if self.frames >= WEIGHED {
            self.next = self.rows;
            if self.is_late() {
                self.next = self.size(1);
                (self.easy, self.wanted) = (0, (self.wanted * LONGER).min(LONGEST));
            } else if self.larger.late * MAY <= self.frames {
                self.easy += 1;
                if self.easy >= self.wanted {
                    (self.easy, self.next) = (0, self.size(-1));
                }
            } else {
                self.easy = 0;
            }
        }
        (self.frames, self.now, self.larger) = (0, Lag::default(), Lag::default());
    }

    /// The same, and the next one is for a window of so many rows.
    pub fn begin_race(&mut self, window: u32) {
        self.end_race();
        self.most = window.max(ANY_WINDOW);
        let most = self.next.min(self.most);
        let size = VIEW_ROWS.into_iter().find(|&rows| rows <= most);
        self.rows = size.unwrap_or(self.next);
    }

    /// So many sizes smaller than this race's, as far as there are any for the screen.
    fn size(&self, smaller: isize) -> u32 {
        let now = VIEW_ROWS.iter().position(|&rows| rows <= self.rows);
        let to = now.unwrap_or(0).saturating_add_signed(smaller);
        let size = VIEW_ROWS[to.min(VIEW_ROWS.len() - 1)];
        if size > self.most { self.rows } else { size }
    }

    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// What is kept for the next start.
    pub fn next(&self) -> u32 {
        self.next
    }
}

/// How long a frame may take on a screen with this `refresh`, in seconds: as many whole refreshes as fit
/// into a sixtieth of one, which on a screen of 144 Hz are two; and one refresh on a slower screen.
fn beat(refresh: f64) -> f64 {
    refresh * (ENOUGH * TO_SPARE / refresh).floor().max(1.0) * TO_SPARE
}

#[cfg(test)]
mod tests {
    use super::*;

    const HZ_60: f64 = 1.0 / 60.0;
    const SCREEN: u32 = 1600;

    /// A frame that took the processor and the chip so many seconds, and then waited for the screen.
    fn frame(processor: f64, chip: f64) -> Took {
        let waited = (HZ_60 - processor - chip).max(0.0);
        Took {
            since: processor + chip + waited,
            waited,
            pixels: chip,
        }
    }

    /// A race of so many of these frames, one after the other and again.
    fn race(pace: &mut Pace, frames: usize, these: &[Took]) {
        pace.begin_race(SCREEN);
        let frames = these.iter().cycle().take(frames);
        frames.for_each(|&took| pace.add(took, HZ_60));
    }

    /// A computer that is too slow has one size less in the next race, down to the smallest, and not
    /// before: a picture that changes while one drives is worse than either.
    #[test]
    fn a_race_whose_frames_come_too_late_has_the_next_one_smaller() {
        let mut pace = Pace::new(1200);
        for (now, next) in [(1200, 960), (960, 800), (800, 640), (640, 640)] {
            race(&mut pace, 1000, &[frame(0.008, 0.010)]);
            assert_eq!((pace.rows(), pace.next()), (now, next));
        }
    }

    /// What the player sees counts, and not the work: a frame that takes longer than a refresh is made up
    /// for by a quick one, and one a second that hangs, as another program has it, is no reason for a
    /// coarser picture in all of the next race.
    #[test]
    fn a_long_frame_now_and_then_is_not_too_late() {
        let mut pace = Pace::new(960);
        let after_it = Took {
            since: 2.0 * HZ_60 - 0.020,
            ..frame(0.006, 0.006)
        };
        race(&mut pace, 1000, &[frame(0.010, 0.010), after_it]);
        assert_eq!(pace.now.late, 0);
        let mut hangs = vec![frame(0.006, 0.008); 120];
        hangs.push(frame(0.080, 0.008));
        race(&mut pace, 1000, &hangs);
        assert!(pace.now.late > 3);
        pace.end_race();
        assert_eq!(pace.next(), 960);
    }

    /// A fast one goes up by one size once the race is over, as far as the screen has rows for it, and a
    /// race that was left at once counts as little as the end that the game gives each more than once.
    #[test]
    fn an_easy_race_has_the_next_one_larger() {
        let easy = [frame(0.004, 0.004)];
        let mut pace = Pace::new(640);
        for (now, next) in [(640, 800), (800, 960), (960, 1200), (1200, 1200)] {
            race(&mut pace, 1000, &easy);
            assert_eq!(pace.rows(), now);
            pace.end_race();
            pace.end_race();
            assert_eq!((pace.rows(), pace.next()), (now, next));
        }
        race(&mut pace, WEIGHED as usize - 1, &[frame(0.050, 0.050)]);
        pace.end_race();
        assert_eq!(pace.next(), 1200, "left at once");
        pace.begin_race(1080);
        (0..1000).for_each(|_| pace.add(easy[0], HZ_60));
        pace.end_race();
        assert_eq!((pace.rows(), pace.next()), (960, 960), "of 1080 rows");
    }

    /// What the driver does in a present is a part of the frame as the player sees it: thirty a second are
    /// too few, whether all are so or one in ten.
    #[test]
    fn a_long_present_counts_where_the_window_is_seen() {
        let long = Took {
            since: 0.033_333,
            waited: 0.018_333,
            pixels: 0.006,
        };
        let mut pace = Pace::new(960);
        race(&mut pace, 1000, &[long]);
        pace.end_race();
        assert_eq!(pace.next(), 800, "each of them");
        let mut some = vec![frame(0.004, 0.004); 9];
        some.push(long);
        let mut pace = Pace::new(960);
        race(&mut pace, 1000, &some);
        pace.end_race();
        assert_eq!(pace.next(), 800, "100 beside 900 good ones");
    }

    /// The older half of a long race is left out of the count, and with it nothing of what it says.
    #[test]
    fn half_of_a_race_says_what_all_of_it_did() {
        for (late, next) in [(36, 960), (37, 800)] {
            let mut pace = Pace::new(960);
            pace.begin_race(960);
            for at in 0..LATELY {
                let since = if at < late { 2.0 * HZ_60 } else { HZ_60 };
                let took = Took {
                    since,
                    ..Took::default()
                };
                pace.add(took, HZ_60);
            }
            assert_eq!((pace.frames, pace.next()), (LATELY / 2, next));
            pace.end_race();
            assert_eq!(pace.next(), next, "{late} late");
        }
    }

    /// Up, and there the chip takes as much longer as it has more pixels: it stays.
    #[test]
    fn what_was_easy_is_in_time_when_it_is_larger() {
        for [larger, smaller] in VIEW_ROWS.array_windows().copied() {
            let more = f64::from(larger * larger) / f64::from(smaller * smaller);
            for processor in [0.001, 0.005, 0.010] {
                // As much as is still easy, and a little more.
                let chip = (HZ_60 - processor) / more;
                let mut pace = Pace::new(smaller);
                race(&mut pace, 1000, &[frame(processor, chip * 1.1)]);
                race(&mut pace, 1000, &[frame(processor, chip)]);
                assert_eq!(pace.rows(), smaller);
                race(&mut pace, 1000, &[frame(processor, chip * more)]);
                pace.end_race();
                assert_eq!((pace.rows(), pace.next()), (larger, larger));
            }
        }
    }

    /// Storms are harder than a day, so a size that looks easy may be too much after all. A player is not
    /// to have that again and again: it is tried after three easy races, and then after nine.
    #[test]
    fn a_size_that_was_too_much_is_seldom_tried_again() {
        let mut pace = Pace::new(960);
        let mut too_much = Vec::new();
        for at in 0..60 {
            pace.begin_race(SCREEN);
            let took = if pace.rows() == 1200 {
                too_much.push(at);
                frame(0.008, 0.010)
            } else {
                frame(0.004, 0.004)
            };
            (0..1000).for_each(|_| pace.add(took, HZ_60));
        }
        assert_eq!(too_much, [1, 5, 15, 25, 35, 45, 55]);
    }

    /// A window that nobody sees is shown a few times a second, and the system can hold a program up for
    /// as long as it likes: neither says anything of the size.
    #[test]
    fn what_nobody_sees_is_not_counted() {
        let hidden = Took {
            since: 0.062,
            waited: 0.050,
            pixels: 0.006,
        };
        let asleep = Took {
            since: 30_000.0,
            ..Took::default()
        };
        let mut pace = Pace::new(800);
        race(&mut pace, 1000, &[hidden]);
        pace.add(asleep, HZ_60);
        (0..3).for_each(|_| pace.add(frame(0.004, 0.004), HZ_60));
        assert_eq!(pace.now.late, 1);
    }

    /// A fast screen is no reason for a coarse picture: on one of 144 Hz every second refresh will do, 72 a
    /// second. And on one of 75 a frame has to be there for each, or there would be 37.
    #[test]
    fn a_frame_may_stay_for_whole_refreshes() {
        for (hz, refreshes) in [(30.0, 1.0), (60.0, 1.0), (59.94, 1.0), (75.0, 1.0)]
            .into_iter()
            .chain([(120.0, 2.0), (143.97, 2.0), (165.0, 2.0), (240.0, 4.0)])
        {
            let refresh = 1.0 / hz;
            let frame = beat(refresh) / refresh;
            assert!((frame - refreshes).abs() < 0.02, "{hz} Hz: {frame}");
        }
    }
}
