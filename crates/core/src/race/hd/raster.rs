//! The HD race's triangles, their corners anywhere between its pixels. As the original's
//! (`race/raster.rs`): turned through a table, in one colour, or shaded from a colour at each
//! corner. Each row is filled where the triangle covers the pixels' middles, so two triangles
//! that share an edge meet on it, wherever it lies.

use super::picture::Picture;

/// A corner, in the HD picture's pixels.
pub(super) type Point = (f32, f32);

/// How far (in pixels) a building's triangle reaches past its edges: the original fills from
/// the left edge + 0.4 to the right edge + 0.6, a tenth more at each side than the pixels it
/// covers, which closes the seams between walls whose corners do not quite meet.
const REACH: f32 = 0.1;

/// The first of `count` pixels whose middle is at `edge` or after it, `count` if none is. Not by
/// `ceil`, a call into a library on most builds, which four a row make slow.
fn first(edge: f32, count: usize) -> usize {
    let from = (edge - 0.5).clamp(0.0, count as f32);
    let whole = from as i32;
    whole as usize + usize::from(from > whole as f32)
}

/// What becomes of the colours over the pixels a triangle covers.
#[derive(Clone, Copy)]
enum Over<'a> {
    Stays,
    Turned(&'a [u8; 256]),
    Covered,
}

impl Picture {
    /// Calls `fill` with each row the triangle covers: its number, its first column, and its
    /// pixels.
    fn rows(
        &mut self,
        mut corners: [Point; 3],
        (reach, over): (f32, Over),
        mut fill: impl FnMut(usize, usize, &mut [u8]),
    ) {
        corners.sort_by(|a, b| a.1.total_cmp(&b.1));
        let [top, middle, bottom] = corners;
        let height = self.pixels.len() / self.width;
        // Each edge from its upper corner to its lower, whichever triangle it belongs to: two
        // that share it get the same numbers.
        let edge = |from: Point, to: Point| {
            let slope = (to.0 - from.0) / (to.1 - from.1);
            move |y: f32| from.0 + (y - from.1) * slope
        };
        let long = edge(top, bottom);
        let (upper, lower) = (edge(top, middle), edge(middle, bottom));
        let sides = corners.map(|corner| corner.0);
        let beside = sides.iter().all(|&x| x < 0.0) || sides.iter().all(|&x| x > self.width as f32);
        if beside {
            return;
        }
        for y in first(top.1, height)..first(bottom.1, height) {
            let at = y as f32 + 0.5;
            let a = long(at);
            let b = if at < middle.1 { upper(at) } else { lower(at) };
            let start = first(a.min(b) - reach, self.width).max(self.left);
            let end = first(a.max(b) + reach, self.width);
            if start < end {
                let row = y * self.width;
                fill(y, start, &mut self.pixels[row + start..row + end]);
                match over {
                    Over::Stays => {}
                    Over::Turned(table) => self.layer.turn(y, start..end, table),
                    Over::Covered => self.layer.cover(y, start..end),
                }
            }
        }
    }

    /// Every pixel turned through `table`, once where triangles share an edge: a second time
    /// would show the edge as a line.
    pub(super) fn turn(&mut self, corners: [Point; 3], table: &[u8; 256]) {
        self.turned(corners, table, Over::Stays);
    }

    /// The same, and the colours over them: a building's shadow darkens smoke's greys, of which
    /// a pixel may have two. A headlight leaves the effects' entries as they are.
    pub(super) fn shade(&mut self, corners: [Point; 3], table: &[u8; 256]) {
        self.turned(corners, table, Over::Turned(table));
    }

    fn turned(&mut self, corners: [Point; 3], table: &[u8; 256], over: Over) {
        self.rows(corners, (0.0, over), |_, _, pixels| {
            for pixel in pixels {
                *pixel = table[usize::from(*pixel)];
            }
        });
    }

    /// In `colour`.
    pub(super) fn flat(&mut self, corners: [Point; 3], colour: u8) {
        self.rows(corners, (REACH, Over::Covered), |_, _, pixels| {
            pixels.fill(colour)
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
        self.rows(corners, (REACH, Over::Covered), |y, x, pixels| {
            let (dx, dy) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let mut colour = ((ca + dx * across + dy * down) * ONE) as i32;
            for pixel in pixels {
                *pixel = (colour.clamp(least, most) >> 16) as u8;
                colour = colour.saturating_add(step);
            }
        });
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
}
