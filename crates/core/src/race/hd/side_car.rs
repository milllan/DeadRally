//! The car on the status bar made from the player's own picture of it for the menus
//! ([`deadrally_gamedata::car_pictures`]), in the place of the original's: as long as that,
//! standing where its wheels do, from the same side, in the driver's colour. Its six states follow
//! the original's six pictures: where one of them has lost its paint, ours is scorched, and it is
//! crumpled more at each. The board shows it wherever it is black there, so the frame and the word
//! "DAMAGE" stay in front.

use std::ops::Range;

use deadrally_gamedata::car_pictures::MENU_PICTURE;

use super::super::intro::HUD;
use super::SCALE;
use super::blank::{CAR, ramp};
use super::damage::{BLACK, noise};
use super::picture::Picture;
use super::shapes::mixed;
use crate::share::Helping;

/// The board's row the car's picture starts at.
const TOP: usize = 50;
/// The rows and columns inside the frame, in the original's pixels of the picture; from this row
/// on its name is written up to this column, and the last row has the frame's corner from there on.
const ROWS: Range<usize> = 3..19;
const COLUMNS: Range<usize> = 4..60;
const NAME: (usize, usize) = (34, 16);
const CORNER: usize = 57;
/// The columns each of the original's cars covers, and the row its wheels stand on.
const LONG: [(f32, f32); 6] = [
    (10.0, 55.0),
    (6.0, 58.0),
    (4.0, 59.0),
    (4.0, 59.0),
    (6.0, 59.0),
    (5.0, 57.0),
];
const GROUND: f32 = 18.8;
/// The original's pixels are higher than wide; the menus' are square.
const PIXEL: f32 = 5.0 / 6.0;

/// The states, and at each: how far the metal is bent, in the original's pixels; how much of the
/// car is scorched wherever it is, and how much of what the original has lost there counts; and
/// how much of the car the soot hides.
const STATES: usize = 6;
const BENT: [f32; STATES] = [0.0, 0.5, 1.3, 2.2, 3.0, 4.0];
const SCORCHED: [f32; STATES] = [0.0, 0.04, 0.13, 0.2, 0.26, 0.32];
const LOST: [f32; STATES] = [0.0, 1.0, 1.0, 0.9, 0.8, 0.75];
const SOOT: [f32; STATES] = [0.0, 0.75, 0.8, 0.82, 0.85, 0.9];
/// From this one on its lamps are out.
const LAMPS_OUT: usize = 3;

/// Whether the board has the car at this pixel of the original's picture of it.
fn is_car(x: usize, y: usize) -> bool {
    let named = y >= NAME.1 && x < NAME.0;
    let corner = y == ROWS.end - 1 && x >= CORNER;
    COLUMNS.contains(&x) && ROWS.contains(&y) && !named && !corner
}

/// What a pixel of the menus' picture is of in the race's palette: how much of it is the driver's
/// colour and that times its entry there, the same for the lamps' red, and how far the rest is from
/// black in the greys.
type Shade = [f32; 5];

/// The menus' greys as places among the race's from black, [`BLACK`], up to white, ten on.
const GREYS: [f32; 16] = [
    0.0, 0.8, 0.8, 1.8, 3.0, 3.6, 4.2, 4.8, 5.3, 6.0, 6.6, 7.3, 8.0, 8.6, 9.3, 9.9,
];
/// The race's first red, dark, and the last that is one, bright.
const REDS: (f32, f32) = (72.0, 76.0);

/// `entry` of the menus' picture, the driver's colours from entry `first` on.
fn shade(entry: u8, first: f32, lamps: bool) -> Shade {
    /// What a lamp that is out shows.
    const DULL: f32 = 4.0;
    let grey = |grey: f32| [0.0, 0.0, 0.0, 0.0, grey];
    let on = f32::from(entry);
    match entry {
        12..=15 | 34..=47 if !lamps => grey(DULL),
        0..=15 => grey(GREYS[usize::from(entry)]),
        // The lamps' bluish glow.
        34..=47 => grey(0.8 + (on - 34.0) * 0.6),
        48..=57 => {
            let red = REDS.0 + (on - 48.0) * 0.45;
            [0.0, 0.0, 1.0, red.min(REDS.1), 0.0]
        }
        // The driver's 32 there are ten here.
        64..=95 => {
            let place = (on - 64.0) * 10.0 / 32.0;
            [1.0, first + place.min(9.0), 0.0, 0.0, 0.0]
        }
        _ => grey(0.0),
    }
}

/// How bright a pixel of the original's picture is, much the same for any driver's colour.
fn bright(entry: u8) -> f32 {
    match entry {
        0..=4 => 0.0,
        5..=14 => f32::from(entry - 4) * 0.1,
        _ => 0.1 + f32::from((entry - 15) % 10) * 0.18,
    }
}

/// Each of the original's `picture`'s pixels as bright as those round it, the board's own left out.
fn softened(picture: &[u8]) -> Vec<f32> {
    const NEAR: [f32; 5] = [1.0, 4.0, 6.0, 4.0, 1.0];
    let at = |x: usize, y: usize| {
        let (mut sum, mut whole) = (0.0, 0.01);
        for (down, across) in (0..5).flat_map(|down| (0..5).map(move |across| (down, across))) {
            // Two up and left of here; what is outside is no car.
            let (x, y) = ((x + across).wrapping_sub(2), (y + down).wrapping_sub(2));
            if is_car(x, y) {
                let part = NEAR[across] * NEAR[down];
                sum += part * bright(picture[y * CAR.0 + x]);
                whole += part;
            }
        }
        sum / whole
    };
    let places = (0..CAR.0 * CAR.1).map(|k| at(k % CAR.0, k / CAR.0));
    places.collect()
}

/// How much of the car the original's picture `now` has lost since it was `whole`.
fn lost(whole: &[f32], now: &[u8]) -> Vec<f32> {
    /// What is dark in both has lost little.
    const DARK: f32 = 0.04;
    let now = softened(now);
    let both = whole.iter().zip(now);
    both.map(|(whole, now)| (1.0 - (now + DARK) / (whole + DARK)).max(0.0))
        .collect()
}

/// `values`, `width` a row, at a place between their middles.
fn between<const N: usize>(
    width: usize,
    height: usize,
    (x, y): (f32, f32),
    values: impl Fn(usize) -> [f32; N],
) -> [f32; N] {
    let place = |at: f32, size: usize| {
        let at = (at - 0.5).clamp(0.0, (size - 1) as f32);
        (at as usize, (at as usize + 1).min(size - 1), at.fract())
    };
    let ((left, right, across), (above, below, down)) = (place(x, width), place(y, height));
    let corners = [(above, left), (above, right), (below, left), (below, right)];
    let corners = corners.map(|(y, x)| values(y * width + x));
    std::array::from_fn(|of| {
        let row = |at: usize| corners[at][of] * (1.0 - across) + corners[at + 1][of] * across;
        row(0) * (1.0 - down) + row(2) * down
    })
}

/// The six states of `car`, `own` its picture from the side and `original` the original's six of
/// the driver in place `slot` on the grid; each as large as the original's picture on the HD bar,
/// black round the car. None when there is no car in the picture.
pub(super) fn states(
    own: &[u8],
    car: usize,
    (original, slot): (&[u8], usize),
    helpers: &Helping,
) -> Option<Vec<Picture>> {
    let (width, height) = MENU_PICTURE;
    let seen = own.iter().enumerate().filter(|&(_, &entry)| entry > BLACK);
    let bounds = seen.fold(None, |bounds, (at, _)| {
        let (x, y) = (at % width, at / width);
        let (left, right, top, foot) = bounds.unwrap_or((x, x, y, y));
        Some((left.min(x), right.max(x), top.min(y), foot.max(y)))
    });
    let (left, right, top, foot) = bounds?;
    let (from, to) = *LONG.get(car)?;
    // So many of its pixels are one of the original's, unless it gets too high for the frame.
    let long = (right + 1 - left) as f32 / (to - from);
    let high = (foot + 1 - top) as f32 * PIXEL / (GROUND - ROWS.start as f32);
    let times = long.max(high);
    let middle = ((from + to) / 2.0, (left + right + 1) as f32 / 2.0);
    let whole = softened(&original[..CAR.0 * CAR.1]);
    let states: Vec<_> = original
        .chunks(CAR.0 * CAR.1)
        .take(STATES)
        .enumerate()
        .map(|(state, original)| {
            let lamps = state < LAMPS_OUT;
            let shades: [Shade; 256] =
                std::array::from_fn(|entry| shade(entry as u8, ramp(slot), lamps));
            (shades, lost(&whole, original))
        })
        .collect();
    // A row of the original's at a time, each for itself: where in it, in which state, and what.
    let mut rows: Vec<(usize, Vec<_>)> = ROWS.map(|y| (y, Vec::new())).collect();
    helpers.each(rows.iter_mut(), |(y, pixels)| {
        let y = *y;
        let places = COLUMNS.filter(|&x| is_car(x, y));
        let places = places.flat_map(|x| (0..SCALE * SCALE).map(move |at| (x, at)));
        for (x, at) in places {
            let at = (x * SCALE + at % SCALE, y * SCALE + at / SCALE);
            let here = |at: usize| (at as f32 + 0.5) / SCALE as f32;
            let (x, y) = (here(at.0), here(at.1));
            let bend = [noise(x, y, 4.5) - 0.5, noise(x + 20.0, y + 9.0, 3.5) - 0.5];
            // The nose most, and the wheels stay on the ground.
            let nose = ((x - middle.0) / (to - from) * 1.6 + 0.55).clamp(0.35, 1.2);
            let bend = [
                bend[0] * nose,
                bend[1] * nose * ((GROUND - y) / 6.0).clamp(0.0, 1.0),
            ];
            let uneven = 0.6 * noise(x, y, 2.2) + 0.4 * noise(x + 7.0, y + 3.0, 1.0);
            for (state, (shades, lost)) in states.iter().enumerate() {
                let bent = [x + bend[0] * BENT[state], y + bend[1] * BENT[state]];
                let place = (
                    (bent[0] - middle.0) * times + middle.1,
                    (bent[1] - GROUND) * times / PIXEL + (foot + 1) as f32,
                );
                let outside = place.0 < 0.0
                    || place.1 < 0.0
                    || place.0 > width as f32
                    || place.1 > height as f32;
                if outside {
                    continue;
                }
                let shade = between(width, height, place, |at| shades[usize::from(own[at])]);
                let soot = if state == 0 {
                    0.0
                } else {
                    let [lost] = between(CAR.0, CAR.1, (x, y), |at| [lost[at]]);
                    let there = lost * LOST[state] + SCORCHED[state] + 0.05 - uneven * 0.95;
                    (there * 3.2).clamp(0.0, 1.0) * SOOT[state]
                };
                pixels.push((state, (at.0 as u16, at.1 as u16), pixel(shade, soot)));
            }
        }
    });
    let mut picture = Picture::new(CAR.0 * SCALE, CAR.1 * SCALE);
    picture.pixels.fill(BLACK);
    let mut pictures = vec![picture; states.len()];
    for (state, at, pixel) in rows.into_iter().flat_map(|(_, pixels)| pixels) {
        pictures[state].set(at, pixel);
    }
    Some(pictures)
}

/// The pixel that shows `shade` with `soot` over it. Of the driver's colour and the lamps' red it has
/// the one there is more of.
fn pixel([painted, at_paint, red, at_red, grey]: Shade, soot: f32) -> (u8, [u8; 3]) {
    let colour = painted + red;
    let at = if painted >= red {
        at_paint / painted.max(0.001)
    } else {
        at_red / red
    };
    // The greys and the soot are one ramp from black.
    let colour = colour * (1.0 - soot);
    let grey = f32::from(BLACK) + grey * (1.0 - soot) / (1.0 - colour).max(0.001);
    let two = |at: f32, share: f32| {
        let part = at.fract();
        (
            [at as u8, at as u8 + 1],
            [share * (1.0 - part), share * part],
        )
    };
    let ((colours, some), (greys, others)) = (two(at, colour), two(grey, 1.0 - colour));
    mixed(
        [colours[0], colours[1], greys[0], greys[1]],
        [some[0], some[1], others[0], others[1]],
    )
}

/// The original's bar with the player's own car in the place of its one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct WithCar {
    states: Vec<Picture>,
    /// The bar, and the state on it; none yet.
    picture: Picture,
    state: Option<usize>,
}

impl WithCar {
    pub(super) fn new(states: Vec<Picture>) -> WithCar {
        WithCar {
            states,
            picture: Picture::new(HUD * SCALE, 0),
            state: None,
        }
    }

    /// It is made whole the next time.
    pub(super) fn forget(&mut self) {
        self.state = None;
    }

    /// The original's bar without its car.
    pub(super) fn without(bar: &[u8]) -> Vec<u8> {
        let mut free = bar.to_vec();
        for (y, x) in ROWS.flat_map(|y| COLUMNS.map(move |x| (y, x))) {
            if is_car(x, y)
                && let Some(pixel) = free.get_mut((TOP + y) * HUD + x)
            {
                *pixel = BLACK;
            }
        }
        free
    }

    /// `bar`, made of [`WithCar::without`] and with these rows changed, with the car in this
    /// `state` behind what it has there; and the rows that have changed then.
    pub(super) fn show(
        &mut self,
        bar: &Picture,
        mut changed: Vec<Range<usize>>,
        state: usize,
    ) -> (&Picture, Vec<Range<usize>>) {
        let car = (TOP + ROWS.start) * SCALE..(TOP + ROWS.end) * SCALE;
        if self.state.is_none() {
            self.picture = bar.clone();
            changed.clear();
            changed.push(0..bar.height());
        } else if self.state != Some(state) {
            changed.push(car.clone());
        }
        self.state = Some(state);
        for rows in &changed {
            self.picture.take_from(bar, (0..bar.width, rows.clone()));
            let Some(car_now) = self.states.get(state) else {
                continue;
            };
            for y in rows.start.max(car.start)..rows.end.min(car.end) {
                for x in COLUMNS.start * SCALE..COLUMNS.end * SCALE {
                    let at = (x as u16, y as u16);
                    let own = car_now.pixel((x as u16, (y - TOP * SCALE) as u16));
                    self.picture.set(at, behind(bar.pixel(at), own));
                }
            }
        }
        (&self.picture, changed)
    }
}

/// A pixel of the bar with `car` showing for as much of it as is black.
fn behind(front: (u8, [u8; 3]), car: (u8, [u8; 3])) -> (u8, [u8; 3]) {
    let shares = |(under, [over, _, hides]): (u8, [u8; 3])| {
        let over_share = f32::from(hides) / 255.0;
        [(under, 1.0 - over_share), (over, over_share)]
    };
    let [one, other] = shares(front);
    let black = [one, other].iter().fold(
        0.0,
        |sum, &(entry, share)| {
            if entry == BLACK { sum + share } else { sum }
        },
    );
    if black == 0.0 {
        return front;
    }
    // What of the front is not black: one entry of the two at most.
    let (entry, share) = if one.0 == BLACK { other } else { one };
    let share = if entry == BLACK { 0.0 } else { share };
    let [under, over] = shares(car);
    mixed(
        [entry, under.0, over.0, BLACK],
        [share, under.1 * black, over.1 * black, 0.0],
    )
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Six of the original's pictures: a car in the colour of the driver in place `slot` on the
    /// grid that gets darker, and "DAMAGE" over it.
    fn originals(slot: u8) -> Vec<u8> {
        let pixel = |at: usize| {
            let (state, x, y) = (at / (CAR.0 * CAR.1), at % CAR.0, at / CAR.0 % CAR.1);
            match (x, y) {
                (4..34, 16..) => 72 + (x % 5) as u8,
                (8..56, 4..18) => 15 + 10 * slot + 7 - state as u8,
                _ => 4,
            }
        };
        (0..STATES * CAR.0 * CAR.1).map(pixel).collect()
    }

    /// The states of a car of every entry a menu's picture may have, for the driver in place `slot`.
    pub(in super::super) fn some(slot: usize) -> Vec<Picture> {
        let (width, height) = MENU_PICTURE;
        let entry = |at: usize| match (at % width, at / width) {
            (x @ 20..170, y @ 30..90) => match (x / 7 + y / 5) % 5 {
                0 => 1 + (x % 15) as u8,
                1 if x > 150 => 34 + (y % 14) as u8,
                1 if x < 40 => 48 + (y % 10) as u8,
                _ => 64 + (y % 32) as u8,
            },
            _ => 0,
        };
        let own: Vec<u8> = (0..width * height).map(entry).collect();
        states(&own, 0, (&originals(slot as u8), slot), &Helping::default()).expect("a car")
    }

    fn pixels(picture: &Picture) -> impl Iterator<Item = (u8, [u8; 3])> {
        let places = (0..picture.pixels.len()).map(|at| (at % picture.width, at / picture.width));
        places.map(|(x, y)| picture.pixel((x as u16, y as u16)))
    }

    /// Between a red lamp and blue paint, or paint and black, there is no third driver's colour: it
    /// would be another one in every race.
    #[test]
    fn the_car_has_its_driver_s_colour_and_no_other_s() {
        for slot in 0..4 {
            let own = 15 + 10 * slot as u8;
            let known =
                |entry| matches!(entry, 4..=14 | 72..=76) || (own..own + 10).contains(&entry);
            for (state, picture) in some(slot).iter().enumerate() {
                for (under, [over, _, hides]) in pixels(picture) {
                    assert!(
                        known(under) && (hides == 0 || known(over)),
                        "{slot} {state}"
                    );
                }
            }
        }
    }

    /// The more damage, the less paint: the player reads the car at a glance. The first two are
    /// much the same, as the original's.
    #[test]
    fn each_state_shows_less_paint() {
        let paint = |picture: &Picture| -> f32 {
            let part = |entry: u8, share: u8| match entry {
                15..=24 => f32::from(share) * f32::from(entry - 14),
                _ => 0.0,
            };
            pixels(picture)
                .map(|(under, [over, _, hides])| part(under, 255 - hides) + part(over, hides))
                .sum()
        };
        let paint: Vec<f32> = some(0)[1..].iter().map(paint).collect();
        assert!(
            paint.is_sorted_by(|before, now| *now < before * 0.99),
            "{paint:?}"
        );
        assert!(paint[4] > paint[0] * 0.1, "and a wreck is still a car");
    }

    /// The frame and the word lie over the car as without one, and there is one behind them.
    #[test]
    fn the_board_is_in_front_of_the_car() {
        let mut bar = Picture::new(HUD * SCALE, 200 * SCALE);
        bar.pixels.fill(BLACK);
        // A part of a letter, half of its edge black.
        for x in 80..100 {
            bar.set((x, 264), (72, [0; 3]));
            bar.set((x, 263), (72, [BLACK, 100, 100]));
        }
        let mut with_car = WithCar::new(some(1));
        let (shown, changed) = with_car.show(&bar, Vec::new(), 0);
        assert_eq!(changed.len(), 1);
        for x in 80..100 {
            assert_eq!(shown.pixel((x, 264)), (72, [0; 3]));
            let (under, [_, _, hides]) = shown.pixel((x, 263));
            assert_eq!((under, hides), (72, 100));
        }
        let car = pixels(shown)
            .filter(|(entry, _)| (25..35).contains(entry))
            .count();
        assert!(car > 5_000, "{car}");
    }

    /// A sheet without a car at that place leaves the original's.
    #[test]
    fn an_empty_picture_is_no_car() {
        let empty = vec![0; MENU_PICTURE.0 * MENU_PICTURE.1];
        assert!(states(&empty, 0, (&originals(0), 0), &Helping::default()).is_none());
    }
}
