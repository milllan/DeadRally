//! Pure helpers that every frontend shares, so all frontends pace ticks, bound audio latency,
//! letterbox and report in exactly the same way. Nothing here reads a clock: the frontend
//! measures time and passes it in.

mod focus;
mod key_list;
mod note;

pub use self::focus::Focus;
pub use self::key_list::KeyList;
pub use self::note::{Note, NotePicture};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{AUDIO_CHANNELS, AUDIO_FRAMES_PER_TICK, AUDIO_SAMPLE_RATE, Frame, TICK_NANOS};

/// The most ticks a frontend runs before presenting a frame. After a stall (a dragged window,
/// a breakpoint, a laptop waking up) the game skips ahead instead of fast-forwarding.
pub const MAX_CATCH_UP_TICKS: u32 = 5;

/// Audio latency the frontend aims for, in ticks (about 43 ms).
pub const AUDIO_TARGET_QUEUE_TICKS: usize = 3;

/// Queued audio above this many ticks is dropped until the queue is back at the target.
pub const AUDIO_MAX_QUEUE_TICKS: usize = 8;

const NANOS_PER_SECOND: u64 = 1_000_000_000;

/// Ticks after the first one before the audio gate locks onto the queue's settled length.
const AUDIO_SETTLE_TICKS: u64 = 2 * NANOS_PER_SECOND / TICK_NANOS;

/// The queue length is averaged over roughly this many ticks, which smooths out the sawtooth
/// of a device that takes its audio in large chunks.
const QUEUE_AVERAGE_TICKS: i64 = 64;

/// Drift correction starts when the average strays this far from the held length: half a tick.
const DRIFT_BAND_FRAMES: i64 = (AUDIO_FRAMES_PER_TICK / 2) as i64;

/// Turns elapsed wall-clock time into a number of ticks to run.
#[derive(Debug, Default)]
pub struct Pacer {
    /// Time not yet turned into ticks, in nanoseconds.
    backlog: u64,
    dropped_ticks: u64,
}

impl Pacer {
    #[must_use]
    pub fn new() -> Pacer {
        Pacer::default()
    }

    /// Adds `elapsed_nanos` of wall-clock time and returns how many ticks to run now, at most
    /// [`MAX_CATCH_UP_TICKS`]. Ticks beyond that are dropped and counted.
    pub fn advance(&mut self, elapsed_nanos: u64) -> u32 {
        self.backlog = self.backlog.saturating_add(elapsed_nanos);
        let due = self.backlog / TICK_NANOS;
        self.backlog %= TICK_NANOS;
        let max = u64::from(MAX_CATCH_UP_TICKS);
        if due > max {
            self.dropped_ticks += due - max;
            MAX_CATCH_UP_TICKS
        } else {
            u32::try_from(due).expect("due <= MAX_CATCH_UP_TICKS")
        }
    }

    #[must_use]
    pub fn dropped_ticks(&self) -> u64 {
        self.dropped_ticks
    }

    /// How much of a tick has passed since the last one run, from 0 up to 1, for
    /// [`crate::Game::draw_between`].
    #[must_use]
    pub fn fraction(&self) -> f64 {
        self.backlog as f64 / TICK_NANOS as f64
    }
}

/// Tells a frontend when its frames are due and which moment each stands for, all in
/// nanoseconds of the frontend's clock, so that they come as evenly as the screen's.
///
/// Without vsync the frames keep a beat of the screen's own rate: each is made ready a little
/// before it is due ([`FrameClock::wake`]) and presented when it is, so neither how long it took
/// nor how late the system wakes the game shows. With vsync the present waits for the screen,
/// and [`FrameClock::vsynced`] takes the unevenness out of when it comes back.
#[derive(Debug)]
pub struct FrameClock {
    /// The time from one of the screen's refreshes to the next.
    period: u64,
    /// The moment the last frame stood for.
    last: Option<u64>,
    /// How long the last frames took to be ready, and where the next goes.
    took: [u64; FRAMES_KEPT],
    at: usize,
}

/// Half a second of frames: one slow frame is forgotten after that.
const FRAMES_KEPT: usize = 32;
/// How much longer than the slowest of them a frame may take and still be ready in time.
const TO_SPARE: u64 = NANOS_PER_SECOND / 2000;

/// The refresh rate of a screen that does not tell its own.
const USUAL_REFRESH_HZ: f64 = 60.0;

impl FrameClock {
    /// A clock for a screen refreshed `hz` times a second; 0 when it does not tell.
    #[must_use]
    pub fn new(hz: f64) -> FrameClock {
        let mut clock = FrameClock {
            period: 0,
            last: None,
            took: [0; FRAMES_KEPT],
            at: 0,
        };
        clock.set_refresh(hz);
        clock
    }

    /// The window is on a screen refreshed `hz` times a second now; 0 when it does not tell.
    pub fn set_refresh(&mut self, hz: f64) {
        let hz = if hz >= 1.0 { hz } else { USUAL_REFRESH_HZ };
        self.period = (NANOS_PER_SECOND as f64 / hz) as u64;
    }

    /// The time from one of the screen's refreshes to the next, in seconds.
    #[must_use]
    pub fn refresh(&self) -> f64 {
        self.period as f64 / NANOS_PER_SECOND as f64
    }

    /// Without vsync, `now`: when the next frame is due, which is also the moment it stands for.
    /// It is a refresh after the last; after a stall the ones missed whole are left out and the
    /// beat goes on.
    pub fn due(&mut self, now: u64) -> u64 {
        let due = self.last.map_or(now, |last| {
            last + (now.saturating_sub(last) / self.period).max(1) * self.period
        });
        self.last = Some(due);
        due
    }

    /// When to start on the frame that is `due`: a little longer before than the slowest of the
    /// last ones took, but no more than a refresh.
    #[must_use]
    pub fn wake(&self, due: u64) -> u64 {
        let slowest = self.took.iter().max().unwrap_or(&0);
        due.saturating_sub((slowest + TO_SPARE).min(self.period))
    }

    /// The frame that is `due` was ready to be presented at `now`.
    pub fn ready(&mut self, due: u64, now: u64) {
        self.took[self.at] = now.saturating_sub(self.wake(due));
        self.at = (self.at + 1) % FRAMES_KEPT;
    }

    /// With vsync, `now` as the last present came back: the moment the next frame stands for.
    /// Presents come back a little early or late, though the screen shows them evenly; the
    /// movement must not follow that. Where they do not keep to the screen's rate it is `now`.
    pub fn vsynced(&mut self, now: u64) -> u64 {
        let moment = self.last.map_or(now, |last| {
            let since = now.saturating_sub(last);
            let refreshes = (since + self.period / 2) / self.period;
            let even = last + refreshes * self.period;
            if refreshes == 0 || even.abs_diff(now) > self.period / 4 {
                // The last moment may be a little ahead of its present: never back from it.
                now.max(last)
            } else if now >= even {
                even + (now - even) / 8
            } else {
                even - (even - now) / 8
            }
        });
        self.last = Some(moment);
        moment
    }

    /// When the screen is refreshed after the last frame's moment: how long to wait with vsync
    /// for a frame that is not presented, whose present would have waited.
    #[must_use]
    pub fn next(&self) -> u64 {
        self.last.unwrap_or(0) + self.period
    }
}

/// The picture a frontend has on the screen, to tell whether the next is another one: the same
/// one need not be uploaded and presented again.
#[derive(Debug, Default)]
pub struct ShownFrame {
    /// Its size and its aspect.
    shape: [u32; 4],
    pixels: Vec<u8>,
    palette: Vec<[u8; 3]>,
    /// An HD race's, in the place of its pixels: a copy of those and of all that lies over them
    /// would be made for each frame, as nearly each is another one.
    painting: Option<Arc<()>>,
    /// What was beside it: a side that changes is another one, so this one need not be copied.
    sides: Option<Arc<[u8]>>,
}

impl ShownFrame {
    /// Takes `frame` for the one shown from now on; whether it is another picture.
    pub fn change(&mut self, frame: &Frame) -> bool {
        let shape = [frame.width, frame.height, frame.aspect.0, frame.aspect.1];
        // Kept, one is never taken for another whose place in memory it had.
        let painting = frame.painting.map(Arc::as_ptr);
        let pixels = if painting.is_some() {
            &[]
        } else {
            frame.pixels
        };
        if self.shape == shape
            && self.palette == frame.palette
            && self.painting.as_ref().map(Arc::as_ptr) == painting
            && self.pixels == pixels
            && self.sides.as_ref().map(Arc::as_ptr)
                == frame.sides.map(|sides| Arc::as_ptr(sides.pixels))
        {
            return false;
        }
        self.shape = shape;
        self.pixels.clear();
        self.pixels.extend_from_slice(pixels);
        self.palette.clear();
        self.palette.extend_from_slice(frame.palette);
        self.painting = frame.painting.cloned();
        self.sides = frame.sides.map(|sides| Arc::clone(sides.pixels));
        true
    }
}

/// Keeps the audio device queue near [`AUDIO_TARGET_QUEUE_TICKS`], so latency is low but
/// stable and identical in every frontend.
///
/// - An empty queue (at start, or after the device ran dry) is first padded with silence up to
///   one tick below the target, so ordinary jitter does not starve the device. Running dry
///   after the start counts as an underrun.
/// - Sound cards run a little fast or slow against the system clock (tens of ppm). Two seconds
///   after the start the gate notes where the queue's average has settled (at least the
///   target) and holds it there by repeating or dropping one stereo frame in a tick when the
///   average strays by more than half a tick. That changes the speed by at most 1/630
///   (0.16 %), which nobody hears, and stops the queue from slowly running dry or filling up.
/// - A queue longer than [`AUDIO_MAX_QUEUE_TICKS`] (after a stall, say) drops incoming audio
///   until it has drained back to the target.
#[derive(Debug, Default)]
pub struct AudioGate {
    started: bool,
    draining: bool,
    underruns: u64,
    discarded_ticks: u64,
    /// Ticks fed so far.
    fed_ticks: u64,
    /// Exponential moving average of the queue length, times `QUEUE_AVERAGE_TICKS`.
    average_scaled: i64,
    /// The queue length the average is held at, once settled.
    hold: Option<i64>,
    /// Frames repeated (positive) minus frames dropped (negative) to correct drift.
    drift_frames: i64,
}

impl AudioGate {
    #[must_use]
    pub fn new() -> AudioGate {
        AudioGate::default()
    }

    /// Appends to `out` what to queue at the audio device for one tick's `samples`
    /// (interleaved stereo), given `queued_frames` stereo frames still waiting to be played.
    /// Call once per tick and queue `out` as it is; it may be empty.
    pub fn feed(&mut self, queued_frames: usize, samples: &[i16], out: &mut Vec<i16>) {
        let queued = i64::try_from(queued_frames).unwrap_or(i64::MAX);
        if self.fed_ticks == 0 {
            self.average_scaled = queued.saturating_mul(QUEUE_AVERAGE_TICKS);
        } else {
            self.average_scaled = self
                .average_scaled
                .saturating_add(queued - self.average_scaled / QUEUE_AVERAGE_TICKS);
        }
        self.fed_ticks += 1;
        let average = self.average_scaled / QUEUE_AVERAGE_TICKS;
        if self.fed_ticks == AUDIO_SETTLE_TICKS {
            let target =
                i64::try_from(AUDIO_TARGET_QUEUE_TICKS * AUDIO_FRAMES_PER_TICK).expect("fits");
            self.hold = Some(average.max(target));
        }

        let queued_ticks = queued_frames / AUDIO_FRAMES_PER_TICK;
        if queued_ticks > AUDIO_MAX_QUEUE_TICKS {
            self.draining = true;
        } else if queued_ticks <= AUDIO_TARGET_QUEUE_TICKS {
            self.draining = false;
        }
        if self.draining {
            self.discarded_ticks += 1;
            return;
        }
        if queued_frames == 0 {
            if self.started {
                self.underruns += 1;
            }
            self.started = true;
            let silence = (AUDIO_TARGET_QUEUE_TICKS - 1) * AUDIO_FRAMES_PER_TICK * AUDIO_CHANNELS;
            out.extend(std::iter::repeat_n(0, silence));
            out.extend_from_slice(samples);
            return;
        }
        let last_frame = samples.len().saturating_sub(AUDIO_CHANNELS);
        match self.hold {
            Some(hold) if average < hold - DRIFT_BAND_FRAMES && !samples.is_empty() => {
                out.extend_from_slice(samples);
                out.extend_from_slice(&samples[last_frame..]);
                self.drift_frames += 1;
            }
            Some(hold) if average > hold + DRIFT_BAND_FRAMES && !samples.is_empty() => {
                out.extend_from_slice(&samples[..last_frame]);
                self.drift_frames -= 1;
            }
            _ => out.extend_from_slice(samples),
        }
    }

    /// Times the queue ran dry after audio had started.
    #[must_use]
    pub fn underruns(&self) -> u64 {
        self.underruns
    }

    #[must_use]
    pub fn discarded_ticks(&self) -> u64 {
        self.discarded_ticks
    }

    /// The counters for a stats line.
    #[must_use]
    pub fn report(&self, queued_frames: usize) -> AudioReport {
        AudioReport {
            underruns: self.underruns,
            discarded_ticks: self.discarded_ticks,
            drift_frames: self.drift_frames,
            queued_frames,
        }
    }
}

/// Where to draw the frame inside the output, in output pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewport {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The largest rectangle with display aspect `aspect` that fits an output of
/// `output_width` x `output_height`, centred; the rest becomes black bars. A zero-sized output
/// (a minimised window) gives a zero-sized viewport.
#[must_use]
pub fn letterbox(output_width: u32, output_height: u32, aspect: (u32, u32)) -> Viewport {
    let (aspect_width, aspect_height) = (u64::from(aspect.0), u64::from(aspect.1));
    let (out_w, out_h) = (u64::from(output_width), u64::from(output_height));
    let (width, height) = if aspect_width == 0 || aspect_height == 0 {
        (out_w, out_h)
    } else if out_w * aspect_height >= out_h * aspect_width {
        (out_h * aspect_width / aspect_height, out_h)
    } else {
        (out_w, out_w * aspect_height / aspect_width)
    };
    let width = u32::try_from(width).expect("width <= output width");
    let height = u32::try_from(height).expect("height <= output height");
    Viewport {
        x: (output_width - width) / 2,
        y: (output_height - height) / 2,
        width,
        height,
    }
}

/// The original's screen in a race, and the widest a widescreen race gets: 21:9.
const RACE_COLUMNS: u32 = 320;
const WIDEST: (u32, u32) = (21, 9);

/// The columns of a widescreen race that fill an output of `output_width` x `output_height`
/// with 200 rows of the original's pixels, 320x200 on a 4:3 screen: 384 on 16:10, 424 on 16:9;
/// a multiple of 4, no fewer than the original's 320 and no more than 21:9 takes.
#[must_use]
pub fn race_columns(output_width: u32, output_height: u32) -> u32 {
    // 320 columns on 4:3: 240 for each time the screen's height goes into its width.
    let columns = |width: u32, height: u32| {
        let across = u64::from(width) * u64::from(RACE_COLUMNS * 3 / 4);
        across.checked_div(u64::from(height)).unwrap_or(0)
    };
    let most = columns(WIDEST.0, WIDEST.1);
    let fitting = columns(output_width, output_height).min(most) & !3;
    u32::try_from(fitting).map_or(RACE_COLUMNS, |fitting| fitting.max(RACE_COLUMNS))
}

/// A picture of `size` at the largest whole scale that fits the output, centred, as `-nogl`
/// shows the original's software picture (spec M7); an output smaller than the picture gets
/// [`letterbox`]'s fit instead.
#[must_use]
pub fn whole_scale(output_width: u32, output_height: u32, size: (u32, u32)) -> Viewport {
    let scale = match size {
        (0, _) | (_, 0) => 0,
        (width, height) => (output_width / width).min(output_height / height),
    };
    if scale == 0 {
        return letterbox(output_width, output_height, size);
    }
    let (width, height) = (size.0 * scale, size.1 * scale);
    Viewport {
        x: (output_width - width) / 2,
        y: (output_height - height) / 2,
        width,
        height,
    }
}

/// Audio counters a frontend reports.
#[derive(Clone, Copy, Debug, Default)]
pub struct AudioReport {
    pub underruns: u64,
    pub discarded_ticks: u64,
    /// Frames repeated minus frames dropped to correct sound-card clock drift.
    pub drift_frames: i64,
    pub queued_frames: usize,
}

/// Counters a frontend prints once per second and once at exit.
#[derive(Debug, Default)]
pub struct RunStats {
    ticks: u64,
    /// How many presents took how long, in microseconds: a list of them all would be gone through
    /// each second, and after some hours take a frame's time.
    presents: BTreeMap<u32, u64>,
}

impl RunStats {
    #[must_use]
    pub fn new() -> RunStats {
        RunStats::default()
    }

    pub fn add_ticks(&mut self, ticks: u32) {
        self.ticks += u64::from(ticks);
    }

    /// Records how long one present took (upload, draw and present), in microseconds.
    pub fn add_present(&mut self, micros: u32) {
        *self.presents.entry(micros).or_default() += 1;
    }

    /// One cumulative log line, for example
    /// `t=60.000s ticks=4286 rate=71.43/s frames=3600 dropped_ticks=0 underruns=0 discarded_ticks=0 drift_frames=+3 queue_ms=39 present_avg_us=850 present_p99_us=1200`.
    #[must_use]
    pub fn line(&self, elapsed_nanos: u64, dropped_ticks: u64, audio: AudioReport) -> String {
        let millis = elapsed_nanos / 1_000_000;
        let rate_centi = if elapsed_nanos == 0 {
            0
        } else {
            u128::from(self.ticks) * 100 * u128::from(NANOS_PER_SECOND) / u128::from(elapsed_nanos)
        };
        let queue_ms = audio.queued_frames as u64 * 1000 / u64::from(AUDIO_SAMPLE_RATE);
        format!(
            "t={}.{:03}s ticks={} rate={}.{:02}/s frames={} dropped_ticks={} underruns={} discarded_ticks={} drift_frames={:+} queue_ms={} present_avg_us={} present_p99_us={}",
            millis / 1000,
            millis % 1000,
            self.ticks,
            rate_centi / 100,
            rate_centi % 100,
            self.frames(),
            dropped_ticks,
            audio.underruns,
            audio.discarded_ticks,
            audio.drift_frames,
            queue_ms,
            self.present_average(),
            self.present_percentile(99),
        )
    }

    fn frames(&self) -> u64 {
        self.presents.values().sum()
    }

    fn present_average(&self) -> u64 {
        let times = self.presents.iter();
        let sum: u64 = times
            .map(|(&micros, count)| u64::from(micros) * count)
            .sum();
        sum.checked_div(self.frames()).unwrap_or(0)
    }

    /// Nearest-rank percentile of the recorded present times; 0 when nothing was presented.
    fn present_percentile(&self, percent: u64) -> u32 {
        let rank = (self.frames() * percent).div_ceil(100).max(1);
        let mut up_to = 0;
        let mut times = self.presents.iter();
        let time = times.find(|(_, count)| {
            up_to += **count;
            up_to >= rank
        });
        time.map_or(0, |(&micros, _)| micros)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_60HZ_NANOS: u64 = 16_666_667;

    #[test]
    fn pacer_turns_wall_clock_time_into_14_ms_ticks_without_drift() {
        // Drift here would desynchronise lap times and music over a long race.
        let mut pacer = Pacer::new();
        let ticks: u32 = (0..36_000).map(|_| pacer.advance(FRAME_60HZ_NANOS)).sum();
        // 36 000 frames of 16 666 667 ns are 600.000012 s: 42 857 whole ticks of 14 ms.
        assert_eq!(ticks, 42_857);
        assert_eq!(pacer.dropped_ticks(), 0);
    }

    #[test]
    fn pacer_caps_catch_up_after_a_stall_and_counts_the_rest() {
        // After a one-second stall the game must not fast-forward 71 ticks in one frame.
        let mut pacer = Pacer::new();
        assert_eq!(pacer.advance(NANOS_PER_SECOND), MAX_CATCH_UP_TICKS);
        assert_eq!(pacer.dropped_ticks(), 71 - u64::from(MAX_CATCH_UP_TICKS));
    }

    #[test]
    fn pacer_survives_absurd_elapsed_times() {
        // A clock jump (suspend, debugger) must not panic on overflow.
        let mut pacer = Pacer::new();
        assert_eq!(pacer.advance(u64::MAX), MAX_CATCH_UP_TICKS);
        assert_eq!(pacer.advance(0), 0);
    }

    #[test]
    fn the_fraction_runs_from_one_tick_to_the_next() {
        // It places the cars between two ticks: a wrong one makes them jump at every tick.
        let mut pacer = Pacer::new();
        assert_eq!(pacer.advance(TICK_NANOS / 4), 0);
        assert_eq!(pacer.fraction(), 0.25);
        assert_eq!(pacer.advance(TICK_NANOS / 2), 0);
        assert_eq!(pacer.fraction(), 0.75);
        assert_eq!(pacer.advance(TICK_NANOS / 2), 1);
        assert_eq!(pacer.fraction(), 0.25);
    }

    const MILLI: u64 = 1_000_000;

    /// Runs a clock at 60 Hz without vsync for frames that take `takes` milliseconds each, the
    /// system waking the game `late` microseconds late: when each is due, and presented.
    fn presents(takes: &[u64], late: u64) -> Vec<(u64, u64)> {
        let mut clock = FrameClock::new(60.0);
        let mut now = 5 * MILLI;
        let wait = |now: u64, until: u64| {
            if until > now {
                until + late * 1000
            } else {
                now
            }
        };
        takes
            .iter()
            .map(|took| {
                let due = clock.due(now);
                now = wait(now, clock.wake(due)) + took * MILLI;
                clock.ready(due, now);
                now = wait(now, due);
                (due, now)
            })
            .collect()
    }

    #[test]
    fn frames_come_on_the_beat_however_long_they_take() {
        // Presented as soon as they are ready, frames of one tick and of two would come 1 to 2 ms
        // apart from their beat, and near the screen's refresh be shown twice or not at all.
        let takes: Vec<u64> = (0..200).map(|k| 3 + k % 3).collect();
        let presents = presents(&takes, 80);
        for pair in presents[4..].windows(2) {
            let step = pair[1].1 - pair[0].1;
            assert!(step.abs_diff(FRAME_60HZ_NANOS) < 10, "{pair:?}");
        }
    }

    #[test]
    fn a_frame_too_late_leaves_the_beat_where_it_is() {
        // After a stall the frames missed are left out: made up for, they would run the game in
        // fast motion, and from another beat the ones after would drift.
        let mut takes = vec![2; 20];
        takes[10] = 40;
        let presents = presents(&takes, 0);
        let first = presents[0].0;
        for (frame, &(due, _)) in presents.iter().enumerate() {
            let beats = (due - first + MILLI) / FRAME_60HZ_NANOS;
            let missed = u64::from(frame > 10);
            assert_eq!(beats, frame as u64 + missed);
            assert!((due - first).abs_diff(beats * FRAME_60HZ_NANOS) < 100);
        }
        assert_eq!(presents[12].0, presents[12].1, "on time again");
    }

    #[test]
    fn a_screen_that_does_not_tell_its_rate_gets_60_frames_a_second() {
        // Some report 0; the game must neither divide by it nor draw as fast as it can.
        let mut clock = FrameClock::new(0.0);
        let first = clock.due(0);
        assert!((clock.due(first) - first).abs_diff(FRAME_60HZ_NANOS) < 2);
        clock.set_refresh(144.0);
        let next = clock.due(first);
        assert!((clock.due(next) - next).abs_diff(6_944_444) < 2);
    }

    #[test]
    fn presents_that_come_back_unevenly_do_not_shake_the_movement() {
        // Vsync shows the frames evenly though the present comes back up to a millisecond early
        // or late: moments that far off would move the track up to two pixels too far.
        let mut clock = FrameClock::new(60.0);
        let off = [0, 900, 100, 1_000, 300, 700, 0, 1_000];
        let moments: Vec<u64> = (0..400u64)
            .map(|k| clock.vsynced(k * FRAME_60HZ_NANOS + off[k as usize % 8] * 1000))
            .collect();
        for pair in moments[100..].windows(2) {
            let step = pair[1] - pair[0];
            assert!(step.abs_diff(FRAME_60HZ_NANOS) < 150_000, "{step}");
        }
        // They stay with the real time, so that the sound does not run away.
        let last = moments[399].abs_diff(399 * FRAME_60HZ_NANOS);
        assert!(last < MILLI, "{last}");
    }

    #[test]
    fn time_never_runs_back() {
        // A present that comes back early gives a moment after it, and the next may come back at
        // once (a window just shown does this): time run back from there stopped the game.
        let mut clock = FrameClock::new(60.0);
        let presents = [0, 13_000, 13_100, 13_200, 29_000, 29_001, 90_000];
        let moments = presents.map(|micros| clock.vsynced(micros * 1000));
        assert!(moments.is_sorted(), "{moments:?}");
        assert!(moments[1] > 13_000_000, "ahead of the present");
    }

    #[test]
    fn a_screen_with_another_rate_than_it_tells_keeps_the_real_time() {
        // Taken for 60 Hz, a 144 Hz screen's frames must not run the game at 2.4 times its speed.
        let mut clock = FrameClock::new(60.0);
        let moments: Vec<u64> = (0..1000u64).map(|k| clock.vsynced(k * 6_944_444)).collect();
        assert!(moments.is_sorted());
        assert!(moments[999].abs_diff(999 * 6_944_444) < 5 * MILLI);
    }

    #[test]
    fn only_another_picture_is_another_frame() {
        // The palette alone changes in every fade: missed, the menus would not come up. The same
        // picture presented again only makes heat.
        let mut palette = [[0; 3]; 256];
        let pixels = [1, 2, 3, 4];
        let frame = |palette, pixels| Frame {
            width: 2,
            height: 2,
            pixels,
            palette,
            aspect: (4, 3),
            layer: None,
            painting: None,
            film: None,
            sides: None,
        };
        let mut shown = ShownFrame::default();
        let black = palette;
        assert!(shown.change(&frame(&black, &pixels)));
        assert!(!shown.change(&frame(&black, &pixels)));
        palette[7] = [1, 0, 0];
        assert!(shown.change(&frame(&palette, &pixels)));
        assert!(shown.change(&frame(&palette, &[1, 2, 3, 5])));
        assert!(!shown.change(&frame(&palette, &[1, 2, 3, 5])));
        // So may a shadow alone, over the same ground: an HD race says when it has painted.
        let paintings = [Arc::new(()), Arc::new(())];
        for painting in &paintings {
            let painted = |palette| Frame {
                painting: Some(painting),
                ..frame(palette, &[1, 2, 3, 5])
            };
            assert!(shown.change(&painted(&palette)));
            assert!(!shown.change(&painted(&palette)));
        }
        let faded = Frame {
            painting: Some(&paintings[1]),
            ..frame(&black, &[1, 2, 3, 5])
        };
        assert!(shown.change(&faded));
        assert!(shown.change(&frame(&palette, &[1, 2, 3, 5])));
    }

    /// One tick of recognisable, non-silent samples.
    fn tick_samples() -> Vec<i16> {
        (1..=AUDIO_FRAMES_PER_TICK * AUDIO_CHANNELS)
            .map(|i| i16::try_from(i).expect("fits"))
            .collect()
    }

    #[test]
    fn audio_gate_primes_an_empty_queue_with_silence() {
        // Queueing one tick at a time into an empty device starves it on the first jitter;
        // starting two ticks ahead keeps the queue near the ~43 ms target.
        let mut gate = AudioGate::new();
        let tick = tick_samples();
        let silence = 2 * AUDIO_FRAMES_PER_TICK * AUDIO_CHANNELS;
        let mut out = Vec::new();
        gate.feed(0, &tick, &mut out);
        assert!(out[..silence].iter().all(|&sample| sample == 0));
        assert_eq!(out[silence..], tick[..]);
        assert_eq!(gate.underruns(), 0, "starting is not an underrun");

        out.clear();
        gate.feed(AUDIO_FRAMES_PER_TICK, &tick, &mut out);
        assert_eq!(out, tick);

        out.clear();
        gate.feed(0, &tick, &mut out);
        assert_eq!(
            out.len(),
            silence + tick.len(),
            "after running dry, prime again"
        );
        assert_eq!(gate.underruns(), 1);
    }

    #[test]
    fn audio_gate_drains_to_target_then_queues_again() {
        // Latency must come back down to ~43 ms, not hover just under the maximum.
        let mut gate = AudioGate::new();
        let tick = tick_samples();
        let frames = AUDIO_FRAMES_PER_TICK;
        let mut fed = |queued: usize| {
            let mut out = Vec::new();
            gate.feed(queued, &tick, &mut out);
            out.len()
        };
        assert_eq!(fed(AUDIO_MAX_QUEUE_TICKS * frames), tick.len());
        assert_eq!(fed((AUDIO_MAX_QUEUE_TICKS + 1) * frames), 0);
        assert_eq!(fed(5 * frames), 0);
        assert_eq!(fed((AUDIO_TARGET_QUEUE_TICKS + 1) * frames), 0);
        assert_eq!(fed(AUDIO_TARGET_QUEUE_TICKS * frames), tick.len());
        assert_eq!(gate.discarded_ticks(), 3);
        assert_eq!(gate.report(7).queued_frames, 7);
    }

    /// Plays `minutes` of game audio into a simulated sound card whose clock runs `ppm` parts
    /// per million fast (positive) or slow (negative) against the game's clock and which takes
    /// `chunk` frames at a time. Returns the gate, how often the card found too few frames, and
    /// the longest queue seen.
    fn simulate_sound_card(
        ppm: u128,
        fast: bool,
        chunk: usize,
        minutes: u64,
    ) -> (AudioGate, u64, usize) {
        let mut gate = AudioGate::new();
        let tick = tick_samples();
        let mut out = Vec::new();
        let (mut queued, mut starved, mut longest) = (0usize, 0u64, 0usize);
        let card_rate = u128::from(AUDIO_SAMPLE_RATE)
            * if fast {
                1_000_000 + ppm
            } else {
                1_000_000 - ppm
            };
        let tick_time = |n: u64| n * TICK_NANOS;
        let pull_time = |n: u64| {
            let nanos = u128::from(n) * chunk as u128 * u128::from(NANOS_PER_SECOND) * 1_000_000
                / card_rate;
            u64::try_from(nanos).expect("fits")
        };
        let end = minutes * 60 * NANOS_PER_SECOND;
        let (mut ticks, mut pulls) = (0, 0);
        while tick_time(ticks).min(pull_time(pulls)) <= end {
            if pull_time(pulls) <= tick_time(ticks) {
                if queued >= chunk {
                    queued -= chunk;
                } else {
                    starved += u64::from(pulls > 0);
                    queued = 0;
                }
                pulls += 1;
            } else {
                out.clear();
                gate.feed(queued, &tick, &mut out);
                queued += out.len() / AUDIO_CHANNELS;
                longest = longest.max(queued);
                ticks += 1;
            }
        }
        (gate, starved, longest)
    }

    #[test]
    fn audio_queue_neither_runs_dry_nor_overflows_when_the_sound_card_clock_drifts() {
        // Sound cards run tens of ppm off the system clock (the M0 soak measured about 60 ppm).
        // Uncorrected, the queue slowly empties (a gap every few minutes) or fills up (a dropped
        // tick). Fifteen simulated minutes at 100 ppm either way must stay clean.
        for fast in [true, false] {
            for chunk in [512, 1024, 2048] {
                let (gate, starved, longest) = simulate_sound_card(100, fast, chunk, 15);
                let case = format!(
                    "100 ppm {}, {chunk}-frame pulls",
                    if fast { "fast" } else { "slow" }
                );
                assert_eq!(starved, 0, "{case}: the card ran out of audio");
                assert_eq!(gate.underruns(), 0, "{case}: underruns");
                assert_eq!(gate.discarded_ticks(), 0, "{case}: ticks dropped");
                assert!(
                    longest <= AUDIO_MAX_QUEUE_TICKS * AUDIO_FRAMES_PER_TICK,
                    "{case}: queue {longest}"
                );
            }
        }
    }

    #[test]
    fn letterbox_adds_side_bars_for_4_3_on_16_9() {
        assert_eq!(
            letterbox(1920, 1080, (4, 3)),
            Viewport {
                x: 240,
                y: 0,
                width: 1440,
                height: 1080
            }
        );
    }

    #[test]
    fn letterbox_adds_top_and_bottom_bars_for_16_9_on_4_3() {
        assert_eq!(
            letterbox(1024, 768, (16, 9)),
            Viewport {
                x: 0,
                y: 96,
                width: 1024,
                height: 576
            }
        );
    }

    #[test]
    fn the_software_picture_is_shown_at_the_largest_whole_scale() {
        // A whole scale keeps the doubled pixels even; a fractional one would make some of
        // the picture's rows and columns wider than others.
        let shown = |width, height| whole_scale(width, height, (640, 480));
        assert_eq!(
            shown(1920, 1080),
            Viewport {
                x: 320,
                y: 60,
                width: 1280,
                height: 960
            }
        );
        assert_eq!(
            shown(640, 480),
            Viewport {
                x: 0,
                y: 0,
                width: 640,
                height: 480
            }
        );
        // A window too small for it is fitted as the scaled picture is.
        assert_eq!(shown(320, 240), letterbox(320, 240, (640, 480)));
        assert_eq!(shown(0, 0), letterbox(0, 0, (640, 480)));
    }

    #[test]
    fn a_widescreen_race_fills_the_screen_it_starts_on() {
        // The columns that leave no bars at the sides: too few and the option does nothing
        // for the player, too many and the race gets bars above and below.
        for (output, columns) in [
            ((1920, 1200), 384),
            ((1920, 1080), 424),
            ((1366, 768), 424),
            ((1024, 768), 320),
            // 21:9 is the widest, and a screen narrower than 4:3 gets the original's view.
            ((2560, 1080), 560),
            ((5120, 1440), 560),
            ((1080, 1920), 320),
            // A minimised window has no shape.
            ((0, 0), 320),
        ] {
            assert_eq!(race_columns(output.0, output.1), columns, "{output:?}");
        }
        for (width, height) in [(1920, 1200), (1920, 1080), (3440, 1440)] {
            let columns = race_columns(width, height);
            let view = letterbox(width, height, (columns * 5, 200 * 6));
            assert_eq!(
                view.height, height,
                "{width}x{height}: the race's full height"
            );
            assert!(
                width - view.width <= width / 40,
                "{width}x{height}: {view:?}"
            );
        }
    }

    #[test]
    fn letterbox_of_a_minimised_window_is_empty() {
        // Some platforms report a 0x0 drawable while minimised; that must not panic.
        assert_eq!(
            letterbox(0, 0, (4, 3)),
            Viewport {
                x: 0,
                y: 0,
                width: 0,
                height: 0
            }
        );
    }

    #[test]
    fn stats_line_reports_rate_and_percentiles() {
        let mut stats = RunStats::new();
        stats.add_ticks(70);
        for micros in 1..=100 {
            stats.add_present(micros);
        }
        let audio = AudioReport {
            underruns: 1,
            discarded_ticks: 2,
            drift_frames: -4,
            queued_frames: 1890,
        };
        assert_eq!(
            stats.line(NANOS_PER_SECOND, 3, audio),
            "t=1.000s ticks=70 rate=70.00/s frames=100 dropped_ticks=3 underruns=1 discarded_ticks=2 drift_frames=-4 queue_ms=39 present_avg_us=50 present_p99_us=99"
        );
    }

    /// A game left running for hours presents millions of frames, and its line is made each second
    /// in the loop that shows them: what is kept of them must not grow with them.
    #[test]
    fn what_the_stats_keep_does_not_grow_with_the_frames() {
        let mut stats = RunStats::new();
        for frame in 0..100_000 {
            stats.add_present(800 + frame % 50);
        }
        assert_eq!(stats.presents.len(), 50);
        let line = stats.line(NANOS_PER_SECOND, 0, AudioReport::default());
        assert!(line.contains(" frames=100000 "), "{line}");
        let times = "present_avg_us=824 present_p99_us=849";
        assert!(line.ends_with(times), "{line}");
    }

    #[test]
    fn stats_line_before_anything_happened_is_all_zero() {
        let line = RunStats::new().line(0, 0, AudioReport::default());
        assert_eq!(
            line,
            "t=0.000s ticks=0 rate=0.00/s frames=0 dropped_ticks=0 underruns=0 discarded_ticks=0 drift_frames=+0 queue_ms=0 present_avg_us=0 present_p99_us=0"
        );
    }
}
