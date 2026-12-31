//! The HD race's buildings: the original's points seen from the same place, but nothing
//! rounded on the way, so a wall and the track under it move as one. What a triangle is filled
//! with, and the order the objects are drawn in, are the original's (`race/scene.rs`).

use super::super::scene::Fill;
use super::making::StuckOn;
use super::raster::Point;
use super::slick::Lights;
use super::weather::takes_at;
use super::{HEIGHT, Hd, SCALE, Still, TIMES};
use crate::layer::{GROUND, OBJECT};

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
        let is_day = self.is_day();
        for &index in order {
            let object = &scene.objects[index];
            let (x, y) = object.position;
            let seen: Vec<Option<Point>> = object
                .points
                .iter()
                .map(|&[px, py, depth]| {
                    let at = (in_256ths(x) + i64::from(px), in_256ths(y) + i64::from(py));
                    self.seen(at, depth)
                })
                .collect();
            for (number, triangle) in object.triangles.iter().enumerate() {
                if let [Some(a), Some(b), Some(c)] = triangle.corners.map(|corner| seen[corner]) {
                    let facing = (c.1 - a.1) * (b.0 - a.0) - (b.1 - a.1) * (c.0 - a.0);
                    if facing < 0.0 {
                        let target = &mut self.picture;
                        // What it takes of the light in the dark: all alike, or evenly between
                        // its corners once it is painted.
                        let depth = |corner: usize| object.points[corner][2];
                        let taken = takes_at(triangle.corners.map(depth));
                        let is_even = taken == [taken[0]; 3];
                        if !is_day {
                            let all = (taken[0] + f32::from(GROUND)) as u8;
                            target.layer.paint_as(if is_even { all } else { OBJECT });
                        }
                        match setup.fill(object, (index, triangle)) {
                            Fill::Flat(colour) => {
                                let lights = lights.and_then(|lights| lights[index][number]);
                                match lights.filter(|_| colour > BLACK) {
                                    Some(lights) => target.solid([a, b, c], colour, lights),
                                    None => target.flat([a, b, c], colour),
                                }
                            }
                            Fill::Shaded(colours) => target.shaded([a, b, c], colours),
                        }
                        if !is_day && !is_even {
                            target.takes([a, b, c], taken);
                        }
                    }
                }
                let which = usize::try_from(setup.picture(index, number));
                let Some(which) = which.ok().filter(|_| pictures) else {
                    continue;
                };
                let picture = &scene.textures[which];
                let at = (i64::from(picture.position.0), i64::from(picture.position.1));
                let size = [picture.width, picture.height].map(|side| side * TIMES);
                if let Some((x, y)) = self.seen(at, picture.depth) {
                    let takes = takes_at([picture.depth; 3])[0] + f32::from(GROUND);
                    self.picture.layer.paint_as(takes as u8);
                    let place = ((x + 0.5).floor() as i32, (y + 0.5).floor() as i32);
                    self.stick(self.which_stuck_on[which], place, size, lights.is_some());
                }
            }
        }
    }
}

impl Hd {
    /// Picture `which` of those stuck on the scene, so wide and high, with its top left at (`x`,
    /// `y`) of the picture.
    fn stick(
        &mut self,
        which: Option<usize>,
        (x, y): (i32, i32),
        [width, height]: [i32; 2],
        shaded: bool,
    ) {
        let outside = x + width <= self.picture.left as i32
            || x >= self.width as i32
            || y + height <= 0
            || y >= HEIGHT as i32;
        let Some(which) = which.filter(|_| !outside) else {
            return;
        };
        self.make_stuck_on(which);
        if let StuckOn::Made(cutout) = &self.stuck_on[which] {
            self.picture.paint_cutout(cutout, (x, y), shaded);
        }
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
