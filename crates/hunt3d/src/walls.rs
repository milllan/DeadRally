//! What stands on a track as triangles, for where the camera may not be and what hides a thing. Made
//! from the track's own faces and not by the view's code, which is what is being looked at.

use deadrally_core::world::Track3d;

pub type Place = [f32; 3];

/// The original's pixels to a metre; its rows are so much higher than wide; and its eye's height in them.
const PIXELS: f32 = 6.75;
const TALL: f32 = 1.2;
const EYE: f32 = 200.0;

/// Where a place on the track's picture is, so many metres up.
pub fn on_track([x, y]: [f64; 2], up: f32) -> Place {
    [x as f32 / PIXELS, up, y as f32 * TALL / PIXELS]
}

pub fn less(a: Place, b: Place) -> Place {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn dot(a: Place, b: Place) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn length(a: Place) -> f32 {
    dot(a, a).sqrt()
}

pub fn cross(a: Place, b: Place) -> Place {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub struct Walls {
    faces: Vec<[Place; 3]>,
}

impl Walls {
    pub fn new(track: &Track3d) -> Walls {
        let faces = track.faces.iter().map(|face| {
            face.corners
                .map(|[x, y, up]| on_track([x, y].map(f64::from), up * EYE / PIXELS))
        });
        Walls {
            faces: faces.collect(),
        }
    }

    /// How many faces the line from `from` to `to` goes through.
    pub fn between(&self, from: Place, to: Place) -> usize {
        self.faces
            .iter()
            .filter(|face| goes_through(face, from, to))
            .count()
    }

    /// How many of the lines from `eye` to these places go in through a face, seen from before it.
    pub fn before(&self, eye: Place, places: &[Place]) -> usize {
        let near = |face: &&[Place; 3]| {
            (0..3).all(|k| {
                let side = face.map(|corner| corner[k]);
                let least = side.iter().copied().fold(f32::MAX, f32::min);
                let most = side.iter().copied().fold(f32::MIN, f32::max);
                (least - 2.0..=most + 2.0).contains(&eye[k])
            })
        };
        let faces: Vec<_> = self.faces.iter().filter(near).collect();
        // The scene's triangles go round to the left as seen from before them, with y down the picture to
        // the right: what the view draws.
        let goes_in = |face: &[Place; 3], to: Place| {
            let normal = cross(less(face[1], face[0]), less(face[2], face[0]));
            goes_through(face, eye, to) && dot(normal, less(to, eye)) < 0.0
        };
        let cut = |to: &&Place| faces.iter().any(|face| goes_in(face, **to));
        places.iter().filter(cut).count()
    }
}

fn goes_through([a, b, c]: &[Place; 3], from: Place, to: Place) -> bool {
    let way = less(to, from);
    let (ab, ac) = (less(*b, *a), less(*c, *a));
    let p = cross(way, ac);
    let size = dot(ab, p);
    if size.abs() < 1e-9 {
        return false;
    }
    let off = less(from, *a);
    let u = dot(off, p) / size;
    let q = cross(off, ab);
    let v = dot(way, q) / size;
    let part = dot(ac, q) / size;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_hides_what_is_behind_it() {
        let wall = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 4.0, 0.0]];
        assert!(goes_through(&wall, [1.0, 1.0, 1.0], [1.0, 1.0, -1.0]));
        assert!(!goes_through(&wall, [3.0, 3.0, 1.0], [3.0, 3.0, -1.0]));
        assert!(!goes_through(&wall, [1.0, 1.0, 1.0], [1.0, 1.0, 0.5]));
    }
}
