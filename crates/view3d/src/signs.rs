//! The pictures stuck on roofs and gates, on the chip.

use std::ops::Range;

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
    /// Where those of each [`Part`] begin and end among them.
    parts: [Range<usize>; 3],
    /// A picture of nothing.
    blank: BindGroup,
}

/// The signs that are drawn together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// In a pit: the ground has to be drawn after them.
    InPits,
    /// Below ground that is whole, which has to be there before them: the Arena's embers ([`embers`]).
    Embers,
    /// On roofs and gates.
    Above,
}

impl Part {
    fn of(sign: &Sign, track: &Track3d) -> Part {
        if sign.corner[2] >= 0.0 {
            return Part::Above;
        }
        // A pit's walls go up to the ground.
        let own = track.faces.iter().filter(|face| face.object == sign.object);
        let mut heights = own.flat_map(|face| face.corners).map(|corner| corner[2]);
        if heights.any(|height| height >= 0.0) {
            Part::InPits
        } else {
            Part::Embers
        }
    }
}

/// Whether the track's road lies over embers, with no ground beside it.
pub fn over_embers(track: &Track3d) -> bool {
    let mut signs = track.signs.iter();
    signs.any(|sign| Part::of(sign, track) == Part::Embers)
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
        let mut signs: Vec<(Part, &Sign)> =
            signs.map(|sign| (Part::of(sign, track), sign)).collect();
        signs.sort_by_key(|(part, _)| *part as usize);
        let begins = |part: usize| signs.partition_point(|(of, _)| (*of as usize) < part);
        let parts = [0, 1, 2].map(|part| begins(part)..begins(part + 1));
        let signs: Vec<&Sign> = signs.into_iter().map(|(_, sign)| sign).collect();
        // They are large.
        let textures = together(&signs, |sign| flat::texture(chip, &sign.picture));
        for (at, (sign, texture)) in signs.into_iter().zip(textures).enumerate() {
            let first = (corners.len() / FLOATS) as u32;
            // What is in a pit is its water.
            let is_above = parts[Part::Above as usize].contains(&at);
            let on_rock = is_above && looks::rocky(track, sign.object);
            corners.extend(corners_of(sign, on_rock));
            pictures.push((chip.skin(&texture, blank, false), first));
        }
        Signs {
            corners: chip.numbers(&corners, BufferUsages::VERTEX),
            pictures,
            parts,
            blank: chip.skin(blank, blank, false),
        }
    }

    /// For a pipeline that wants a thing's pictures and draws what has none.
    pub fn bind(&self, pass: &mut RenderPass) {
        pass.set_bind_group(1, &self.blank, &[]);
    }

    /// Those of a part, if it has any, by the pipeline for them: [`embers`]'s or [`pipeline`]'s.
    pub fn draw(&self, pass: &mut RenderPass, pipeline: &RenderPipeline, part: Part) {
        let pictures = &self.pictures[self.parts[part as usize].clone()];
        if pictures.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        for (skin, first) in pictures {
            pass.set_bind_group(1, skin, &[]);
            pass.draw(*first..first + 6, 0..1);
        }
    }
}

fn corners_of(sign: &Sign, on_rock: bool) -> Vec<f32> {
    let [x, y, height] = sign.corner;
    let corner = |[across, down]: [f32; 2]| {
        let at = [x + sign.size[0] * across, y + sign.size[1] * down, height];
        Vec3::in_scene(at) + Vec3::UP * ABOVE
    };
    let mut numbers = flat::square(corner, 0.0);
    // No shadow has to be dark here: it says what the shader is to wear it like.
    for last in numbers.iter_mut().skip(FLOATS - 1).step_by(FLOATS) {
        *last = f32::from(u8::from(on_rock));
    }
    numbers
}

pub fn pipeline(chip: &Chip) -> RenderPipeline {
    drawn_by(chip, include_str!("shaders/sign.wgsl"))
}

/// For [`Part::Embers`].
pub fn embers(chip: &Chip) -> RenderPipeline {
    drawn_by(chip, include_str!("shaders/embers.wgsl"))
}

fn drawn_by(chip: &Chip, shader: &str) -> RenderPipeline {
    let corner = VertexBufferLayout {
        array_stride: FLOATS as u64 * 4,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32],
    };
    chip.pipeline(shader, &[corner], Over::LiesOn)
}
