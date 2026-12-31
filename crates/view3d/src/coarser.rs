//! A model with fewer triangles for where it is small in the picture: a car has some 20,000, which the
//! tilted camera shows on a few ten thousand pixels, and four of them cost a small chip more than all the
//! rest of the world. Corners that lie within a cell of a grid become one.

use std::collections::BTreeMap;

use crate::model::{FLOATS, Part};

/// Places on the model's picture further apart than this, of 1, are of different pieces of it.
const PIECE: f32 = 1.0 / 24.0;

type Cell = [i32; 3];

/// Which of a few ways a surface looks: a thin sheet's two sides stay two.
fn side(way: &[f32]) -> Cell {
    [0, 1, 2].map(|k| (way[k] * 0.72).round() as i32)
}

/// `part` with its corners on a grid of `cell` metres, as corners and three of them for each triangle.
pub fn coarser(part: &Part, cell: f32) -> (Vec<f32>, Vec<u32>) {
    let mut corners: Vec<f32> = Vec::new();
    // The first corner in a cell gives all of that cell their place, so that no gap opens between two
    // pieces; what each piece has on the picture there stays its own.
    let mut places: BTreeMap<Cell, [f32; 3]> = BTreeMap::new();
    let mut known: BTreeMap<(Cell, [i32; 2], Cell), u32> = BTreeMap::new();
    let mut new = |corner: &[f32]| {
        let at = [0, 1, 2].map(|k| (corner[k] / cell).floor() as i32);
        let place = *places
            .entry(at)
            .or_insert([corner[0], corner[1], corner[2]]);
        let on = [6, 7].map(|k| (corner[k] / PIECE).floor() as i32);
        *known
            .entry((at, on, side(&corner[3..6])))
            .or_insert_with(|| {
                corners.extend(place);
                corners.extend(&corner[3..]);
                (corners.len() / FLOATS) as u32 - 1
            })
    };
    let which: Vec<u32> = part.corners.chunks(FLOATS).map(&mut new).collect();
    let place = |at: u32| &corners[at as usize * FLOATS..][..3];
    let triangles = part.order.as_chunks::<3>().0.iter();
    let triangles = triangles.map(|three| [0, 1, 2].map(|k| which[three[k] as usize]));
    // Two corners in one place make a line of it.
    let left = triangles
        .filter(|&[a, b, c]| place(a) != place(b) && place(b) != place(c) && place(c) != place(a));
    let order = left.flatten().collect();
    (corners, order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::Vec3;

    /// A flat sheet of many small squares, its two halves far apart on the picture.
    #[test]
    fn it_has_fewer_triangles_and_no_gaps() {
        const SIDE: usize = 100;
        let mut part = Part {
            name: String::new(),
            corners: Vec::new(),
            order: Vec::new(),
            at: Vec3::default(),
            wheel: None,
        };
        for half in 0..2u8 {
            let first = (part.corners.len() / FLOATS) as u32;
            for at in 0..(SIDE + 1) * (SIDE + 1) {
                let [x, z] = [at % (SIDE + 1), at / (SIDE + 1)].map(|at| at as f32 / SIDE as f32);
                let (x_there, on) = (x + f32::from(half), (x + f32::from(half) * 1.5) / 3.0);
                part.corners
                    .extend([x_there, 0.0, z, 0.0, 1.0, 0.0, on, z / 3.0]);
            }
            for at in 0..SIDE * SIDE {
                let corner = (at / SIDE * (SIDE + 1) + at % SIDE) as u32 + first;
                let down = corner + SIDE as u32 + 1;
                part.order
                    .extend([corner, down, corner + 1, corner + 1, down, down + 1]);
            }
        }
        let (corners, order) = coarser(&part, 0.05);
        assert!(order.len() * 8 < part.order.len(), "{}", order.len());
        let place = |at: u32| {
            Vec3::new(
                corners[at as usize * FLOATS],
                0.0,
                corners[at as usize * FLOATS + 2],
            )
        };
        let area = order.chunks(3).map(|three| {
            let [a, b, c] = [0, 1, 2].map(|k| place(three[k]));
            (b - a).cross(c - a).0[1] * 0.5
        });
        // Nothing lies twice and nothing is missing but at the rim.
        let area: f32 = area.sum();
        assert!((1.9..2.01).contains(&area.abs()), "{area}");
    }
}
