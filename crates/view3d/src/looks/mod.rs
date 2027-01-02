//! How the world looks: the track's ground, what stands on it and round it, the sky, the lamps and the
//! rain, all of it made by code from the original's own data (docs/design/2026-12-31-3d-view-design.md).
//! [`Looks`] is what does not depend on the track, [`TrackLooks`] a track's own ([`made`]); both take
//! long to make and are made on a thread. Each frame is a few draws in the world's pass, all by group 0
//! ([`crate::frame`]).

mod around;
mod clean;
mod closed;
mod facades;
mod garden;
mod lamps;
mod leaves;
mod lumps;
mod made;
mod maps;
mod noise;
mod objects;
mod pattern;
mod pipelines;
mod space;

use std::ops::Range;

use wgpu::RenderPass;

use self::lumps::Way;
use self::pipelines::Pipelines;
use crate::air::Air;
use crate::camera::Seen;
use crate::chip::Chip;

pub use self::garden::lamps as garden_lamps;
pub use self::lumps::Lump;
pub use self::made::{Ground, TrackLooks};
pub use self::noise::grain;
pub use self::objects::rocky;

/// The drops and the splashes of rain that is 1 heavy.
const DROPS: f32 = 3400.0;
const SPLASHES: f32 = 900.0;
/// So many times those there are under an eye far off (`shaders/rain.wgsl`).
const FAR_RAIN: f32 = 2.0;

pub struct Looks {
    pipelines: Pipelines,
}

/// What of the scene is before the camera.
pub struct Shown {
    /// Its lumps, the nearest first, as what one hides is left out at once.
    shapes: Vec<(Way, Range<u32>)>,
    /// The same as few parts as there can be, by whether the camera is within them: what is seen of each
    /// is known by the time they are drawn.
    parts: Vec<(bool, Range<u32>)>,
    /// The pits among them.
    pits: Vec<Range<u32>>,
}

impl Shown {
    pub fn new(track: &TrackLooks, seen: &Seen) -> Shown {
        let ahead = (seen.to - seen.eye).unit();
        let shown = track.lumps.iter().filter(|lump| lump.shows(seen, ahead));
        let mut shown: Vec<(f32, &Lump)> = shown.map(|lump| (lump.away(seen.eye), lump)).collect();
        shown.sort_by(|a, b| a.0.total_cmp(&b.0));
        let pits = shown.iter().filter(|(_, lump)| lump.is_pit());
        let pits = pits.map(|(_, lump)| lump.corners.clone()).collect();
        let shape = |(_, lump): (f32, &Lump)| (lump.way(seen), lump.corners.clone());
        let shapes: Vec<(Way, Range<u32>)> = shown.into_iter().map(shape).collect();
        let parts = shapes.iter().cloned();
        Shown {
            parts: joined(parts.map(|(way, corners)| (way == Way::Within, corners))),
            shapes,
            pits,
        }
    }
}

/// Those that follow each other as one.
fn joined(all: impl Iterator<Item = (bool, Range<u32>)>) -> Vec<(bool, Range<u32>)> {
    let mut all: Vec<_> = all.collect();
    all.sort_by_key(|(within, corners)| (*within, corners.start));
    let mut parts: Vec<(bool, Range<u32>)> = Vec::new();
    for (within, corners) in all {
        match parts.last_mut() {
            Some((last, before)) if *last == within && before.end == corners.start => {
                before.end = corners.end;
            }
            _ => parts.push((within, corners)),
        }
    }
    parts
}

impl Looks {
    pub fn new(chip: &Chip) -> Looks {
        Looks {
            pipelines: Pipelines::new(chip),
        }
    }

    /// The scene without its colours. Where several houses stand one behind the other, as they do before a
    /// camera over a town, those of each would be worked out for what is seen of one.
    pub fn draw_shapes(&self, pass: &mut RenderPass, track: &TrackLooks, shown: &Shown) {
        pass.set_vertex_buffer(0, track.corners.slice(..));
        let mut last = None;
        for (way, corners) in &shown.shapes {
            if last.replace(way) != Some(way) {
                pass.set_pipeline(self.pipelines.shape(*way));
            }
            pass.draw(corners.clone(), 0..1);
        }
    }

    /// The colours of the scene, whose shapes are there.
    pub fn draw_colours(&self, pass: &mut RenderPass, track: &TrackLooks, shown: &Shown) {
        pass.set_vertex_buffer(0, track.corners.slice(..));
        let mut last = None;
        for (within, corners) in &shown.parts {
            if last.replace(within) != Some(within) {
                pass.set_pipeline(self.pipelines.colours(*within));
            }
            pass.draw(corners.clone(), 0..1);
        }
    }

    /// The ground, and the sky where nothing else is. All that is in the pits has to be there before: the
    /// ground is left out over them.
    pub fn draw_ground(&self, pass: &mut RenderPass, track: &TrackLooks, shown: &Shown) {
        if !shown.pits.is_empty() {
            pass.set_vertex_buffer(0, track.corners.slice(..));
            for pipeline in &self.pipelines.open {
                pass.set_pipeline(pipeline);
                for corners in &shown.pits {
                    pass.draw(corners.clone(), 0..1);
                }
            }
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

    /// The rain and its splashes, over all there is, for an eye that is so much `far_off` ([`Seen::is_far_off`]).
    pub fn draw_rain(&self, pass: &mut RenderPass, air: &Air, far_off: f32) {
        if air.rain > 0.0 {
            // That under an eye far off has twice as many, and on the way there every other one is of it.
            let many = match far_off {
                0.0 => 1.0,
                1.0 => FAR_RAIN,
                _ => 2.0 * FAR_RAIN,
            };
            pass.set_pipeline(&self.pipelines.splashes);
            pass.draw(0..6, 0..(SPLASHES * air.rain * many) as u32);
            pass.set_pipeline(&self.pipelines.drops);
            pass.draw(0..6, 0..(DROPS * air.rain * many) as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parts that follow each other are drawn as one, whatever order they were seen in; one the camera is
    /// in is not, or its near walls would be before the eye.
    #[test]
    fn the_scene_is_drawn_in_few_parts_and_whole() {
        let all = [
            (false, 30..60),
            (true, 60..90),
            (false, 0..30),
            (false, 90..99),
        ];
        let parts = [(false, 0..60), (false, 90..99), (true, 60..90)];
        assert_eq!(joined(all.into_iter()), parts);
    }
}
