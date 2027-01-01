//! When the HD race's track and the pictures stuck on its buildings are made ([`super::painter`]).
//! All at once would take most of a race's load, so the load makes only what the first view shows.
//! The rest comes a little in each tick, what is nearest to the view first: the cars stand for five
//! seconds, while the view tilts up and the lights are red, or for three when the player cuts that
//! short, and what is left then goes on as they drive. What is shown or painted on before its turn
//! is made then: every square is made once, and is the same whenever that is.

use std::ops::RangeInclusive;

use deadrally_gamedata::image::{Image, Palette};
use deadrally_gamedata::race::SceneTexture;

use super::cutout::Cutout;
use super::moment::Between;
use super::painter::Painter;
use super::picture::Picture;
use super::{HEIGHT, Hd, SCALE, Still};
use crate::share::Helping;
use crate::sharp::{Original, Source};

/// A square's side, in the original's pixels.
const SQUARE: usize = 32;
/// How much a tick makes, while there is any left, in pixels of the original's that take time: less
/// than a millisecond's work for a fast computer, and all of any track in 330 ticks.
const A_TICK: usize = 2000;
/// How far from the view, in squares, the track may show soon: a car takes a second or so there
/// from the start.
const SOON: usize = 4;
/// How many ticks' shares one makes while a view in 3D waits for the whole track.
const WANTED: usize = 3;

/// A square of a picture, in the original's pixels.
#[derive(Clone, Copy, Debug)]
struct Square {
    at: (usize, usize),
    size: (usize, usize),
}

impl Square {
    /// How long it took to make, `slow` of its pixels not of one colour with those round them: as
    /// many of those, eight times as long as the others.
    fn took(self, slow: usize) -> usize {
        slow + self.size.0 * self.size.1 / 8
    }
}

/// A picture not all of whose squares are made.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sketch {
    original: Original,
    width: usize,
    height: usize,
    /// Which are, row for row, and the first that may not be.
    made: Vec<bool>,
    next: usize,
}

impl Sketch {
    fn new(source: Source) -> Sketch {
        let (across, down) = (
            source.width.div_ceil(SQUARE),
            source.height.div_ceil(SQUARE),
        );
        Sketch {
            original: Original::of(source),
            width: source.width,
            height: source.height,
            made: vec![false; across * down],
            next: 0,
        }
    }

    /// Whether it is all made.
    fn is_made(&mut self) -> bool {
        while self.made.get(self.next) == Some(&true) {
            self.next += 1;
        }
        self.next == self.made.len()
    }

    /// The square not made that is the fewest squares off the columns `across` and the rows `down`,
    /// and how many that is.
    fn nearest(
        &self,
        across: &RangeInclusive<usize>,
        down: &RangeInclusive<usize>,
    ) -> Option<(usize, usize)> {
        let off = |at: usize, of: &RangeInclusive<usize>| {
            of.start().saturating_sub(at) + at.saturating_sub(*of.end())
        };
        let in_a_row = self.width.div_ceil(SQUARE);
        let left = (0..self.made.len()).filter(|&which| !self.made[which]);
        left.map(|which| {
            let (column, row) = (which % in_a_row, which / in_a_row);
            (off(column, across).max(off(row, down)), which)
        })
        .min()
    }

    /// Square `which` is about to be made, if it is not: where in the picture it is, and how large.
    fn begin(&mut self, which: usize) -> Option<Square> {
        if std::mem::replace(&mut self.made[which], true) {
            return None;
        }
        let across = self.width.div_ceil(SQUARE);
        let (x, y) = (which % across * SQUARE, which / across * SQUARE);
        let size = (SQUARE.min(self.width - x), SQUARE.min(self.height - y));
        Some(Square { at: (x, y), size })
    }

    /// The squares that have a pixel of the enlarged picture from (`x`, `y`) on, so many `across`
    /// and `down`.
    fn squares(
        &self,
        (x, y): (usize, usize),
        (across, down): (usize, usize),
    ) -> impl Iterator<Item = usize> + use<> {
        const SIDE: usize = SQUARE * SCALE;
        let in_a_row = self.width.div_ceil(SQUARE);
        let columns = x / SIDE..(x + across).div_ceil(SIDE).min(in_a_row);
        let rows = y / SIDE..(y + down).div_ceil(SIDE).min(self.height.div_ceil(SQUARE));
        rows.flat_map(move |row| columns.clone().map(move |column| row * in_a_row + column))
    }
}

/// A picture stuck on a building.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum StuckOn {
    Made(Box<Cutout>),
    Sketched(Box<(Sketch, CutoutSketch)>),
}

/// A picture with clear pixels so far.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CutoutSketch {
    cutout: Cutout,
    /// How much each pixel of the row of squares hides that is being made.
    hides: Vec<u8>,
}

impl StuckOn {
    pub(super) fn new(source: Source) -> StuckOn {
        let (width, height) = (source.width * SCALE, source.height * SCALE);
        let cutout = CutoutSketch {
            cutout: Cutout::new(Picture::new(width, height)),
            hides: vec![0; width * SQUARE * SCALE],
        };
        StuckOn::Sketched(Box::new((Sketch::new(source), cutout)))
    }

    fn is_made(&self) -> bool {
        matches!(self, StuckOn::Made(_))
    }

    /// Squares of it made that take at least so long, or all; how long they took.
    fn make(&mut self, painter: &Painter, at_least: usize) -> usize {
        let StuckOn::Sketched(all) = self else {
            return 0;
        };
        let (sketch, CutoutSketch { cutout, hides }) = all.as_mut();
        let mut count = 0;
        while !sketch.is_made() && count < at_least {
            let Some(square) = sketch.begin(sketch.next) else {
                break;
            };
            let Square { at, size } = square;
            let to = (&mut cutout.picture, &mut **hides);
            count += square.took(painter.paint_stuck_on(&sketch.original, at, size, to));
            if (at.0 + size.0) * SCALE == cutout.picture.width {
                cutout.add_rows(&hides[..cutout.picture.width * size.1 * SCALE]);
            }
        }
        if sketch.is_made() {
            let cutout = std::mem::replace(cutout, Cutout::new(Picture::new(1, 0)));
            *self = StuckOn::Made(Box::new(cutout));
        }
        count
    }
}

/// What is left to be made.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Making {
    painter: Painter,
    track: Sketch,
}

impl Making {
    pub(super) fn new(palette: &Palette, track: &Image, still: &Still) -> Making {
        Making {
            painter: Painter::new(palette, track, still),
            track: Sketch::new(Source {
                pixels: &track.pixels,
                width: track.width as usize,
                height: track.height as usize,
                clear: false,
            }),
        }
    }

    /// The part of the track from (`x`, `y`) on, so many pixels `across` and `down`.
    pub(super) fn make_track(
        &mut self,
        ground: &mut Picture,
        ((x, y), size): ((usize, usize), (usize, usize)),
        helpers: &Helping,
    ) {
        let squares = self.track.squares((x, y), size);
        let squares = squares
            .filter_map(|which| self.track.begin(which))
            .collect();
        self.make_squares(ground, squares, helpers);
    }

    /// These `squares` of the track; how long they took.
    fn make_squares(&self, ground: &mut Picture, squares: Vec<Square>, helpers: &Helping) -> usize {
        let blank = |square| (square, Vec::new(), 0);
        let mut made: Vec<(Square, Vec<u8>, usize)> = squares.into_iter().map(blank).collect();
        helpers.each(made.iter_mut(), |(square, pixels, took)| {
            let original = &self.track.original;
            let slow = self
                .painter
                .paint_track(original, square.at, square.size, pixels);
            *took = square.took(slow);
        });
        for (Square { at, size }, pixels, _) in &made {
            let rows = pixels.chunks(size.0 * SCALE);
            for (y, row) in (at.1 * SCALE..).zip(rows) {
                let first = y * ground.width + at.0 * SCALE;
                ground.pixels[first..first + row.len()].copy_from_slice(row);
            }
        }
        made.iter().map(|(.., took)| took).sum()
    }
}

/// The scene's `pictures` from its `pixels`: each that is not the same as one before it, and which
/// of those each is.
pub(super) fn stuck_on(
    pictures: &[SceneTexture],
    pixels: &[u8],
) -> (Vec<StuckOn>, Vec<Option<usize>>) {
    let (mut different, mut known) = (Vec::new(), Vec::new());
    let mut which = Vec::new();
    for picture in pictures {
        let size = |side: i32| usize::try_from(side).unwrap_or(0);
        let (width, height) = (size(picture.width), size(picture.height));
        let place = (size(picture.offset), width, height);
        let pixels = pixels.get(place.0..place.0 + width * height);
        let Some(pixels) = pixels.filter(|pixels| !pixels.is_empty()) else {
            which.push(None);
            continue;
        };
        let same = known.iter().position(|other| *other == place);
        which.push(Some(same.unwrap_or(known.len())));
        if same.is_none() {
            known.push(place);
            different.push(StuckOn::new(Source {
                pixels,
                width,
                height,
                clear: true,
            }));
        }
    }
    (different, which)
}

impl Hd {
    /// What the race's first frame shows made, while the race loads.
    pub(in crate::race) fn make_first(&mut self) {
        let next = std::mem::take(&mut self.next);
        self.paint_moment(&Between::new(&next, &next, 0.0), 0.0);
        self.next = next;
    }

    /// All of the track made, for a race that starts with a view that sees far.
    pub(in crate::race) fn make_all(&mut self) {
        while self.make_far() {}
    }

    /// A larger share a tick of all of the track while a view in 3D waits for it; whether it does.
    pub(super) fn make_wanted(&mut self) -> bool {
        self.world_waits() && (0..WANTED).all(|_| self.make_far())
    }

    /// A tick's share of the pictures on the track made, and of the track round the view, as far as
    /// it may show soon; whether there was any left.
    pub(super) fn make_near(&mut self) -> bool {
        self.make_share(SOON)
    }

    /// The same of all of the track.
    pub(super) fn make_far(&mut self) -> bool {
        self.make_share(usize::MAX)
    }

    fn make_share(&mut self, squares: usize) -> bool {
        const SIDE: usize = SQUARE * SCALE;
        let Some(making) = &mut self.making else {
            return false;
        };
        let (hands, mut count) = (self.helpers.hands(), 0);
        // The pictures first: one of them that comes into view is made whole.
        let mut left = self
            .stuck_on
            .iter_mut()
            .filter(|picture| !picture.is_made());
        while count < A_TICK {
            let share = (A_TICK - count).div_ceil(hands);
            let some = left.by_ref().take(hands).map(|picture| (picture, 0));
            let mut some: Vec<(&mut StuckOn, usize)> = some.collect();
            if some.is_empty() {
                break;
            }
            self.helpers.each(some.iter_mut(), |(picture, took)| {
                *took = picture.make(&making.painter, share);
            });
            count += some.iter().map(|(_, took)| took).sum::<usize>();
        }
        // Then what is nearest to the view.
        let (x, y) = (self.camera.0 as usize, self.camera.1 as usize);
        let across = x / SIDE..=(x + self.width - self.left as usize - 1) / SIDE;
        let down = y / SIDE..=(y + HEIGHT - 1) / SIDE;
        while count < A_TICK {
            let mut some = Vec::new();
            let mut nearest = making.track.nearest(&across, &down);
            if nearest.is_none() {
                self.making = None;
                break;
            }
            while let Some((far, which)) = nearest
                && far <= squares
            {
                some.extend(making.track.begin(which));
                if some.len() == hands {
                    break;
                }
                nearest = making.track.nearest(&across, &down);
            }
            if some.is_empty() {
                break;
            }
            count += making.make_squares(&mut self.ground, some, &self.helpers);
        }
        count > 0
    }

    /// These of the pictures stuck on the scene made, if they are not.
    pub(super) fn make_stuck_on(&mut self, which: &[usize]) {
        if let Some(making) = &self.making {
            let pictures = self.stuck_on.iter_mut().enumerate();
            let pictures = pictures.filter(|(at, _)| which.contains(at));
            self.helpers.each(pictures, |(_, picture)| {
                picture.make(&making.painter, usize::MAX);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::SCALE;
    use super::super::tests::{car, frame, hd, on_track};
    use super::*;
    use crate::share::tests::backwards;

    /// Who cuts the intro short has the lights on green with half of the track still to be made. A
    /// car that drives off any way at full speed must find what comes into its view made by then:
    /// a row of squares made as it shows takes ten ticks' work in one, which is seen as a jerk.
    #[test]
    fn the_track_is_made_before_the_cars_get_there() {
        // The ticks the lights leave for it, but for those of the boards and the slick look.
        const WAIT: usize = 110;
        const SPEED: f32 = 5.0;
        let track = (900, 900);
        let mut waited = on_track(track, 384, false);
        let start = (450.0, 450.0);
        frame(&mut waited, car(start, 0.0), |_| {});
        waited.make_first();
        for _ in 0..WAIT {
            assert!(waited.make_near() || waited.make_far());
        }
        for way in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0), (0.7, 0.7)] {
            let mut hd = waited.clone();
            for tick in 1..=50u8 {
                let _ = hd.make_near() || hd.make_far();
                let Some(making) = &hd.making else {
                    break;
                };
                let made = making.track.made.clone();
                let gone = f32::from(tick) * SPEED;
                let at = (start.0 + way.0 * gone, start.1 + way.1 * gone);
                frame(&mut hd, car(at, 0.0), |_| {});
                hd.show(None);
                let view = (hd.camera.0 as usize, hd.camera.1 as usize);
                let size = (hd.width - hd.left as usize, HEIGHT);
                let track = &hd.making.as_ref().unwrap().track;
                let late = track.squares(view, size).filter(|&which| !made[which]);
                assert_eq!(late.count(), 0, "{way:?} {tick}");
            }
        }
    }

    /// A square of the track is the same whenever it is made: with the view on it, a mine painted
    /// into it, or in its turn. Were it not, the track would change under the cars, or show where
    /// the squares meet. Nor does it matter who makes them.
    #[test]
    fn the_track_is_the_same_however_it_is_made() {
        let mut whole = hd(320);
        let size = (whole.ground.width, whole.ground.height());
        let making = whole.making.as_mut().unwrap();
        // All in one, no squares.
        let of_track = (size.0 / SCALE, size.1 / SCALE);
        let ground = &mut whole.ground.pixels;
        let track = &making.track.original;
        making.painter.paint_track(track, (0, 0), of_track, ground);

        for (helpers, most) in [(Helping::default(), 25..35), (backwards(), 5..35)] {
            let mut hd = hd(320);
            hd.set_helpers(&helpers);
            frame(&mut hd, car((350.0, 40.0), 0.0), |_| {});
            hd.make_first();
            let left = |hd: &Hd| {
                let made = hd.making.as_ref().map(|making| &making.track.made);
                made.map_or(0, |made| made.iter().filter(|made| !**made).count())
            };
            assert!((1..13 * 10).contains(&left(&hd)), "only the view");
            let mut ticks = 0;
            while hd.make_far() {
                ticks += 1;
            }
            assert!(most.contains(&ticks), "a part each tick: {ticks}");
            for (at, (ours, whole)) in hd
                .ground
                .pixels
                .iter()
                .zip(&whole.ground.pixels)
                .enumerate()
            {
                assert_eq!(ours, whole, "({}, {})", at % size.0, at / size.0);
            }
            for y in 0..size.1 {
                assert!(
                    hd.ground
                        .layer
                        .parts(y, 0..size.0)
                        .eq(whole.ground.layer.parts(y, 0..size.0))
                );
            }
        }
    }
}
