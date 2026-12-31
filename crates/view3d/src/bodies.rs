//! What is drawn solid and moves: models on the chip, and in each frame which of their parts are where,
//! in which paint and in which state. Whose they are ([`crate::cars`], [`crate::things`]) is not known
//! here.

use std::ops::Range;

use deadrally_core::world::Picture;
use wgpu::{BindGroup, BindGroupLayout, Buffer, BufferUsages, IndexFormat, RenderPass};
use wgpu::{RenderPipeline, TextureFormat, TextureViewDimension};
use wgpu::{VertexBufferLayout, VertexStepMode, vertex_attr_array};

use crate::chip::{COLOUR, Chip, Over, PLAIN, bytes};
use crate::coarser::coarser;
use crate::colours::copies_of;
use crate::maths::{Mat4, Vec3};
use crate::model::{FLOATS, Model, Wheel};

/// The numbers of a part that is drawn: where, in which paint, and in which state.
const EACH: usize = 24;
/// From so far away on, in metres, a model is drawn with the corners of a grid as fine as this: some two
/// pixels of the tilted camera's picture.
const FAR: f32 = 12.0;
const FINE: f32 = 0.034;
/// So many parts there may be in a frame.
const MOST: usize = 512;

/// A part of a model on the chip.
pub struct Part {
    pub name: String,
    pub at: Vec3,
    pub wheel: Option<Wheel>,
    order: Range<u32>,
    /// The same with fewer triangles, for afar.
    far: Range<u32>,
}

/// A model on the chip.
struct OnChip {
    corners: Buffer,
    order: Buffer,
    parts: Vec<Part>,
    skin: BindGroup,
    /// How far it reaches from its middle, behind, down and to the left, and the other way.
    reach: [[f32; 3]; 2],
    wears: bool,
}

/// How a part looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    /// Its driver's colour, as light, and how much of it all shows.
    pub paint: [f32; 4],
    /// How much of the sun's light it is in.
    pub sun: f32,
    /// How bright its lamps are.
    pub glow: f32,
    /// 0 as good as new, to 3, and 4 burnt out.
    pub damage: usize,
}

impl State {
    /// Whole, in the sun, and in no driver's colour.
    pub const PLAIN: State = State {
        paint: [0.0, 0.0, 0.0, 1.0],
        sun: 1.0,
        glow: 0.0,
        damage: 0,
    };
}

pub struct Bodies {
    models: Vec<OnChip>,
    layout: BindGroupLayout,
    pipeline: RenderPipeline,
    each: Buffer,
    numbers: Vec<f32>,
    /// What to draw: which model, which of its parts, and whether as seen from afar.
    drawn: Vec<(usize, usize, bool)>,
    eye: Vec3,
}

impl Bodies {
    pub fn new(chip: &Chip) -> Bodies {
        let picture = Chip::picture(TextureViewDimension::D2);
        let layout = chip.layout(&[picture, picture, Chip::SOFT, picture, picture]);
        Bodies {
            models: Vec::new(),
            pipeline: pipeline(chip, &layout),
            layout,
            each: chip.buffer((MOST * EACH * 4) as u64, BufferUsages::VERTEX),
            numbers: Vec::new(),
            drawn: Vec::new(),
            eye: Vec3::default(),
        }
    }

    /// Takes a model over to the chip; its number here.
    pub fn add(&mut self, chip: &Chip, model: &Model) -> usize {
        self.models.push(OnChip::new(chip, &self.layout, model));
        self.models.len() - 1
    }

    pub fn parts(&self, model: usize) -> &[Part] {
        &self.models[model].parts
    }

    /// The part called so.
    pub fn part(&self, model: usize, name: &str) -> Option<usize> {
        let mut parts = self.parts(model).iter();
        parts.position(|part| part.name == name)
    }

    pub fn reach(&self, model: usize) -> [[f32; 3]; 2] {
        self.models[model].reach
    }

    /// Another frame begins, seen from `eye`.
    pub fn begin(&mut self, eye: Vec3) {
        self.eye = eye;
        self.numbers.clear();
        self.drawn.clear();
    }

    pub fn put(&mut self, (model, part): (usize, usize), placed: Mat4, state: &State) {
        if self.drawn.len() == MOST {
            return;
        }
        // Without a picture of its damage it is sooted by the shader alone.
        let wears = f32::from(u8::from(self.models[model].wears));
        self.numbers.extend(placed.0.as_flattened());
        self.numbers.extend(state.paint);
        self.numbers
            .extend([state.sun, state.glow, state.damage as f32, wears]);
        let [x, y, z, _] = placed.0[3];
        let far = (self.eye - Vec3([x, y, z])).length() > FAR;
        self.drawn.push((model, part, far));
    }

    /// All parts of a model as they are.
    pub fn put_whole(&mut self, model: usize, placed: Mat4, state: &State) {
        for part in 0..self.parts(model).len() {
            self.put((model, part), placed, state);
        }
    }

    pub fn send(&self, chip: &Chip) {
        chip.queue
            .write_buffer(&self.each, 0, &bytes(&self.numbers));
    }

    pub fn draw(&self, pass: &mut RenderPass) {
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(1, self.each.slice(..));
        let mut last = None;
        for (each, &(which, part, far)) in (0..).zip(&self.drawn) {
            let model = &self.models[which];
            if last.replace(which) != Some(which) {
                pass.set_bind_group(1, &model.skin, &[]);
                pass.set_vertex_buffer(0, model.corners.slice(..));
                pass.set_index_buffer(model.order.slice(..), IndexFormat::Uint32);
            }
            let part = &model.parts[part];
            let order = if far { &part.far } else { &part.order };
            pass.draw_indexed(order.clone(), 0, each..each + 1);
        }
    }
}

impl OnChip {
    fn new(chip: &Chip, layout: &BindGroupLayout, model: &Model) -> OnChip {
        let mut corners = Vec::new();
        let mut order: Vec<u32> = Vec::new();
        let mut parts = Vec::new();
        let mut reach = [[f32::MAX; 3], [f32::MIN; 3]];
        for part in &model.parts {
            let (first, from) = ((corners.len() / FLOATS) as u32, order.len() as u32);
            corners.extend_from_slice(&part.corners);
            order.extend(part.order.iter().map(|at| at + first));
            for corner in part.corners.chunks(FLOATS) {
                for axis in 0..3 {
                    let at = corner[axis] + part.at.0[axis];
                    reach[0][axis] = reach[0][axis].min(at);
                    reach[1][axis] = reach[1][axis].max(at);
                }
            }
            let end = order.len() as u32;
            let (fewer, fewer_order) = coarser(part, FINE);
            let first = (corners.len() / FLOATS) as u32;
            corners.extend(fewer);
            order.extend(fewer_order.iter().map(|at| at + first));
            parts.push(Part {
                name: part.name.clone(),
                at: part.at,
                wheel: part.wheel,
                order: from..end,
                far: end..order.len() as u32,
            });
        }
        let texture = |picture: &Picture, format: TextureFormat| {
            let mut levels = copies_of(picture);
            if model.is_plain {
                levels.truncate(1);
            }
            let size = [picture.width as u32, picture.height as u32];
            let texture = chip.texture(size, (levels.len() as u32, format));
            for (level, copy) in (0..).zip(&levels) {
                chip.put((&texture, level), (0, 0), (&copy.pixels, copy.width as u32));
            }
            texture
        };
        let blank = Picture {
            width: 1,
            height: 1,
            pixels: vec![[0; 4]],
        };
        let (worn, worn_finish) = match &model.worn {
            Some(worn) => (&worn.colour, &worn.finish),
            None => (&blank, &blank),
        };
        let pictures = [
            texture(&model.colour, COLOUR),
            texture(&model.finish, PLAIN),
            texture(worn, COLOUR),
            texture(worn_finish, PLAIN),
        ];
        let order_bytes: Vec<u8> = order.iter().flat_map(|at| at.to_le_bytes()).collect();
        let order = chip.buffer(order_bytes.len() as u64, BufferUsages::INDEX);
        chip.queue.write_buffer(&order, 0, &order_bytes);
        OnChip {
            corners: chip.numbers(&corners, BufferUsages::VERTEX),
            order,
            parts,
            skin: chip.skin_of(layout, &pictures.each_ref(), false),
            reach,
            wears: model.worn.is_some(),
        }
    }
}

fn pipeline(chip: &Chip, layout: &BindGroupLayout) -> RenderPipeline {
    let corner = VertexBufferLayout {
        array_stride: FLOATS as u64 * 4,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
    };
    let each = VertexBufferLayout {
        array_stride: EACH as u64 * 4,
        step_mode: VertexStepMode::Instance,
        attributes: &vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4
        ],
    };
    let source = concat!(
        include_str!("shaders/thing.wgsl"),
        include_str!("shaders/car.wgsl")
    );
    let over = Over::Hides { one_sided: false };
    chip.pipeline_with(layout, source, &[corner, each], over)
}
