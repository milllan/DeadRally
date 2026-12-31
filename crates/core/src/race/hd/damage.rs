//! How damaged a car is, over its picture: scorched paint, a little more of it at each of three
//! steps (DeadRally's; on the track the original shows nothing before a wreck burns). The steps
//! come where the original's status bar takes its next picture of the player's car.
//!
//! The soot lies in the layer, so the driver's colour shows through it, and only on what the
//! picture has as the car's body: not on its shadow, its windows or its lamps. It has a place on
//! the car, so it turns with it.

use deadrally_gamedata::car_pictures::{LAMP, SHADOW};

use super::super::cars::FRAMES;
use super::super::driving::RADIANS;
use super::picture::{Picture, rows};
use super::{CAR, SCALE};
use crate::trig::{cos, sin};

/// How many steps there are, and how much of the damage bar is left where the first comes; each
/// next one a fifth of the bar later.
const STEPS: i32 = 3;
const FIFTH: i32 = 0x5000;

/// The step a car with `left` of its damage bar shows: 0 for none.
pub(in crate::race) fn step(left: i32) -> usize {
    let fifths = left.max(1).saturating_add(FIFTH - 1) / FIFTH;
    (STEPS + 1 - fifths).max(0) as usize
}

/// Soot's entry: the darkest grey, the same on every track.
const SOOT: u8 = 5;
/// The last of the entries the original's cars have for their shadow, windows and outlines.
pub(super) const BLACK: u8 = 4;

/// Half of the car seen from above that has soot, along it and across, in the original's pixels.
const HALF: (f32, f32) = (20.0, 12.0);
const LENGTH: usize = 2 * HALF.0 as usize * SCALE;
const WIDTH: usize = 2 * HALF.1 as usize * SCALE;

/// A patch of soot: the step it comes with, its middle ahead of the car's and to the side, how
/// far it reaches along the car and across, and how much of the paint it hides there. Off the
/// middle, where the player's stripe is.
struct Patch(usize, (f32, f32), (f32, f32), f32);

const PATCHES: [Patch; 6] = [
    Patch(1, (12.0, 6.0), (5.5, 4.0), 0.7),
    Patch(1, (-6.0, -7.5), (6.0, 3.0), 0.65),
    Patch(2, (10.0, -6.0), (6.5, 4.0), 0.75),
    Patch(2, (-3.0, 7.5), (7.0, 3.0), 0.7),
    Patch(3, (-11.0, 5.0), (5.5, 4.0), 0.75),
    Patch(3, (2.0, -6.5), (6.5, 3.5), 0.7),
];

/// The soot at each step, how much of the paint it hides at each place of the car.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Soot(Vec<Vec<u8>>);

impl Soot {
    pub(super) fn new() -> Soot {
        let at = |place: usize, half: f32| (place as f32 + 0.5) / SCALE as f32 - half;
        let places = || (0..LENGTH * WIDTH).map(|k| (at(k / WIDTH, HALF.0), at(k % WIDTH, HALF.1)));
        let step = |step| places().map(|place| soot(step, place)).collect();
        Soot((1..=STEPS as usize).map(step).collect())
    }
}

/// How much soot hides at (`along`, `across`) of a car at `step`, of 255.
fn soot(step: usize, (along, across): (f32, f32)) -> u8 {
    // Its edges are uneven, and it is thinner here and there.
    let uneven = 0.65 * noise(along, across, 2.5) + 0.35 * noise(along, across, 1.0);
    let shows = PATCHES.iter().filter(|patch| patch.0 <= step);
    let shows = shows.fold(1.0, |shows, Patch(_, middle, reach, hides)| {
        let (x, y) = ((along - middle.0) / reach.0, (across - middle.1) / reach.1);
        let there = 1.6 - x * x - y * y - 1.6 * uneven;
        shows * (1.0 - hides * (3.0 * there).clamp(0.0, 1.0))
    });
    ((1.0 - shows) * 255.0) as u8
}

/// A number from 0 to 1 that wanders over the car, from one to the next in `size` pixels.
pub(super) fn noise(along: f32, across: f32, size: f32) -> f32 {
    let (x, y) = ((along + 32.0) / size, (across + 32.0) / size);
    let (column, row) = (x as u32, y as u32);
    let corner = |x: u32, y: u32| {
        let mixed =
            (x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77)).wrapping_mul(0xC2B2_AE3D);
        (mixed >> 24) as f32 / 255.0
    };
    let eased = |part: f32| part * part * (3.0 - 2.0 * part);
    let (across, down) = (eased(x - column as f32), eased(y - row as f32));
    let line = |y| corner(column, y) * (1.0 - across) + corner(column + 1, y) * across;
    line(row) * (1.0 - down) + line(row + 1) * down
}

impl Picture {
    /// The soot of `step` over the car whose picture `which` was painted at `at`; on every other
    /// car (`mirrored`) its other way round.
    pub(super) fn scorch(
        &mut self,
        (picture, which): (&[u8], usize),
        at: (i32, i32),
        (soot, step, mirrored): (&Soot, usize, bool),
    ) {
        let Some(soot) = step.checked_sub(1).and_then(|step| soot.0.get(step)) else {
            return;
        };
        // From a pixel of the picture to a place on the car: along it, across it. A row of the
        // picture is a fifth further on than a column.
        let turn = (which % FRAMES) as f64 * 360.0 / FRAMES as f64 * RADIANS;
        let (sin, cos) = (sin(turn) as f32, cos(turn) as f32);
        let side = if mirrored { -1.0 } else { 1.0 };
        let on_car = |x: i32, y: i32| {
            let middle = CAR as f32 / 2.0 - 0.5;
            let (x, y) = (x as f32 - middle, (y as f32 - middle) * 1.2);
            let along = LENGTH as f32 / 2.0 - x * sin - y * cos;
            let across = WIDTH as f32 / 2.0 + (x * cos - y * sin) * side;
            (along, across)
        };
        /// A whole pixel of the car: 16 bits for its parts.
        const ONE: f32 = 65_536.0;
        let height = self.height();
        for (y, left, line) in
            rows((picture, CAR), at, (self.left, self.width)).take_while(|(y, ..)| *y < height)
        {
            let is_body = |&pixel: &u8| pixel > BLACK && pixel != SHADOW && pixel != LAMP;
            let Some(first) = line.iter().position(is_body) else {
                continue;
            };
            let end = line.iter().rposition(is_body).unwrap_or(first) + 1;
            let (along, across) = on_car((left + first) as i32 - at.0, y as i32 - at.1);
            // From pixel to pixel in whole numbers, which takes half as long.
            let whole = |place: f32| (place * ONE) as i32;
            let (mut along, mut across) = (whole(along), whole(across));
            let (forward, aside) = (whole(-sin), whole(cos * side));
            self.layer.change(y, left + first..left + end, |x, over| {
                for (over, pixel) in over.iter_mut().zip(&line[x - left..]) {
                    let (row, column) = ((along >> 16) as usize, (across >> 16) as usize);
                    if is_body(pixel) && row < LENGTH && column < WIDTH {
                        let hides = soot[row * WIDTH + column];
                        *over = [SOOT, hides, hides];
                    }
                    along += forward;
                    across += aside;
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `picture`, all of it a car's, at `at` of a picture of ground (entry 30) whose first `left`
    /// columns stay, scorched as at `step`.
    fn scorched(
        picture: &[u8],
        which: usize,
        step: usize,
        (at, left): ((i32, i32), usize),
    ) -> Picture {
        let mut to = Picture::new(CAR, CAR);
        to.pixels.fill(30);
        to.left = left;
        to.paint_car((picture, CAR), at);
        to.scorch((picture, which), at, (&Soot::new(), step, false));
        to
    }

    const HERE: ((i32, i32), usize) = ((0, 0), 0);

    /// The steps come with the status bar's next pictures of the car, at 40, 60 and 80 per cent of
    /// damage, and a wreck keeps the last: between them a car would show one thing on the track
    /// and another on the bar.
    #[test]
    fn a_car_is_scorched_in_three_steps() {
        let at = |damage: i32| step((100 - damage) << 10);
        for (damage, shows) in [
            (0, 0),
            (39, 0),
            (40, 1),
            (59, 1),
            (60, 2),
            (80, 3),
            (100, 3),
        ] {
            assert_eq!(at(damage), shows, "{damage} %");
        }
        assert_eq!((at(130), at(-20)), (3, 0), "from a damaged save");
    }

    /// Each step has more soot and keeps what the last one had, and most of the paint stays clear
    /// of it at the last: by its colour a driver is told from the others.
    #[test]
    fn each_step_is_a_little_more_and_the_paint_stays() {
        // As large as the cars: 100 rows high and 56 columns wide.
        let body = |at: usize| (52..108).contains(&(at % CAR)) && (30..130).contains(&(at / CAR));
        let car: Vec<u8> = (0..CAR * CAR)
            .map(|at| if body(at) { 20 } else { 0 })
            .collect();
        let mut before = scorched(&car, 0, 0, HERE).layer.hides();
        assert!(before.iter().all(|&hides| hides == 0));
        for step in 1..=3 {
            let hides = scorched(&car, 0, step, HERE).layer.hides();
            assert!(hides.iter().zip(&before).all(|(now, then)| now >= then));
            let soot = |hides: &[u8]| hides.iter().filter(|&&hides| hides > 60).count();
            assert!(soot(&hides) > soot(&before) + 300, "step {step}");
            assert!(soot(&hides) < 100 * 56 / 2, "step {step}");
            // The player's stripe.
            let stripe = |y: usize| y * CAR + 76..y * CAR + 84;
            assert!((30..130).all(|y| hides[stripe(y)].iter().all(|&hides| hides < 60)));
            before = hides;
        }
    }

    /// Soot is on the paint alone: on the shadow it would lie on the track, and over the lamps
    /// it would hide that the car brakes.
    #[test]
    fn soot_stays_on_the_body() {
        let kinds = [20, 0, SHADOW, LAMP, 3];
        let car: Vec<u8> = (0..CAR * CAR).map(|at| kinds[at % CAR % 5]).collect();
        let (clean, damaged) = (scorched(&car, 0, 0, HERE), scorched(&car, 0, 3, HERE));
        assert_eq!(clean.pixels, damaged.pixels);
        for at in (0..CAR * CAR).filter(|&at| car[at] != 20) {
            let (x, y) = (at % CAR, at / CAR);
            assert_eq!(clean.layer.pixel(x, y), damaged.layer.pixel(x, y));
        }
        assert!(clean.layer != damaged.layer);
    }

    /// The soot turns with the car: the same patch is on the same wing whichever way it faces,
    /// up or, a quarter of the pictures on, left.
    #[test]
    fn soot_turns_with_the_car() {
        let car = vec![20; CAR * CAR];
        let hides = |which| scorched(&car, which, 2, HERE).layer.hides();
        let (up, left) = (hides(0), hides(FRAMES / 4));
        let on = |hides: &[u8], x: i32, y: i32| hides[((80 + y) * 160 + 80 + x) as usize];
        let mut same = 0;
        // `ahead` of the car's middle and to its right, in the picture's columns.
        for ahead in (-60..60).step_by(6) {
            for right in (-30..30).step_by(6) {
                let one = on(&up, right, -ahead * 5 / 6);
                let other = on(&left, -ahead, -right * 5 / 6);
                same += usize::from(one.abs_diff(other) < 50);
            }
        }
        assert!(same > 180, "{same} of 200");
    }

    /// A car across the view's left edge leaves the status bar as it is.
    #[test]
    fn soot_stops_at_the_status_bar() {
        let car = vec![20; CAR * CAR];
        let hides = scorched(&car, 0, 3, ((-20, 10), 50)).layer.hides();
        let left = (0..CAR * CAR).filter(|at| at % CAR < 50);
        assert!(left.into_iter().all(|at| hides[at] == 0));
        assert!(hides.iter().any(|&hides| hides > 100));
    }
}
