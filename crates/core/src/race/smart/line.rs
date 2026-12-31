//! The way round a track for the smart opponents, worked out once as a race starts: points along
//! the middle of the road, found by following the original's guide (`-LR1.BPK`: 8 on the road's
//! middle, less on its left, more on its right) from the grid, how much road there is on either
//! side of each (the track's mask), and the line through the bends between those edges.
//!
//! Everything here is in the cars' own measure: their steps down the picture are 5/6 of those
//! across it, so a place's row counts 6/5 and a bend is as wide whichever way it lies.

use deadrally_gamedata::race::Track;

use crate::trig::{cos, sin};

use super::super::driving::RADIANS;
use super::super::water::Water;

/// The picture's rows to the cars' measure.
pub(super) const TALL: f64 = 1.2;
/// Between two points, and the most points a track may have.
pub(super) const STEP: f64 = 8.0;
const MOST: usize = 1500;
/// The guide's value on the road's middle, and how far to its sides that is looked for.
const MIDDLE: u8 = 8;
const REACH: i32 = 40;
/// The ground a car drives well on (the mask's kinds): the road, and what speeds it up.
const ROAD: [u8; 2] = [15, 11];
/// The widest a side of the road is measured, and what of it a car's middle keeps off.
const WIDEST: i32 = 60;
const CAR: f64 = 9.0;
/// How far a car's wheels are to either side of its middle, and a little more.
const WHEELS: f64 = 6.0;
/// The strips that speed a car up, and how far beside one a car's middle has a corner on it.
const STRIP: u8 = 11;
const ON_STRIP: f64 = 5.0;
/// The passes that smooth the middle and those that find the line.
const SMOOTHINGS: usize = 6;
const PASSES: usize = 4000;

pub(super) type Vector = [f64; 2];

pub(super) fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// `a` turned a quarter to the left as the picture shows it, whose rows go down.
pub(super) fn left_of(a: Vector) -> Vector {
    [a[1], -a[0]]
}

fn length(a: Vector) -> f64 {
    dot(a, a).sqrt()
}

pub(super) fn towards(from: Vector, to: Vector) -> (Vector, f64) {
    let d = [to[0] - from[0], to[1] - from[1]];
    let l = length(d);
    if l > 0.0 {
        ([d[0] / l, d[1] / l], l)
    } else {
        ([0.0, 0.0], 0.0)
    }
}

/// The way a car turned `angle` degrees faces.
pub(super) fn facing(angle: f32) -> Vector {
    let r = (f64::from(angle) + 180.0) * RADIANS;
    [sin(r), cos(r)]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Point {
    pub(super) at: Vector,
    /// The way to the left across the road.
    pub(super) across: Vector,
    /// How far a car's middle may go to the left of the point, and (below 0) to the right.
    pub(super) left: f64,
    pub(super) right: f64,
    /// Where the line is between them.
    pub(super) line: f64,
}

/// A place on the road's middle, for who has to know where beside it something lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::race) struct Beside {
    /// In the cars' own measure, and the way to the left across the road.
    pub(in crate::race) at: Vector,
    pub(in crate::race) across: Vector,
    /// How far the road goes to either side.
    pub(in crate::race) left: f64,
    pub(in crate::race) right: f64,
}

impl Beside {
    /// From one to the next.
    pub(in crate::race) const STEP: f64 = STEP;

    /// Those round `track` from the grid; none if the guide does not lead round it.
    pub(in crate::race) fn all(track: &Track, grid: (f32, f32, f32)) -> Vec<Beside> {
        let points = points(track, grid).unwrap_or_default();
        let beside = points.iter().map(|point| Beside {
            at: point.at,
            across: point.across,
            left: point.left + CAR,
            right: CAR - point.right,
        });
        beside.collect()
    }
}

/// The points round the track, the first by the grid and the last before it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line(pub(super) Vec<Point>);

impl Point {
    /// How far a car's middle may go to the left and to the right without a wheel in a puddle, from
    /// where the road is dry.
    pub(super) fn dry(&self, water: &Water) -> (f64, f64) {
        let is_wet = |off: f64| {
            let [x, y] = beside(self.at, self.across, off);
            water.is_at(x, y / TALL)
        };
        let middle = 0.0f64.clamp(self.right, self.left);
        let until = |way: f64, end: f64| {
            let far = (end - middle).abs() as i32;
            let mut steps = (0..=far).map(f64::from);
            let wet = steps.find(|step| is_wet(middle + way * (step + WHEELS)));
            wet.map_or(end, |step| middle + way * (step - 1.0).max(0.0))
        };
        (until(1.0, self.left), until(-1.0, self.right))
    }
}

fn byte(pixels: &[u8], (width, height): (i32, i32), (x, y): (i32, i32)) -> Option<u8> {
    let inside = (0..width).contains(&x) && (0..height).contains(&y);
    inside.then(|| pixels.get((y * width + x) as usize).copied())?
}

fn beside(at: Vector, across: Vector, off: f64) -> Vector {
    [at[0] + across[0] * off, at[1] + across[1] * off]
}

fn pixel(at: Vector) -> (i32, i32) {
    (at[0].floor() as i32, (at[1] / TALL).floor() as i32)
}

/// The road's middle beside `at`: half way through what the guide has as its middle, or where
/// it goes from the one side's values to the other's.
fn middle(track: &Track, at: Vector, across: Vector) -> Option<f64> {
    let size = (track.guide.width as i32, track.guide.height as i32);
    let value = |off: i32| {
        let (x, y) = pixel(beside(at, across, f64::from(off)));
        byte(&track.guide.pixels, size, (x >> 2, y >> 2))
    };
    // To the left the values fall.
    let edge = |off: i32| value(off).is_some_and(|here| here <= MIDDLE);
    let half = |off: &i32| edge(*off + 1) && !edge(*off);
    let past = |off: i32| value(off).is_some_and(|here| here < MIDDLE);
    let first = (-REACH..REACH).filter(half).min_by_key(|off| off.abs())?;
    let last = (first..REACH).find(|&off| past(off)).unwrap_or(first);
    Some(f64::from(first + last) / 2.0)
}

/// How far the road goes from `at` along `across`, a car's half width taken off.
fn room(track: &Track, at: Vector, across: Vector) -> f64 {
    let size = (track.mask.width as i32, track.mask.height as i32);
    let road = |off: i32| {
        let kind = byte(
            &track.mask.pixels,
            size,
            pixel(beside(at, across, f64::from(off))),
        );
        kind.is_some_and(|kind| ROAD.contains(&(kind & 15)))
    };
    let end = (0..WIDEST).find(|&off| !road(off)).unwrap_or(WIDEST);
    f64::from(end) - CAR
}

/// From where to where a strip lies across the road at `point`, if one does.
fn strip(track: &Track, point: &Point) -> Option<(f64, f64)> {
    let size = (track.mask.width as i32, track.mask.height as i32);
    let on = |off: &i32| {
        let at = pixel(beside(point.at, point.across, f64::from(*off)));
        byte(&track.mask.pixels, size, at).is_some_and(|kind| kind & 15 == STRIP)
    };
    let (right, left) = ((point.right - CAR) as i32, (point.left + CAR) as i32);
    let mut strip = (right..=left).filter(on);
    let first = strip.next()?;
    Some((first.into(), strip.next_back().unwrap_or(first).into()))
}

/// The road's middle round `track` from the grid, evenly spaced; `None` if the guide does not lead
/// round it.
pub(super) fn road(track: &Track, (x, y, angle): (f32, f32, f32)) -> Option<Vec<Vector>> {
    let start = [f64::from(x), f64::from(y) * TALL];
    let points = follow(track, start, facing(angle))?;
    let mut points = evened(&points);
    for _ in 0..SMOOTHINGS {
        points = smoothed(&points);
    }
    Some(evened(&points))
}

/// The points round `track` with how much road there is at each, the line in the middle still.
fn points(track: &Track, grid: (f32, f32, f32)) -> Option<Vec<Point>> {
    let points = road(track, grid)?;
    let count = points.len();
    let point = |i: usize| {
        let (ahead, _) = towards(points[(i + count - 1) % count], points[(i + 1) % count]);
        let across = left_of(ahead);
        let back = [-across[0], -across[1]];
        let (left, right) = (room(track, points[i], across), room(track, points[i], back));
        // Where the road is narrower than a car, the middle of it.
        let (left, right) = if left + right > 0.0 {
            (left, -right)
        } else {
            let middle = (left - right) / 2.0;
            (middle, middle)
        };
        Point {
            at: points[i],
            across,
            left,
            right,
            line: 0.0f64.clamp(right, left),
        }
    };
    Some((0..count).map(point).collect())
}

impl Line {
    /// The line round `track` from the grid, round the puddles where there is `water`; `None` if the
    /// guide does not lead round it.
    pub(super) fn new(track: &Track, grid: (f32, f32, f32), water: Option<&Water>) -> Option<Line> {
        let mut line = points(track, grid)?;
        let Some(water) = water else {
            straighten(&mut line);
            return Some(Line(line));
        };
        let mut dry = line.clone();
        for point in &mut dry {
            (point.left, point.right) = point.dry(water);
        }
        straighten(&mut dry);
        for (point, dry) in line.iter_mut().zip(dry) {
            point.line = dry.line;
        }
        Some(Line(line))
    }

    /// The way for a lap alone, off the road's middle at each point: `short` of the way from the line
    /// with the widest bends to the shortest there is, past every strip that speeds a car up if
    /// `strips`.
    pub(super) fn alone(&self, track: &Track, short: f64, strips: bool) -> Vec<f64> {
        let mut wide = self.0.clone();
        for point in wide.iter_mut().filter(|_| strips) {
            if let Some((right, left)) = strip(track, point) {
                let near = |off: f64| off.clamp(point.right, point.left);
                (point.right, point.left) = (near(right - ON_STRIP), near(left + ON_STRIP));
                point.line = point.line.clamp(point.right, point.left);
            }
        }
        let mut near = wide.clone();
        straighten(&mut wide);
        shorten(&mut near);
        let both = wide.iter().zip(&near);
        both.map(|(wide, near)| wide.line + short * (near.line - wide.line))
            .collect()
    }

    /// The point `ahead` further round than point `at`.
    pub(super) fn along(&self, at: usize, ahead: f64) -> usize {
        let points = at as i64 + (ahead / STEP).round() as i64;
        points.rem_euclid(self.0.len() as i64) as usize
    }

    /// The place `off` to the left of point `i`.
    pub(super) fn place(&self, i: usize, off: f64) -> Vector {
        let point = &self.0[i % self.0.len()];
        beside(point.at, point.across, off)
    }

    /// The nearest of the `count` points from `first` on to `at`, and its distance squared.
    pub(super) fn nearest(&self, at: Vector, first: usize, count: usize) -> (usize, f64) {
        let mut best = (0, f64::MAX);
        for k in first..first + count.min(self.0.len()) {
            let i = k % self.0.len();
            let d = [at[0] - self.0[i].at[0], at[1] - self.0[i].at[1]];
            let far = dot(d, d);
            if far < best.1 {
                best = (i, far);
            }
        }
        best
    }
}

/// The road's middle from the grid round to it again.
fn follow(track: &Track, start: Vector, mut ahead: Vector) -> Option<Vec<Vector>> {
    let mut points: Vec<Vector> = Vec::new();
    let mut at = start;
    while points.len() < MOST {
        if let Some(off) = middle(track, at, left_of(ahead)) {
            at = beside(at, left_of(ahead), off);
        }
        if let Some(&last) = points.last() {
            let (way, far) = towards(last, at);
            if far > 0.0 {
                // Half the old way, so that the guide's steps of 4 pixels do not show.
                let sum = [ahead[0] + way[0], ahead[1] + way[1]];
                ahead = towards([0.0, 0.0], sum).0;
            }
        }
        if points.len() > 40 && towards(at, points[0]).1 < STEP {
            return Some(points);
        }
        points.push(at);
        at = beside(at, ahead, STEP);
    }
    None
}

/// A round of points `STEP` apart along `points`.
fn evened(points: &[Vector]) -> Vec<Vector> {
    let around = || points.iter().zip(points.iter().cycle().skip(1));
    let all: f64 = around().map(|(&a, &b)| towards(a, b).1).sum();
    let count = (all / STEP).floor().max(1.0);
    let step = all / count;
    let (mut even, mut gone) = (Vec::new(), 0.0);
    for (&a, &b) in around() {
        let (way, far) = towards(a, b);
        while even.len() as f64 * step < gone + far && (even.len() as f64) < count {
            even.push(beside(a, way, even.len() as f64 * step - gone));
        }
        gone += far;
    }
    even
}

fn smoothed(points: &[Vector]) -> Vec<Vector> {
    let n = points.len();
    let mean = |i: usize, axis: usize| {
        let (before, after) = (points[(i + n - 1) % n], points[(i + 1) % n]);
        (before[axis] + 2.0 * points[i][axis] + after[axis]) / 4.0
    };
    (0..n).map(|i| [mean(i, 0), mean(i, 1)]).collect()
}

/// The line with the widest bends between the road's edges: each place moved across the road to
/// where it bends least with the two either side of it, over and over.
fn straighten(points: &mut [Point]) {
    let n = points.len();
    let place = |p: &Point| beside(p.at, p.across, p.line);
    for _ in 0..PASSES {
        for i in 0..n {
            let q = |k: usize| place(&points[(i + n + k - 2) % n]);
            let (a, b, c, d) = (q(0), q(1), q(3), q(4));
            let point = &points[i];
            let best = [0, 1].map(|k| (4.0 * (b[k] + c[k]) - a[k] - d[k]) / 6.0);
            let off = dot([best[0] - point.at[0], best[1] - point.at[1]], point.across);
            points[i].line = off.clamp(point.right, point.left);
        }
    }
}

/// The shortest line between the road's edges: each place moved to between the two beside it.
fn shorten(points: &mut [Point]) {
    let n = points.len();
    let place = |p: &Point| beside(p.at, p.across, p.line);
    for _ in 0..PASSES {
        for i in 0..n {
            let (a, b) = (place(&points[(i + n - 1) % n]), place(&points[(i + 1) % n]));
            let point = &points[i];
            let middle = [0, 1].map(|k| (a[k] + b[k]) / 2.0 - point.at[k]);
            points[i].line = dot(middle, point.across).clamp(point.right, point.left);
        }
    }
}
