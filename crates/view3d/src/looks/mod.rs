//! How the world looks: the track's ground, what stands on it and round it, the sky, the lamps and the
//! rain, all of it made by code from the original's own data (docs/design/2026-12-31-3d-view-design.md).
//! [`Looks`] is what does not depend on the track, [`TrackLooks`] a track's own ([`made`]); both take
//! long to make and are made on a thread. Each frame is a few draws in the world's pass, all by group 0
//! ([`crate::frame`]).

mod around;
mod clean;
mod facades;
mod garden;
mod lamps;
mod leaves;
mod lumps;
mod made;
mod maps;
mod noise;
mod objects;
mod pipelines;
mod space;

use wgpu::RenderPass;

use self::pipelines::Pipelines;
use crate::air::Air;
use crate::camera::Seen;
use crate::chip::Chip;

pub use self::garden::lamps as garden_lamps;
pub use self::lumps::Lump;
pub use self::made::{Ground, TrackLooks};
pub use self::noise::grain;

/// The drops and the splashes of rain that is 1 heavy.
const DROPS: f32 = 3400.0;
const SPLASHES: f32 = 900.0;

pub struct Looks {
    pipelines: Pipelines,
}

impl Looks {
    pub fn new(chip: &Chip) -> Looks {
        Looks {
            pipelines: Pipelines::new(chip),
        }
    }

    /// What hides what is behind it: the scene, the nearest first, the ground, and the sky where nothing
    /// else is.
    pub fn draw(&self, pass: &mut RenderPass, track: &TrackLooks, seen: &Seen) {
        pass.set_vertex_buffer(0, track.corners.slice(..));
        let ahead = (seen.to - seen.eye).unit();
        let shown = track.lumps.iter().filter(|lump| lump.shows(seen, ahead));
        let mut shown: Vec<(f32, &Lump)> = shown.map(|lump| (lump.away(seen.eye), lump)).collect();
        shown.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut last = None;
        for (_, lump) in shown {
            let way = lump.way(seen);
            if last != Some(way) {
                last = Some(way);
                pass.set_pipeline(self.pipelines.scene(way));
            }
            pass.draw(lump.corners.clone(), 0..1);
        }
        pass.set_pipeline(&self.pipelines.ground);
        pass.draw(0..6, 0..1);
        pass.set_pipeline(&self.pipelines.sky);
        pass.draw(0..3, 0..1);
    }

    /// The glow of the track's lamps, and their streaks on a wet road.
    pub fn draw_lamps(&self, pass: &mut RenderPass, track: &TrackLooks, air: &Air) {
        let lamps = track.lamps_count;
        if lamps > 0 {
            pass.set_vertex_buffer(0, track.lamps.slice(..));
            if air.is_wet() {
                pass.set_pipeline(&self.pipelines.streak);
                pass.draw(0..6, 0..lamps);
            }
            if air.lamps > 0.0 {
                pass.set_pipeline(&self.pipelines.glow);
                pass.draw(0..6, 0..lamps);
            }
        }
    }

    /// The rain and its splashes, over all there is.
    pub fn draw_rain(&self, pass: &mut RenderPass, air: &Air) {
        if air.rain > 0.0 {
            pass.set_pipeline(&self.pipelines.splashes);
            pass.draw(0..6, 0..(SPLASHES * air.rain) as u32);
            pass.set_pipeline(&self.pipelines.drops);
            pass.draw(0..6, 0..(DROPS * air.rain) as u32);
        }
    }
}
