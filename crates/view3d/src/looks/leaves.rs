//! Crowns of trees and bushes from near. The original's are balls of a few large facets, which from above
//! are a tree; here each facet is bent round and comes apart into tufts, where the original's ball is.

use std::collections::BTreeMap;

use super::space::{V3, add, cross, dot, length, part, smooth, sub, times, unit};

/// How far the tufts stand out and in, of the crown's size, and how many there are to it.
const TUFTS: f32 = 0.085;
const MANY: f32 = 4.6;

/// A corner of a crown: its place, the way it looks, and how much light reaches it, 1 in the middle.
pub type Corner = (V3, V3, f32);

/// Hills and hollows in space, 0 to 1, one to each whole step.
fn hills(at: V3, seed: u32) -> f32 {
    let low = at.map(f32::floor);
    let of = |k: usize| smooth(0.0, 1.0, at[k] - low[k]);
    let (tx, ty, tz) = (of(0), of(1), of(2));
    let value = |dx: i32, dy: i32, dz: i32| {
        let [x, y, z] = [(0, dx), (1, dy), (2, dz)].map(|(k, by)| (low[k] as i32 + by) as u32);
        let mixed = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663);
        part(mixed ^ z.wrapping_mul(83_492_791), seed)
    };
    let mut sum = 0.0;
    for (dx, wx) in [(0, 1.0 - tx), (1, tx)] {
        for (dy, wy) in [(0, 1.0 - ty), (1, ty)] {
            for (dz, wz) in [(0, 1.0 - tz), (1, tz)] {
                sum += value(dx, dy, dz) * wx * wy * wz;
            }
        }
    }
    sum
}

/// As long as twice the facet is large, and the way that looks.
fn across([a, b, c]: [V3; 3]) -> V3 {
    cross(sub(b, a), sub(c, a))
}

/// How many of the facets' sides have another facet beyond them, as a part.
fn joined(facets: &[[V3; 3]]) -> f32 {
    let place = |at: V3| at.map(|part| (part * 50.0).round() as i32);
    let side = |facet: &[V3; 3], k: usize| {
        let (a, b) = (place(facet[k]), place(facet[(k + 1) % 3]));
        (a.min(b), a.max(b))
    };
    let mut sides = BTreeMap::new();
    for facet in facets {
        (0..3).for_each(|k| *sides.entry(side(facet, k)).or_insert(0) += 1);
    }
    let joined = sides.values().filter(|&&count| count > 1).sum::<i32>();
    joined as f32 / (facets.len() * 3).max(1) as f32
}

/// Whether these facets are leaves that hang out into the air, a fern's or a palm's: single sheets, each
/// with its sides open. A hedge and a cactus are bodies, closed but for their feet.
pub fn hang(facets: &[[V3; 3]]) -> bool {
    joined(facets) < 0.76
}

/// The middle and the size of these facets, if they are a crown: seen from there nearly all of them look
/// outwards, and they hang together all round, though many are open below. A palm's or a fern's fronds do
/// not.
fn ball(facets: &[[V3; 3]]) -> Option<(V3, f32)> {
    let (mut middle, mut all) = ([0.0; 3], 0.0);
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for facet in facets {
        let area = length(across(*facet));
        for &at in facet {
            middle = add(middle, times(at, area / 3.0));
            low = std::array::from_fn(|k| low[k].min(at[k]));
            high = std::array::from_fn(|k| high[k].max(at[k]));
        }
        all += area;
    }
    let middle = times(middle, 1.0 / all.max(1e-6));
    let out = facets.iter().map(|facet| {
        let way = across(*facet);
        let from = sub(facet[0], middle);
        if dot(way, from) > 0.0 {
            length(way)
        } else {
            0.0
        }
    });
    let size = sub(high, low);
    let least = size.into_iter().fold(f32::MAX, f32::min);
    let is_round = out.sum::<f32>() > all * 0.9 && joined(facets) > 0.8;
    let is_ball = facets.len() >= 16 && least > 1.0 && is_round;
    is_ball.then(|| (middle, size.iter().sum::<f32>() / 6.0))
}

/// The crown of these facets, each side of them cut into so many: three corners for each triangle. None if
/// they are no crown.
pub fn crown(facets: &[[V3; 3]], cuts: usize, seed: u32) -> Option<Vec<Corner>> {
    let (middle, size) = ball(facets)?;
    // The way the surface looks at a corner: that of all facets there.
    let looks = |at: V3| {
        let mut sum = [0.0; 3];
        for facet in facets {
            if facet.iter().any(|&other| length(sub(other, at)) < 0.03) {
                sum = add(sum, across(*facet));
            }
        }
        unit(sum)
    };
    let step = MANY / size;
    let tuft = |at: V3| {
        let on = times(sub(at, middle), step);
        0.65 * hills(on, seed) + 0.35 * hills(times(on, 2.3), seed + 1)
    };
    let mut out = Vec::with_capacity(facets.len() * cuts * cuts * 3);
    for facet in facets {
        let ways = facet.map(looks);
        let corner = |i: usize, j: usize| -> Corner {
            let share = [i, j, cuts - i - j].map(|n| n as f32 / cuts as f32);
            let mixed = |of: &[V3; 3]| {
                let sum = (0..3).fold([0.0; 3], |sum, k| add(sum, times(of[k], share[k])));
                (sum, unit(sum))
            };
            let (flat, _) = mixed(facet);
            let (_, way) = mixed(&ways);
            // Bent round: where the planes the surface has at the three corners are there.
            let bent = (0..3).fold([0.0; 3], |sum, k| {
                let off = dot(sub(flat, facet[k]), ways[k]);
                add(sum, times(sub(flat, times(ways[k], off)), share[k]))
            });
            let at = add(flat, times(sub(bent, flat), 0.7));
            let high = tuft(at);
            let slope: V3 = std::array::from_fn(|k| {
                let mut beside = at;
                beside[k] += 0.08;
                (tuft(beside) - high) / 0.08
            });
            let along = sub(slope, times(way, dot(slope, way)));
            let tall = TUFTS * 2.0 * size;
            let place = add(at, times(way, (high - 0.5) * tall));
            // Light comes to the tufts and not between them, and less to the crown's foot.
            let light = 0.45 + 1.1 * high;
            (place, unit(sub(way, times(along, tall * 0.9))), light)
        };
        // Row by row, each shorter by one than the last; most are in several triangles.
        let corners = (0..=cuts).map(|i| (0..=cuts - i).map(|j| corner(i, j)).collect());
        let corners: Vec<Vec<Corner>> = corners.collect();
        for i in 0..cuts {
            let (row, next) = (&corners[i], &corners[i + 1]);
            for j in 0..cuts - i {
                out.extend([row[j], next[j], row[j + 1]]);
                if i + j + 1 < cuts {
                    out.extend([next[j], next[j + 1], row[j + 1]]);
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A ball of a few large facets, as the original's crowns are.
    pub fn round() -> Vec<[V3; 3]> {
        let at = |turn: usize, up: f32| {
            let (sin, cos) = (turn as f32 / 6.0 * std::f32::consts::TAU).sin_cos();
            let wide = 3.0 * (1.0 - up * up).sqrt();
            [20.0 + wide * cos, 8.0 + 2.0 * up, 30.0 + wide * sin]
        };
        let sides = (0..6).flat_map(|turn| {
            let [a, b] = [-0.5, 0.5].map(|up| [at(turn, up), at(turn + 1, up)]);
            let (foot, top) = ([20.0, 6.0, 30.0], [20.0, 10.0, 30.0]);
            [
                [a[0], b[0], a[1]],
                [a[1], b[0], b[1]],
                [foot, a[0], a[1]],
                [top, b[1], b[0]],
            ]
        });
        sides.collect()
    }

    /// Where two facets meet both have the same corners, or the sky would show through the crown; and it
    /// stays as large as it was.
    #[test]
    fn a_crown_has_no_gaps() {
        let crown = crown(&round(), 4, 5).expect("it is one");
        assert_eq!(crown.len(), 24 * 16 * 3);
        let place = |corner: &Corner| corner.0.map(|part| (part * 500.0).round() as i32);
        let mut sides = BTreeMap::new();
        for three in crown.as_chunks::<3>().0 {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (place(&three[a]), place(&three[b]));
                *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let open = sides.iter().filter(|(_, count)| **count != 2).count();
        assert_eq!(open, 0, "of {}", sides.len());
        let far = crown
            .iter()
            .map(|corner| length(sub(corner.0, [20.0, 8.0, 30.0])));
        assert!(far.fold(0.0, f32::max) < 3.6);
    }

    /// Five leaves of six facets in a row, as the original's ferns have them.
    pub fn fern() -> Vec<[V3; 3]> {
        let leaf = |turn: usize| {
            let (sin, cos) = (turn as f32 * 1.3).sin_cos();
            let at = move |n: usize| {
                let (out, aside) = (n as f32 * 0.6, [0.4, -0.4][n % 2]);
                let up = 3.0 - (out - 2.5) * (out - 2.5) * 0.4;
                [out * cos - aside * sin, up, out * sin + aside * cos]
            };
            (0..6).map(move |n| [at(n), at(n + 1), at(n + 2)])
        };
        (0..5).flat_map(leaf).collect()
    }

    /// Leaves one can drive under are sheets; what is closed is a wall, however green.
    #[test]
    fn leaves_hang_and_a_hedge_stands() {
        assert!(hang(&fern()));
        // Four sides and a top.
        let at = |k: usize, up: f32| {
            let (x, z) = [(0.0, 0.0), (9.0, 0.0), (9.0, 2.0), (0.0, 2.0)][k % 4];
            [x, up, z]
        };
        let mut hedge = vec![
            [at(0, 3.0), at(1, 3.0), at(2, 3.0)],
            [at(0, 3.0), at(2, 3.0), at(3, 3.0)],
        ];
        for k in 0..4 {
            hedge.push([at(k, 0.0), at(k + 1, 0.0), at(k + 1, 3.0)]);
            hedge.push([at(k, 0.0), at(k + 1, 3.0), at(k, 3.0)]);
        }
        assert!(!hang(&hedge));
        assert!(!hang(&round()));
    }

    /// A palm's fronds are no ball of leaves.
    #[test]
    fn fronds_are_no_crown() {
        let frond = |turn: usize| {
            let (sin, cos) = (turn as f32).sin_cos();
            let at = |out: f32, up: f32, aside: f32| {
                [out * cos - aside * sin, up, out * sin + aside * cos]
            };
            [at(0.0, 5.0, 0.0), at(2.0, 5.5, 0.6), at(4.0, 4.0, 0.0)]
        };
        let fronds: Vec<_> = (0..24).map(frond).collect();
        assert!(crown(&fronds, 4, 1).is_none());
        assert!(crown(&[], 4, 1).is_none());
    }
}
