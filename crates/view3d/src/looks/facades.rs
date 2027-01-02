//! The scene's walls: which triangles are one wall, what that is a wall of, and where its windows,
//! doors and shutters are. All from the triangles themselves, the same every time. What a wall
//! looks like close up is `scene.wgsl`'s; here it gets a frame to draw in, in metres.

use deadrally_core::world::Face;

use super::garden;
use super::leaves::{crown, hang};
use super::objects::{Group, Object, is_green, is_rough, objects};
use super::space::{V3, light, linear, mixed, places as places_of};
use crate::place::Place;

/// Each side of a facet of a tree's crown is cut into so many; and of a tree so much is green at least,
/// with the trunk and the side without light, which are not.
const CUTS: usize = 4;
const TREE: f32 = 0.15;
/// The same of a plant whose leaves hang: most of it. And the [`Corner::cells`] of leaves that do, which
/// give way to the eye.
const PLANT: f32 = 0.5;
pub const HANGS: [u8; 2] = [1, 0];

/// What a surface is, as `scene.wgsl` has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// Posts, gates, lamps, signs: as the original has them, a little worn.
    Plain = 0,
    /// A house's wall, with a grid of [`Cell`]s.
    House = 1,
    /// What lies flat, on a house or anything else; one with no `size` is without seams.
    Roof = 2,
    /// Uneven stone.
    Rock = 3,
    /// Trees and bushes; a crown's `size` begins with 1.
    Leaves = 4,
    /// A wall too low for a house.
    Low = 5,
    /// Glass that shines by night: a lamp's.
    Lamp = 6,
    /// A house or a tree far outside the track.
    Far = 7,
}

/// What is in a cell of a house's wall: the low three bits; the rest is chance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Cell {
    Blank = 0,
    Window = 1,
    Door = 2,
    Shutter = 3,
    Vent = 4,
    Boarded = 5,
    /// A window with somebody in, by night.
    Lit = 6,
}

/// A corner of the scene, as `scene.wgsl` takes it. All of a triangle but the place, the normal, the
/// colour and the place on the wall is the same at its three corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub place: V3,
    pub normal: V3,
    /// The fourth is how much of its light the original has there, whose black and dark sides are paler from
    /// the street: a view as from above has them as dark.
    pub colour: [u8; 4],
    /// Metres to the right along its wall and up from the wall's foot, as seen from outside.
    pub wall: [f32; 2],
    /// How long and how high that wall is.
    pub size: [f32; 2],
    /// Where the first cell begins, and a cell's size. Of a rock its facet's own colour as light, which a view as
    /// from above shows.
    pub grid: [f32; 4],
    pub kind: Kind,
    /// How many cells it has across and up; of leaves, [`HANGS`] if they do.
    pub cells: [u8; 2],
    /// Chance, the same for the whole object.
    pub chance: u8,
    /// The number of its first cell.
    pub first: u32,
}

impl Corner {
    pub const BYTES: usize = 60;

    pub fn write(&self, out: &mut Vec<u8>) {
        let mut floats = |values: &[f32]| {
            for value in values {
                out.extend(value.to_le_bytes());
            }
        };
        floats(&self.place);
        floats(&self.wall);
        floats(&self.size);
        floats(&self.grid);
        let byte = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8;
        out.extend([
            byte(self.normal[0]),
            byte(self.normal[1]),
            byte(self.normal[2]),
            0,
        ]);
        out.extend(self.colour);
        out.extend([self.kind as u8, self.cells[0], self.cells[1], self.chance]);
        out.extend(self.first.to_le_bytes());
    }
}

/// The scene ready to be drawn.
#[derive(Clone, Debug, Default)]
pub struct Walls {
    /// Three for each triangle.
    pub corners: Vec<Corner>,
    /// Every wall's cells, row after row from its foot.
    pub cells: Vec<u8>,
    /// The corners in lumps that hang together, to be drawn nearest first: where each ends.
    pub ends: Vec<usize>,
}

impl Walls {
    /// Of the scene's own faces and the `sides` it has got ([`super::closed`]).
    pub fn new(own: &[Face], sides: &[Face], place: Place) -> Walls {
        let faces = &[own, sides].concat()[..];
        let mut places: Vec<[V3; 3]> = faces.iter().map(places_of).collect();
        stand(own, &mut places, faces);
        let objects = objects(faces, &places);
        // What each is its own faces say: with sides it is as much a rock, a house or a lamp as without.
        let bare = super::objects::objects(own, &places[..own.len()]);
        let mut walls = Walls::default();
        for (object, bare) in objects.iter().zip(&bare) {
            walls.object((object, bare), &objects, (faces, &places), place);
            walls.ends.push(walls.corners.len());
        }
        walls
    }

    fn object(
        &mut self,
        (object, bare): (&Object, &Object),
        all: &[Object],
        (faces, places): (&[Face], &[[V3; 3]]),
        place: Place,
    ) {
        if let Some(lamp) = garden::lamp(bare.faces.iter().map(|&face| &faces[face])) {
            return self.garden_lamp(lamp);
        }
        let is_house = bare.is_house(place);
        let own: Vec<[V3; 3]> = bare.faces.iter().map(|&face| places[face]).collect();
        let rough = is_rough(&own);
        let chance = (mixed(object.index as u32, 7) & 255) as u8;
        let usual = bare.usual_colour((faces, places), false);
        let (leaves, grown) = (
            bare.usual_colour((faces, places), true),
            bare.grown((faces, places)),
        );
        let soft = object.soft(places, |face| not_black(faces[face].colours[0], usual));
        let grows = !matches!(place, Place::Works);
        let is_trunk = |&face: &usize| {
            let [r, g, _] = faces[face].colours[0];
            r > 20 && u32::from(r) * 5 > u32::from(g) * 6
        };
        let hangs = grows && grown > PLANT && hang(&own);
        // What is nearly black is a crown's side without light; but where leaves hang, a side of the trunk.
        let is_leafy = |group: &Group| {
            grows
                && (group.faces.iter().all(|&face| is_green(&faces[face]))
                    || !hangs && grown > 0.25 && !group.faces.iter().any(is_trunk))
        };
        // The great hooks of the jungle are smooth, and no stone is as orange.
        let [red, _, blue] = usual;
        let is_thorn = matches!(place, Place::Jungle) && red > 60.0 && blue < red * 0.35;
        // A crown is on a trunk, and all of it that is not that: the side without light is nearly black in
        // the original and hardly green. What is green without a trunk is a cactus.
        let (trunk, top): (Vec<usize>, Vec<usize>) =
            bare.faces.iter().partition(|face| is_trunk(face));
        let top: Vec<_> = top.into_iter().map(|face| places[face]).collect();
        let is_tree = grows && !trunk.is_empty() && grown > TREE;
        let crown = is_tree.then(|| crown(&top, CUTS, object.index as u32));
        let crown = crown.flatten();
        let has_crown = crown.is_some();
        let lit = bare.lit_leaves((faces, places));
        self.leaves(
            crown.as_deref().unwrap_or_default(),
            (
                lit,
                as_painted(bare.seen_from_above((faces, places), is_trunk), lit),
            ),
        );
        // Leaves that hang are a lump of their own, after the trunk: that has an inside, as a wall has.
        let mut groups: Vec<(usize, &Group)> = object.groups.iter().enumerate().collect();
        groups.sort_by_key(|(_, group)| hangs && is_leafy(group));
        let mut trunk_ends = !hangs;
        for (number, group) in groups {
            let size = group.size();
            let mut cells = ([0u8; 2], [0.0f32; 4], self.cells.len() as u32);
            if has_crown && !group.faces.iter().any(is_trunk) {
                continue;
            }
            let leafy = is_leafy(group);
            let stone = place.has_rocks();
            let kind = if leafy {
                if hangs {
                    cells.0 = HANGS;
                }
                if !trunk_ends {
                    self.ends.push(self.corners.len());
                    trunk_ends = true;
                }
                Kind::Leaves
            } else if group.stands() && is_house && size[0] > 1.2 {
                if let Some((grid, count)) = layout(size) {
                    let seed = mixed(object.index as u32 * 64 + number as u32, 91);
                    let made = object.cells(group, (grid, count), (all, places), (place, seed));
                    self.cells.extend(made);
                    cells = (count.map(|n| n as u8), grid, cells.2);
                }
                Kind::House
            } else if rough && stone && !is_thorn {
                Kind::Rock
            } else if group.normal[1] > 0.8 && group.area > 2.5 {
                Kind::Roof
            } else if group.stands() && size[0] > 1.5 && bare.top < 4.5 {
                Kind::Low
            } else {
                Kind::Plain
            };
            // The flat top of a mesa is no roof, and has no seams.
            let is_mesa = kind == Kind::Roof && matches!(place, Place::Rock | Place::Desert);
            let size = if is_mesa { [0.0; 2] } else { size };
            for &face in &group.faces {
                for k in 0..3 {
                    let at = places[face][k];
                    let is_soft = matches!(kind, Kind::Rock | Kind::Leaves) || rough;
                    let (way, colour) = soft[object.faces.binary_search(&face).unwrap_or(0)][k];
                    let normal = if is_soft { way } else { group.normal };
                    let painted = faces[face].colours[k];
                    let lifted = not_black(painted, if leafy { leaves } else { usual });
                    let much = as_painted(painted.map(f32::from), lifted.map(f32::from));
                    let [r, g, b] = if is_soft && stone && !leafy {
                        colour
                    } else {
                        lifted
                    };
                    self.corners.push(Corner {
                        place: at,
                        normal,
                        colour: [r, g, b, much],
                        wall: group.on(at),
                        size,
                        grid: if kind == Kind::Rock {
                            facet(painted)
                        } else {
                            cells.1
                        },
                        kind,
                        cells: cells.0,
                        chance,
                        first: cells.2,
                    });
                }
            }
        }
    }
}

impl Walls {
    /// A crown of leaves of this colour, of which the original has so much ([`Corner::colour`]).
    pub fn leaves(&mut self, crown: &[super::leaves::Corner], (colour, much): ([f32; 3], u8)) {
        let corner = |&(place, normal, light): &super::leaves::Corner| {
            let [r, g, b] = colour.map(|part| (part * light).min(255.0) as u8);
            Corner {
                place,
                normal,
                colour: [r, g, b, much],
                wall: [0.0; 2],
                size: [1.0, 0.0],
                grid: [0.0; 4],
                kind: Kind::Leaves,
                cells: HANGS,
                chance: 0,
                first: 0,
            }
        };
        self.corners.extend(crown.iter().map(corner));
    }
}

/// Many of the original's objects begin one step of its heights over the ground, 12 cm, which from above
/// nobody sees: from beside one sees under them. They go down to it with their feet. What is no higher
/// than that lies there. How high they begin is said by their `own` faces: the sides they have got go down to it.
fn stand(own: &[Face], places: &mut [[V3; 3]], faces: &[Face]) {
    const STEP: f32 = 0.2;
    let count = own.iter().map(|face| face.object + 1).max().unwrap_or(0);
    let mut heights = vec![[f32::MAX, f32::MIN]; count];
    for (face, place) in own.iter().zip(places.iter()) {
        let [low, high] = &mut heights[face.object];
        for at in place {
            (*low, *high) = (low.min(at[1]), high.max(at[1]));
        }
    }
    for (face, place) in faces.iter().zip(places) {
        let [low, high] = heights[face.object];
        if low > 0.0 && low < STEP && high > 2.0 * STEP {
            let feet = place.iter_mut().filter(|at| at[1] < STEP);
            feet.for_each(|at| at[1] = 0.0);
        }
    }
}

/// A grid of cells for a wall so large, if it has room for any: where it begins, a cell's size, and
/// how many there are.
fn layout([long, high]: [f32; 2]) -> Option<([f32; 4], [usize; 2])> {
    /// A storey, a window with the wall beside it, and the least a wall keeps free at its ends.
    const STOREY: f32 = 3.1;
    const WINDOW: f32 = 2.5;
    const END: f32 = 0.45;
    let rows = (high / STOREY).round().max(1.0);
    let columns = ((long - 2.0 * END) / WINDOW).round().max(1.0);
    if high < 1.7 || long < 2.0 {
        return None;
    }
    let cell = [(long - 2.0 * END) / columns, high / rows];
    let grid = [END, 0.0, cell[0], cell[1]];
    Some((
        grid,
        [columns.min(255.0) as usize, rows.min(255.0) as usize],
    ))
}

/// The original has parts of its walls all black, which from above are only gaps between roofs:
/// from the street they are the same wall in the dark.
fn not_black(colour: [u8; 3], usual: [f32; 3]) -> [u8; 3] {
    if colour.iter().any(|&part| part > 13) {
        return colour;
    }
    std::array::from_fn(|k| colour[k].max((usual[k] * 0.42) as u8))
}

/// [`Corner::grid`] of a rock with a facet of this colour.
pub fn facet(colour: [u8; 3]) -> [f32; 4] {
    let [r, g, b] = colour.map(linear);
    [r, g, b, 0.0]
}

/// How much of the light of `shown` the original's own colour has, as [`Corner::colour`] wants it.
fn as_painted(own: [f32; 3], shown: [f32; 3]) -> u8 {
    let [own, shown] = [own, shown].map(|colour| light(colour.map(|part| linear(part as u8))));
    (own / shown.max(1e-5) * 255.0).min(255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::super::leaves::tests::{fern, round};
    use super::super::space::{ACROSS, DOWN};
    use super::*;

    /// A box of so many metres with its low corner at (`x`, 0, `z`): four walls and a roof.
    fn block(object: usize, [x, z]: [f32; 2], [wide, high, deep]: [f32; 3]) -> Vec<Face> {
        let at = |k: usize, up: f32| {
            let (dx, dz) = [(0.0, 0.0), (wide, 0.0), (wide, deep), (0.0, deep)][k % 4];
            [(x + dx) / ACROSS, (z + dz) / DOWN, up * 6.75 / 200.0]
        };
        let face = |corners| Face {
            corners,
            colours: [[60, 50, 40]; 3],
            object,
        };
        let mut faces: Vec<Face> = (0..4)
            .flat_map(|k| {
                let four = [at(k + 1, 0.0), at(k, 0.0), at(k, high), at(k + 1, high)];
                [
                    face([four[0], four[1], four[2]]),
                    face([four[0], four[2], four[3]]),
                ]
            })
            .collect();
        faces.push(face([at(0, high), at(3, high), at(2, high)]));
        faces.push(face([at(0, high), at(2, high), at(1, high)]));
        faces
    }

    /// A fence whose posts end a hand's breadth over the ground would hang there; a slab as thin as that
    /// lies on it, and a gate's beam hangs up where it is.
    #[test]
    fn what_hangs_just_over_the_ground_stands_on_it() {
        let lowest = |from: f32, high: f32| {
            let mut faces = block(0, [10.0, 10.0], [3.0, high, 0.4]);
            for corner in faces.iter_mut().flat_map(|face| &mut face.corners) {
                corner[2] += from * 6.75 / 200.0;
            }
            let walls = Walls::new(&faces, &[], Place::Works);
            let ups = walls.corners.iter().map(|corner| corner.place[1]);
            ups.fold(f32::MAX, f32::min)
        };
        assert!(lowest(0.12, 2.4).abs() < 1e-4);
        assert!((lowest(0.12, 0.1) - 0.12).abs() < 1e-3);
        assert!((lowest(4.0, 1.0) - 4.0).abs() < 1e-3);
    }

    /// The original paints a tree's side without light nearly black, which is not green, and that had left
    /// some trees as they were. A cactus is as round and as green, and no tree.
    #[test]
    fn a_crown_is_on_a_trunk() {
        let leaf = |(at, facet): (usize, [V3; 3])| Face {
            corners: facet.map(|[x, y, z]| [x / ACROSS, z / DOWN, y * 6.75 / 200.0]),
            // One in three has light.
            colours: [[[4, 44, 16], [0, 8, 8], [0, 8, 8]][at % 3]; 3],
            object: 0,
        };
        let round: Vec<Face> = round().into_iter().enumerate().map(leaf).collect();
        let crowned = |faces: &[Face]| {
            let walls = Walls::new(faces, &[], Place::City);
            let leaves = walls.corners.iter().filter(|corner| corner.size[0] == 1.0);
            leaves.count()
        };
        let mut tree = block(0, [19.8, 29.8], [0.4, 7.0, 0.4]);
        for face in &mut tree {
            face.colours = [[52, 20, 0]; 3];
        }
        tree.extend(round.iter().copied());
        assert_eq!(crowned(&tree), round.len() * CUTS * CUTS * 3);
        assert_eq!(crowned(&round), 0);
    }

    /// A palm's trunk stands while its leaves give way, also where the original has a side of it nearly
    /// black; and who is in it does not see it from within, which would be so if it were one lump with them.
    #[test]
    fn a_palm_s_trunk_stands() {
        let leaf = |facet: [V3; 3]| Face {
            corners: facet.map(|[x, y, z]| [x / ACROSS, z / DOWN, (y + 4.0) * 6.75 / 200.0]),
            colours: [[28, 64, 28]; 3],
            object: 0,
        };
        let mut palm = block(0, [0.0, 0.0], [0.6, 6.0, 0.6]);
        for (at, face) in palm.iter_mut().enumerate() {
            face.colours = [[[52, 32, 24], [8, 0, 0]][at / 2 % 2]; 3];
        }
        let trunk = palm.len() * 3;
        // The original has the leaves among the trunk's sides.
        palm.splice(4..4, fern().into_iter().map(leaf));
        let walls = Walls::new(&palm, &[], Place::Rock);
        assert_eq!(walls.ends, [trunk, palm.len() * 3]);
        let (trunk, leaves) = walls.corners.split_at(trunk);
        assert!(trunk.iter().all(|corner| corner.kind != Kind::Leaves));
        assert!(trunk.iter().all(|corner| corner.cells != HANGS));
        let hang = |corner: &Corner| corner.kind == Kind::Leaves && corner.cells == HANGS;
        assert!(leaves.iter().all(hang));
    }

    fn what(cells: &[u8]) -> Vec<u8> {
        cells.iter().map(|cell| cell & 7).collect()
    }

    /// A house has windows; the same thing as low as a garden wall, or as thin as one, has not.
    #[test]
    fn only_what_is_as_large_as_a_house_has_windows() {
        let walls = |size| Walls::new(&block(0, [10.0, 10.0], size), &[], Place::City);
        let house = walls([14.0, 9.3, 12.0]);
        assert!(
            house
                .corners
                .iter()
                .any(|corner| corner.kind == Kind::House)
        );
        let is_window = |cell: &u8| [Cell::Window as u8, Cell::Lit as u8].contains(cell);
        assert!(what(&house.cells).iter().filter(|&c| is_window(c)).count() > 8);
        let low = walls([14.0, 1.4, 12.0]);
        assert!(low.cells.is_empty());
        assert!(low.corners.iter().any(|corner| corner.kind == Kind::Low));
        let thin = walls([14.0, 9.3, 0.8]);
        assert!(!what(&thin.cells).iter().any(is_window));
    }

    /// Where two houses touch, neither looks into the other's bricks; and the same scene has the same
    /// windows every time.
    #[test]
    fn a_window_looks_out() {
        let mut faces = block(0, [10.0, 10.0], [14.0, 9.3, 12.0]);
        faces.extend(block(1, [24.5, 5.0], [14.0, 12.4, 22.0]));
        let walls = Walls::new(&faces, &[], Place::City);
        assert_eq!(walls.cells, Walls::new(&faces, &[], Place::City).cells);
        let mut shut = 0;
        for corner in &walls.corners {
            if corner.kind == Kind::House && corner.normal[0] > 0.9 && corner.place[0] < 24.1 {
                let first = corner.first as usize;
                let count = usize::from(corner.cells[0]) * usize::from(corner.cells[1]);
                assert!(
                    what(&walls.cells[first..first + count])
                        .iter()
                        .all(|&c| c == 0)
                );
                shut += 1;
            }
        }
        assert_eq!(shut, 6);
    }

    /// A rock at the track's side whose feet are a hand's breadth over the ground stands on it, also with the
    /// sides it gets, which go all the way down; and a dome those close is as little a house as without them.
    #[test]
    fn what_gets_sides_stays_what_it_is() {
        // A roof at the track's side and the one wall across from that.
        let mut body = block(0, [0.2, 60.0], [14.0, 9.0, 12.0]);
        body.drain(4..8);
        body.drain(..2);
        for corner in body.iter_mut().flat_map(|face| &mut face.corners) {
            corner[2] += 0.12 * 6.75 / 200.0;
        }
        let sides = super::super::closed::sides(&body, [960.0, 800.0], Place::Works);
        assert!(!sides.is_empty());
        let walls = Walls::new(&body, &sides, Place::Works);
        let ups = walls.corners.iter().map(|corner| corner.place[1]);
        let over = ups.filter(|&up| up > 1e-4 && up < 1.0).count();
        assert_eq!(over, 0, "corners in the air");
        let is_house = |sides: &[Face]| {
            let walls = Walls::new(&body, sides, Place::Works);
            walls
                .corners
                .iter()
                .any(|corner| corner.kind == Kind::House)
        };
        assert!(!is_house(&[]) && !is_house(&sides));
    }

    /// The desert's barrels are turned, and one rock of circuit 4, two rings of corners, is not.
    #[test]
    fn a_rock_of_two_uneven_rings_is_no_barrel() {
        let ring = |uneven: f32| -> Vec<[V3; 3]> {
            let at = |k: usize, up: f32| {
                let (sin, cos) = (k as f32 / 8.0 * std::f32::consts::TAU).sin_cos();
                let far = (2.0 - up * 0.3) * if k % 8 < 4 { 1.0 } else { 1.0 - uneven };
                [far * cos, up, far * sin]
            };
            let sides = (0..8).flat_map(|k| {
                [
                    [at(k, 0.0), at(k + 1, 2.0), at(k + 1, 0.0)],
                    [at(k, 0.0), at(k, 2.0), at(k + 1, 2.0)],
                ]
            });
            sides.collect()
        };
        assert!(!is_rough(&ring(0.15)) && is_rough(&ring(0.6)));
    }
}
