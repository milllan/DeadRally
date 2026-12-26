//! The HD race's buildings: the original's points seen from the same place, but nothing
//! rounded on the way, so a wall and the track under it move as one. What a triangle is filled
//! with, and the order the objects are drawn in, are the original's (`race/scene.rs`).

use deadrally_gamedata::race::Scene;

use super::super::scene::{Fill, Setup};
use super::raster::Point;
use super::{HEIGHT, Hd, SCALE, TIMES, paint};

/// The places' fractions: a point is given in 256ths of the original's pixels.
const FRACTION: f32 = 256.0;

impl Hd {
    /// A point `at` on the track in 256ths of the original's pixels at `depth`, in the
    /// picture: `None` at or behind the eye. `width` the view's in the original's pixels.
    fn seen(&self, at: (i64, i64), depth: i32, width: i32) -> Option<Point> {
        if depth <= 0 {
            return None;
        }
        let half = ((width >> 1) * TIMES, HEIGHT as i32 / 2);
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

    /// The scene over the picture, its objects in `order`, in a view `width` of the original's
    /// pixels wide; the pictures stuck on them only with `pictures`.
    pub(in crate::race) fn scene(
        &mut self,
        scene: &Scene,
        setup: &Setup,
        order: impl Iterator<Item = usize>,
        width: i32,
        pictures: bool,
    ) {
        let in_256ths = |at: i32| i64::from(at) * FRACTION as i64;
        for index in order {
            let object = &scene.objects[index];
            let (x, y) = object.position;
            let seen: Vec<Option<Point>> = object
                .points
                .iter()
                .map(|&[px, py, depth]| {
                    let at = (in_256ths(x) + i64::from(px), in_256ths(y) + i64::from(py));
                    self.seen(at, depth, width)
                })
                .collect();
            for (number, triangle) in object.triangles.iter().enumerate() {
                if let [Some(a), Some(b), Some(c)] = triangle.corners.map(|corner| seen[corner]) {
                    let facing = (c.1 - a.1) * (b.0 - a.0) - (b.1 - a.1) * (c.0 - a.0);
                    if facing < 0.0 {
                        let mut target = self.target();
                        match setup.fill(object, (index, triangle)) {
                            Fill::Flat(colour) => target.flat([a, b, c], colour),
                            Fill::Shaded(colours) => target.shaded([a, b, c], colours),
                        }
                    }
                }
                let which = usize::try_from(setup.picture(index, number));
                let Some(which) = which.ok().filter(|_| pictures) else {
                    continue;
                };
                let picture = &scene.textures[which];
                let at = (i64::from(picture.position.0), i64::from(picture.position.1));
                let across = usize::try_from(picture.width).unwrap_or(0) * SCALE;
                if let Some((x, y)) = self.seen(at, picture.depth, width)
                    && across > 0
                {
                    let place = ((x + 0.5).floor() as i32, (y + 0.5).floor() as i32);
                    let enlarged = (self.stuck_on[which].as_slice(), across);
                    paint(&mut self.picture, self.width, enlarged, place, true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::hd;

    /// A wall's foot (depth 256) is on the same pixel of the track wherever the view is, and its
    /// top moves faster but evenly: rounded to the original's pixels, walls shake against the
    /// track.
    #[test]
    fn a_wall_s_foot_stays_on_the_track() {
        let mut hd = hd(320);
        for tick in 0..30u8 {
            let car = (180.0 + f32::from(tick) * 0.3, 140.0);
            hd.move_view(car, [0.0; 2], 0, (64, 256));
            let foot = hd.seen((190 << 8, 130 << 8), 256, 256).unwrap();
            let (x, y) = hd.pixel((190, 130));
            assert_eq!(foot, (x as f32, y as f32), "tick {tick}");
            // Half as far from the eye, twice as far from the view's middle.
            let top = hd.seen((190 << 8, 130 << 8), 128, 256).unwrap();
            let middle = (256.0 + 512.0, 400.0);
            assert_eq!(top.0 - middle.0, 2.0 * (foot.0 - middle.0), "tick {tick}");
            assert_eq!(top.1 - middle.1, 2.0 * (foot.1 - middle.1), "tick {tick}");
        }
        assert_eq!(hd.seen((0, 0), 0, 256), None, "at the eye");
    }
}
