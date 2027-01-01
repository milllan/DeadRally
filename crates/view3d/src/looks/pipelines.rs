//! How each part of the world is drawn on the chip.

use wgpu::{RenderPipeline, VertexBufferLayout, VertexStepMode, vertex_attr_array};

use super::facades::Corner;
use super::lumps::Way;
use crate::chip::{Chip, Over};

pub struct Pipelines {
    pub sky: RenderPipeline,
    pub ground: RenderPipeline,
    /// Where the ground is open: what is seen there if nothing else is, and the opening.
    pub open: [RenderPipeline; 2],
    /// The scene's shapes by [`Way`], and its colours from both sides and from the front alone.
    shapes: [RenderPipeline; 3],
    colours: [RenderPipeline; 2],
    pub glow: RenderPipeline,
    pub streak: RenderPipeline,
    pub drops: RenderPipeline,
    pub splashes: RenderPipeline,
}

impl Pipelines {
    pub fn new(chip: &Chip) -> Pipelines {
        let corner = [VertexBufferLayout {
            array_stride: Corner::BYTES as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: &vertex_attr_array![
                0 => Float32x3, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4,
                4 => Snorm8x4, 5 => Unorm8x4, 6 => Uint8x4, 7 => Uint32
            ],
        }];
        let lamp = [VertexBufferLayout {
            array_stride: 32,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        }];
        let hides = Over::Hides { one_sided: false };
        let both = ["corner", "pixel"];
        let scene = include_str!("shaders/scene.wgsl");
        let shape =
            |pixel, one_sided| chip.shape_pipeline((scene, ("corner", pixel)), &corner, one_sided);
        let colours = |one_sided| {
            let over = Over::Fills { one_sided };
            chip.world_pipeline((scene, both), &corner, over)
        };
        let glow = include_str!("shaders/glow.wgsl");
        let rain = include_str!("shaders/rain.wgsl");
        Pipelines {
            sky: chip.world_pipeline((include_str!("shaders/sky.wgsl"), both), &[], hides),
            ground: chip.world_pipeline((include_str!("shaders/ground.wgsl"), both), &[], hides),
            open: [
                chip.world_pipeline((scene, ["under", "earth"]), &corner, hides),
                chip.world_pipeline((scene, ["opening", "nothing"]), &corner, Over::Keeps),
            ],
            // As the ways are numbered.
            shapes: [
                shape(None, false),
                shape(Some("shape"), false),
                shape(Some("shape"), true),
            ],
            colours: [false, true].map(colours),
            glow: chip.world_pipeline((glow, ["glow_corner", "glow"]), &lamp, Over::LiesOn),
            streak: chip.world_pipeline((glow, ["streak_corner", "streak"]), &lamp, Over::LiesOn),
            drops: chip.world_pipeline((rain, ["drop_corner", "drop_there"]), &[], Over::LiesOn),
            splashes: chip.world_pipeline(
                (rain, ["splash_corner", "drop_there"]),
                &[],
                Over::LiesOn,
            ),
        }
    }

    pub fn shape(&self, way: Way) -> &RenderPipeline {
        &self.shapes[way as usize]
    }

    pub fn colours(&self, within: bool) -> &RenderPipeline {
        &self.colours[usize::from(within)]
    }
}
