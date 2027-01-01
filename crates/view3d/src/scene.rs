//! What stands on the track, on the chip: the original's triangles in its colours, and the pictures
//! stuck on them.

use deadrally_core::world::{Sign, Track3d};
use wgpu::{BindGroup, Buffer, BufferUsages, RenderPass, RenderPipeline, Texture, VertexStepMode};
use wgpu::{VertexBufferLayout, vertex_attr_array};

use crate::chip::{Chip, Over};
use crate::colours::light;
use crate::flat::{self, FLOATS};
use crate::maths::Vec3;

/// A sign is so far above what it is stuck on, in metres, that it does not flicker with it.
const ABOVE: f32 = 0.06;

pub struct Scene {
    corners: Buffer,
    count: u32,
    /// All signs' corners, and the picture of each and its six of them.
    signs: Buffer,
    pictures: Vec<(BindGroup, u32)>,
}

impl Scene {
    pub fn new(chip: &Chip, track: &Track3d, blank: &Texture) -> Scene {
        let mut corners = Vec::with_capacity(track.faces.len() * 18);
        for face in &track.faces {
            for (corner, colour) in face.corners.into_iter().zip(face.colours) {
                corners.extend(Vec3::in_scene(corner).0);
                corners.extend(light(colour));
            }
        }
        let mut signs = Vec::new();
        let mut pictures = Vec::new();
        for sign in track.signs.iter().filter(|sign| flat::shows(&sign.picture)) {
            let first = (signs.len() / FLOATS) as u32;
            signs.extend(corners_of(sign));
            let texture = flat::texture(chip, &sign.picture);
            pictures.push((chip.skin(&texture, blank, false), first));
        }
        Scene {
            count: track.faces.len() as u32 * 3,
            corners: chip.numbers(&corners, BufferUsages::VERTEX),
            signs: chip.numbers(&signs, BufferUsages::VERTEX),
            pictures,
        }
    }

    pub fn draw(&self, pass: &mut RenderPass) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.draw(0..self.count, 0..1);
    }

    /// By [`flat`]'s pipeline.
    pub fn draw_signs(&self, pass: &mut RenderPass) {
        pass.set_vertex_buffer(0, self.signs.slice(..));
        for (skin, first) in &self.pictures {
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
        array_stride: 24,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x3],
    };
    let source = include_str!("shaders/scene.wgsl");
    // The original has no far sides: it leaves out what is seen from behind, and so what is seen from
    // within, as when the camera is in a house.
    chip.pipeline(source, &[corner], Over::Hides { one_sided: true })
}
