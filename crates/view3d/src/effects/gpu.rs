//! The effects on the graphics chip: the pictures they are made of, the picture of their light, and
//! the draw of each frame's.

use deadrally_core::world::World;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindingResource, Buffer,
    BufferUsages, Color, CommandEncoder, FilterMode, LoadOp, MipmapFilterMode, Operations,
    RenderPass, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline, SamplerDescriptor,
    StoreOp, Texture, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
    TextureViewDimension, VertexBufferLayout, VertexStepMode, vertex_attr_array,
};

use super::colours::{Colours, ROWS, STEPS};
use super::frame::{Air, Body, Frame};
use super::ground::{Earth, Ground};
use super::lights::{self, Lights};
use super::shapes;
use super::sprites::{self, Sprite};
use super::ways::{CarNow, Way};
use crate::camera::Seen;
use crate::chip::{COLOUR, Chip, Over};
use crate::ground::GroundTexture;

/// The most pictures and corners of lights in a frame: of the pictures the nearest stay.
const MOST: usize = 6000;
const MOST_CORNERS: usize = 6000;

/// The first corner of the lights' picture, in metres: it lies round what the view looks at, and moves
/// by whole pixels of its own, or the lights would swim on the road.
pub fn light_corner(seen: &Seen) -> [f32; 2] {
    let step = lights::METRES / lights::SIDE as f32;
    let way = (seen.to - seen.eye).0;
    let far = (way[0] * way[0] + way[2] * way[2]).sqrt().max(0.01);
    [0, 2].map(|k| {
        let middle = seen.eye.0[k] + way[k] / far * lights::METRES * 0.36;
        ((middle - lights::METRES / 2.0) / step).floor() * step
    })
}

/// The picture of the effects' light, which all shaders read, and what it is drawn with.
pub struct Lamps {
    pub picture: TextureView,
    pipeline: RenderPipeline,
    corners: Buffer,
}

impl Lamps {
    pub fn new(chip: &Chip) -> Lamps {
        let side = [lights::SIDE; 2];
        let usage = TextureUsages::RENDER_ATTACHMENT;
        let picture = chip.texture_for(side, (1, TextureFormat::Rgba16Float), usage);
        let corner = VertexBufferLayout {
            array_stride: lights::BYTES as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4],
        };
        let source = include_str!("../shaders/lights.wgsl");
        Lamps {
            picture: picture.create_view(&Default::default()),
            pipeline: chip.light_pipeline(source, &[corner]),
            corners: chip.buffer((MOST_CORNERS * lights::BYTES) as u64, BufferUsages::VERTEX),
        }
    }
}

pub struct Effects {
    /// What each heat looks like in this race; `with` it and their shapes the pictures are drawn.
    heat: Texture,
    with: BindGroup,
    pipeline: RenderPipeline,
    sprites: Buffer,
    colours: Option<Colours>,
    ways: Vec<Way>,
    /// What the last frame was made of, its memory for the next, and how much of it there is.
    shown: Vec<Sprite>,
    lights: Lights,
    bytes: Vec<u8>,
    count: u32,
}

impl Effects {
    pub fn new(chip: &Chip) -> Effects {
        let side = shapes::SIDE as u32;
        let shapes = chip.textures(
            side,
            shapes::COUNT,
            (shapes::LEVELS, TextureFormat::Rg8Unorm),
        );
        for (layer, levels) in (0..).zip(shapes::all()) {
            for (level, bytes) in (0..).zip(levels) {
                chip.put_bytes((&shapes, level, layer), (&bytes, side >> level), 2);
            }
        }
        let shapes = shapes.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let heat = chip.texture([STEPS, ROWS], (1, COLOUR));
        let layout = chip.layout(&[
            Chip::picture(TextureViewDimension::D2Array),
            Chip::picture(TextureViewDimension::D2),
            Chip::SOFT,
        ]);
        let instance = VertexBufferLayout {
            array_stride: sprites::BYTES as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![
                0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32, 4 => Float32x4
            ],
        };
        let source = include_str!("../shaders/sprites.wgsl");
        Effects {
            with: bound(chip, &layout, (&shapes, &heat)),
            pipeline: chip.pipeline_with(&layout, source, &[instance], Over::LiesOn),
            heat,
            sprites: chip.buffer((MOST * sprites::BYTES) as u64, BufferUsages::VERTEX),
            colours: None,
            ways: Vec::new(),
            shown: Vec::new(),
            lights: Lights::default(),
            bytes: Vec::new(),
            count: 0,
        }
    }

    /// Another race begins.
    pub fn forget(&mut self) {
        self.colours = None;
        self.ways.clear();
    }

    /// The effects of `world` worked out and sent, and their light drawn into its picture before the
    /// world's pass of `commands` begins, by the group `of_frame` that has the frame's numbers alone.
    pub fn take(
        &mut self,
        (chip, lamps): (&Chip, &Lamps),
        (commands, of_frame): (&mut CommandEncoder, &BindGroup),
        (world, ground, earth): (&World, &GroundTexture, Earth),
        (seen, bodies): (&Seen, &[Body]),
    ) {
        let heat = &self.heat;
        let colours = self.colours.get_or_insert_with(|| {
            let colours = Colours::new(&world.track.palette);
            chip.put((heat, 0), (0, 0), (&colours.heat, STEPS));
            colours
        });
        let time = world.ticks as f32;
        let cars: Vec<CarNow> = world.cars.iter().map(CarNow::of).collect();
        self.ways.resize_with(cars.len(), Way::default);
        for (way, car) in self.ways.iter_mut().zip(&cars) {
            way.goes_on(time, car);
        }
        let mut frame = Frame {
            time,
            births: &world.births,
            mines: &world.mines,
            cars: &cars,
            ways: &self.ways,
            bodies,
            player: world.view.player,
            colours,
            air: Air::DAY,
            ground: &Ground {
                track: &world.track,
                tiles: ground.means(),
                earth,
            },
            eye: seen.eye.0,
            sprites: std::mem::take(&mut self.shown),
            lights: std::mem::take(&mut self.lights),
        };
        frame.sprites.clear();
        frame.lights.clear();
        frame.work_out();
        (self.shown, self.lights) = (frame.sprites, frame.lights);

        let corners = (self.lights.corners(&mut self.bytes) as usize).min(MOST_CORNERS);
        let bytes = &self.bytes[..corners * lights::BYTES];
        chip.queue.write_buffer(&lamps.corners, 0, bytes);
        let way = (seen.to - seen.eye).0;
        sprites::in_order(&self.shown, (seen.eye.0, way), &mut self.bytes);
        let count = self.shown.len().min(MOST);
        let first = self.bytes.len() - count * sprites::BYTES;
        chip.queue
            .write_buffer(&self.sprites, 0, &self.bytes[first..]);
        self.count = count as u32;

        let mut pass = commands.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &lamps.picture,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&lamps.pipeline);
        pass.set_bind_group(0, of_frame, &[]);
        pass.set_vertex_buffer(0, lamps.corners.slice(..));
        pass.draw(0..corners as u32, 0..1);
    }

    /// Over all of the world that hides what is behind it.
    pub fn draw(&self, pass: &mut RenderPass) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.with, &[]);
        pass.set_vertex_buffer(0, self.sprites.slice(..));
        pass.draw(0..6, 0..self.count);
    }
}

fn bound(
    chip: &Chip,
    layout: &BindGroupLayout,
    (shapes, heat): (&TextureView, &Texture),
) -> BindGroup {
    let heat = heat.create_view(&Default::default());
    let sampler = chip.device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        ..Default::default()
    });
    let entry = |binding, resource| BindGroupEntry { binding, resource };
    chip.device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            entry(0, BindingResource::TextureView(shapes)),
            entry(1, BindingResource::TextureView(&heat)),
            entry(2, BindingResource::Sampler(&sampler)),
        ],
    })
}
