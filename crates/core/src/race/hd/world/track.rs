//! What of a track a view in 3D gets once a race: the original's scene in its places and colours,
//! and the pictures stuck on it as the picture from above has them.

use std::sync::Arc;

use deadrally_gamedata::image::Palette;

use super::super::super::scene::Fill;
use super::super::making::StuckOn;
use super::super::{Hd, SCALE};
use super::boards;
use super::colour;
use crate::world::{Face, Picture, Sign, Track3d};

/// The depth of the ground: what is higher has less, and the eye none.
const GROUND: f32 = 256.0;
const FRACTION: f32 = 256.0;

fn height(depth: i32) -> f32 {
    1.0 - depth as f32 / GROUND
}

impl Hd {
    pub(super) fn track_3d(
        &self,
        palette: &Palette,
        (number, reversed, mask): (usize, bool, &[u8]),
    ) -> Track3d {
        let (scene, setup) = (&self.still.scene, &self.still.setup);
        let mut faces = Vec::new();
        for (index, object) in scene.objects.iter().enumerate() {
            let place = |corner: usize| {
                let [x, y, depth] = object.points[corner];
                [
                    object.position.0 as f32 + x as f32 / FRACTION,
                    object.position.1 as f32 + y as f32 / FRACTION,
                    height(depth),
                ]
            };
            faces.extend(object.triangles.iter().map(|triangle| Face {
                corners: triangle.corners.map(place),
                colours: match setup.fill(object, (index, triangle)) {
                    Fill::Flat(entry) => [colour(palette, usize::from(entry)); 3],
                    Fill::Shaded(entries) => {
                        entries.map(|entry| colour(palette, entry.clamp(0, 255) as usize))
                    }
                },
                object: index,
            }));
        }
        // They are large, and the race waits for this.
        let blank = |picture| (picture, Arc::<Picture>::default());
        let mut pictures: Vec<(&StuckOn, Arc<Picture>)> = self.stuck_on.iter().map(blank).collect();
        self.helpers.each(pictures.iter_mut(), |(picture, made)| {
            if let StuckOn::Made(cutout) = picture {
                *made = Arc::new(boards::cutout(cutout, palette));
            }
        });
        let signs = scene.textures.iter().zip(&self.which_stuck_on);
        let signs = signs.filter_map(|(sign, which)| {
            // One drawn so large on the screen at its height is so much smaller on the ground.
            let part = sign.depth as f32 / GROUND;
            Some(Sign {
                corner: [
                    sign.position.0 as f32 / FRACTION,
                    sign.position.1 as f32 / FRACTION,
                    height(sign.depth),
                ],
                size: [sign.width as f32 * part, sign.height as f32 * part],
                object: usize::try_from(sign.object).ok()?,
                picture: Arc::clone(&pictures[(*which)?].1),
            })
        });
        let shadows = &self.still.shadows;
        let point = |corner: usize| {
            let (x, y) = shadows.points[corner];
            [x as f32, y as f32]
        };
        Track3d {
            number,
            reversed,
            palette: palette.0.map(|entry| entry.map(crate::expand_6bit)),
            kinds: mask.iter().map(|kind| kind & 15).collect(),
            size: [
                self.ground.width,
                self.ground.pixels.len() / self.ground.width,
            ],
            faces,
            signs: signs.collect(),
            shadows: shadows.triangles.iter().map(|t| t.map(point)).collect(),
            road: self.course.clone(),
        }
    }
}

const _: () = assert!(SCALE == crate::world::SCALE);
