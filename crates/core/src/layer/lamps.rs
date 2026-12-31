//! The lights on a picture in the dark ([`super::lights`]): where each is and how strong, from which
//! the light on a row of the picture's cells is worked out as it is needed.

use std::ops::Range;

use super::sky::{CELL, WHOLE};

/// A place in the picture, and a way in it: (1, 0) is right, (0, 1) down.
pub(crate) type Point = (f32, f32);

/// How much higher than wide the picture's pixels show: 6 to 5. Shapes are round on the screen, so
/// lengths are in the width of a pixel.
pub(crate) const TALL: f32 = 1.2;

/// Red, green and blue: 1 shows what is there as by day.
pub(crate) type Light = [f32; 3];

/// The most light there is anywhere.
const MOST: f32 = 1.9;
/// How many rays a headlight has, how wide they spread to each side for a step ahead, and how far
/// behind the lamps they come together, in pixels.
pub(crate) const RAYS: usize = 33;
pub(crate) const SPREAD: f32 = 0.8;
pub(crate) const BEHIND: f32 = 46.0;
/// How far a wall is lit where a ray meets it.
const INTO: (f32, f32) = (14.0, 78.0);
/// How far each of a car's lamps is from the middle, how much further its light is for a step ahead,
/// and how wide that is to each side, and how much wider.
const ASIDE: (f32, f32) = (20.0, 0.08);
const WIDE: (f32, f32) = (24.0, 0.36);
/// How far behind the lamps it begins.
const BACK: f32 = 8.0;

/// From 0 at `from` to 1 at `to` without a corner.
#[inline]
pub(crate) fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// The whole part of a number of 0 to 255, by way of one so large that it has no other: a plain
/// conversion looks at each for what is no number, and the compiler does not do many at once.
#[inline]
pub(super) fn whole(of: f32) -> u8 {
    const LARGE: f32 = 8_388_608.0;
    let near = of + LARGE;
    let less = u32::from(near - LARGE > of);
    near.to_bits().wrapping_sub(less) as u8
}

/// A light, and the rows of the cells' corners there may be some of it on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lamp {
    rows: Range<usize>,
    colour: Light,
    shape: Shape,
}

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    /// All round a place, up to so far from there.
    Round { at: Point, far: f32 },
    /// A car's two headlights from between them that way, so far ahead, and how far each of the
    /// rays goes before a wall stops it.
    Beam {
        at: Point,
        way: Point,
        far: f32,
        rays: [f32; RAYS],
    },
}

/// What a row of corners is worked out with: for each column how much light there is, and for a
/// headlight how far ahead it is and between which rays.
#[derive(Clone, Debug, Default)]
pub(super) struct Row {
    much: Vec<f32>,
    ahead: Vec<f32>,
    ray: Vec<f32>,
}

/// The corners from `from` to `to` in the picture, of `count` in a row of them that begins `off`
/// before it.
fn corners(from: f32, to: f32, off: f32, count: usize) -> Range<usize> {
    let at = |place: f32| (place + off) * (1.0 / CELL as f32);
    let first = at(from).clamp(0.0, count as f32) as usize;
    first..(at(to).clamp(-1.0, count as f32 - 1.0) + 1.0) as usize
}

impl Lamp {
    /// A light all round `at` that ends `far` from there, on corners of which `down` rows begin
    /// `off` above the picture.
    pub(super) fn round(at: Point, far: f32, light: Light, (off, down): (usize, usize)) -> Lamp {
        Lamp {
            rows: corners(at.1 - far / TALL, at.1 + far / TALL, off as f32, down),
            colour: light.map(|part| part.min(MOST) * WHOLE),
            shape: Shape::Round { at, far },
        }
    }

    /// A car's two headlights from `at` between them the way `way`, `far` ahead but for where the
    /// `rays` end; the same.
    pub(super) fn beam(
        (at, way, far): (Point, Point, f32),
        rays: [f32; RAYS],
        light: Light,
        (off, down): (usize, usize),
    ) -> Lamp {
        let edge = (ASIDE.0 + WIDE.0, ASIDE.1 + WIDE.1);
        let ends = [-1.0, 1.0].map(|side: f32| {
            let aside = (edge.0 + edge.1 * far) * side;
            at.1 + (way.1 * far + way.0 * aside) / TALL
        });
        let start = (edge.0 / TALL, at.1 - way.1 * BACK / TALL);
        let top = ends[0].min(ends[1]).min(start.1 - start.0);
        let foot = ends[0].max(ends[1]).max(start.1 + start.0);
        Lamp {
            rows: corners(top, foot, off as f32, down),
            colour: light.map(|part| part.min(MOST) * WHOLE),
            shape: Shape::Beam { at, way, far, rays },
        }
    }

    /// Adds what it has on the corners' row `row`, whose light so far is `cells`; the first corner is
    /// so far `off` left of the picture and above it.
    pub(super) fn add(
        &self,
        row: usize,
        off: (usize, usize),
        cells: &mut [[u8; 4]],
        with: &mut Row,
    ) {
        /// The part of a light that is not seen.
        const LEAST: f32 = 1.0 / 128.0;
        if !self.rows.contains(&row) {
            return;
        }
        let off = (off.0 as f32, off.1 as f32);
        let y = (row * CELL) as f32 - off.1;
        let (from, to) = match &self.shape {
            Shape::Round { at, far } => {
                let dy = (y - at.1) * TALL;
                let side = (far * far - dy * dy).max(0.0).sqrt();
                (at.0 - side, at.0 + side)
            }
            Shape::Beam { at, way, far, .. } => beam_across(*at, *way, *far, y),
        };
        let within = corners(from, to, off.0, cells.len());
        if within.is_empty() {
            return;
        }
        with.much.clear();
        let columns = within.start as i32..within.end as i32;
        with.much
            .extend(columns.map(|column| (column * CELL as i32) as f32 - off.0));
        match &self.shape {
            Shape::Round { at, far } => {
                let (whole, dy) = (1.0 / (far * far), (y - at.1) * TALL);
                for much in &mut with.much {
                    let dx = *much - at.0;
                    let left = (1.0 - (dx * dx + dy * dy) * whole).max(0.0);
                    *much = left * left;
                }
            }
            Shape::Beam { at, way, far, rays } => {
                beam_row(with, (*at, *way, *far), rays, y);
            }
        }
        let [r, g, b] = self.colour;
        let colour = [r, g, b, 0.0];
        for (cell, &much) in cells[within].iter_mut().zip(&with.much) {
            if much < LEAST {
                continue;
            }
            for (cell, part) in cell.iter_mut().zip(colour) {
                // The more there is, the less another light adds: in a fight a car keeps its
                // colour.
                let there = f32::from(*cell);
                let left = 1.0 - there * (1.0 / (MOST * WHOLE));
                *cell = whole(there + part * much * left.max(0.0));
            }
        }
    }
}

/// From where to where a headlight's light is on the picture's row `y`: on a row how far ahead and
/// how far aside a place is changes evenly.
fn beam_across(at: Point, way: Point, far: f32, y: f32) -> (f32, f32) {
    let edge = (ASIDE.0 + WIDE.0, ASIDE.1 + WIDE.1);
    let dy = (y - at.1) * TALL;
    let (ahead, side) = (dy * way.1, dy * way.0);
    let (mut from, mut to) = (-far * 1.5, far * 1.5);
    for (inside, more) in [
        (ahead + BACK, way.0),
        (far - ahead, -way.0),
        (edge.0 + edge.1 * ahead - side, edge.1 * way.0 + way.1),
        (edge.0 + edge.1 * ahead + side, edge.1 * way.0 - way.1),
    ] {
        if more.abs() < 1e-6 {
            if inside <= 0.0 {
                to = from;
            }
        } else if more > 0.0 {
            from = from.max(-inside / more);
        } else {
            to = to.min(-inside / more);
        }
    }
    (at.0 + from, at.0 + to)
}

/// How much of a headlight there is on row `y` at each of the places in `with.much`, in their
/// place. In three steps, as the compiler does many places at once but for the rays.
fn beam_row(with: &mut Row, (at, way, far): (Point, Point, f32), rays: &[f32; RAYS], y: f32) {
    let Row { much, ahead, ray } = with;
    ahead.resize(much.len(), 0.0);
    ray.resize(much.len(), 0.0);
    let dy = (y - at.1) * TALL;
    for ((much, on), ray) in much.iter_mut().zip(&mut *ahead).zip(&mut *ray) {
        let dx = *much - at.0;
        let ahead = dx * way.0 + dy * way.1;
        let side = dy * way.0 - dx * way.1;
        let narrow = 1.0 / (WIDE.0 + WIDE.1 * ahead.max(0.0));
        let lamp = |middle: f32| {
            let off = (side - middle) * narrow;
            let there = (1.0 - off * off).max(0.0);
            there * there
        };
        let aside = ASIDE.0 + ASIDE.1 * ahead;
        *much = lamp(aside) + lamp(-aside);
        *on = ahead;
        // Between two rays.
        let between = (side / ((ahead + BEHIND) * SPREAD) + 1.0) * ((RAYS - 1) as f32 / 2.0);
        *ray = between.clamp(0.0, RAYS as f32 - 1.01);
    }
    for (ray, &much) in ray.iter_mut().zip(&*much) {
        if much > 0.0 {
            let first = *ray as usize;
            *ray = rays[first] + (rays[first + 1] - rays[first]) * (*ray - first as f32);
        }
    }
    for ((much, &ahead), &reach) in much.iter_mut().zip(&*ahead).zip(&*ray) {
        let left = (1.0 - ahead / far).max(0.0);
        *much = *much
            * left
            * (0.3 + 0.7 * left)
            * smooth(-BACK, 26.0, ahead)
            * smooth(reach + INTO.1, reach + INTO.0, ahead);
    }
}
