//! The HD race's triangles, their corners anywhere between its pixels. As the original's
//! (`race/raster.rs`): turned through a table, in one colour, or shaded from a colour at each
//! corner. Each row is filled where the triangle covers the pixels' middles, so two triangles
//! that share an edge meet on it, wherever it lies.

use std::ops::Range;

use super::bands::Band;
use super::picture::Picture;
use crate::layer::{ROWS, Shading, Strip};

/// A corner, in the HD picture's pixels.
pub(super) type Point = (f32, f32);

/// How far (in pixels) a building's triangle reaches past its edges: the original fills from
/// the left edge + 0.4 to the right edge + 0.6, a tenth more at each side than the pixels it
/// covers, which closes the seams between walls whose corners do not quite meet.
const REACH: f32 = 0.1;

/// So many of a triangle's rows are worked out at once: the compiler makes few steps of them.
const AT_ONCE: usize = 8;

/// The first of `count` pixels whose middle is at `edge` or after it, `count` if none is. Not by
/// `ceil`, a call into a library on most builds, nor by a cast, which looks for what does not fit.
#[inline(always)]
fn first(edge: f32, count: f32) -> u32 {
    /// Added to a number from 0 to that, it leaves the nearest whole one in the lowest bits.
    const WHOLE: f32 = 8_388_608.0;
    let from = edge - 0.5;
    let from = if from > 0.0 { from } else { 0.0 };
    let from = if from < count { from } else { count };
    let nearest = from + WHOLE;
    (nearest.to_bits() & 0x007F_FFFF).wrapping_add(u32::from(nearest - WHOLE < from))
}

/// An edge from its upper corner to its lower, whichever triangle it belongs to: two that share it
/// get the same numbers.
#[derive(Clone, Copy)]
struct Edge {
    from: Point,
    slope: f32,
}

impl Edge {
    fn new(from: Point, to: Point) -> Edge {
        let slope = (to.0 - from.0) / (to.1 - from.1);
        Edge { from, slope }
    }

    #[inline(always)]
    fn at(self, y: f32) -> f32 {
        self.from.0 + (y - self.from.1) * self.slope
    }
}

/// Those of a picture's rows, `height` of them, a triangle covers that is seen between the columns
/// `left` and `width`; none if it is beside them.
pub(super) fn rows_of(
    corners: [Point; 3],
    (left, width): (usize, usize),
    height: usize,
) -> Range<usize> {
    let [a, b, c] = corners;
    let least = |a: f32, b: f32| if a < b { a } else { b };
    let most = |a: f32, b: f32| if a > b { a } else { b };
    // A pixel more than it may reach.
    let beside = most(most(a.0, b.0), c.0) < left as f32 - 1.0
        || least(least(a.0, b.0), c.0) > width as f32 + 1.0;
    if beside {
        return 0..0;
    }
    let first = |y: f32| first(y, height as f32) as usize;
    first(least(least(a.1, b.1), c.1))..first(most(most(a.1, b.1), c.1))
}

/// Calls `paint` with each of the `rows` the triangle covers and the columns there, from column
/// `left` up to `width`; it reaches so far past its edges.
#[inline(always)]
fn spans(
    mut corners: [Point; 3],
    reach: f32,
    (left, width): (usize, usize),
    rows: Range<usize>,
    mut paint: impl FnMut(usize, Range<usize>),
) {
    // A picture is a few thousand pixels large at most.
    let across = width as f32;
    let beside = corners.iter().all(|&(x, _)| x < 0.0) || corners.iter().all(|&(x, _)| x > across);
    if beside {
        return;
    }
    corners.sort_by(|a, b| a.1.total_cmp(&b.1));
    let [top, middle, bottom] = corners;
    let from = (first(top.1, rows.end as f32) as usize).max(rows.start);
    let end = first(bottom.1, rows.end as f32) as usize;
    if from >= end {
        return;
    }
    let long = Edge::new(top, bottom);
    let (upper, lower) = (Edge::new(top, middle), Edge::new(middle, bottom));
    for some in (from..end).step_by(AT_ONCE) {
        let (mut starts, mut ends) = ([0; AT_ONCE], [0; AT_ONCE]);
        let mut y = some as f32 + 0.5;
        let middles: [f32; AT_ONCE] = std::array::from_fn(|_| {
            let at = y;
            y += 1.0;
            at
        });
        for ((start, end), at) in starts.iter_mut().zip(&mut ends).zip(middles) {
            let a = long.at(at);
            let (above, below) = (upper.at(at), lower.at(at));
            let b = if at < middle.1 { above } else { below };
            let (least, most) = if a < b { (a, b) } else { (b, a) };
            *start = first(least - reach, across);
            *end = first(most + reach, across);
        }
        for (y, (start, end)) in (some..end).zip(starts.into_iter().zip(ends)) {
            let start = (start as usize).max(left);
            if start < end as usize {
                paint(y, start..end as usize);
            }
        }
    }
}

/// The `lights` at the corners, evenly between them.
pub(super) fn evenly(corners: [Point; 3], lights: [f32; 3]) -> Shading {
    let [a, b, c] = corners;
    let (ux, uy, vx, vy) = (b.0 - a.0, b.1 - a.1, c.0 - a.0, c.1 - a.1);
    let area = ux * vy - vx * uy;
    let (u, v) = (lights[1] - lights[0], lights[2] - lights[0]);
    let across = (u * vy - v * uy) / area;
    let down = (v * ux - u * vx) / area;
    // In a sliver it would change by more from pixel to pixel: that is lit all alike.
    if across.abs() < 1.0 && down.abs() < 1.0 {
        Shading::new(lights[0] - a.0 * across - a.1 * down, across, down)
    } else {
        Shading::new(lights.iter().sum::<f32>() / 3.0, 0.0, 0.0)
    }
}

impl Band<'_> {
    /// Calls `paint` with each row the triangle covers: the layer over it, its number in the
    /// band and its columns, and its pixels.
    #[inline(always)]
    fn rows(
        &mut self,
        corners: [Point; 3],
        reach: f32,
        mut paint: impl FnMut(&mut Strip, (usize, Range<usize>), &mut [u8]),
    ) {
        let (top, across) = (self.top, (self.left, self.width));
        spans(corners, reach, across, self.its_rows(), |y, columns| {
            let row = &mut self.pixels[(y - top) * across.1..][..across.1];
            paint(self.layer, (y - top, columns.clone()), &mut row[columns]);
        });
    }

    /// Every pixel turned through `table`, the colours over it too, as a pixel may have two: once
    /// where triangles share an edge, as a second time would show it as a line.
    pub(super) fn turn(&mut self, corners: [Point; 3], table: &Table) {
        self.rows(corners, 0.0, |layer, (y, columns), pixels| {
            table.turn(pixels);
            layer.turn(y, columns, &table.turned);
        });
    }

    /// In `colour`.
    pub(super) fn flat(&mut self, corners: [Point; 3], colour: u8) {
        self.rows(corners, REACH, |layer, (y, columns), pixels| {
            pixels.fill(colour);
            layer.cover(y, columns);
        });
    }

    /// In `colour`, with light and shade over it that run evenly between the `lights` at the
    /// corners ([`Strip::shade`]).
    pub(super) fn solid(&mut self, corners: [Point; 3], colour: u8, lights: [f32; 3]) {
        let shading = evenly(corners, lights).below(self.top);
        self.rows(corners, REACH, |layer, (y, columns), pixels| {
            pixels.fill(colour);
            layer.shade(y, columns, &shading);
        });
    }

    /// Shaded evenly from the `colours` at the corners.
    pub(super) fn shaded(&mut self, corners: [Point; 3], colours: [i32; 3]) {
        /// The colours' fractions: 16 bits.
        const ONE: f32 = 65_536.0;
        let [a, b, c] = corners;
        let [ca, cb, cc] = colours.map(|colour| colour as f32);
        let (ux, uy, vx, vy) = (b.0 - a.0, b.1 - a.1, c.0 - a.0, c.1 - a.1);
        let area = ux * vy - vx * uy;
        if area == 0.0 {
            return;
        }
        let across = ((cb - ca) * vy - (cc - ca) * uy) / area;
        let down = ((cc - ca) * ux - (cb - ca) * vx) / area;
        let least = colours[0].min(colours[1]).min(colours[2]) << 16;
        let most = colours[0].max(colours[1]).max(colours[2]) << 16;
        let step = (across * ONE) as i32;
        let top = self.top;
        self.rows(corners, REACH, |layer, (y, columns), pixels| {
            let (dx, dy) = (
                columns.start as f32 + 0.5 - a.0,
                (top + y) as f32 + 0.5 - a.1,
            );
            let colour = ((ca + dx * across + dy * down) * ONE) as i32;
            shade(pixels, colour, step, (least, most));
            layer.cover(y, columns);
        });
    }
}

impl Picture {
    /// See [`Band::turn`].
    pub(super) fn turn(&mut self, corners: [Point; 3], table: &Table) {
        let rows = rows_of(corners, (self.left, self.width), self.height());
        let bands = self.bands().skip(rows.start / ROWS);
        let bands = bands.take(rows.end.div_ceil(ROWS) - rows.start / ROWS);
        bands.for_each(|mut band| band.turn(corners, table));
    }

    /// See [`Band::flat`].
    #[cfg(test)]
    pub(super) fn flat(&mut self, corners: [Point; 3], colour: u8) {
        self.bands().for_each(|mut band| band.flat(corners, colour));
    }

    /// See [`Band::shaded`].
    #[cfg(test)]
    fn shaded(&mut self, corners: [Point; 3], colours: [i32; 3]) {
        self.bands()
            .for_each(|mut band| band.shaded(corners, colours));
    }
}

/// `pixels` in `colour`, each a `step` further on than the one before it, between the `least` and
/// the `most`; all in 65536ths.
fn shade(pixels: &mut [u8], mut colour: i32, step: i32, (least, most): (i32, i32)) {
    let (blocks, mut rest) = pixels.as_chunks_mut::<AT_ONCE>();
    // In a sliver between far colours they run on past what there is.
    let far = (blocks.len() * AT_ONCE) as i32;
    let end = step
        .checked_mul(far)
        .and_then(|far| colour.checked_add(far));
    if let Some(end) = end {
        let mut colours = [colour; AT_ONCE];
        for (k, colour) in (0..).zip(&mut colours) {
            *colour = colour.wrapping_add(step.wrapping_mul(k));
        }
        let on = step.wrapping_mul(AT_ONCE as i32);
        for pixels in blocks {
            for (pixel, colour) in pixels.iter_mut().zip(&mut colours) {
                let from = if *colour > least { *colour } else { least };
                *pixel = (if from < most { from } else { most } >> 16) as u8;
                *colour = colour.wrapping_add(on);
            }
        }
        colour = end;
    } else {
        rest = pixels;
    }
    for pixel in rest {
        *pixel = (colour.clamp(least, most) >> 16) as u8;
        colour = colour.saturating_add(step);
    }
}

/// A table colours are turned through, and which of them it changes: from this one up to so many
/// further on. The buildings' shadows change the cars' colours only, and lie on the track, which
/// has none of those.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::race) struct Table {
    pub(super) turned: [u8; 256],
    first: u8,
    count: u8,
}

impl Table {
    pub(in crate::race) fn new(turned: [u8; 256]) -> Table {
        let changes = |entry: &u8| turned[usize::from(*entry)] != *entry;
        let first = (0..=255).find(changes).unwrap_or(0);
        let last = (0..=255).rfind(changes).unwrap_or(0);
        Table {
            turned,
            first,
            count: last - first,
        }
    }

    fn turn(&self, pixels: &mut [u8]) {
        /// As many as are looked at together.
        const AT_ONCE: usize = 16;
        let changes = |pixels: &[u8; AT_ONCE]| {
            let mut changes = 0;
            for pixel in pixels {
                changes |= u8::from(pixel.wrapping_sub(self.first) <= self.count);
            }
            changes != 0
        };
        // The last ones, some of them once more, rather than the rest one by one: before any is
        // turned.
        let ends = pixels.last_chunk().is_none_or(changes);
        let (blocks, rest) = pixels.as_chunks_mut::<AT_ONCE>();
        for pixels in blocks {
            if changes(pixels) {
                self.turn_all(pixels);
            }
        }
        if ends {
            self.turn_all(rest);
        }
    }

    fn turn_all(&self, pixels: &mut [u8]) {
        for pixel in pixels {
            *pixel = self.turned[usize::from(*pixel)];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 64;

    fn drawn(draw: impl FnOnce(&mut Picture)) -> Vec<u8> {
        let mut picture = Picture::new(WIDTH, WIDTH);
        picture.pixels.fill(1);
        draw(&mut picture);
        picture.pixels
    }

    /// Two halves of a shadow or of a headlight's cone darken or light every pixel once: twice,
    /// or not at all, would draw a line across the track.
    #[test]
    fn triangles_that_share_an_edge_turn_every_pixel_once() {
        let mut table = [0; 256];
        table[1] = 2;
        table[2] = 3;
        let table = Table::new(table);
        let corners = [(3.3, 2.1), (50.7, 9.9), (44.2, 58.6), (5.5, 40.4)];
        let pixels = drawn(|target| {
            for [a, b, c] in [[0, 1, 2], [2, 3, 0]] {
                target.turn([corners[a], corners[b], corners[c]], &table);
            }
        });
        assert!(pixels.iter().all(|&pixel| pixel <= 2));
        // Row 30 runs from the left edge (3.3 to 5.5) to the right one (50.7 to 44.2).
        let row = &pixels[30 * WIDTH..31 * WIDTH];
        let (first, last) = (
            row.iter().position(|&pixel| pixel == 2).unwrap(),
            row.iter().rposition(|&pixel| pixel == 2).unwrap(),
        );
        assert_eq!((first, last), (5, 47));
        assert!(row[first..=last].iter().all(|&pixel| pixel == 2));
    }

    /// A wall moves by less than the original's pixel with the track under it; its corners
    /// rounded to whole ones, it would shake against it.
    #[test]
    fn a_corner_between_the_original_s_pixels_moves_the_wall() {
        let width = |by: f32| {
            let square = [(10.0 + by, 10.0), (30.0 + by, 10.0), (10.0 + by, 30.0)];
            let pixels = drawn(|target| target.flat(square, 9));
            pixels[10 * WIDTH..11 * WIDTH]
                .iter()
                .position(|&pixel| pixel == 9)
        };
        assert_eq!([width(0.0), width(1.0), width(2.0)], [10, 11, 12].map(Some));
    }

    /// The shades run evenly between the corners' colours and never past them, at a sliver's
    /// ends too: past them the palette has other colours.
    #[test]
    fn a_shaded_triangle_stays_between_its_corners_colours() {
        let pixels = drawn(|target| {
            target.shaded([(0.0, 0.0), (40.0, 0.0), (0.0, 40.0)], [100, 110, 100]);
            target.shaded([(5.0, 50.0), (60.0, 50.6), (30.0, 51.4)], [100, 110, 105]);
        });
        assert_eq!((pixels[0], pixels[38]), (100, 109));
        assert!(pixels[..40].is_sorted());
        let painted = |pixel: &&u8| **pixel != 1;
        assert!(
            pixels
                .iter()
                .filter(painted)
                .all(|p| (100..=110).contains(p))
        );
    }

    /// Triangles reach out of the picture on every side; what is outside is left out.
    #[test]
    fn a_triangle_past_the_sides_is_cut() {
        let pixels = drawn(|target| {
            target.flat([(-500.0, -500.0), (900.0, -400.0), (30.0, 4000.0)], 9);
            target.flat([(-50.0, 10.0), (-10.0, 10.0), (-20.0, 30.0)], 8);
            target.flat([(100.0, 10.0), (200.0, 10.0), (90.0, 30.0)], 8);
        });
        assert!(pixels.iter().all(|&pixel| pixel == 9));
    }

    /// Many at once, the pixels are what they are one by one, also in a sliver between far colours
    /// and where a table changes only a few entries.
    #[test]
    fn many_at_once_are_the_same_as_one_by_one() {
        for (colour, step) in [
            (9 << 16, 7_000),
            (200 << 16, -90_001),
            (5, 400_000_000),
            (-70_000, 3),
        ] {
            for count in [1, 8, 37] {
                let mut pixels = vec![0; count];
                shade(&mut pixels, colour, step, (8 << 16, 190 << 16));
                for (at, pixel) in (0..).zip(pixels) {
                    let exact = i64::from(colour) + i64::from(step) * at;
                    assert_eq!(i64::from(pixel), exact.clamp(8 << 16, 190 << 16) >> 16);
                }
            }
        }
        let same: [u8; 256] = std::array::from_fn(|entry| entry as u8);
        for change in [vec![], vec![0u8], vec![255], vec![5, 6, 90]] {
            let mut turned = same;
            for &entry in &change {
                turned[usize::from(entry)] = 77;
            }
            let mut pixels = same;
            Table::new(turned).turn(&mut pixels);
            assert_eq!(pixels, turned, "{change:?}");
        }
    }
}
