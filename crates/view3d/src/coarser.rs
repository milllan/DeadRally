//! A model with fewer triangles for where it is small in the picture: a car has some 20,000, which the
//! tilted camera shows on a few ten thousand pixels, and four of them cost a small chip more than all the
//! rest of the world. One corner after the other is drawn into a neighbour, first those that are missed
//! least: by the planes of the triangles round it (Garland and Heckbert's quadrics). Those at the end of
//! a piece of the model's picture stay, so that no gap opens and no colour runs over.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use crate::maths::Vec3;
use crate::model::{FLOATS, Part};

/// What a bend of the surface's own way counts beside a bend of its shape, in metres.
const BEND: f32 = 0.02;

/// The squares of the distances from a place to some planes, summed: the ten numbers of that.
#[derive(Clone, Copy, Default)]
struct Planes([f32; 10]);

impl Planes {
    fn of(way: Vec3, on: Vec3) -> Planes {
        let [a, b, c] = way.0;
        let d = -way.dot(on);
        let numbers = [
            a * a,
            a * b,
            a * c,
            a * d,
            b * b,
            b * c,
            b * d,
            c * c,
            c * d,
        ];
        let mut planes = Planes::default();
        planes.0[..9].copy_from_slice(&numbers);
        planes.0[9] = d * d;
        planes
    }

    fn add(&mut self, other: &Planes) {
        for (own, other) in self.0.iter_mut().zip(other.0) {
            *own += other;
        }
    }

    fn off(&self, Vec3([x, y, z]): Vec3) -> f32 {
        let [aa, ab, ac, ad, bb, bc, bd, cc, cd, dd] = self.0;
        let twice = ab * x * y + ac * x * z + ad * x + bc * y * z + bd * y + cd * z;
        (aa * x * x + bb * y * y + cc * z * z + dd + 2.0 * twice).max(0.0)
    }
}

/// A corner to be drawn into another: how much that is missed, in steps, and the state of the corner that
/// was worked out for.
type Wish = Reverse<(u32, u32, u32, u32)>;

struct Mesh<'a> {
    corners: &'a [[f32; FLOATS]],
    triangles: Vec<Option<[u32; 3]>>,
    /// Each corner's triangles, planes and state, and whether it stays.
    round: Vec<Vec<u32>>,
    planes: Vec<Planes>,
    state: Vec<u32>,
    stays: Vec<bool>,
}

impl Mesh<'_> {
    fn place(&self, at: u32) -> Vec3 {
        let [x, y, z, ..] = self.corners[at as usize];
        Vec3([x, y, z])
    }

    /// As long as twice the triangle is large.
    fn way(&self, [a, b, c]: [u32; 3]) -> Vec3 {
        let [a, b, c] = [a, b, c].map(|at| self.place(at));
        (b - a).cross(c - a)
    }

    fn triangles_of(&self, corner: u32) -> impl Iterator<Item = [u32; 3]> {
        let round = self.round[corner as usize].iter();
        round.filter_map(|&at| self.triangles[at as usize])
    }

    /// The neighbour that `corner` is missed least in, and how much, in metres.
    fn wish(&self, corner: u32) -> Option<(f32, u32)> {
        if self.stays[corner as usize] {
            return None;
        }
        let own = &self.planes[corner as usize];
        let looks = |at: u32| Vec3(std::array::from_fn(|k| self.corners[at as usize][3 + k]));
        let mut best: Option<(f32, u32)> = None;
        for next in self.triangles_of(corner).flatten() {
            if next == corner || best.is_some_and(|(_, known)| known == next) {
                continue;
            }
            let bend = 1.0 - looks(corner).dot(looks(next));
            let missed = own.off(self.place(next)).sqrt() + bend * BEND;
            if best.is_some_and(|(least, _)| least <= missed) {
                continue;
            }
            // No triangle may turn over, nor become a sliver.
            let fits = self.triangles_of(corner).all(|three| {
                if three.contains(&next) {
                    return true;
                }
                let new = self.way(three.map(|at| if at == corner { next } else { at }));
                let old = self.way(three);
                new.dot(old) > 0.5 * new.length() * old.length() && new.length() > 1e-7
            });
            if fits {
                best = Some((missed, next));
            }
        }
        best
    }

    fn ask(&self, corner: u32, wishes: &mut BinaryHeap<Wish>, most: f32) {
        if let Some((missed, next)) = self.wish(corner).filter(|(missed, _)| *missed < most) {
            let steps = (missed * 1e6) as u32;
            wishes.push(Reverse((steps, corner, next, self.state[corner as usize])));
        }
    }

    /// Draws `corner` into `next`; those round it now.
    fn draw_in(&mut self, corner: u32, next: u32) -> Vec<u32> {
        let planes = self.planes[corner as usize];
        self.planes[next as usize].add(&planes);
        for at in std::mem::take(&mut self.round[corner as usize]) {
            let Some(three) = &mut self.triangles[at as usize] else {
                continue;
            };
            if three.contains(&next) {
                self.triangles[at as usize] = None;
            } else {
                *three = three.map(|at| if at == corner { next } else { at });
                self.round[next as usize].push(at);
            }
        }
        let triangles = &self.triangles;
        self.round[next as usize].retain(|&at| triangles[at as usize].is_some());
        let mut near: Vec<u32> = self.triangles_of(next).flatten().collect();
        near.sort_unstable();
        near.dedup();
        near
    }
}

/// The corners at the end of a piece: where the shape ends, or another piece begins in the same place.
fn ends(part: &Part, corners: &[[f32; FLOATS]]) -> Vec<bool> {
    let place = |corner: &[f32; FLOATS]| [0, 1, 2].map(|k| corner[k].to_bits());
    let mut in_place: BTreeMap<[u32; 3], u32> = BTreeMap::new();
    for corner in corners {
        *in_place.entry(place(corner)).or_default() += 1;
    }
    let mut ends: Vec<bool> = corners
        .iter()
        .map(|corner| in_place[&place(corner)] > 1)
        .collect();
    let mut sides: BTreeMap<[u32; 2], u32> = BTreeMap::new();
    for &[a, b, c] in part.order.as_chunks::<3>().0 {
        for side in [[a, b], [b, c], [c, a]] {
            *sides
                .entry([side[0].min(side[1]), side[0].max(side[1])])
                .or_default() += 1;
        }
    }
    for ([a, b], triangles) in sides {
        if triangles != 2 {
            ends[a as usize] = true;
            ends[b as usize] = true;
        }
    }
    ends
}

/// The order of the corners of `part` with none missed by more than `most` metres.
pub fn coarser(part: &Part, most: f32) -> Vec<u32> {
    let corners = part.corners.as_chunks::<FLOATS>().0;
    let triangles = part.order.as_chunks::<3>().0;
    let mut mesh = Mesh {
        corners,
        triangles: triangles.iter().copied().map(Some).collect(),
        round: vec![Vec::new(); corners.len()],
        planes: vec![Planes::default(); corners.len()],
        state: vec![0; corners.len()],
        stays: ends(part, corners),
    };
    for (number, &three) in (0..).zip(triangles) {
        let planes = Planes::of(mesh.way(three).unit(), mesh.place(three[0]));
        for at in three {
            mesh.round[at as usize].push(number);
            mesh.planes[at as usize].add(&planes);
        }
    }
    let mut wishes = BinaryHeap::new();
    for corner in 0..corners.len() as u32 {
        mesh.ask(corner, &mut wishes, most);
    }
    while let Some(Reverse((_, corner, next, state))) = wishes.pop() {
        if mesh.state[corner as usize] != state {
            continue;
        }
        mesh.state[corner as usize] += 1;
        for near in mesh.draw_in(corner, next) {
            mesh.state[near as usize] += 1;
            mesh.ask(near, &mut wishes, most);
        }
    }
    mesh.triangles.into_iter().flatten().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wavy sheet of many small squares: nearly all go where it is flat, its rim stays whole, and it
    /// is as high as before.
    #[test]
    fn it_has_fewer_triangles_and_the_same_shape() {
        const SIDE: usize = 80;
        let mut part = Part {
            name: String::new(),
            corners: Vec::new(),
            order: Vec::new(),
            at: Vec3::default(),
            wheel: None,
        };
        let high = |x: f32| if x > 0.5 { (x * 12.0).sin() * 0.1 } else { 0.0 };
        for at in 0..(SIDE + 1) * (SIDE + 1) {
            let [x, z] = [at % (SIDE + 1), at / (SIDE + 1)].map(|at| at as f32 / SIDE as f32);
            part.corners.extend([x, high(x), z, 0.0, 1.0, 0.0, x, z]);
        }
        for at in 0..SIDE * SIDE {
            let corner = (at / SIDE * (SIDE + 1) + at % SIDE) as u32;
            let down = corner + SIDE as u32 + 1;
            part.order
                .extend([corner, down, corner + 1, corner + 1, down, down + 1]);
        }
        let order = coarser(&part, 0.004);
        assert!(order.len() * 6 < part.order.len(), "{}", order.len());
        let place = |at: u32| {
            let corner = &part.corners[at as usize * FLOATS..];
            Vec3::new(corner[0], corner[1], corner[2])
        };
        let mut area = 0.0;
        for three in order.as_chunks::<3>().0 {
            let [a, b, c] = three.map(place);
            let way = (b - a).cross(c - a);
            assert!(way.0[1] > 0.0, "turned over");
            area += way.0[1] * 0.5;
            let middle = (a + b + c) * (1.0 / 3.0);
            assert!((middle.0[1] - high(middle.0[0])).abs() < 0.03, "{middle:?}");
        }
        assert!((area - 1.0).abs() < 1e-3, "{area}");
    }
}
