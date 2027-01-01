//! The map of the circuit in a corner of the HD race's view (DeadRally's,
//! docs/design/2026-12-31-track-map-design.md): the course as a thin see-through line in its true
//! shape with the finish line across it, and on it the cars as dots in their own colours, the
//! player's larger and ringed in white, wrecks as crosses. It is laid over the picture, so it
//! stands still while the track moves under it.

use super::super::RAMPS;
use super::super::driving::Car;
use super::effects::edge;
use super::moment::{Between, Piece};
use super::picture::Picture;
use super::shapes::{ACROSS, DOWN, Spot, inside, two};
use super::{HEIGHT, Hd, SCALE};
use crate::layer::Pixel;

/// The most columns and rows the course gets, and how far it is from the picture's right side and
/// from its foot, where the list of keys is; all in the picture's pixels.
const MOST: [f64; 2] = [224.0, 176.0];
const BESIDE: usize = 36;
const BELOW: usize = 48;
/// One of the picture's pixels on the screen, in the measure of [`super::shapes`].
const WIDE: f32 = ACROSS / SCALE as f32;
const HIGH: f32 = DOWN / SCALE as f32;
/// Half the line's width, the dark round it, and how much each hides of what is under it.
const LINE: f32 = 8.0;
const DARK: f32 = 13.0;
const LINE_HIDES: f32 = 0.8;
const DARK_HIDES: f32 = 0.6;
/// The finish line: half its length, across the course, and half its width.
const FINISH: (f32, f32) = (30.0, 8.0);
/// A car's dot and the player's; the white ring round that one; and the black round either.
const DOT: f32 = 24.0;
const OWN: f32 = 28.0;
const RING: f32 = 11.0;
/// And the red one round a car the race's rules are about to put out, while it flashes.
const ALARM: f32 = 22.0;
const BLACK_RIM: f32 = 7.0;
/// A wreck's cross: half the length and half the width of its two bars.
const CROSS: (f32, f32) = (28.0, 7.0);
/// The race's black and white, and which of a car's ten entries its dot has: its colour a little
/// lighter, so that a dark one shows too.
const BLACK: u8 = 4;
const WHITE: u8 = 14;
const RED: u8 = 76;
const LIGHTER: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct TrackMap {
    /// The columns and rows from its course's top left that its picture has beyond the course.
    out: usize,
    /// Its picture's width, and that: the light and how much it hides of what is under it.
    width: usize,
    pixels: Vec<Pixel>,
    /// A place on the track in the original's pixels to one from the picture's top left.
    corner: [f64; 2],
    scale: f64,
}

/// How far `at` is from the line between `a` and `b`.
fn from_line(at: Spot, a: Spot, b: Spot) -> f32 {
    let (along, off) = ((b.0 - a.0, b.1 - a.1), (at.0 - a.0, at.1 - a.1));
    let length = along.0 * along.0 + along.1 * along.1;
    let part = (off.0 * along.0 + off.1 * along.1) / length.max(1e-6);
    let part = part.clamp(0.0, 1.0);
    let (x, y) = (off.0 - along.0 * part, off.1 - along.1 * part);
    (x * x + y * y).sqrt()
}

impl TrackMap {
    /// The map of the `course`, the way round the track in the original's pixels, with the finish
    /// line at its place number `finish`.
    fn new(course: &[[f64; 2]], finish: Option<usize>) -> TrackMap {
        let least = |axis: usize| course.iter().map(|at| at[axis]).fold(f64::MAX, f64::min);
        let most = |axis: usize| course.iter().map(|at| at[axis]).fold(f64::MIN, f64::max);
        let corner = [least(0), least(1)];
        let size = [most(0) - corner[0], most(1) - corner[1]].map(|size| size.max(1.0));
        let scale = (MOST[0] / size[0]).min(MOST[1] / size[1]);
        let out = ((LINE + DARK).max(FINISH.0 + DARK) / WIDE) as usize + 1;
        let [width, height] = size.map(|size| (size * scale).round() as usize + 2 * out);
        let mut map = TrackMap {
            out,
            width,
            pixels: Vec::new(),
            corner,
            scale,
        };
        let spots: Vec<Spot> = course.iter().map(|at| on_screen(map.place(*at))).collect();
        // How far each pixel is from the nearest line, each less its half width.
        let mut far = vec![f32::MAX; width * height];
        let mut draw = |a: Spot, b: Spot, half: f32| {
            let reach = half + DARK + HIGH;
            let first = |a: f32, b: f32, one: f32| ((a.min(b) - reach) / one).max(0.0) as usize;
            let last = |a: f32, b: f32, one: f32| ((a.max(b) + reach) / one).max(0.0) as usize;
            for y in first(a.1, b.1, HIGH)..last(a.1, b.1, HIGH).min(height) {
                for x in first(a.0, b.0, WIDE)..last(a.0, b.0, WIDE).min(width) {
                    let pixel = &mut far[y * width + x];
                    *pixel = pixel.min(from_line(middle(x, y), a, b) - half);
                }
            }
        };
        for (&a, &b) in spots.iter().zip(spots.iter().cycle().skip(1)) {
            draw(a, b, LINE);
        }
        if let Some(at) = finish {
            let count = spots.len();
            let (before, after) = (spots[(at + count - 1) % count], spots[(at + 1) % count]);
            let (x, y) = (after.0 - before.0, after.1 - before.1);
            let by = FINISH.0 / (x * x + y * y).sqrt().max(1e-6);
            let (across, middle) = ((-y * by, x * by), spots[at]);
            draw(
                (middle.0 - across.0, middle.1 - across.1),
                (middle.0 + across.0, middle.1 + across.1),
                FINISH.1,
            );
        }
        map.pixels = far.iter().map(|&far| line_pixel(far)).collect();
        map
    }

    /// Where a place on the track is, from its picture's top left.
    fn place(&self, at: [f64; 2]) -> (f64, f64) {
        let place = |axis: usize| (at[axis] - self.corner[axis]) * self.scale + self.out as f64;
        (place(0), place(1))
    }
}

/// A place in the picture's pixels on the screen, and the middle of a pixel there.
fn on_screen((x, y): (f64, f64)) -> Spot {
    (x as f32 * WIDE, y as f32 * HIGH)
}

fn middle(x: usize, y: usize) -> Spot {
    ((x as f32 + 0.5) * WIDE, (y as f32 + 0.5) * HIGH)
}

/// The course's pixel so `far` from its line's edge: white over the dark round it.
fn line_pixel(far: f32) -> Pixel {
    let line = inside(far) * LINE_HIDES;
    let dark = (1.0 - far.max(0.0) / DARK).max(0.0) * DARK_HIDES;
    let of = |part: f32| (part * 255.0 + 0.5) as u8;
    let hides = of(1.0 - (1.0 - line) * (1.0 - dark));
    let entry = if line > 0.0 { WHITE } else { BLACK };
    if entry == BLACK {
        [entry, hides, hides]
    } else {
        [entry, of(line), hides]
    }
}

/// How a car is on the map: a dot, one with a red ring, a cross, or not at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::race) enum OnMap {
    Drives,
    InDanger,
    Wreck,
    Out,
}

/// What a car on the map looks like: its colour and its ring's, and how wide that is.
#[derive(Clone, Copy, Debug)]
struct Mark {
    entry: u8,
    ring: f32,
    rim: u8,
    wreck: bool,
}

impl Mark {
    /// How far a place `x` and `y` from its middle is from its edge, less than 0 inside.
    fn edge(self, (x, y): Spot) -> f32 {
        if self.wreck {
            let bar = |along: f32, off: f32| (along.abs() - CROSS.0).max(off.abs() - CROSS.1);
            const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;
            let (down, up) = ((x + y) * HALF, (x - y) * HALF);
            bar(down, up).min(bar(up, down))
        } else {
            (x * x + y * y).sqrt() - if self.ring > 0.0 { OWN } else { DOT }
        }
    }
}

impl Picture {
    /// The map's course with its picture's top left at (`left`, `top`).
    fn lay_course(&mut self, map: &TrackMap, (left, top): (usize, usize)) {
        for (y, line) in (top..).zip(map.pixels.chunks(map.width)) {
            // What is empty costs nothing.
            let mut x = 0;
            while let Some(gap) = line[x..].iter().position(|pixel| pixel[2] != 0) {
                x += gap;
                let run = line[x..].iter().take_while(|pixel| pixel[2] != 0);
                let from = left + x;
                let run = &line[x..x + run.count()];
                self.layer.change(y, from..from + run.len(), |at, over| {
                    for (over, &[entry, light, hides]) in over.iter_mut().zip(&run[at - from..]) {
                        *over = edge(*over, [entry, light, hides]);
                    }
                });
                x += run.len();
            }
        }
    }

    /// `mark` with its middle at `at` of the picture's pixels.
    fn lay_mark(&mut self, mark: Mark, at: (f64, f64)) {
        let around = |at: f64, one: f32| {
            let reach = f64::from((CROSS.0.max(OWN) + ALARM + BLACK_RIM) / one) + 1.0;
            (at - reach).max(0.0) as usize..(at + reach) as usize
        };
        let at_middle = on_screen(at);
        for y in around(at.1, HIGH) {
            for x in around(at.0, WIDE) {
                let pixel = middle(x, y);
                let far = mark.edge((pixel.0 - at_middle.0, pixel.1 - at_middle.1));
                let there = inside(far - mark.ring - BLACK_RIM);
                if there <= 0.0 || x >= self.width {
                    continue;
                }
                if there < 1.0 {
                    let by = (there * 255.0) as u8;
                    self.layer.change(y, x..x + 1, |_, over| {
                        over[0] = edge(over[0], [BLACK, by, by]);
                    });
                    continue;
                }
                let own = inside(far);
                let (index, over) = if mark.ring > 0.0 && own <= 0.0 {
                    two(BLACK, mark.rim, inside(far - mark.ring))
                } else if mark.ring > 0.0 {
                    two(mark.rim, mark.entry, own)
                } else {
                    two(BLACK, mark.entry, own)
                };
                self.pixels[y * self.width + x] = index;
                self.layer.replace((x, y), &[over]);
            }
        }
    }
}

impl Hd {
    /// Takes the way round the track, in the original's pixels, and which place of it is on the
    /// finish line.
    pub(in crate::race) fn set_course(&mut self, course: &[[f64; 2]], finish: Option<usize>) {
        self.track_map = Some(TrackMap::new(course, finish));
        self.course = course.iter().map(|at| at.map(|at| at as f32)).collect();
    }

    /// Whether the map shows; none where the race has none.
    pub(in crate::race) fn map(&self) -> Option<bool> {
        self.track_map.as_ref().map(|_| self.map_on)
    }

    /// The map shows from now on when `on`, or not, at once: also where the race stands.
    pub(in crate::race) fn set_map(&mut self, on: bool) {
        if self.map_on != on {
            self.map_on = on;
            self.paint_again();
        }
    }

    /// The map for the race's next frame, the car in place `danger` with a red ring.
    pub(in crate::race) fn cars_on_map(&mut self, cars: &[Car], danger: Option<usize>) {
        let looks = cars.iter().enumerate().map(|(slot, car)| match car {
            car if !car.shows() => OnMap::Out,
            car if car.handling.damage <= 0 => OnMap::Wreck,
            _ if danger == Some(slot) => OnMap::InDanger,
            _ => OnMap::Drives,
        });
        self.next.pieces.push(Piece::Map(looks.collect()));
    }

    /// It, with the cars where they are at this moment: the wrecks under the others, a practice's
    /// ghost among those, and the player's over all.
    pub(super) fn show_map(&mut self, looks: &[OnMap], between: &Between) {
        let Some(map) = self.track_map.as_ref().filter(|_| self.map_on) else {
            return;
        };
        let height = map.pixels.len() / map.width;
        let corner = (
            self.width + map.out - BESIDE - map.width,
            HEIGHT + map.out - BELOW - height,
        );
        self.picture.lay_course(map, corner);
        let player = between.shown.view.player;
        let mark = |slot: usize| Mark {
            entry: (RAMPS[slot % RAMPS.len()] + LIGHTER) as u8,
            ring: match looks.get(slot) {
                Some(OnMap::InDanger) => ALARM,
                _ if slot == player => RING,
                _ => 0.0,
            },
            rim: match looks.get(slot) {
                Some(OnMap::InDanger) => RED,
                _ => WHITE,
            },
            wreck: looks.get(slot) == Some(&OnMap::Wreck),
        };
        let cars = between.cars.iter().enumerate();
        let cars = cars.filter(|(slot, _)| looks.get(*slot) != Some(&OnMap::Out));
        let mut marks: Vec<_> = cars.map(|(slot, car)| (mark(slot), car)).collect();
        // The ghost has the second driver's entries.
        marks.extend(between.ghost.iter().map(|ghost| (mark(1), ghost)));
        marks.sort_by_key(|(mark, _)| (mark.ring > 0.0, !mark.wreck));
        for (mark, car) in marks {
            let (x, y) = map.place([car.x, car.y]);
            let at = (x + corner.0 as f64, y + corner.1 as f64);
            self.picture.lay_mark(mark, at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{all_of, car, hd};
    use super::*;

    /// A course twice as wide as high round a track of 400x300, its first place on the finish line.
    const COURSE: [[f64; 2]; 4] = [
        [100.0, 100.0],
        [300.0, 100.0],
        [300.0, 200.0],
        [100.0, 200.0],
    ];

    /// A race with cars at `places` of it, the first the player's, and `wrecks` among them.
    fn race(places: &[(f32, f32)], wrecks: &[usize]) -> Hd {
        let mut hd = hd(384);
        all_of(&mut hd, 99);
        hd.set_course(&COURSE, Some(0));
        hd.set_map(true);
        let mut cars: Vec<Car> = places.iter().map(|&at| car(at, 0.0)).collect();
        for &wreck in wrecks {
            cars[wreck].handling.damage = 0;
        }
        hd.move_view((&cars, 0), [0.0; 2], 0, 64);
        hd.cars_on_map(&cars, None);
        hd.show(None);
        hd
    }

    /// The pixel of the picture that shows this place of the track on the map.
    fn at(x: f64, y: f64) -> (u16, u16) {
        let scale = MOST[0] / 200.0;
        let (right, foot) = ((1536 - BESIDE) as f64, (HEIGHT - BELOW) as f64);
        let place = (right - (300.0 - x) * scale, foot - (200.0 - y) * scale);
        (place.0 as u16, place.1 as u16)
    }

    /// The map tells the truth: the course in its shape, and each car in its colour where it is on
    /// it, the player's ringed in white and over the others. Between them the track shows as it is.
    #[test]
    fn the_cars_are_on_the_course_where_they_are_on_the_track() {
        let hd = race(&[(100.0, 200.0), (300.0, 100.0), (103.0, 200.0)], &[]);
        let entry = |place| hd.picture.pixel(place).0;
        let own = |slot: usize| (RAMPS[slot] + LIGHTER) as u8;
        assert_eq!(entry(at(100.0, 200.0)), own(0));
        assert_eq!(entry(at(300.0, 100.0)), own(1));
        let (x, y) = at(100.0, 200.0);
        assert_eq!((entry((x - 7, y)), entry((x + 6, y))), (WHITE, WHITE));
        for (x, y) in [
            (200.0, 100.0),
            (300.0, 150.0),
            (200.0, 200.0),
            (100.0, 150.0),
        ] {
            let (under, [entry, light, hides]) = hd.picture.pixel(at(x, y));
            assert_eq!((under, entry), (99, WHITE), "({x}, {y})");
            assert!(light > 180 && light < hides && hides < 255, "see-through");
        }
        for (x, y) in [(200.0, 150.0), (120.0, 120.0), (280.0, 180.0)] {
            assert_eq!(hd.picture.pixel(at(x, y)), (99, [0; 3]), "({x}, {y})");
        }
    }

    /// A wreck is no car to look out for: a cross, not a dot; and a car beside it lies over it.
    #[test]
    fn a_wreck_is_a_cross() {
        let hd = race(&[(100.0, 200.0), (300.0, 150.0), (300.0, 100.0)], &[1]);
        let own = |slot: usize| (RAMPS[slot] + LIGHTER) as u8;
        let beside = |(x, y): (u16, u16), slot| {
            let there = |x, y| hd.picture.pixel((x, y)).0 == own(slot);
            (there(x, y), there(x + 3, y), there(x + 3, y + 2))
        };
        assert_eq!(beside(at(300.0, 150.0), 1), (true, false, true));
        assert_eq!(beside(at(300.0, 100.0), 2), (true, true, true));
    }

    /// Switched off it is gone at once, and on it is back, also while the race stands.
    #[test]
    fn it_comes_and_goes_at_once() {
        let mut hd = race(&[(100.0, 200.0)], &[]);
        hd.stop();
        let with = hd.picture.clone();
        hd.set_map(false);
        // Left of the view is the status bar, which this race has not.
        assert!(hd.picture.pixels.iter().all(|at| [0, 99].contains(at)));
        assert!(hd.picture.layer.hides().iter().all(|&hides| hides == 0));
        hd.set_map(true);
        assert!(hd.picture == with);
    }
}
