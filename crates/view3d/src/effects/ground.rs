//! What the effects ask of the track: what is under a wheel, its colour, and where walls stand.

use deadrally_core::world::{SCALE, TILE, Track3d};

use super::space::Vec3;

/// The tracks whose road itself is of earth: every car leaves dust behind it.
const OF_EARTH: [usize; 4] = [4, 5, 6, 9];
/// How bright a road is, all in all, that lamps show well on, and how much stronger they may be on a
/// darker one.
const SHOWS: f32 = 0.034;
const NEEDS: (f32, f32) = (0.9, 3.2);

/// What of a track the effects work out once.
#[derive(Clone, Copy, Debug)]
pub struct Earth {
    /// How strong a lamp has to be to show on this road: the darkest swallow nearly all of it.
    pub needs: f32,
    dusty: bool,
}

/// How many of the original's pixels a tile of the ground is wide.
const PIXELS: usize = TILE / SCALE;

impl Earth {
    /// Of a `track` whose tiles have these colours all in all, as light.
    pub fn new(track: &Track3d, tiles: &[[f32; 3]]) -> Earth {
        let across = track.size[0].div_ceil(TILE);
        let bright = |colour: &[f32; 3]| colour.iter().sum::<f32>() / 3.0;
        let of_road = tiles.iter().enumerate().filter(|(which, _)| {
            let middle =
                [which % across, which / across].map(|at| ((at * 2 + 1) * PIXELS / 2) as f32);
            track.is_road(middle)
        });
        let mut road: Vec<f32> = of_road.map(|(_, colour)| bright(colour)).collect();
        road.sort_by(f32::total_cmp);
        let usual = road.get(road.len() / 2).copied().unwrap_or(SHOWS);
        Earth {
            needs: (SHOWS / usual.max(0.001)).clamp(NEEDS.0, NEEDS.1),
            dusty: OF_EARTH.contains(&track.number),
        }
    }
}

pub struct Ground<'a> {
    pub track: &'a Track3d,
    pub tiles: &'a [[f32; 3]],
    pub earth: Earth,
}

impl Ground<'_> {
    pub fn is_wall(&self, at: [f32; 2]) -> bool {
        self.track.is_wall(at)
    }

    pub fn is_earth(&self) -> bool {
        self.earth.dusty
    }

    /// How much dust there is to raise at a place, 0 to 1.
    pub fn dust(&self, at: [f32; 2]) -> f32 {
        if self.track.is_road(at) {
            if self.earth.dusty { 0.75 } else { 0.0 }
        } else if self.track.is_wall(at) {
            0.0
        } else {
            1.0
        }
    }

    /// The ground's colour round a place.
    pub fn colour(&self, at: [f32; 2]) -> Vec3 {
        let across = self.track.size[0].div_ceil(TILE);
        let [x, y] = at.map(|at| at.max(0.0) as usize / PIXELS);
        let tile = self.tiles.get(y * across + x.min(across - 1));
        tile.copied().unwrap_or_default()
    }
}
