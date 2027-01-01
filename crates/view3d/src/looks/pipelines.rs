//! How each part of the world is drawn on the chip.

use wgpu::{RenderPipeline, VertexBufferLayout, VertexStepMode, vertex_attr_array};

use super::facades::Corner;
use super::lumps::Way;
use crate::chip::{Chip, Over};

pub struct Pipelines {
    pub sky: RenderPipeline,
    pub ground: RenderPipeline,
    whole: RenderPipeline,
    holes: RenderPipeline,
    within: RenderPipeline,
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
        let within = Over::Hides { one_sided: true };
        let scene = include_str!("shaders/scene.wgsl");
        let glow = include_str!("shaders/glow.wgsl");
        let rain = include_str!("shaders/rain.wgsl");
        let both = ["corner", "pixel"];
        Pipelines {
            sky: chip.world_pipeline((include_str!("shaders/sky.wgsl"), both), &[], hides),
            ground: chip.world_pipeline((include_str!("shaders/ground.wgsl"), both), &[], hides),
            whole: chip.world_pipeline((scene, ["corner", "whole_pixel"]), &corner, hides),
            holes: chip.world_pipeline((scene, both), &corner, hides),
            within: chip.world_pipeline((scene, both), &corner, within),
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

    pub fn scene(&self, way: Way) -> &RenderPipeline {
        match way {
            Way::Whole => &self.whole,
            Way::Holes => &self.holes,
            Way::Within => &self.within,
        }
    }
}
