//! The HD race's buildings: the original's points seen from the same place, but nothing
//! rounded on the way, so a wall and the track under it move as one. What a triangle is filled
//! with, and the order the objects are drawn in, are the original's (`race/scene.rs`).

use std::ops::Range;

use super::super::scene::Fill;
use super::bands::{Shape, Taking};
use super::making::StuckOn;
use super::raster::Point;
use super::slick::Lights;
use super::weather::takes_at;
use super::{HEIGHT, Hd, SCALE, Still, TIMES};
use crate::layer::GROUND;

/// The places' fractions: a point is given in 256ths of the original's pixels.
const FRACTION: f32 = 256.0;
/// The last of the entries that are black, which no light falls on.
const BLACK: u8 = 4;

impl Hd {
    /// A point `at` on the track in 256ths of the original's pixels at `depth`, in the
    /// picture: `None` at or behind the eye.
    fn seen(&self, at: (i64, i64), depth: i32) -> Option<Point> {
        if depth <= 0 {
            return None;
        }
        let half = ((self.width as i32 - self.left) >> 1, HEIGHT as i32 / 2);
        // From the view's middle, exactly; then the only rounding, an f32's.
        let place = |at: i64, camera: i32, half: i32| {
            let from = at - i64::from(camera + half) * (256 / i64::from(TIMES));
            half as f32 + from as f32 * SCALE as f32 / depth as f32
        };
        Some((
            place(at.0, self.camera.0, half.0) + self.left as f32,
            place(at.1, self.camera.1, half.1),
        ))
    }

    /// The scene over the picture, its objects in `order`; the pictures stuck on them only with
    /// `pictures`, and the `lights` on them only if there are any.
    pub(super) fn scene(
        &mut self,
        still: &Still,
        order: &[usize],
        (pictures, lights): (bool, Option<&Lights>),
    ) {
        let (scene, setup) = (&still.scene, &still.setup);
        let in_256ths = |at: i32| i64::from(at) * FRACTION as i64;
        let lights = lights.map(|lights| lights.of(scene));
        let has_air = self.has_air();
        let mut to_paint = std::mem::take(&mut self.to_paint_in_bands);
        to_paint.begin();
        let (mut seen, mut to_make) = (Vec::new(), Vec::new());
        for &index in order {
            let object = &scene.objects[index];
            let (x, y) = object.position;
            seen.clear();
            seen.extend(object.points.iter().map(|&[px, py, depth]| {
                let at = (in_256ths(x) + i64::from(px), in_256ths(y) + i64::from(py));
                self.seen(at, depth)
            }));
            if !setup.has_pictures(index) && self.is_outside(&seen) {
                continue;
            }
            for (number, triangle) in object.triangles.iter().enumerate() {
                if let [Some(a), Some(b), Some(c)] = triangle.corners.map(|corner| seen[corner]) {
                    let facing = (c.1 - a.1) * (b.0 - a.0) - (b.1 - a.1) * (c.0 - a.0);
                    if facing < 0.0 {
                        // What it takes of the light in the dark: all alike, or evenly between
                        // its corners.
                        let takes = has_air.then(|| {
                            let depth = |corner: usize| object.points[corner][2];
                            let taken = takes_at(triangle.corners.map(depth));
                            if taken == [taken[0]; 3] {
                                Taking::All((taken[0] + f32::from(GROUND)) as u8)
                            } else {
                                Taking::Evenly(taken)
                            }
                        });
                        let corners = [a, b, c];
                        let shape = match setup.fill(object, (index, triangle)) {
                            Fill::Flat(colour) => {
                                let lights = lights.and_then(|lights| lights[index][number]);
                                match lights.filter(|_| colour > BLACK) {
                                    Some(lights) => Shape::Solid(corners, colour, lights),
                                    None => Shape::Flat(corners, colour),
                                }
                            }
                            Fill::Shaded(colours) => Shape::Shaded(corners, colours),
                        };
                        to_paint.triangle(&self.picture, corners, (shape, takes));
                    }
                }
                let which = usize::try_from(setup.picture(index, number));
                let Some(which) = which.ok().filter(|_| pictures) else {
                    continue;
                };
                let picture = &scene.textures[which];
                let at = (i64::from(picture.position.0), i64::from(picture.position.1));
                let size = [picture.width, picture.height].map(|side| side * TIMES);
                let Some(which) = self.which_stuck_on[which] else {
                    continue;
                };
                if let Some((x, y)) = self.seen(at, picture.depth) {
                    let place = ((x + 0.5).floor() as i32, (y + 0.5).floor() as i32);
                    let rows = self.rows_stuck_on(place, size);
                    if !rows.is_empty() {
                        if !matches!(self.stuck_on[which], StuckOn::Made(_)) {
                            to_make.push(which);
                        }
                        let takes = takes_at([picture.depth; 3])[0] + f32::from(GROUND);
                        let takes = has_air.then_some(Taking::All(takes as u8));
                        let shape = Shape::StuckOn(which, place, lights.is_some());
                        to_paint.push(rows, (shape, takes));
                    }
                }
            }
        }
        if !to_make.is_empty() {
            self.make_stuck_on(&to_make);
        }
        let with = (&still.shade, &*self.stuck_on);
        to_paint.paint(&mut self.picture, with, &self.helpers);
        self.to_paint_in_bands = to_paint;
    }

    /// Whether nothing between these points, each where it is seen, is in the picture.
    fn is_outside(&self, points: &[Option<Point>]) -> bool {
        let (mut least, mut most) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for point in points {
            let Some((x, y)) = *point else {
                // At or behind the eye: no triangle with it is drawn, but the others may be.
                continue;
            };
            least = (least.0.min(x), least.1.min(y));
            most = (most.0.max(x), most.1.max(y));
        }
        // A pixel more than anything reaches past its corners.
        most.0 < self.picture.left as f32 - 1.0
            || most.1 < -1.0
            || least.0 > self.width as f32 + 1.0
            || least.1 > HEIGHT as f32 + 1.0
    }

    /// The picture's rows that have something of one so large stuck on the scene, with its top left
    /// at (`x`, `y`).
    fn rows_stuck_on(&self, (x, y): (i32, i32), [width, height]: [i32; 2]) -> Range<usize> {
        if x + width <= self.picture.left as i32 || x >= self.width as i32 {
            return 0..0;
        }
        let row = |at: i32| usize::try_from(at).unwrap_or(0).min(HEIGHT);
        row(y)..row(y + height)
    }

    /// The track's shadows over the picture.
    pub(super) fn shadows_on_track(&mut self, still: &Still) {
        let mut to_paint = std::mem::take(&mut self.to_paint_in_bands);
        to_paint.begin();
        for corners in &still.shadows.triangles {
            // Whole pixels of the original's track.
            let corners = corners.map(|corner| {
                let (x, y) = still.shadows.points[corner];
                let (x, y) = self.in_picture((x * TIMES, y * TIMES));
                (x as f32, y as f32)
            });
            to_paint.triangle(&self.picture, corners, (Shape::Turned(corners), None));
        }
        to_paint.paint(&mut self.picture, (&still.shade, &[]), &self.helpers);
        self.to_paint_in_bands = to_paint;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{car, hd};

    /// A wall's foot (depth 256) is on the same pixel of the track wherever the view is, and its
    /// top moves faster but evenly: rounded to the original's pixels, walls shake against the
    /// track.
    #[test]
    fn a_wall_s_foot_stays_on_the_track() {
        let mut hd = hd(320);
        for tick in 0..30u8 {
            let car = car((180.0 + f32::from(tick) * 0.3, 140.0), 0.0);
            hd.move_view((&[car], 0), [0.0; 2], 0, 64);
            hd.show(None);
            let foot = hd.seen((190 << 8, 130 << 8), 256).unwrap();
            let (x, y) = hd.in_picture((190 * 4, 130 * 4));
            assert_eq!(foot, (x as f32, y as f32), "tick {tick}");
            // Half as far from the eye, twice as far from the view's middle.
            let top = hd.seen((190 << 8, 130 << 8), 128).unwrap();
            let middle = (256.0 + 512.0, 400.0);
            assert_eq!(top.0 - middle.0, 2.0 * (foot.0 - middle.0), "tick {tick}");
            assert_eq!(top.1 - middle.1, 2.0 * (foot.1 - middle.1), "tick {tick}");
        }
        assert_eq!(hd.seen((0, 0), 0), None, "at the eye");
    }
}
