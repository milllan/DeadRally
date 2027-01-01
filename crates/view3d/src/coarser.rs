//! A model with fewer triangles for where it is small in the picture: a car has some 20,000, which the
//! tilted camera shows on a few ten thousand pixels, and four of them cost a small chip more than all the
//! rest of the world. One corner after the other is drawn into a neighbour, first those that are missed
//! least: by the planes of the triangles round it (Garland and Heckbert's quadrics). Where pieces of the
//! model's picture meet there are several corners in one place; those go on along the pieces' sides
//! together, so that no gap opens and no colour runs over.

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

/// A place to be drawn into another: how much that is missed, in steps, and the state of the place that was
/// worked out for.
type Wish = Reverse<(u32, u32, u32, u32)>;

/// The corners in one place, one for each piece of the picture or bend that meets another there. They go
/// together or not at all.
#[derive(Default)]
struct Place {
    corners: Vec<u32>,
    planes: Planes,
    state: u32,
}

struct Mesh<'a> {
    corners: &'a [[f32; FLOATS]],
    triangles: Vec<Option<[u32; 3]>>,
    /// Each corner's triangles, and its place.
    round: Vec<Vec<u32>>,
    place_of: Vec<u32>,
    places: Vec<Place>,
}

impl Mesh<'_> {
    fn at(&self, corner: u32) -> Vec3 {
        corner_at(self.corners, corner)
    }

    /// As long as twice the triangle is large.
    fn way(&self, [a, b, c]: [u32; 3]) -> Vec3 {
        let [a, b, c] = [a, b, c].map(|corner| self.at(corner));
        (b - a).cross(c - a)
    }

    fn triangles_of(&self, corner: u32) -> impl Iterator<Item = [u32; 3]> {
        let round = self.round[corner as usize].iter();
        round.filter_map(|&at| self.triangles[at as usize])
    }

    /// The places next to one.
    fn near(&self, place: u32) -> Vec<u32> {
        let corners = self.places[place as usize].corners.iter();
        let near = corners.flat_map(|&corner| self.triangles_of(corner).flatten());
        let mut near: Vec<u32> = near.map(|at| self.place_of[at as usize]).collect();
        near.sort_unstable();
        near.dedup();
        near.retain(|&other| other != place);
        near
    }

    /// Which corner of place `to` each one of `place` goes into: its neighbour there. None if one has no
    /// neighbour there, for it would leave its piece, or two.
    fn pairs(&self, place: u32, to: u32) -> Option<Vec<(u32, u32)>> {
        let pair = |&corner: &u32| {
            let next = self.triangles_of(corner).flatten();
            let mut next = next.filter(|&next| self.place_of[next as usize] == to);
            let first = next.next()?;
            next.all(|other| other == first).then_some((corner, first))
        };
        self.places[place as usize]
            .corners
            .iter()
            .map(pair)
            .collect()
    }

    /// The place next to it that `place` is missed least in, and how much, in metres.
    fn wish(&self, place: u32) -> Option<(f32, u32)> {
        let own = &self.places[place as usize];
        let looks = |at: u32| Vec3(std::array::from_fn(|k| self.corners[at as usize][3 + k]));
        let mut best: Option<(f32, u32)> = None;
        for to in self.near(place) {
            let Some(pairs) = self.pairs(place, to) else {
                continue;
            };
            let Some(&(_, there)) = pairs.first() else {
                continue;
            };
            let bends = pairs.iter().map(|&(a, b)| 1.0 - looks(a).dot(looks(b)));
            let missed = own.planes.off(self.at(there)).sqrt() + bends.fold(0.0, f32::max) * BEND;
            if best.is_some_and(|(least, _)| least <= missed) {
                continue;
            }
            // No triangle may turn over, nor become a sliver.
            let fits = |&(corner, next): &(u32, u32)| {
                self.triangles_of(corner).all(|three| {
                    if three.contains(&next) {
                        return true;
                    }
                    let new = self.way(three.map(|at| if at == corner { next } else { at }));
                    let old = self.way(three);
                    new.dot(old) > 0.5 * new.length() * old.length() && new.length() > 1e-7
                })
            };
            if pairs.iter().all(fits) {
                best = Some((missed, to));
            }
        }
        best
    }

    fn ask(&self, place: u32, wishes: &mut BinaryHeap<Wish>, most: f32) {
        if let Some((missed, to)) = self.wish(place).filter(|(missed, _)| *missed < most) {
            let steps = (missed * 1e6) as u32;
            wishes.push(Reverse((
                steps,
                place,
                to,
                self.places[place as usize].state,
            )));
        }
    }

    /// Draws `place` into `to`.
    fn draw_in(&mut self, place: u32, to: u32) {
        let Some(pairs) = self.pairs(place, to) else {
            return;
        };
        for (corner, next) in pairs {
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
        }
        let planes = std::mem::take(&mut self.places[place as usize]).planes;
        self.places[to as usize].planes.add(&planes);
        // What is left without a triangle holds nothing up.
        let (triangles, round) = (&self.triangles, &mut self.round);
        self.places[to as usize].corners.retain(|&corner| {
            round[corner as usize].retain(|&at| triangles[at as usize].is_some());
            !round[corner as usize].is_empty()
        });
    }
}

/// The corners' places, by number, and how many there are.
fn places(corners: &[[f32; FLOATS]]) -> (Vec<u32>, Vec<Place>) {
    let mut known: BTreeMap<[u32; 3], u32> = BTreeMap::new();
    let mut places: Vec<Place> = Vec::new();
    let place_of = (0..).zip(corners).map(|(number, corner)| {
        let at = [0, 1, 2].map(|k| corner[k].to_bits());
        let place = *known.entry(at).or_insert_with(|| {
            places.push(Place::default());
            places.len() as u32 - 1
        });
        places[place as usize].corners.push(number);
        place
    });
    (place_of.collect(), places)
}

/// The order of the corners of `part` with none missed by more than `most` metres.
pub fn coarser(part: &Part, most: f32) -> Vec<u32> {
    let corners = part.corners.as_chunks::<FLOATS>().0;
    let triangles = part.order.as_chunks::<3>().0;
    let (place_of, places) = places(corners);
    let mut mesh = Mesh {
        corners,
        triangles: triangles.iter().copied().map(Some).collect(),
        round: vec![Vec::new(); corners.len()],
        place_of,
        places,
    };
    let mut sides: BTreeMap<[u32; 2], u32> = BTreeMap::new();
    let sides_of = |[a, b, c]: [u32; 3]| [[a, b], [b, c], [c, a]];
    let side = |[a, b]: [u32; 2]| [a.min(b), a.max(b)];
    for &three in triangles {
        for two in sides_of(three) {
            *sides.entry(side(two)).or_default() += 1;
        }
    }
    for (number, &three) in (0..).zip(triangles) {
        let way = mesh.way(three).unit();
        let mut add = |corner: u32, planes: &Planes| {
            let place = mesh.place_of[corner as usize] as usize;
            mesh.places[place].planes.add(planes);
        };
        let planes = Planes::of(way, corner_at(corners, three[0]));
        for at in three {
            add(at, &planes);
        }
        // The end of a piece stays where it is: a plane stands on it.
        for two in sides_of(three)
            .into_iter()
            .filter(|&two| sides[&side(two)] != 2)
        {
            let [a, b] = two.map(|at| corner_at(corners, at));
            let stands = Planes::of(way.cross(b - a).unit(), a);
            add(two[0], &stands);
            add(two[1], &stands);
        }
        for at in three {
            mesh.round[at as usize].push(number);
        }
    }
    // Corners that no triangle has would keep the others of their place.
    let round = &mesh.round;
    for place in &mut mesh.places {
        place
            .corners
            .retain(|&corner| !round[corner as usize].is_empty());
    }
    let mut wishes = BinaryHeap::new();
    for place in 0..mesh.places.len() as u32 {
        mesh.ask(place, &mut wishes, most);
    }
    while let Some(Reverse((_, place, to, state))) = wishes.pop() {
        if mesh.places[place as usize].state != state {
            continue;
        }
        mesh.draw_in(place, to);
        // Its own wishes are void, and so are those of all round it.
        mesh.places[place as usize].state = state + 1;
        let mut round = mesh.near(to);
        round.push(to);
        for near in round {
            mesh.places[near as usize].state += 1;
            mesh.ask(near, &mut wishes, most);
        }
    }
    mesh.triangles.into_iter().flatten().flatten().collect()
}

fn corner_at(corners: &[[f32; FLOATS]], at: u32) -> Vec3 {
    let [x, y, z, ..] = corners[at as usize];
    Vec3([x, y, z])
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
