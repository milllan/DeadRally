//! `bench`: how long a race's ticks take, each 14 ms of the game, and turning their frames into
//! the colours the frontend uploads. The ticks before the race run unmeasured. With `hz`, how
//! long drawing the movement between ticks takes, for a screen refreshed that often. [`menus`] is
//! `bench --menus`, the same for the screens before and after the races.
//!
//! [`motion`] is `motion`: how far the track moves from one of the screen's frames to the next,
//! with that movement and without it.

use std::fmt::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use deadrally_core::host::{Pacer, ShownFrame};
use deadrally_core::{Game, MenuPictures, TICK_NANOS};

use crate::{Press, press_due};

/// Plays `ticks` ticks with `keys` and reports the race's; its frames those of a screen
/// refreshed `hz` times a second, if given, with the movement between ticks.
pub fn run(game: &mut Game, ticks: u64, keys: &[Press], hz: Option<u64>) -> String {
    if hz.is_some() {
        game.set_smooth_race(true);
    }
    let (mut in_race, mut between, mut colours) = (Vec::new(), Vec::new(), Vec::new());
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
        let mut to_colours = |game: &Game| {
            let frame = game.frame();
            size = (frame.width, frame.height);
            rgba.resize(size.0 as usize * size.1 as usize * 4, 0);
            let start = Instant::now();
            frame.write_rgba(&mut rgba);
            colours.push(start.elapsed());
        };
        let Some(hz) = hz else {
            to_colours(game);
            continue;
        };
        for fraction in fractions(done, hz) {
            let start = Instant::now();
            game.draw_between(fraction);
            between.push(start.elapsed());
            to_colours(game);
        }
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
    let rows = [
        ("tick", &mut in_race),
        ("between ticks", &mut between),
        ("to colours", &mut colours),
    ];
    for (name, times) in rows.into_iter().filter(|(_, times)| !times.is_empty()) {
        write_times(&mut report, name, times);
    }
    if let Some(peak) = peak_memory() {
        let _ = writeln!(report, "peak memory: {peak}");
    }
    report
}

/// Plays `ticks` ticks with `keys` and reports those of the screens before and after the races:
/// how long each takes with turning its frame into colours, where that has changed, and the ones
/// that take longest; and the same of a film's. `pictures` are the sharp ones of an HD game. As in the frontend threads make
/// them ahead, and every tick starts at its time: so they are as far, and the processor is as awake.
pub fn menus(
    game: &mut Game,
    ticks: u64,
    keys: &[Press],
    pictures: Option<Arc<MenuPictures>>,
) -> String {
    const LONGEST: usize = 5;
    const THREADS: usize = 4;
    for pictures in pictures.iter().flat_map(|all| [all; THREADS]) {
        let pictures = Arc::clone(pictures);
        std::thread::spawn(move || pictures.make_all());
    }
    let (mut in_menus, mut colours, mut both) = (Vec::new(), Vec::new(), Vec::new());
    let mut films = Vec::new();
    let mut size = (0, 0);
    let (mut rgba, mut samples) = (Vec::new(), Vec::new());
    let mut shown = ShownFrame::default();
    let begun = Instant::now();
    for done in 0..ticks {
        let due = Duration::from_nanos(done * TICK_NANOS);
        std::thread::sleep(due.saturating_sub(begun.elapsed()));
        press_due(game, keys, done);
        let start = Instant::now();
        game.tick();
        let tick = start.elapsed();
        samples.clear();
        game.take_audio(&mut samples);
        let frame = game.frame();
        // A race has its own times.
        if game.race_trace().is_some() {
            continue;
        }
        rgba.resize(frame.width as usize * frame.height as usize * 4, 0);
        let start = Instant::now();
        if shown.change(&frame) {
            frame.write_rgba(&mut rgba);
        }
        let to_colours = start.elapsed();
        if frame.film.is_some() || frame.height < 480 {
            films.push(tick + to_colours);
            continue;
        }
        size = (frame.width, frame.height);
        in_menus.push(tick);
        colours.push(to_colours);
        both.push((tick + to_colours, done));
    }
    let mut report = format!(
        "menus: {} ticks, frames {}x{}\n",
        both.len(),
        size.0,
        size.1
    );
    let mut together = both.iter().map(|&(time, _)| time).collect();
    for (name, times) in [
        ("tick", &mut in_menus),
        ("to colours", &mut colours),
        ("both", &mut together),
    ] {
        write_times(&mut report, name, times);
    }
    if !films.is_empty() {
        let name = format!("films, {} ticks, both", films.len());
        write_times(&mut report, &name, &mut films);
    }
    both.sort_unstable();
    let longest = both.iter().rev().take(LONGEST);
    let longest: Vec<String> = longest
        .map(|&(time, tick)| format!("{:.2} ms at tick {tick}", millis(time)))
        .collect();
    let _ = writeln!(report, "longest: {}", longest.join(", "));
    if let Some(peak) = peak_memory() {
        let _ = writeln!(report, "peak memory: {peak}");
    }
    report
}

/// A line of `report`: how long `times` are.
fn write_times(report: &mut String, name: &str, times: &mut [Duration]) {
    let [p50, p95, p99, most] = percentiles(times).map(millis);
    let _ = writeln!(
        report,
        "{name}: p50 {p50:.2} ms, p95 {p95:.2} ms, p99 {p99:.2} ms, most {most:.2} ms"
    );
}

/// Where in tick `tick` the frames of a screen refreshed `hz` times a second fall, as fractions
/// of it.
fn fractions(tick: u64, hz: u64) -> impl Iterator<Item = f64> {
    let frame = move |k: u64| k * 1_000_000_000 / hz;
    let start = tick * TICK_NANOS;
    let first = (start * hz).div_ceil(1_000_000_000);
    (first..)
        .map(frame)
        .skip_while(move |&at| at < start)
        .take_while(move |&at| at < start + TICK_NANOS)
        .map(move |at| (at - start) as f64 / TICK_NANOS as f64)
}

/// Plays `ticks` ticks with `keys` and reports, from tick `from`, how far the HD race's track
/// moves in its picture from each frame of a screen refreshed `hz` times a second to the next,
/// in the picture's pixels: with each frame the last tick, and with the movement between ticks.
/// Paced as the frontend is.
pub fn motion(game: &mut Game, (from, ticks): (u64, u64), keys: &[Press], hz: u64) -> String {
    game.set_smooth_race(true);
    let mut pacer = Pacer::new();
    let (mut done, mut frames, mut last_nanos) = (0, 0u64, 0);
    let mut last = None;
    let mut steps = [Vec::new(), Vec::new()];
    let mut report = String::from("frame tick fraction ticks between\n");
    let mut samples = Vec::new();
    'frames: loop {
        frames += 1;
        let now = frames * 1_000_000_000 / hz;
        for _ in 0..pacer.advance(now - last_nanos) {
            if done == ticks {
                break 'frames;
            }
            press_due(game, keys, done);
            game.tick();
            samples.clear();
            game.take_audio(&mut samples);
            done += 1;
        }
        last_nanos = now;
        if done < from {
            continue;
        }
        let views = [0.0, pacer.fraction()].map(|fraction| {
            game.draw_between(fraction);
            game.hd_race_view()
        });
        let [Some(ticked), Some(between)] = views else {
            last = None;
            continue;
        };
        if let Some(last) = last.replace([ticked, between]) {
            let moved = [(ticked, last[0]), (between, last[1])].map(|(to, from)| {
                let (x, y) = (f64::from(to.0 - from.0), f64::from(to.1 - from.1));
                (x * x + y * y).sqrt()
            });
            let _ = writeln!(
                report,
                "{frames} {done} {:.3} {:.1} {:.1}",
                pacer.fraction(),
                moved[0],
                moved[1]
            );
            steps[0].push(moved[0]);
            steps[1].push(moved[1]);
        }
    }
    for (name, steps) in [("ticks", &steps[0]), ("between", &steps[1])] {
        let _ = writeln!(report, "{name}: {}", spread(steps));
    }
    report
}

/// The mean of `steps`, how far they are spread round it, and the least and the most.
fn spread(steps: &[f64]) -> String {
    let count = steps.len().max(1) as f64;
    let mean = steps.iter().sum::<f64>() / count;
    let off = steps.iter().map(|step| (step - mean) * (step - mean));
    let deviation = (off.sum::<f64>() / count).sqrt();
    let least = steps.iter().copied().fold(f64::INFINITY, f64::min);
    let most = steps.iter().copied().fold(0.0, f64::max);
    format!(
        "{} steps, mean {mean:.2} pixels, standard deviation {deviation:.2}, least {least:.1}, most {most:.1}",
        steps.len()
    )
}

/// The most memory the run has had, as Linux tells it; no other system does this way.
fn peak_memory() -> Option<String> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?;
    Some(line.trim().to_owned())
}

pub fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// The times half, 95 % and 99 % of `times` are no longer than, and the longest.
pub fn percentiles(times: &mut [Duration]) -> [Duration; 4] {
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

    /// A screen's frames fall into the ticks evenly and each into one: one left out or counted
    /// twice would show as a jerk the game does not have.
    #[test]
    fn every_frame_of_the_screen_falls_into_one_tick() {
        for hz in [60, 144] {
            let frames: Vec<f64> = (0..1000)
                .flat_map(|tick| fractions(tick, hz).map(move |part| tick as f64 + part))
                .collect();
            assert_eq!(frames.len() as u64, 14 * hz);
            let step = 1e9 / hz as f64 / TICK_NANOS as f64;
            for pair in frames.windows(2) {
                assert!((pair[1] - pair[0] - step).abs() < 1e-6, "{pair:?}");
            }
        }
    }

    /// The movement is measured over the ticks asked for, also where a frame of the screen runs two
    /// and only one is left, or two measures of one drive are of different ones; and a long
    /// drive's sound is not kept.
    #[test]
    fn the_movement_s_run_is_the_ticks_asked_for_and_keeps_no_sound() {
        for (ticks, hz) in [(6, 60), (3, 50), (100, 144)] {
            let [mut measured, mut played] = [Game::test_scene(), Game::test_scene()];
            motion(&mut measured, (0, ticks), &[], hz);
            for _ in 0..ticks {
                played.tick();
            }
            assert!(measured.frame().pixels == played.frame().pixels);
            let mut kept = Vec::new();
            measured.take_audio(&mut kept);
            assert!(kept.is_empty(), "{} samples", kept.len());
        }
    }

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
