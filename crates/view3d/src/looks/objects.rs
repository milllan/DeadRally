//! The scene's objects taken apart: which of their triangles are one wall, whether that is a house's, a
//! rock's or a tree's, and what is in each cell of a house's wall ([`super::facades`]).

use std::collections::{BTreeMap, BTreeSet};

use deadrally_core::world::{Face, Track3d};

use super::facades::Cell;
use super::space::{
    V3, add, cross, dot, encoded_part, length, linear, mixed, part, places, sub, times, unit,
};
use crate::place::Place;

/// Triangles of an object that are in one plane and hang together.
#[derive(Clone, Debug)]
pub struct Group {
    pub faces: Vec<usize>,
    pub normal: V3,
    /// Right and up along it.
    pub right: V3,
    pub low: [f32; 2],
    pub high: [f32; 2],
    pub area: f32,
}

impl Group {
    pub fn size(&self) -> [f32; 2] {
        [self.high[0] - self.low[0], self.high[1] - self.low[1]]
    }

    pub fn stands(&self) -> bool {
        self.normal[1].abs() < 0.25
    }

    /// Where a point is on it.
    pub fn on(&self, at: V3) -> [f32; 2] {
        [dot(at, self.right) - self.low[0], at[1] - self.low[1]]
    }
}

pub struct Object {
    pub index: usize,
    pub faces: Vec<usize>,
    pub groups: Vec<Group>,
    pub top: f32,
    pub low: V3,
    pub high: V3,
}

pub fn is_green(face: &Face) -> bool {
    face.colours.iter().all(|&[r, g, b]| {
        let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
        g > 12 && g * 10 > r * 12 && g * 10 > b * 13
    })
}

pub fn objects(faces: &[Face], places: &[[V3; 3]]) -> Vec<Object> {
    let count = faces.iter().map(|face| face.object + 1).max().unwrap_or(0);
    let mut own = vec![Vec::new(); count];
    for (number, face) in faces.iter().enumerate() {
        own[face.object].push(number);
    }
    let objects = own
        .into_iter()
        .enumerate()
        .filter(|(_, own)| !own.is_empty());
    let objects = objects.map(|(index, own)| {
        let points = || own.iter().flat_map(|&face| places[face]);
        let of = |of: fn(f32, f32) -> f32, from: f32| {
            points().fold([from; 3], |all, at| {
                std::array::from_fn(|k| of(all[k], at[k]))
            })
        };
        let (low, high) = (of(f32::min, f32::MAX), of(f32::max, f32::MIN));
        Object {
            index,
            groups: groups(&own, places),
            faces: own,
            top: high[1],
            low,
            high,
        }
    });
    objects.collect()
}

fn normal([a, b, c]: [V3; 3]) -> (V3, f32) {
    let across = cross(sub(b, a), sub(c, a));
    let long = length(across);
    (times(across, 1.0 / long.max(1e-9)), long / 2.0)
}

fn groups(own: &[usize], places: &[[V3; 3]]) -> Vec<Group> {
    let near = |a: V3, b: V3| length(sub(a, b)) < 0.03;
    let mut left: Vec<(usize, V3, f32)> = own
        .iter()
        .map(|&face| {
            let (normal, area) = normal(places[face]);
            (face, normal, area)
        })
        .collect();
    let mut groups = Vec::new();
    while let Some((first, normal, area)) = left.pop() {
        let mut group = Group {
            faces: vec![first],
            normal,
            right: unit(cross([0.0, 1.0, 0.0], normal)),
            low: [f32::MAX; 2],
            high: [f32::MIN; 2],
            area,
        };
        if group.right == [0.0; 3] || normal[1].abs() > 0.999 {
            group.right = [1.0, 0.0, 0.0];
        }
        let level = dot(places[first][0], normal);
        let mut next = 0;
        while let Some(&face) = group.faces.get(next) {
            next += 1;
            let mut at = 0;
            while at < left.len() {
                let (other, its, area) = left[at];
                let in_plane = dot(its, normal) > 0.995
                    && places[other]
                        .iter()
                        .all(|&point| (dot(point, normal) - level).abs() < 0.08);
                let touches = || {
                    let corners = places[face].iter();
                    let shared = corners.filter(|&&a| places[other].iter().any(|&b| near(a, b)));
                    shared.count() >= 1
                };
                if in_plane && touches() {
                    group.faces.push(other);
                    group.area += area;
                    left.swap_remove(at);
                } else {
                    at += 1;
                }
            }
        }
        for at in group.faces.iter().flat_map(|&face| places[face]) {
            for (k, value) in [dot(at, group.right), at[1]].into_iter().enumerate() {
                group.low[k] = group.low[k].min(value);
                group.high[k] = group.high[k].max(value);
            }
        }
        group.faces.sort_unstable();
        groups.push(group);
    }
    groups
}

impl Object {
    /// Whether somebody could live or work in it: it stands on the ground with walls that are as
    /// long and as high as a room at least, on more than one side.
    pub fn is_house(&self, place: Place) -> bool {
        if matches!(place, Place::Rock) {
            return false;
        }
        let mut sides: Vec<V3> = Vec::new();
        let (mut large, mut all) = (0.0, 0.0);
        for group in self.groups.iter().filter(|group| group.stands()) {
            all += group.area;
            let [long, high] = group.size();
            let filled = group.area / (long * high).max(1e-3);
            if long >= 3.0 && high >= 1.7 && filled > 0.55 {
                large += group.area;
                if group.low[1] < 0.8 && sides.iter().all(|&side| dot(side, group.normal) < 0.8) {
                    sides.push(group.normal);
                }
            }
        }
        self.top >= 4.6 && sides.len() >= 2 && large > all * 0.45
    }

    /// How much of it is green.
    pub fn grown(&self, (faces, places): (&[Face], &[[V3; 3]])) -> f32 {
        let (mut green, mut all) = (0.0, 1e-3);
        for &face in &self.faces {
            let (_, area) = normal(places[face]);
            all += area;
            green += if is_green(&faces[face]) { area } else { 0.0 };
        }
        green / all
    }

    /// Its colour all in all, or that of its leaves, without what is black.
    pub fn usual_colour(&self, (faces, places): (&[Face], &[[V3; 3]]), leaves: bool) -> [f32; 3] {
        let (mut sum, mut all) = ([0.0; 3], 1e-3);
        for &face in &self.faces {
            let colour = faces[face].colours[0];
            if colour.iter().any(|&part| part > 13) && is_green(&faces[face]) == leaves {
                let (_, area) = normal(places[face]);
                for (sum, part) in sum.iter_mut().zip(colour) {
                    *sum += f32::from(part) * area;
                }
                all += area;
            }
        }
        sum.map(|part| part / all)
    }

    /// The colour of its leaves where the light falls on them: the original paints those on the other side
    /// nearly black.
    pub fn lit_leaves(&self, (faces, places): (&[Face], &[[V3; 3]])) -> [f32; 3] {
        let (mut sum, mut all) = ([0.0; 3], 1e-3);
        for &face in self.faces.iter().filter(|&&face| is_green(&faces[face])) {
            let colour = faces[face].colours[0].map(f32::from);
            let much = normal(places[face]).1 * colour[1] * colour[1];
            for (sum, part) in sum.iter_mut().zip(colour) {
                *sum += part * much;
            }
            all += much;
        }
        sum.map(|part| part / all)
    }

    /// What of it is not trunk as one sees it from above, all in all.
    pub fn seen_from_above(
        &self,
        (faces, places): (&[Face], &[[V3; 3]]),
        is_trunk: impl Fn(&usize) -> bool,
    ) -> [f32; 3] {
        let (mut sum, mut all) = ([0.0; 3], 1e-3);
        for &face in self.faces.iter().filter(|face| !is_trunk(face)) {
            let (normal, area) = normal(places[face]);
            let much = normal[1].max(0.0) * area;
            sum = add(sum, times(faces[face].colours[0].map(linear), much));
            all += much;
        }
        sum.map(|part| encoded_part(part / all) * 255.0)
    }

    /// Each face's corners' normals and `colours`, those of the faces round a point smoothed where they
    /// are not too far apart.
    pub fn soft(
        &self,
        places: &[[V3; 3]],
        colours: impl Fn(usize) -> [u8; 3],
    ) -> Vec<[(V3, [u8; 3]); 3]> {
        let own = self.faces.iter().map(|&f| (normal(places[f]), colours(f)));
        let own: Vec<((V3, f32), [u8; 3])> = own.collect();
        let soft = |face: usize, at: V3| {
            let (mut way, mut colour, mut all) = ([0.0; 3], [0.0; 3], 0.0);
            for (other, &((normal, area), its)) in self.faces.iter().zip(&own) {
                let shares = places[*other].iter().any(|&p| length(sub(p, at)) < 0.03);
                if shares && dot(normal, own[face].0.0) > 0.45 {
                    let area = area.max(1e-4);
                    way = add(way, times(normal, area));
                    colour = add(colour, times(its.map(f32::from), area));
                    all += area;
                }
            }
            (unit(way), colour.map(|part| (part / all) as u8))
        };
        self.faces
            .iter()
            .enumerate()
            .map(|(n, &face)| places[face].map(|at| soft(n, at)))
            .collect()
    }

    /// What is in each cell of `group`: nothing where the wall is not all there, or something
    /// stands right in front of it.
    pub fn cells(
        &self,
        group: &Group,
        (grid, [columns, rows]): ([f32; 4], [usize; 2]),
        (all, places): (&[Object], &[[V3; 3]]),
        (place, seed): (Place, u32),
    ) -> Vec<u8> {
        let on_ground = group.low[1] < 0.8;
        // What the whole house is like.
        let own = |k: u32| part(self.index as u32, 400 + k);
        let works = matches!(place, Place::Works) || own(0) < 0.3;
        let alive = if matches!(place, Place::City) {
            0.34
        } else {
            0.16
        };
        let wall_at = |u: f32, v: f32| {
            let along = times(group.right, u + group.low[0]);
            // Up the wall, which may lean.
            let up = v + group.low[1];
            let level = dot(places[group.faces[0]][0], group.normal);
            let flat = add(along, [0.0, up, 0.0]);
            add(flat, times(group.normal, level - dot(flat, group.normal)))
        };
        let door = (part(seed, 1) * columns as f32) as usize;
        // Nobody lives in a wall: what is thinner than a room has no more than a hole or two.
        let [long, high] = group.size();
        let middle = wall_at(long / 2.0, high / 2.0);
        let inwards = times(group.normal, -1.0);
        let is_thin = self.stops((add(middle, times(inwards, 0.05)), inwards), 2.4, places);
        let mut cells = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            for column in 0..columns {
                let chance = mixed(seed, (row * 256 + column) as u32);
                let of = |k: u32| part(chance, k);
                let (u, v) = (
                    grid[0] + (column as f32 + 0.5) * grid[2],
                    grid[1] + (row as f32 + 0.5) * grid[3],
                );
                let (du, dv) = (grid[2] * 0.36, grid[3] * 0.36);
                let is_there = [
                    (0.0, 0.0),
                    (-1.0, -1.0),
                    (1.0, -1.0),
                    (-1.0, 1.0),
                    (1.0, 1.0),
                ]
                .iter()
                .all(|&(x, y)| {
                    let at = wall_at(u + x * du, v + y * dv);
                    group
                        .faces
                        .iter()
                        .any(|&face| holds(places[face], at, group.normal))
                });
                let is_free = is_there && {
                    let from = add(wall_at(u, v), times(group.normal, 0.05));
                    !all.iter()
                        .any(|other| other.stops((from, group.normal), 1.6, places))
                };
                let what = if !is_free {
                    Cell::Blank
                } else if is_thin {
                    match of(6) {
                        x if x < 0.05 => Cell::Vent,
                        x if x < 0.10 && row > 0 => Cell::Boarded,
                        _ => Cell::Blank,
                    }
                } else if row == 0 && on_ground {
                    if works && columns > 1 && column % 3 == door % 3 {
                        Cell::Shutter
                    } else if column == door {
                        Cell::Door
                    } else if of(1) < 0.45 {
                        Cell::Blank
                    } else if of(2) < 0.35 {
                        Cell::Boarded
                    } else {
                        Cell::Window
                    }
                } else if works {
                    // A row of windows high up, and air for the machines.
                    match () {
                        () if (row + column).is_multiple_of(5) && of(3) < 0.6 => Cell::Vent,
                        () if row + 1 == rows || part(seed, 30 + row as u32) < 0.35 => {
                            if of(4) < alive * 0.8 {
                                Cell::Lit
                            } else {
                                Cell::Window
                            }
                        }
                        () => Cell::Blank,
                    }
                } else {
                    match of(5) {
                        x if x < alive => Cell::Lit,
                        x if x < alive + 0.08 => Cell::Boarded,
                        _ => Cell::Window,
                    }
                };
                cells.push(what as u8 | (chance >> 9) as u8 & 0xF8);
            }
        }
        cells
    }

    /// Whether a line from a point goes through it within `far`.
    fn stops(&self, (from, along): (V3, V3), far: f32, places: &[[V3; 3]]) -> bool {
        let near = (0..3).all(|k| from[k] > self.low[k] - far && from[k] < self.high[k] + far);
        near && self.faces.iter().any(|&face| {
            let [a, b, c] = places[face];
            let (normal, _) = normal([a, b, c]);
            let towards = dot(along, normal);
            if towards.abs() < 1e-4 {
                return false;
            }
            let at = dot(sub(a, from), normal) / towards;
            (0.0..far).contains(&at) && holds([a, b, c], add(from, times(along, at)), normal)
        })
    }
}

/// Whether the sides of what has these triangles go every which way, as rocks' do.
pub fn is_rough(own: &[[V3; 3]]) -> bool {
    let (mut odd, mut all) = (0.0, 0.0);
    for &face in own {
        let (normal, area) = normal(face);
        all += area;
        let up = normal[1].abs();
        if (0.12..0.97).contains(&up) {
            odd += area;
        }
    }
    let side = |k: usize| {
        let side = own.iter().flatten().map(|at| at[k]);
        let (low, high) = side.fold((f32::MAX, f32::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        });
        high - low
    };
    let wide = side(0).max(side(2));
    odd > all * 0.4 && wide > 1.5 && own.len() > 6 && !is_turned(own, wide)
}

/// Whether it is round and made as if turned on a lathe, in a few rings of corners: the desert's barrels, whose
/// rings have a colour each. No rock is: one of circuit 4 has two rings too, but no two corners as far from their
/// middle.
fn is_turned(own: &[[V3; 3]], wide: f32) -> bool {
    const RINGS: std::ops::RangeInclusive<usize> = 2..=6;
    const ROUND: usize = 6;
    let mut rings: BTreeMap<i32, BTreeSet<[i32; 2]>> = BTreeMap::new();
    let whole = |part: f32| (part * 20.0).round() as i32;
    for &[x, y, z] in own.iter().flatten() {
        rings
            .entry(whole(y))
            .or_default()
            .insert([whole(x), whole(z)]);
    }
    // A barrel's corners are at most a fifth nearer to its middle than others.
    let is_circle = |ring: &BTreeSet<[i32; 2]>| {
        let share = 1.0 / ring.len() as f32;
        let middle = [0, 1].map(|k| ring.iter().map(|at| at[k] as f32).sum::<f32>() * share);
        let far = ring
            .iter()
            .map(|at| (at[0] as f32 - middle[0]).hypot(at[1] as f32 - middle[1]));
        let (least, most) = far.fold((f32::MAX, 0.0f32), |(low, high), far| {
            (low.min(far), high.max(far))
        });
        ring.len() >= ROUND && least > most * 0.7
    };
    wide < 6.0 && RINGS.contains(&rings.len()) && rings.values().all(is_circle)
}

/// Whether the object `index` of a track's scene is made of stone here.
pub fn rocky(track: &Track3d, index: usize) -> bool {
    let own = track.faces.iter().filter(|face| face.object == index);
    let own: Vec<[V3; 3]> = own.map(places).collect();
    Place::of(track.number).has_rocks() && is_rough(&own)
}

/// Whether a point in a triangle's plane is inside it.
fn holds([a, b, c]: [V3; 3], at: V3, normal: V3) -> bool {
    let side = |from: V3, to: V3| dot(cross(sub(to, from), sub(at, from)), normal) > -1e-3;
    side(a, b) && side(b, c) && side(c, a)
}
