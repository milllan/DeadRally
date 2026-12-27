//! An HD picture as it is painted: palette indices, and the true colours over them. Everything
//! opaque goes into the indices and covers the colours that were there, so what is painted
//! later lies over a shadow painted before it.

use std::ops::Range;

use deadrally_gamedata::car_pictures::{LAMP, SHADOW};

use crate::layer::{Layer, Pixel};

/// How much of the ground a car's shadow hides, of 255. By eye: the lines on a light track still
/// show through it, and it still shows on a dark one.
const SHADE: u8 = 153;
/// The entries of a tail lamp, dark and lit, much the same red on every track; and the lit one's
/// light is of the same.
const DARK: u8 = 73;
const LIT: u8 = 76;
/// How far a tail lamp's light reaches across the picture, and how bright it is at the lamp, of
/// 255. By eye: seen at a glance, with the ground and what lies on it still showing through.
const REACH: i32 = 19;
const BRIGHT: i32 = 190;
/// The light round a lamp, for each row and column from it; round on the screen, where a pixel
/// is 5 wide and 6 high.
const GLOW: [[u8; SPAN]; SPAN] = glow();
const SPAN: usize = 2 * REACH as usize + 1;

const fn glow() -> [[u8; SPAN]; SPAN] {
    let mut light = [[0; SPAN]; SPAN];
    let whole = 25 * REACH * REACH;
    let mut at = 0;
    while at < SPAN * SPAN {
        let (x, y) = ((at % SPAN) as i32 - REACH, (at / SPAN) as i32 - REACH);
        let left = whole - 25 * x * x - 36 * y * y;
        if left > 0 {
            // Squared, so that it ends without an edge.
            light[at / SPAN][at % SPAN] = (BRIGHT * left / whole * left / whole) as u8;
        }
        at += 1;
    }
    light
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Picture {
    pub(super) width: usize,
    /// The first column the race is painted into: what is left of it stays, the status bar.
    pub(super) left: usize,
    pub(super) pixels: Vec<u8>,
    pub(super) layer: Layer,
    /// The columns and rows of the pictures of several colours on the track, whose pixels have two
    /// shades, for the cars' shadows on them.
    pub(super) shaded: Vec<(Range<usize>, Range<usize>)>,
}

/// The rows of a picture (its pixels and its width) with its top left at (`x`, `y`) of another
/// painted from column `first` up to `across`: for each the other's row and column it starts at,
/// and what of it is inside.
pub(super) fn rows(
    (picture, width): (&[u8], usize),
    (x, y): (i32, i32),
    (first, across): (usize, usize),
) -> impl Iterator<Item = (usize, usize, &[u8])> {
    let skipped = usize::try_from(first as i64 - i64::from(x)).unwrap_or(0);
    let skipped = skipped.min(width);
    let left = usize::try_from(x).unwrap_or(0).clamp(first, across);
    let shown = (width - skipped).min(across - left);
    let above = usize::try_from(-i64::from(y)).unwrap_or(0);
    let top = usize::try_from(y).unwrap_or(0);
    let lines = picture.chunks(width).skip(above).enumerate();
    lines.map(move |(row, line)| (top + row, left, &line[skipped..skipped + shown]))
}

/// `picture` (its 0 bytes left out when `clear`) with its top left at `at` of `to`, rows of
/// `stride` painted from column `first` on; what falls outside is left out.
pub(super) fn paint(
    to: &mut [u8],
    (first, stride): (usize, usize),
    picture: (&[u8], usize),
    at: (i32, i32),
    clear: bool,
) {
    let height = to.len() / stride;
    for (y, left, line) in rows(picture, at, (first, stride)).take_while(|(y, ..)| *y < height) {
        let row = &mut to[y * stride + left..][..line.len()];
        if clear {
            for (pixel, &new) in row.iter_mut().zip(line) {
                // Written either way, so that the compiler does many at once.
                *pixel = if new == 0 { *pixel } else { new };
            }
        } else {
            row.copy_from_slice(line);
        }
    }
}

impl Picture {
    pub(super) fn new(width: usize, height: usize) -> Picture {
        Picture {
            width,
            left: 0,
            pixels: vec![0; width * height],
            layer: Layer::new(width, height),
            shaded: Vec::new(),
        }
    }

    /// One with the status bar's columns at its left: its layer keeps them apart.
    pub(super) fn beside(bar: usize, width: usize, height: usize) -> Picture {
        Picture {
            layer: Layer::split_at(width, height, bar),
            ..Picture::new(width, height)
        }
    }

    pub(super) fn copy(&mut self, from: &Picture) {
        self.pixels.copy_from_slice(&from.pixels);
        self.layer.clone_from(&from.layer);
    }

    /// Black all over.
    pub(super) fn clear(&mut self) {
        self.pixels.fill(0);
        self.layer.clear();
    }

    /// `count` pixels from column `x` of row `y` black.
    pub(super) fn blacken(&mut self, (x, y): (usize, usize), count: usize) {
        self.pixels[y * self.width + x..][..count].fill(0);
        self.layer.cover(y, x..x + count);
    }

    pub(super) fn height(&self) -> usize {
        self.pixels.len() / self.width
    }

    /// A pixel: its entry, and the true colour over it.
    pub(super) fn pixel(&self, (x, y): (u16, u16)) -> (u8, Pixel) {
        let (x, y) = (usize::from(x), usize::from(y));
        (self.pixels[y * self.width + x], self.layer.pixel(x, y))
    }

    pub(super) fn set(&mut self, (x, y): (u16, u16), (index, over): (u8, Pixel)) {
        let (x, y) = (usize::from(x), usize::from(y));
        self.pixels[y * self.width + x] = index;
        self.layer.put(x, y, over);
    }

    /// [`paint`] into it.
    pub(super) fn paint(&mut self, picture: (&[u8], usize), at: (i32, i32), clear: bool) {
        let across = (self.left, self.width);
        paint(&mut self.pixels, across, picture, at, clear);
        if self.layer.is_empty() {
            return;
        }
        let height = self.height();
        for (y, left, line) in
            rows(picture, at, (self.left, self.width)).take_while(|(y, ..)| *y < height)
        {
            if clear {
                self.layer.cover_by(y, left, line);
            } else {
                self.layer.cover(y, left..left + line.len());
            }
        }
    }

    /// The same for a car's picture: where it is [`SHADOW`], what is under it is darkened, and
    /// its tail lamps are dark.
    pub(super) fn paint_car(&mut self, picture: (&[u8], usize), at: (i32, i32)) {
        let height = self.height();
        let across = at.0..at.0 + picture.1 as i32;
        let beside = |columns: &Range<usize>| {
            columns.end as i32 <= across.start || columns.start as i32 >= across.end
        };
        let shaded = self.shaded.iter().filter(|(columns, _)| !beside(columns));
        let shaded: Vec<_> = shaded.cloned().collect();
        for (y, left, line) in
            rows(picture, at, (self.left, self.width)).take_while(|(y, ..)| *y < height)
        {
            let row = &mut self.pixels[y * self.width + left..][..line.len()];
            for (pixel, &new) in row.iter_mut().zip(line) {
                *pixel = if new == 0 || new == SHADOW {
                    *pixel
                } else if new == LAMP {
                    DARK
                } else {
                    new
                };
            }
            for (columns, _) in shaded.iter().filter(|(_, rows)| rows.contains(&y)) {
                let shadow = (SHADOW, SHADE);
                self.layer.dim((y, left), line, shadow, columns.clone());
            }
            self.layer.darken((y, left), line, SHADOW, SHADE);
        }
    }

    /// The tail lamps of a car painted at `at` lit, and their light on it and on the ground round
    /// them.
    pub(super) fn light_lamps(&mut self, (picture, width): (&[u8], usize), at: (i32, i32)) {
        for (y, row) in (at.1..).zip(picture.chunks(width)) {
            let mut x = 0;
            while let Some(gap) = row[x..].iter().position(|&pixel| pixel == LAMP) {
                x += gap;
                let count = row[x..].iter().take_while(|&&pixel| pixel == LAMP).count();
                self.light_lamp((at.0 + x as i32, y), count);
                x += count;
            }
        }
    }

    /// `count` pixels of a lamp from (`x`, `y`) on lit, and the light round them.
    fn light_lamp(&mut self, (x, y): (i32, i32), count: usize) {
        let (width, height) = (self.width, self.height());
        let inside = |at: i32, size: usize| usize::try_from(at).unwrap_or(0).min(size);
        let first = self.left;
        if (0..height as i32).contains(&y) {
            let row = y as usize * width;
            let end = inside(x + count as i32, width).max(first);
            let lamp = inside(x, width).max(first)..end;
            self.pixels[row + lamp.start..row + lamp.end].fill(LIT);
        }
        let mut light = Vec::with_capacity(SPAN + count);
        for (y, round) in (y - REACH..).zip(&GLOW) {
            if !(0..height as i32).contains(&y) {
                continue;
            }
            // As beside it to the left, all along it, and to the right.
            let (before, after) = round.split_at(REACH as usize);
            light.clear();
            light.extend_from_slice(before);
            light.resize(REACH as usize + count - 1, after[0]);
            light.extend_from_slice(after);
            let left = x - REACH;
            let shown =
                inside(first as i32 - left, light.len())..inside(width as i32 - left, light.len());
            self.layer.light(
                (y as usize, inside(left, width).max(first)),
                &light[shown],
                LIT,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A car of 4x1: a wheel, two pixels of shadow, and a clear one.
    const CAR: [u8; 4] = [4, SHADOW, SHADOW, 0];

    /// A shadow leaves the ground's colour where it is, darkened; the next car's body lies over
    /// it, and so do a wall and what is not clear of a picture on it. Under any of them it would
    /// show as a dark patch on a roof.
    #[test]
    fn a_shadow_lies_on_the_ground_and_under_what_comes_later() {
        let under = |paint: fn(&mut Picture)| {
            let mut picture = Picture::new(8, 2);
            picture.pixels.fill(30);
            picture.paint_car((&CAR, 4), (1, 0));
            assert_eq!(picture.pixels[..8], [30, 4, 30, 30, 30, 30, 30, 30]);
            paint(&mut picture);
            let hides = picture.layer.hides();
            assert_eq!(hides[8..], [0; 8]);
            (picture.pixels[..8].to_vec(), hides[..8].to_vec())
        };
        const S: u8 = SHADE;
        assert_eq!(under(|_| {}).1, [0, 0, S, S, 0, 0, 0, 0]);
        // The next car, its shadow over the first one's.
        let (pixels, hides) = under(|picture| picture.paint_car((&CAR, 4), (2, 0)));
        assert_eq!(pixels, [30, 4, 4, 30, 30, 30, 30, 30]);
        assert_eq!(hides, [0, 0, 0, S, S, 0, 0, 0]);
        const WALL: [(f32, f32); 3] = [(-9.0, -9.0), (3.0, -9.0), (3.0, 99.0)];
        assert_eq!(
            under(|picture| picture.flat(WALL, 9)).1,
            [0, 0, 0, S, 0, 0, 0, 0]
        );
        // A headlight or a building's shadow turns the ground, and leaves the car's shadow.
        assert_eq!(
            under(|picture| {
                picture.turn(WALL, &[7; 256]);
                picture.shade(WALL, &[7; 256]);
            })
            .1,
            [0, 0, S, S, 0, 0, 0, 0]
        );
        for (clear, left) in [(true, S), (false, 0)] {
            let mut picture = Picture::new(8, 2);
            picture.paint_car((&CAR, 4), (1, 0));
            picture.paint((&[0, 9], 2), (2, 0), clear);
            assert_eq!(picture.layer.hides()[2..4], [left, 0], "clear: {clear}");
        }
    }

    /// A car's tail lamps are dark until it brakes; then they are bright, and the ground round
    /// them, its shadow and the car's own tail are lit less and less. The next car and a wall
    /// hide the light. A car without lamps lights nothing.
    #[test]
    fn a_braking_car_lights_its_lamps_and_the_ground_round_them() {
        const WIDTH: usize = 80;
        const AT: usize = 40 * WIDTH + 40;
        let braking = |car: [u8; 4]| {
            let mut picture = Picture::new(WIDTH, WIDTH);
            picture.pixels.fill(30);
            picture.paint_car((&car, 4), (39, 40));
            assert!(picture.layer.lights().iter().all(|&light| light == 0));
            let dark = picture.pixels[AT];
            picture.light_lamps((&car, 4), (39, 40));
            (dark, picture)
        };
        let (dark, mut picture) = braking([4, LAMP, LAMP, SHADOW]);
        assert_eq!((dark, picture.pixels[AT]), (DARK, LIT));
        assert_eq!(picture.pixels[AT - 1..AT + 3], [4, LIT, LIT, 30]);
        let light = picture.layer.lights();
        assert_eq!(light[AT..AT + 2], [BRIGHT as u8; 2]);
        for step in [1, WIDTH] {
            let away: Vec<u8> = (1..=20).map(|by| light[AT - by * step]).collect();
            assert!(away.is_sorted_by(|a, b| a >= b), "{away:?}");
            assert!(away[0] > 150 && away[19] == 0, "{away:?}");
        }
        assert_eq!(picture.layer.hides()[AT + 2], SHADE);
        picture.paint_car((&[4; 4], 4), (39, 41));
        assert_eq!(picture.layer.lights()[AT + WIDTH..][..3], [0; 3]);
        let (_, picture) = braking([4, DARK, LIT, SHADOW]);
        assert!(picture.layer.lights().iter().all(|&light| light == 0));
        assert_eq!(picture.pixels[AT], DARK);
    }

    /// A lamp at the picture's sides, and one just out of it, light what of it they reach.
    #[test]
    fn a_light_across_the_picture_s_sides_is_cut() {
        for at in [(0, 0), (-3, 5), (49, 39), (52, 20), (20, -4), (20, 44)] {
            let mut picture = Picture::new(50, 40);
            picture.light_lamps((&[LAMP], 1), at);
            let lights = picture.layer.lights();
            let lit = |(x, y): (i32, i32)| lights[(y * 50 + x) as usize];
            let nearest = (at.0.clamp(0, 49), at.1.clamp(0, 39));
            let off = ((nearest.0 - at.0) + REACH, (nearest.1 - at.1) + REACH);
            assert_eq!(lit(nearest), GLOW[off.1 as usize][off.0 as usize], "{at:?}");
            assert_eq!(lit((49 - nearest.0, 39 - nearest.1)), 0, "{at:?}");
        }
    }

    /// A car half out of the picture has its shadow cut with it.
    #[test]
    fn a_shadow_across_the_picture_s_side_is_cut() {
        let mut picture = Picture::new(8, 2);
        for at in [(-2, 0), (6, 1), (8, 0), (0, 2), (0, -1)] {
            picture.paint_car((&CAR, 4), at);
        }
        let mut hides = [0; 16];
        hides[0] = SHADE;
        hides[15] = SHADE;
        assert_eq!(picture.layer.hides(), hides);
    }
}
