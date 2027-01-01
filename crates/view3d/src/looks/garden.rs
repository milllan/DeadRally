//! The lamps on Suburbia's lawns. The original has each as a white cone as high as a child, and over its
//! tip a picture of the lid, which from above is a lamp; from beside it the lid would hang in the air over
//! a cone. Here it stands on a post, with its glass under the lid.

use deadrally_core::world::{Face, Track3d};

use super::facades::{Corner, Kind, Walls};
use super::space::{V3, add, cross, length, places, sub, unit};

/// The lid's, the post's and the glass's colours.
const IRON: [u8; 3] = [62, 62, 66];
const GLASS: [u8; 3] = [214, 210, 190];
/// The rings round the lamp from its foot up, as parts of how wide and how high the cone is: how far out
/// each is, how high, and whether what goes up from there is glass.
const RINGS: [(f32, f32, bool); 9] = [
    (0.62, 0.0, false),
    (0.56, 0.07, false),
    (0.16, 0.12, false),
    (0.16, 0.56, false),
    (0.46, 0.58, true),
    (0.66, 0.84, false),
    (1.16, 0.83, false),
    (1.10, 0.88, false),
    (0.14, 1.06, false),
];
const SIDES: usize = 8;

/// Where such a lamp stands and how wide and high it is, if these faces of an object are one.
pub fn lamp<'a>(faces: impl Iterator<Item = &'a Face>) -> Option<(V3, f32, f32)> {
    let mut lamp: Option<(V3, f32)> = None;
    for (count, face) in faces.enumerate() {
        let points = places(face);
        let tip = points
            .into_iter()
            .reduce(|a, b| if a[1] > b[1] { a } else { b })?;
        let is_bright = face.colours[0].iter().all(|&part| part > 150);
        let (top, wide) = lamp.unwrap_or((tip, 0.0));
        if count >= 8 || !is_bright || tip[1] > 2.0 || length(sub(tip, top)) > 0.03 {
            return None;
        }
        let off = |at: &V3| (at[0] - top[0]).hypot(at[2] - top[2]);
        lamp = Some((top, points.iter().map(off).fold(wide, f32::max)));
    }
    let (top, wide) = lamp?;
    let is_cone = (0.1..0.7).contains(&wide) && top[1] > 0.5;
    is_cone.then(|| ([top[0], 0.0, top[2]], wide, top[1]))
}

/// The numbers of a track's objects that are such lamps.
pub fn lamps(track: &Track3d) -> Vec<usize> {
    let count = track.faces.iter().map(|face| face.object + 1).max();
    let own = |object: &usize| {
        let object = *object;
        track.faces.iter().filter(move |face| face.object == object)
    };
    let all = 0..count.unwrap_or(0);
    all.filter(|object| lamp(own(object)).is_some()).collect()
}

/// The box round the glass of the lamp at `foot`.
pub fn glass((foot, wide, high): (V3, f32, f32)) -> (V3, V3) {
    let (from, to) = (RINGS[4], RINGS[5]);
    let out = to.0 * wide;
    (
        add(foot, [-out, from.1 * high, -out]),
        add(foot, [out, to.1 * high, out]),
    )
}

impl Walls {
    pub fn garden_lamp(&mut self, (foot, wide, high): (V3, f32, f32)) {
        let at = |(out, up, _): (f32, f32, bool), side: usize| {
            let (sin, cos) = (side as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            add(foot, [cos * out * wide, up * high, sin * out * wide])
        };
        let mut put = |corners: [V3; 3], is_glass: bool| {
            let normal = unit(cross(
                sub(corners[1], corners[0]),
                sub(corners[2], corners[0]),
            ));
            let [r, g, b] = if is_glass { GLASS } else { IRON };
            self.corners.extend(corners.map(|place| Corner {
                place,
                normal,
                colour: [r, g, b, 255],
                wall: [0.0; 2],
                size: [0.0; 2],
                grid: [0.0; 4],
                kind: if is_glass { Kind::Lamp } else { Kind::Plain },
                cells: [0; 2],
                chance: 0,
                first: 0,
            }));
        };
        for side in 0..SIDES {
            for two in RINGS.windows(2) {
                let [a, b] = [0, 1].map(|by| at(two[0], side + by));
                let [d, c] = [0, 1].map(|by| at(two[1], side + by));
                put([a, c, b], two[0].2);
                put([a, d, c], two[0].2);
            }
            let top = RINGS[RINGS.len() - 1];
            let middle = add(foot, [0.0, top.1 * high, 0.0]);
            put([at(top, side), middle, at(top, side + 1)], false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cone of six white sides, as the original's, and one of them as `tall`.
    fn cone(tall: f32) -> Vec<Face> {
        let foot = |side: usize| {
            let (sin, cos) = (side as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
            [100.0 + 2.0 * cos, 80.0 + 2.0 * sin, 0.0]
        };
        let side = |side| Face {
            corners: [[100.0, 80.0, tall], foot(side + 1), foot(side)],
            colours: [[196; 3]; 3],
            object: 0,
        };
        (0..6).map(side).collect()
    }

    /// It stands where the cone stood, its sides look outwards, and its glass alone shines.
    #[test]
    fn a_cone_becomes_a_lamp_in_its_place() {
        let high = 1.27 * 6.75 / 200.0;
        let found = lamp(cone(high).iter()).expect("a lamp");
        let mut walls = Walls::default();
        walls.garden_lamp(found);
        let (foot, wide, tall) = found;
        let (low, top) = glass(found);
        for three in walls.corners.as_chunks::<3>().0 {
            let middle = three
                .iter()
                .fold([0.0; 3], |sum, corner| add(sum, corner.place));
            let middle = middle.map(|part| part / 3.0);
            let out = |k: usize| (middle[k] - foot[k]) * three[0].normal[k];
            let is_flat = three[0].normal[1].abs() > 0.6;
            assert!(is_flat || out(0) + out(2) > 0.0);
            assert!(three.iter().all(|corner| {
                let off = sub(corner.place, foot);
                off[0].hypot(off[2]) < wide * 1.2 && off[1] < tall * 1.1
            }));
            let is_in = (0..3).all(|k| (low[k]..=top[k]).contains(&middle[k]));
            assert!(three[0].kind != Kind::Lamp || is_in);
        }
        // A post of the same width is none, nor is a pyramid as high as a house.
        assert!(lamp(cone(high * 4.0).iter()).is_none());
    }
}
