//! The lamps that stand on a track, found in its scene: street lamps by the arm that holds a flat
//! head out over the road, garden lamps by being small and white. They glow by night, and by day
//! in the rain a little.

use deadrally_core::world::Face;

use super::facades::{Corner, Kind};
use super::maps::Map;
use super::space::{ACROSS, DOWN, V3, cross, length, linear, places, sub};

/// A light that is seen as one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: V3,
    /// How wide its glow is, in metres.
    pub wide: f32,
    /// Its colour, linear, as bright as it is.
    pub colour: [f32; 3],
}

/// The lamps of a scene whose ground has `pools` of light painted ([`super::maps::Maps::lamps`]);
/// `hooks` with those of the Arena and the jungle, whose lamps are the tips of great hooks;
/// their glass among the `corners`, three a face in any order, is told apart.
pub fn find(faces: &[Face], corners: &mut [Corner], pools: &Map, hooks: bool) -> Vec<Lamp> {
    let count = faces.iter().map(|face| face.object + 1).max().unwrap_or(0);
    let mut lamps = Vec::new();
    let mut heads: Vec<(V3, V3)> = Vec::new();
    for object in 0..count {
        let own = || faces.iter().filter(|face| face.object == object);
        let points: Vec<V3> = own().flat_map(places).collect();
        if own().any(is_leaf) {
            continue;
        }
        let Some((low, high)) = bounds(&points) else {
            continue;
        };
        let size: V3 = std::array::from_fn(|k| high[k] - low[k]);
        let wide = size[0].max(size[2]);
        if high[1] < 2.0
            && wide < 1.3
            && low[1] < 0.3
            && is_bright(own())
            && pool_at(low, pools) > 60
        {
            // A garden lamp.
            let at = [
                (low[0] + high[0]) / 2.0,
                high[1] * 0.8,
                (low[2] + high[2]) / 2.0,
            ];
            lamps.push(light_at(at, 1.5, pools, 0.8));
            heads.push((low, high));
        } else if (3.0..14.0).contains(&high[1]) && (1.5..16.0).contains(&wide) && size[1] > 2.5 {
            // What is thin and stands, with something at its top that hangs out from its foot.
            let foot: Vec<V3> = points
                .iter()
                .copied()
                .filter(|p| p[1] < high[1] * 0.3)
                .collect();
            let Some(foot) = bounds(&foot) else { continue };
            let thick = (foot.1[0] - foot.0[0]).max(foot.1[2] - foot.0[2]);
            if thick > 6.0 {
                continue;
            }
            let foot = [(foot.0[0] + foot.1[0]) / 2.0, (foot.0[2] + foot.1[2]) / 2.0];
            let known = lamps.len();
            for head in flat_heads(own(), high[1] * 0.72) {
                if thick > 2.0 {
                    break;
                }
                let size: V3 = std::array::from_fn(|k| head.1[k] - head.0[k]);
                let x = (head.0[0] + head.1[0]) / 2.0;
                let z = (head.0[2] + head.1[2]) / 2.0;
                // Flat, and off its post: a sign stands upright.
                if (x - foot[0]).hypot(z - foot[1]) < 0.8 || size[1] > 1.2 {
                    continue;
                }
                lamps.push(light_at([x, head.0[1] - 0.08, z], 2.6, pools, 1.0));
                let low = [head.0[0], head.0[1] - 0.4, head.0[2]];
                heads.push((low, head.1));
            }
            if hooks && lamps.len() == known && high[1] > 4.0 {
                // A hook whose tip hangs over a painted pool of light.
                let off = |p: &V3| (p[0] - foot[0]).hypot(p[2] - foot[1]);
                let over = || points.iter().filter(|p| p[1] > high[1] * 0.5);
                let tip = over().max_by(|a, b| off(a).total_cmp(&off(b)));
                let Some(tip) = tip.filter(|tip| off(tip) > 1.8) else {
                    continue;
                };
                let near = over().filter(|&p| length(sub(*p, *tip)) < 1.6);
                let near: Vec<V3> = near.copied().collect();
                let Some((low, high)) = bounds(&near) else {
                    continue;
                };
                let [x, y, z] = [
                    (low[0] + high[0]) / 2.0,
                    low[1] - 0.1,
                    (low[2] + high[2]) / 2.0,
                ];
                if pool_at([x, y, z], pools) > 110 {
                    lamps.push(light_at([x, y, z], 3.0, pools, 1.0));
                }
            }
        }
    }
    for face in corners.as_chunks_mut::<3>().0 {
        let inside = |p: V3| {
            heads
                .iter()
                .any(|(low, high)| (0..3).all(|k| p[k] > low[k] - 0.02 && p[k] < high[k] + 0.02))
        };
        if face.iter().all(|corner| inside(corner.place)) {
            for corner in face {
                corner.kind = Kind::Lamp;
            }
        }
    }
    lamps
}

/// The flat plates of a lamp post higher than `above`: the brightest of what lies level there, those
/// that hang together as one, and no arm, which is thin.
fn flat_heads<'a>(faces: impl Iterator<Item = &'a Face>, above: f32) -> Vec<(V3, V3)> {
    let bright = |face: &Face| {
        face.colours[0]
            .iter()
            .map(|&part| u32::from(part))
            .sum::<u32>()
    };
    let mut flat: Vec<([V3; 3], u32, f32)> = faces
        .filter_map(|face| {
            let places = places(face);
            let [a, b, c] = places;
            let across = cross(sub(b, a), sub(c, a));
            let is_flat = across[1].abs() > 0.72 * length(across);
            let is_up = places.iter().all(|p| p[1] > above);
            (is_flat && is_up).then(|| (places, bright(face), length(across) / 2.0))
        })
        .collect();
    let most = flat.iter().map(|face| face.1).max().unwrap_or(0);
    flat.retain(|face| face.1 * 3 >= most * 2 && face.1 > 90);
    let mut heads: Vec<((V3, V3), f32)> = Vec::new();
    while let Some((places, _, area)) = flat.pop() {
        let mut head = (bounds(&places).unwrap_or_default(), area);
        let mut at = 0;
        while at < flat.len() {
            let near =
                |p: &V3| (0..3).all(|k| p[k] > head.0.0[k] - 0.15 && p[k] < head.0.1[k] + 0.15);
            if flat[at].0.iter().any(near) {
                let (places, _, area) = flat.swap_remove(at);
                let all = [places[0], places[1], places[2], head.0.0, head.0.1];
                head = (bounds(&all).unwrap_or_default(), head.1 + area);
                at = 0;
            } else {
                at += 1;
            }
        }
        heads.push(head);
    }
    let long = |(low, high): &(V3, V3)| (high[0] - low[0]).hypot(high[2] - low[2]);
    heads
        .into_iter()
        .filter(|(head, area)| *area > 0.35 && area / long(head).max(0.1) > 0.25)
        .map(|(head, _)| head)
        .collect()
}

fn is_leaf(face: &Face) -> bool {
    let [r, g, b] = face.colours[0].map(i32::from);
    g > 40 && g * 10 > r * 12 && g * 10 > b * 13
}

fn is_bright<'a>(mut faces: impl Iterator<Item = &'a Face>) -> bool {
    faces.any(|face| face.colours[0].iter().all(|&part| part > 150))
}

fn bounds(points: &[V3]) -> Option<(V3, V3)> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(low, high), p| {
        (
            std::array::from_fn(|k| low[k].min(p[k])),
            std::array::from_fn(|k| high[k].max(p[k])),
        )
    }))
}

/// How bright the painted light under a place is, or up to 2.5 m beside it, of 255.
fn pool_at(at: V3, pools: &Map) -> u8 {
    let [width, height] = pools.size;
    let span = |at: f32, size: usize| {
        let far = 16.0;
        (at - far).max(0.0) as usize..((at + far).max(0.0) as usize).min(size)
    };
    let columns = span(at[0] / ACROSS, width);
    let rows = span(at[2] / DOWN, height);
    let pixels = rows.flat_map(|y| columns.clone().map(move |x| (y * width + x) * 4));
    let bright = pixels.filter_map(|from| pools.pixels[from..from + 3].iter().copied().max());
    bright.max().unwrap_or(0)
}

/// A lamp with the colour of the pool of light painted under it.
fn light_at(at: V3, wide: f32, pools: &Map, strong: f32) -> Lamp {
    let pixel = |x: i32, y: i32| {
        let inside = |v: i32, size: usize| usize::try_from(v).ok().filter(|&v| v < size);
        let at = inside(y, pools.size[1])? * pools.size[0] + inside(x, pools.size[0])?;
        pools.pixels.get(at * 4..at * 4 + 3)
    };
    let (x, y) = ((at[0] / ACROSS) as i32, (at[2] / DOWN) as i32);
    let mut best = [0u8; 3];
    for dy in -10..=10 {
        for dx in -10..=10 {
            let brighter = pixel(x + dx, y + dy).filter(|p| p.iter().max() > best.iter().max());
            if let Some(p) = brighter {
                best.copy_from_slice(p);
            }
        }
    }
    let most = best.into_iter().max().unwrap_or(0).max(1);
    let colour = if most < 24 {
        [1.0, 0.86, 0.62]
    } else {
        best.map(|p| linear((u16::from(p) * 255 / u16::from(most)) as u8) * 0.8 + 0.2)
    };
    Lamp {
        at,
        wide,
        colour: colour.map(|part| part * strong),
    }
}

/// Every lamp has its pool of light on the ground: painted by the original under most, put into
/// `map` ([`super::maps::Maps::lamps`]) under those where it is not.
pub fn pools(map: &mut Map, lamps: &[Lamp]) {
    let [width, height] = map.size;
    for lamp in lamps {
        // As far out as it is high, and half as much again.
        let far = (lamp.at[1] * 1.5).clamp(3.0, 9.0);
        let (x, y) = (lamp.at[0] / ACROSS, lamp.at[2] / DOWN);
        let (dx, dy) = (far / ACROSS, far / DOWN);
        let span = |from: f32, by: f32, size: usize| {
            (from - by).max(0.0) as usize..((from + by).max(0.0) as usize).min(size)
        };
        for row in span(y, dy, height) {
            for column in span(x, dx, width) {
                let off = ((column as f32 - x) / dx).hypot((row as f32 - y) / dy);
                let much = (1.0 - off * off).max(0.0);
                let at = (row * width + column) * 4;
                for (byte, part) in map.pixels[at..at + 3].iter_mut().zip(lamp.colour) {
                    let pool = (part.sqrt() * much * much * 190.0) as u8;
                    *byte = (*byte).max(pool);
                }
            }
        }
    }
}
