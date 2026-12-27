//! The marks tires leave on the HD race's track. The original turns 2x2 of its pixels through a
//! table at each step of a wheel, the next step a pixel further on, so each pixel of a mark is
//! turned about twice. Here a step is the piece of a band as wide from one place of the wheel to
//! the next: each pixel of the band is one step's, which turns it as many times at once. The
//! pixels along the band's sides are turned half as often: so they have no steps, and need no
//! second entry, which would cost time in every frame from then on.

use super::SCALE;
use super::picture::Picture;

/// A place's parts: this many of a pixel of the HD picture. Whole numbers, so that a step ends
/// where the next one starts, and a mark is the same on the track and in a frame.
const PARTS: f32 = 16.0;
/// Half a band's width.
const HALF: f32 = SCALE as f32;
/// How often the original turns a pixel of a mark whose steps are one of its pixels long.
const TIMES: f32 = 2.0;

/// The shortest step that is a piece of a band, in the original's pixels: at a shorter one the
/// wheel spins as good as on the spot, and turns all under it once, as in the original.
const SHORT: f32 = 0.7;
/// How much two steps have to go the same way for the one to go on where the other ends, as the
/// cosine of what is between them.
const ON: f32 = 0.7;

/// A step of a wheel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Step {
    /// The middle of the band where it starts and where it ends, in parts of the HD picture's
    /// pixels on the track.
    start: (i32, i32),
    end: (i32, i32),
    /// The way it goes, of length 1, and the way the band goes where it starts.
    way: (f32, f32),
    from: (f32, f32),
    /// How often the band's pixels are turned.
    times: usize,
}

/// A place's top left, and the width and height from there.
type Area = ((i32, i32), (usize, usize));

impl Step {
    /// The wheel at (`x`, `y`) of the original's track, going on by `step`; `last` its last one, if
    /// it left a mark.
    pub(super) fn new([x, y]: [f32; 2], step: [f32; 2], last: Option<&Step>) -> Step {
        // The middle of the original's 2x2 pixels.
        let parts = |at: f32| ((at + 1.0) * SCALE as f32 * PARTS + 0.5).floor() as i32;
        let long = (step[0] * step[0] + step[1] * step[1]).sqrt();
        let way = if long > 0.0 {
            (step[0] / long, step[1] / long)
        } else {
            (1.0, 0.0)
        };
        let mut new = Step {
            start: (parts(x), parts(y)),
            end: (parts(x + step[0]), parts(y + step[1])),
            way,
            from: way,
            // As dark, however far it is to the next one, and never without a mark: a mine throws a
            // braking car several pixels in one step.
            times: ((TIMES / long.max(SHORT) + 0.5) as usize).max(1),
        };
        if long < SHORT {
            let half = HALF * PARTS;
            let off = ((half * way.0) as i32, (half * way.1) as i32);
            (new.end, new.times) = ((new.start.0 + off.0, new.start.1 + off.1), 1);
            new.start = (new.start.0 - off.0, new.start.1 - off.1);
        } else if let Some(last) = last.filter(|last| last.leads_to(&new)) {
            // Where the wheel turns, a pixel would be both steps' or neither's.
            (new.start, new.from) = (last.end, last.way);
        }
        new
    }

    /// Whether `next` goes on where it ends.
    fn leads_to(&self, next: &Step) -> bool {
        let near = |a: i32, b: i32| a.abs_diff(b) <= 2;
        let same = self.way.0 * next.way.0 + self.way.1 * next.way.1;
        near(self.end.0, next.start.0) && near(self.end.1, next.start.1) && same > ON
    }

    /// What has all of it.
    pub(super) fn area(&self) -> Area {
        let around = |a: i32, b: i32| {
            // Its corners reach further than its side is long.
            let edge = 2 * HALF as i32;
            let first = a.min(b).div_euclid(PARTS as i32) - edge;
            let last = a.max(b).div_euclid(PARTS as i32) + edge;
            (first, (last - first + 1) as usize)
        };
        let (left, width) = around(self.start.0, self.end.0);
        let (top, height) = around(self.start.1, self.end.1);
        ((left, top), (width, height))
    }
}

impl Picture {
    /// `step` on the track in this picture of it, whose top left is at `corner` of the track.
    pub(super) fn stain(&mut self, step: &Step, corner: (i32, i32), table: &[u8; 256]) {
        let ((left, top), (width, height)) = step.area();
        let (left, top) = (left - corner.0, top - corner.1);
        let inside = |at: i32, first: usize, size: usize| {
            usize::try_from(at).unwrap_or(0).clamp(first, size)
        };
        let columns =
            inside(left, self.left, self.width)..inside(left + width as i32, self.left, self.width);
        let rows = inside(top, 0, self.height())..inside(top + height as i32, 0, self.height());
        let along = |(x, y): (f32, f32), way: (f32, f32)| x * way.0 + y * way.1;
        for y in rows {
            for x in columns.clone() {
                // From a place to the pixel's middle.
                let from = |place: (i32, i32)| {
                    let middle = |at: usize, corner: i32| {
                        (at as i32 + corner) * PARTS as i32 + PARTS as i32 / 2
                    };
                    let across = (middle(x, corner.0) - place.0) as f32 / PARTS;
                    let down = (middle(y, corner.1) - place.1) as f32 / PARTS;
                    (across, down)
                };
                let (start, end) = (from(step.start), from(step.end));
                let aside = (end.0 * step.way.1 - end.1 * step.way.0).abs();
                let of_step = along(start, step.from) >= 0.0 && along(end, step.way) < 0.0;
                if !of_step || aside >= HALF + 0.5 {
                    continue;
                }
                let times = if aside <= HALF - 0.5 {
                    step.times
                } else {
                    (step.times + usize::from(aside < HALF)) / 2
                };
                let turned =
                    |entry: u8| (0..times).fold(entry, |entry, _| table[usize::from(entry)]);
                let at = y * self.width + x;
                self.pixels[at] = turned(self.pixels[at]);
                let [entry, light, hides] = self.layer.pixel(x, y);
                if light != 0 {
                    self.layer.put(x, y, [turned(entry), light, hides]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::EMPTY;

    /// A table that turns each entry into the next.
    fn table() -> [u8; 256] {
        std::array::from_fn(|entry| (entry as u8).saturating_add(1))
    }

    /// A track of entry 10 a wheel has gone over from (10, 20) of the original's pixels, `count`
    /// steps of `step`; how many times each pixel is turned.
    fn marked(step: [f32; 2], count: i32) -> Vec<u8> {
        let mut picture = Picture::new(240, 240);
        picture.pixels.fill(10);
        let mut last = None;
        for at in 0..count {
            let at = [10.0 + step[0] * at as f32, 20.0 + step[1] * at as f32];
            let next = Step::new(at, step, last.as_ref());
            picture.stain(&next, (0, 0), &table());
            last = Some(next);
        }
        assert!(picture.layer.is_empty());
        picture.pixels.iter().map(|entry| entry - 10).collect()
    }

    /// A mark is where the original's is, two of its pixels wide, and as dark, whichever way the
    /// car goes, also when its wheels spin.
    #[test]
    fn a_mark_is_as_wide_and_as_dark_as_the_original_s() {
        for step in [
            [1.0, 0.0],
            [0.0, 1.0],
            [0.7, 0.7],
            [0.96, -0.3],
            [0.4, 0.2],
            [0.0, 0.0],
        ] {
            let marked = marked(step, 20);
            let sum: usize = marked.iter().map(|&times| usize::from(times)).sum();
            // The original turns 2x2 pixels a step, here 8x8.
            let as_dark = sum as f32 / (20.0 * 64.0);
            assert!((as_dark - 1.0).abs() < 0.12, "{step:?}: {as_dark}");
        }
        let across = marked([1.0, 0.0], 30);
        let column: Vec<u8> = across[100..].iter().step_by(240).copied().collect();
        // From row 20 to 22, turned twice.
        let expected = |row: usize| if (80..88).contains(&row) { 2 } else { 0 };
        assert!(
            column
                .iter()
                .enumerate()
                .all(|(row, &times)| times == expected(row))
        );
    }

    /// A mine throws a braking car several pixels in one step: the original has a mark there, and
    /// so has this.
    #[test]
    fn a_long_step_leaves_a_mark() {
        assert!(marked([-5.0, 1.0], 1).contains(&1));
    }

    /// Along a mark every place is as dark, and none is left out: were it made of separate steps,
    /// it would be a row of beads.
    #[test]
    fn a_mark_is_the_same_all_along() {
        for step in [[0.8, 0.6], [1.0, 0.25], [0.31, 0.95]] {
            let marked = marked(step, 40);
            let length = (step[0] * step[0] + step[1] * step[1]).sqrt();
            for at in 0..100 {
                for aside in -2..=2 {
                    let (along, aside) = (at as f32 + 4.0, aside as f32);
                    let x = 44.0 + (along * step[0] - aside * step[1]) / length;
                    let y = 84.0 + (along * step[1] + aside * step[0]) / length;
                    assert_eq!(
                        marked[y as usize * 240 + x as usize],
                        2,
                        "{step:?} ({x}, {y})"
                    );
                }
            }
        }
    }

    /// A wheel that turns leaves a band that bends: where one step ends and the next goes another
    /// way, no pixel is left out or turned by both, which would show as a nick.
    #[test]
    fn a_mark_has_no_nicks_where_the_wheel_turns() {
        let mut picture = Picture::new(240, 240);
        let (mut at, mut last) = ([10.0f32, 20.0f32], None);
        for step in 0..45 {
            let turn = f64::from(step / 4) * 0.12;
            let way = [crate::trig::cos(turn) as f32, crate::trig::sin(turn) as f32];
            let next = Step::new(at, way, last.as_ref());
            picture.stain(&next, (0, 0), &table());
            at = [at[0] + way[0], at[1] + way[1]];
            last = Some(next);
        }
        assert!(picture.pixels.iter().all(|&times| times <= 2));
        // Turned once only at the sides: never with a pixel turned twice above and below.
        for place in 240..240 * 239 {
            let [above, here, below] =
                [place - 240, place, place + 240].map(|at| picture.pixels[at]);
            let [left, right] = [place - 1, place + 1].map(|at| picture.pixels[at]);
            let nick = here < 2 && (above, below) == (2, 2) && (left == 2 || right == 2);
            assert!(!nick, "({}, {})", place % 240, place / 240);
        }
    }

    /// The marks on the track and those in the frames of the tick they are made in are the same to
    /// the bit, and none gets into the status bar.
    #[test]
    fn a_mark_is_the_same_in_every_picture_of_the_track() {
        let step = Step::new([30.3, 20.7], [0.9, 0.7], None);
        let mut whole = Picture::new(240, 240);
        whole.stain(&step, (0, 0), &table());
        let mut part = Picture::new(60, 60);
        part.left = 25;
        part.stain(&step, (100, 50), &table());
        for at in 0..60 * 60 {
            let (x, y) = (at % 60, at / 60);
            let of_whole = whole.pixels[(y + 50) * 240 + x + 100];
            let expected = if x < 25 { 0 } else { of_whole };
            assert_eq!(part.pixels[at], expected, "({x}, {y})");
        }
        assert!(part.pixels.iter().any(|&entry| entry > 0));
    }

    /// A mark over a painted line's edge turns both its colours: turned to one, the line would
    /// have steps in the mark.
    #[test]
    fn a_mark_over_an_edge_turns_both_colours() {
        let mut picture = Picture::new(60, 60);
        picture.pixels.fill(10);
        picture.layer.put(22, 24, [90, 100, 100]);
        picture.stain(&Step::new([4.0, 5.0], [1.0, 0.0], None), (0, 0), &table());
        assert_eq!(picture.pixels[24 * 60 + 22], 12);
        assert_eq!(picture.layer.pixel(22, 24), [92, 100, 100]);
        assert_eq!(picture.layer.pixel(23, 24), EMPTY);
    }
}
