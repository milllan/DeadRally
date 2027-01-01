//! The pictures stuck on roofs and gates, on the chip.

use deadrally_core::world::{Sign, Track3d};
use wgpu::{BindGroup, Buffer, BufferUsages, RenderPass, RenderPipeline, Texture, VertexStepMode};
use wgpu::{VertexBufferLayout, vertex_attr_array};

use crate::chip::{Chip, Over};
use crate::flat::{self, FLOATS};
use crate::looks;
use crate::maths::Vec3;
use crate::together::together;

/// A sign is so far above what it is stuck on, in metres, that it does not flicker with it.
const ABOVE: f32 = 0.06;

pub struct Signs {
    /// All signs' corners, and the picture of each and its first of six of them.
    corners: Buffer,
    pictures: Vec<(BindGroup, u32)>,
    /// So many of them, the first ones, are below the ground.
    deep: usize,
    /// A picture of nothing.
    blank: BindGroup,
}

impl Signs {
    pub fn new(chip: &Chip, track: &Track3d, blank: &Texture) -> Signs {
        let mut corners = Vec::new();
        let mut pictures = Vec::new();
        // A garden lamp has its lid itself.
        let lamps = looks::garden_lamps(track);
        let signs = track
            .signs
            .iter()
            .filter(|sign| flat::shows(&sign.picture) && !lamps.contains(&sign.object));
        let (mut signs, others): (Vec<&Sign>, _) = signs.partition(|sign| sign.corner[2] < 0.0);
        let deep = signs.len();
        signs.extend::<Vec<&Sign>>(others);
        // They are large.
        let textures = together(&signs, |sign| flat::texture(chip, &sign.picture));
        for (sign, texture) in signs.into_iter().zip(textures) {
            let first = (corners.len() / FLOATS) as u32;
            corners.extend(corners_of(sign));
            pictures.push((chip.skin(&texture, blank, false), first));
        }
        Signs {
            corners: chip.numbers(&corners, BufferUsages::VERTEX),
            pictures,
            deep,
            blank: chip.skin(blank, blank, false),
        }
    }

    /// For a pipeline that wants a thing's pictures and draws what has none.
    pub fn bind(&self, pass: &mut RenderPass) {
        pass.set_bind_group(1, &self.blank, &[]);
    }

    /// By [`pipeline`]'s: those below the ground, which has to be drawn after them, or the others.
    pub fn draw(&self, pass: &mut RenderPass, below: bool) {
        let (deep, others) = self.pictures.split_at(self.deep);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        for (skin, first) in if below { deep } else { others } {
            pass.set_bind_group(1, skin, &[]);
            pass.draw(*first..first + 6, 0..1);
        }
    }
}

fn corners_of(sign: &Sign) -> Vec<f32> {
    let [x, y, height] = sign.corner;
    let corner = |[across, down]: [f32; 2]| {
        let at = [x + sign.size[0] * across, y + sign.size[1] * down, height];
        Vec3::in_scene(at) + Vec3::UP * ABOVE
    };
    flat::square(corner, 0.0)
}

pub fn pipeline(chip: &Chip) -> RenderPipeline {
    let corner = VertexBufferLayout {
        array_stride: FLOATS as u64 * 4,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x2],
    };
    chip.pipeline(include_str!("shaders/sign.wgsl"), &[corner], Over::LiesOn)
}
