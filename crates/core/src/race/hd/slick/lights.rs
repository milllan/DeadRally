//! Light and shade on the buildings and rocks of the slick look. The original fills most of their
//! triangles with one colour each. Here each corner of such a triangle has a little light or shade
//! of its own over that colour: darker towards the ground, brighter towards the side the light
//! comes from, and across an edge that is not sharp as if the surface were round. In the middle of
//! a face it comes to about the original's colour, so a rock is as easy to tell from the road.
//!
//! Where the light comes from is read off the original's colours, for each group of objects that
//! touch: it is another side on every track, on some from rock to rock, and on a reversed circuit
//! it has turned round with the track. Along a flat face the light changes evenly, or the triangles
//! it is made of would show.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use deadrally_gamedata::image::Palette;
use deadrally_gamedata::race::{Scene, SceneObject};

/// The depth of the ground; what is higher has less.
const GROUND: f32 = 256.0;
/// How much a corner is darkened at the ground and lightened at the top, and how high that is, in
/// 256ths of the eye's height.
const FOOT: f32 = -0.16;
const TOP: f32 = 0.08;
const HIGH: f32 = 70.0;
/// How much brighter a group is at its end towards the light, and darker at the other.
const ACROSS: f32 = 0.2;
/// How much of the roundness counts, and the most light and shade there is.
const ROUND: f32 = 0.7;
const MOST: f32 = 0.4;
/// Two faces whose normals have less than this in common meet at a sharp edge.
const SHARP: f32 = 0.7;
/// The last of the entries that are black, which no light falls on.
const BLACK: i32 = 4;
/// An object whose sides are smaller than so many of the original's pixels all in all, as a post or
/// a fence, stays in its colours: the light on it would not be seen, and a view is full of them. Never
/// a part of one, or the light would end at a line across a wall.
const LEAST: f32 = 2000.0;
/// The same for a colour whose brightest part is not even this.
const DARK: f32 = 0.12;
/// The kinds of triangles that are not of one colour, or black whatever the light.
const SHADED: [i32; 5] = [0x80, 0x81, 0x82, 0x83, 0x8A];

type Vector = [f32; 3];

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: Vector) -> f32 {
    dot(a, a).sqrt()
}

fn unit(a: Vector) -> Vector {
    let length = length(a);
    a.map(|part| if length > 0.0 { part / length } else { 0.0 })
}

/// A triangle's side of the object: the way it faces (right, down, and up from the ground), and how
/// large it is.
#[derive(Clone, Copy)]
struct Face {
    way: Vector,
    size: f32,
}

fn faces(object: &SceneObject) -> Vec<Face> {
    // The points are in 256ths of a pixel, the depth in 256ths of the eye's height, which is
    // about a view's width.
    let point = |at: usize| {
        let [x, y, depth] = object.points[at].map(|part| part as f32);
        [x / 256.0, y / 256.0, GROUND - depth]
    };
    let face = |corners: [usize; 3]| {
        let [a, b, c] = corners.map(point);
        let [u, v] = [b, c].map(|to| [to[0] - a[0], to[1] - a[1], to[2] - a[2]]);
        let across = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        // What shows faces up.
        let up = if across[2] < 0.0 { -1.0 } else { 1.0 };
        Face {
            way: unit(across).map(|part| part * up),
            size: length(across),
        }
    };
    object.triangles.iter().map(|t| face(t.corners)).collect()
}

/// How the brightness of an object's faces goes with the way they face, summed up so that several
/// objects count as one.
#[derive(Clone, Copy, Default)]
struct Fit {
    ways: [f32; 3],
    with: [f32; 2],
    all: f32,
    weight: f32,
}

impl Fit {
    fn of(object: &SceneObject, faces: &[Face], brightness: &[f32; 256]) -> Fit {
        let flat = object.triangles.iter().zip(faces);
        let flat = flat.filter_map(|(triangle, face)| {
            let is_plain = triangle.colour > BLACK && !SHADED.contains(&triangle.colour);
            let lit = brightness[triangle.colour as usize & 0xFF];
            (is_plain && face.size > 0.0).then(|| (face.way, lit, face.size.sqrt()))
        });
        let flat: Vec<_> = flat.collect();
        let weight: f32 = flat.iter().map(|(.., weight)| weight).sum();
        let mean = |of: fn(&(Vector, f32, f32)) -> f32| {
            let sum: f32 = flat.iter().map(|face| of(face) * face.2).sum();
            sum / weight.max(1.0)
        };
        let (right, down, bright) = (mean(|f| f.0[0]), mean(|f| f.0[1]), mean(|f| f.1));
        let mut fit = Fit {
            weight,
            ..Fit::default()
        };
        for (way, lit, weight) in flat {
            let (x, y) = (way[0] - right, way[1] - down);
            let more = (lit - bright) / bright.max(0.02);
            let ways = [x * x, x * y, y * y];
            fit = fit.and(Fit {
                ways: ways.map(|part| part * weight),
                with: [x, y].map(|part| part * more * weight),
                all: more * more * weight,
                weight: 0.0,
            });
        }
        fit
    }

    fn and(self, other: Fit) -> Fit {
        Fit {
            ways: [0, 1, 2].map(|k| self.ways[k] + other.ways[k]),
            with: [0, 1].map(|k| self.with[k] + other.with[k]),
            all: self.all + other.all,
            weight: self.weight + other.weight,
        }
    }

    /// Which way the light comes from, as how much brighter a face is for each step of its normal
    /// that way; the less the colours go with it, as where they are paint, the less it is.
    fn light(&self) -> [f32; 2] {
        // Faces that all look one way tell nothing.
        let some = 0.02 * self.weight + 1e-6;
        let [a, b, c] = [self.ways[0] + some, self.ways[1], self.ways[2] + some];
        let area = a * c - b * b;
        let [x, y] = self.with;
        let light = [(x * c - y * b) / area, (y * a - x * b) / area];
        let explained = (light[0] * x + light[1] * y) / self.all.max(1e-6);
        light.map(|part| part * (2.0 * explained).clamp(0.0, 1.0))
    }
}

/// For each object the first one of its group: those that have a corner in about the same place, as
/// the pieces of one long wall do, which would show if each were lit for itself.
fn groups(scene: &Scene) -> Vec<usize> {
    /// Places so close together, in the original's pixels, are the same: twice, with the squares
    /// they are told by moved by half, or two close ones could be in different squares.
    const CLOSE: i32 = 8;
    fn find(first: &[usize], mut at: usize) -> usize {
        while first[at] != at {
            at = first[at];
        }
        at
    }
    let mut first: Vec<usize> = (0..scene.objects.len()).collect();
    for moved in [0, CLOSE / 2] {
        let mut corners = BTreeMap::new();
        for (index, object) in scene.objects.iter().enumerate() {
            for &[x, y, depth] in &object.points {
                let (x, y) = ((x >> 8) + object.position.0, (y >> 8) + object.position.1);
                let place = [x, y, depth].map(|at| (at + moved).div_euclid(CLOSE));
                let other = *corners.entry(place).or_insert(index);
                let (a, b) = (find(&first, index), find(&first, other));
                first[a.max(b)] = a.min(b);
            }
        }
    }
    (0..first.len()).map(|at| find(&first, at)).collect()
}

/// How much brighter a triangle is at its corners, in 128ths, or darker below 0; `None` where it stays
/// as it is.
type Corners = Option<[f32; 3]>;

/// Those of each triangle of each object, worked out when they first show.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::race::hd) struct Lights {
    /// How bright each entry of the palette is, and its brightest part.
    brightness: [f32; 256],
    brightest: [f32; 256],
    corners: OnceCell<Vec<Vec<Corners>>>,
}

impl Lights {
    pub(super) fn new(palette: &Palette) -> Lights {
        let brightness = palette.0.map(|[r, g, b]| {
            let [r, g, b] = [r, g, b].map(f32::from);
            (0.35 * r + 0.5 * g + 0.15 * b) / 63.0
        });
        Lights {
            brightness,
            brightest: palette.0.map(|[r, g, b]| f32::from(r.max(g).max(b)) / 63.0),
            corners: OnceCell::new(),
        }
    }

    /// Those of each of its triangles, of each object of the `scene`.
    pub(in crate::race::hd) fn of(&self, scene: &Scene) -> &[Vec<Corners>] {
        self.corners.get_or_init(|| self.work_out(scene))
    }

    fn work_out(&self, scene: &Scene) -> Vec<Vec<Corners>> {
        let faces: Vec<Vec<Face>> = scene.objects.iter().map(faces).collect();
        let groups = groups(scene);
        let mut fits = vec![Fit::default(); faces.len()];
        for ((object, faces), &group) in scene.objects.iter().zip(&faces).zip(&groups) {
            fits[group] = fits[group].and(Fit::of(object, faces, &self.brightness));
        }
        let lights: Vec<[f32; 2]> = fits.iter().map(Fit::light).collect();
        // How far towards the light a corner is, and from where to where each group goes.
        let along = |index: usize, at: usize| {
            let object = &scene.objects[index];
            let [x, y, _] = object.points[at].map(|part| part as f32 / 256.0);
            let (x, y) = (x + object.position.0 as f32, y + object.position.1 as f32);
            let [right, down] = lights[groups[index]];
            let whole = (right * right + down * down).sqrt();
            // A weak light, as of a group whose colours tell little, is not seen from far.
            (x * right + y * down) / whole.max(1e-6) * (4.0 * whole).min(1.0)
        };
        let mut ends = vec![(f32::MAX, f32::MIN); faces.len()];
        for (index, object) in scene.objects.iter().enumerate() {
            for at in 0..object.points.len() {
                let end = &mut ends[groups[index]];
                let along = along(index, at);
                *end = (end.0.min(along), end.1.max(along));
            }
        }
        let objects = scene.objects.iter().zip(&faces).enumerate();
        objects
            .map(|(index, (object, faces))| {
                // Twice a triangle's size each.
                let is_large = faces.iter().map(|face| face.size).sum::<f32>() > 2.0 * LEAST;
                let ([right, down], (from, to)) = (lights[groups[index]], ends[groups[index]]);
                let corner = |at: usize, face: Vector| {
                    let mut around = [0.0; 3];
                    for (triangle, other) in object.triangles.iter().zip(faces) {
                        if triangle.corners.contains(&at) && dot(face, other.way) > SHARP {
                            around = [0, 1, 2].map(|k| around[k] + other.way[k]);
                        }
                    }
                    let around = unit(around);
                    let round = (around[0] - face[0]) * right + (around[1] - face[1]) * down;
                    let height = (GROUND - object.points[at][2] as f32) / HIGH;
                    let high = FOOT + (TOP - FOOT) * height.clamp(0.0, 1.0);
                    let far = (along(index, at) - (from + to) / 2.0) / (to - from).max(1.0) * 2.0;
                    let light = high + far * ACROSS + round * ROUND;
                    light.clamp(-MOST, MOST)
                };
                let triangles = object.triangles.iter().zip(faces);
                triangles
                    .map(|(triangle, face)| {
                        let is_seen =
                            is_large && self.brightest[triangle.colour as usize & 0xFF] > DARK;
                        // As much brighter as there is room: past white a roof would be one flat
                        // patch.
                        let entry = triangle.colour as usize & 0xFF;
                        let room = (1.0 / self.brightest[entry].max(0.1) - 1.0) / (TOP + ACROSS);
                        is_seen.then(|| {
                            triangle.corners.map(|at| {
                                let light = corner(at, face.way);
                                let light = if light > 0.0 {
                                    light * room.min(1.0)
                                } else {
                                    light
                                };
                                light * 128.0
                            })
                        })
                    })
                    .collect()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use deadrally_gamedata::race::SceneTriangle;

    use super::*;

    /// The light on a house of 80 by 80 pixels, in so many 256ths each, by its triangle: a flat roof
    /// on two slopes, the left one in a lighter colour.
    fn house(side: i32) -> Vec<Corners> {
        let point = |x: i32, y: i32, depth: i32| [x * side, y * side, depth];
        let points = [(0, 256), (30, 200), (50, 200), (80, 256)];
        let points = points
            .into_iter()
            .flat_map(|(x, depth)| [point(x, 0, depth), point(x, 80, depth)]);
        let colours = [120, 80, 40].into_iter().enumerate();
        let triangles = colours.flat_map(|(slope, colour)| {
            let first = 2 * slope;
            [[0, 1, 3], [3, 2, 0]].map(|corners| SceneTriangle {
                corners: corners.map(|corner| first + corner),
                colour,
            })
        });
        let scene = Scene {
            objects: vec![SceneObject {
                points: points.collect(),
                triangles: triangles.collect(),
                bounds: [0; 4],
                position: (100, 100),
            }],
            ..Scene::default()
        };
        let mut palette = Palette::BLACK;
        for (entry, colour) in palette.0.iter_mut().enumerate() {
            *colour = [entry as u8 / 4; 3];
        }
        let lights = Lights::new(&palette);
        lights.of(&scene)[0].clone()
    }

    /// The light has to come from where the original's painted light does, or a rock's bright side
    /// would be the one in the dark: on a reversed circuit that is the other side.
    #[test]
    fn the_light_comes_from_the_original_s_side() {
        for turned in [false, true] {
            // As on a reversed circuit.
            let lights = house(if turned { -256 } else { 256 });
            let lights: Vec<[f32; 3]> = lights.into_iter().flatten().collect();
            // The flat roof, from its lighter neighbour to its darker one.
            let [from, _, to] = lights[2];
            assert!(from > to + 5.0, "turned {turned}: {lights:?}");
            // A slope gets darker towards the ground.
            let [foot, _, top] = lights[0];
            assert!(top > foot, "turned {turned}: {lights:?}");
        }
    }

    /// A flat face of two triangles is lit evenly from side to side: were it not, the line between
    /// them would show across every roof.
    #[test]
    fn the_triangles_of_a_flat_face_do_not_show() {
        let lights: Vec<[f32; 3]> = house(256).into_iter().flatten().collect();
        for [first, second] in lights.as_chunks::<2>().0 {
            // They share two corners, and the steps along both pairs of sides are the same.
            assert_eq!((first[0], first[2]), (second[2], second[0]));
            let (left, right) = (first[1] - first[0], second[0] - second[1]);
            assert!((left - right).abs() < 0.01, "{first:?} {second:?}");
        }
    }

    /// An object is lit as a whole or not at all: a light that ends at a line across a wall shows the
    /// triangles it is made of.
    #[test]
    fn an_object_is_not_lit_in_part() {
        for (side, is_lit) in [(256, true), (40, false)] {
            assert!(house(side).iter().all(|light| light.is_some() == is_lit));
        }
    }
}
