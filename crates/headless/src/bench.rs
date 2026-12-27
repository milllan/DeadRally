//! `bench`: how long a race's ticks take, each 14 ms of the game, and turning their frames into
//! the colours the frontend uploads. The ticks before the race run unmeasured.

use std::fmt::Write;
use std::time::{Duration, Instant};

use deadrally_core::Game;

use crate::{Press, press_due};

/// Plays `ticks` ticks with `keys` and reports the race's.
pub fn run(game: &mut Game, ticks: u64, keys: &[Press]) -> String {
    let (mut in_race, mut colours) = (Vec::new(), Vec::new());
    let mut load = None;
    let mut size = (0, 0);
    let mut rgba = Vec::new();
    let mut samples = Vec::new();
    for done in 0..ticks {
        press_due(game, keys, done);
        let start = Instant::now();
        game.tick();
        let tick = start.elapsed();
        samples.clear();
        game.take_audio(&mut samples);
        if game.race_trace().is_none() {
            continue;
        }
        if load.is_none() {
            // The tick that loads the race.
            load = Some(tick);
            continue;
        }
        in_race.push(tick);
        let frame = game.frame();
        size = (frame.width, frame.height);
        rgba.resize(frame.pixels.len() * 4, 0);
        let start = Instant::now();
        frame.write_rgba(&mut rgba);
        colours.push(start.elapsed());
    }
    let Some(load) = load else {
        return "no race in these ticks\n".to_owned();
    };
    let mut report = format!(
        "race: {} ticks, frames {}x{}, loaded in {:.1} ms\n",
        in_race.len(),
        size.0,
        size.1,
        millis(load)
    );
    for (name, times) in [("tick", &mut in_race), ("to colours", &mut colours)] {
        let [p50, p95, p99, most] = percentiles(times).map(millis);
        let _ = writeln!(
            report,
            "{name}: p50 {p50:.2} ms, p95 {p95:.2} ms, p99 {p99:.2} ms, most {most:.2} ms"
        );
    }
    if let Some(peak) = peak_memory() {
        let _ = writeln!(report, "peak memory: {peak}");
    }
    report
}

/// The most memory the run has had, as Linux tells it; no other system does this way.
fn peak_memory() -> Option<String> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?;
    Some(line.trim().to_owned())
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// The times half, 95 % and 99 % of `times` are no longer than, and the longest.
fn percentiles(times: &mut [Duration]) -> [Duration; 4] {
    times.sort_unstable();
    [50, 95, 99, 100].map(|percent| {
        let rank = (times.len() * percent).div_ceil(100);
        times
            .get(rank.saturating_sub(1))
            .copied()
            .unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slow tick now and then is what a player sees as a jerk: the ranks must not round it
    /// away.
    #[test]
    fn the_percentiles_are_the_ranks_of_the_times() {
        let mut times: Vec<Duration> = (1..=200).rev().map(Duration::from_millis).collect();
        assert_eq!(
            percentiles(&mut times),
            [100, 190, 198, 200].map(Duration::from_millis)
        );
        assert_eq!(percentiles(&mut []), [Duration::ZERO; 4]);
    }
}
