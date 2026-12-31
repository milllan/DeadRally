//! The buildings as the camera meets them: which of their triangles a line goes through, and
//! whether a place is within one.

/// A triangle in metres, z up, its corners the way round they are in the original's scene.
pub type Triangle = [[f32; 3]; 3];

/// The side of a square of the ground whose triangles are kept together, in metres.
const SQUARE: f32 = 4.0;

/// Where a line goes through a triangle: how much of it lies before, and whether it goes in there
/// (else it comes out).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub part: f32,
    pub enters: bool,
}

/// What stands on the track: its triangles, found by where they are, and its objects.
#[derive(Clone, Debug, Default)]
pub struct Solid {
    triangles: Vec<Triangle>,
    objects: Vec<Object>,
    corner: [f32; 2],
    size: [usize; 2],
    /// For each square, the triangles over it.
    squares: Vec<Vec<u32>>,
}

pub(crate) fn less(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// The place `part` of the way from `a` to `b`.
pub(crate) fn between(a: [f32; 3], b: [f32; 3], part: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * part)
}

/// Some of the triangles, one after the other, and the box they fill, from the ground on.
#[derive(Clone, Debug)]
struct Object {
    triangles: std::ops::Range<usize>,
    least: [f32; 3],
    most: [f32; 3],
}

/// How much of all directions an object's walls fill, seen from a place within it, and none from
/// outside. Some lack the walls that nobody sees from above, so it is little to ask for.
const WITHIN: f32 = 0.3;

/// The part of all directions `triangle` fills seen from `at`, less than 0 from behind.
fn fills(triangle: &Triangle, at: [f32; 3]) -> f32 {
    let [a, b, c] = triangle.map(|corner| less(corner, at));
    let [la, lb, lc] = [a, b, c].map(|v| dot(v, v).sqrt());
    let under = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
    dot(a, cross(b, c)).atan2(under) / (2.0 * std::f32::consts::PI)
}

impl Solid {
    /// Of each object's triangles.
    pub fn new(objects: Vec<Vec<Triangle>>) -> Solid {
        let mut from = 0;
        let boxes = objects
            .iter()
            .filter(|object| !object.is_empty())
            .map(|object| {
                let ends = |k: usize, start: f32, pick: fn(f32, f32) -> f32| {
                    object.iter().flatten().map(|p| p[k]).fold(start, pick)
                };
                let triangles = from..from + object.len();
                from = triangles.end;
                Object {
                    triangles,
                    least: [0, 1, 2]
                        .map(|k| ends(k, if k == 2 { 0.0 } else { f32::MAX }, f32::min)),
                    most: [0, 1, 2].map(|k| ends(k, f32::MIN, f32::max)),
                }
            });
        let boxes: Vec<Object> = boxes.collect();
        let triangles: Vec<Triangle> = objects.into_iter().flatten().collect();
        let all = || triangles.iter().flatten();
        let least = [0, 1].map(|k| all().map(|p| p[k]).fold(f32::MAX, f32::min));
        let most = [0, 1].map(|k| all().map(|p| p[k]).fold(f32::MIN, f32::max));
        if triangles.is_empty() {
            return Solid::default();
        }
        let size = [0, 1].map(|k| ((most[k] - least[k]) / SQUARE) as usize + 1);
        let mut squares = vec![Vec::new(); size[0] * size[1]];
        for (number, triangle) in triangles.iter().enumerate() {
            let range = |k: usize| {
                let at = |p: &[f32; 3]| ((p[k] - least[k]) / SQUARE) as usize;
                let (a, b, c) = (at(&triangle[0]), at(&triangle[1]), at(&triangle[2]));
                a.min(b).min(c)..=a.max(b).max(c)
            };
            for y in range(1) {
                for x in range(0) {
                    squares[y * size[0] + x].push(number as u32);
                }
            }
        }
        Solid {
            triangles,
            objects: boxes,
            corner: least,
            size,
            squares,
        }
    }

    /// Whether `at` is within an object: its walls all round it. They have no floors, so each counts
    /// with its picture in the ground. Under a roof on pillars is not within, in a tunnel is.
    pub fn is_within(&self, at: [f32; 3]) -> bool {
        self.objects.iter().any(|object| {
            let boxed = (0..3).all(|k| (object.least[k]..=object.most[k]).contains(&at[k]));
            let under = [at[0], at[1], -at[2]];
            let one = |t: &Triangle| fills(t, at) + fills(t, under);
            boxed
                && self.triangles[object.triangles.clone()]
                    .iter()
                    .map(one)
                    .sum::<f32>()
                    > WITHIN
        })
    }

    /// Goes through the squares under the line from `from` to `to`, nearest first, and gives each
    /// its triangles and how much of the line lies before its far side, until `each` says stop.
    fn along(&self, from: [f32; 3], to: [f32; 3], mut each: impl FnMut(&[u32], f32) -> bool) {
        if self.squares.is_empty() {
            return;
        }
        let way = less(to, from);
        // The part of the line over the squares.
        let (mut first, mut last) = (0.0f32, 1.0f32);
        for k in 0..2 {
            let (low, high) = (
                self.corner[k],
                self.corner[k] + self.size[k] as f32 * SQUARE,
            );
            if way[k].abs() < 1e-9 {
                if from[k] < low || from[k] > high {
                    return;
                }
                continue;
            }
            let (a, b) = ((low - from[k]) / way[k], (high - from[k]) / way[k]);
            first = first.max(a.min(b));
            last = last.min(a.max(b));
        }
        if first > last {
            return;
        }
        let start = between(from, to, first);
        let square = |k: usize| {
            let at = ((start[k] - self.corner[k]) / SQUARE).floor() as i32;
            at.clamp(0, self.size[k] as i32 - 1)
        };
        let mut at = [square(0), square(1)];
        let step = [0, 1].map(|k| if way[k] < 0.0 { -1 } else { 1 });
        let edge = |at: i32, k: usize| {
            if way[k].abs() < 1e-9 {
                return f32::INFINITY;
            }
            let side = (at + i32::from(step[k] > 0)) as f32 * SQUARE + self.corner[k];
            (side - from[k]) / way[k]
        };
        loop {
            let next = [edge(at[0], 0), edge(at[1], 1)];
            let k = usize::from(next[1] < next[0]);
            let here = &self.squares[at[1] as usize * self.size[0] + at[0] as usize];
            if each(here, next[k]) || next[k] >= last {
                return;
            }
            at[k] += step[k];
            if !(0..self.size[k] as i32).contains(&at[k]) {
                return;
            }
        }
    }

    fn through(&self, number: u32, from: [f32; 3], way: [f32; 3]) -> Option<Hit> {
        let [a, b, c] = self.triangles[number as usize];
        let (ab, ac) = (less(b, a), less(c, a));
        let p = cross(way, ac);
        let size = dot(ab, p);
        if size.abs() < 1e-9 {
            return None;
        }
        let off = less(from, a);
        let u = dot(off, p) / size;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let q = cross(off, ab);
        let v = dot(way, q) / size;
        if v < 0.0 || u + v > 1.0 {
            return None;
        }
        let part = dot(ac, q) / size;
        // The scene's triangles go round to the left as seen from outside.
        (0.0..=1.0).contains(&part).then_some(Hit {
            part,
            enters: size > 0.0,
        })
    }

    /// Where the line from `from` to `to` first goes through a triangle that `counts`, given where.
    pub fn first(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        counts: impl Fn([f32; 3]) -> bool,
    ) -> Option<Hit> {
        let way = less(to, from);
        let mut best: Option<Hit> = None;
        self.along(from, to, |numbers, until| {
            for &number in numbers {
                if let Some(hit) = self.through(number, from, way)
                    && best.is_none_or(|best| hit.part < best.part)
                    && counts(between(from, to, hit.part))
                {
                    best = Some(hit);
                }
            }
            best.is_some_and(|best| best.part <= until)
        });
        best
    }

    /// Whether nothing stands between `from` and `to`.
    pub fn is_clear(&self, from: [f32; 3], to: [f32; 3]) -> bool {
        self.first(from, to, |_| true).is_none()
    }

    /// Every triangle the line goes through, the nearest first.
    pub fn all(&self, from: [f32; 3], to: [f32; 3]) -> Vec<Hit> {
        let way = less(to, from);
        let mut seen: Vec<u32> = Vec::new();
        self.along(from, to, |numbers, _| {
            seen.extend(numbers);
            false
        });
        seen.sort_unstable();
        seen.dedup();
        let hits = seen.iter().filter_map(|&n| self.through(n, from, way));
        let mut hits: Vec<Hit> = hits.collect();
        hits.sort_by(|a, b| a.part.total_cmp(&b.part));
        hits
    }
}
