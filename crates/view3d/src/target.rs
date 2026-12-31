//! The picture the chip draws on, and the way back from there.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use wgpu::{
    Buffer, BufferUsages, Color, CommandEncoder, Extent3d, LoadOp, MapMode, Operations, Origin3d,
    PollType, RenderPass, RenderPassColorAttachment, RenderPassDepthStencilAttachment,
    RenderPassDescriptor, StoreOp, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, Texture, TextureDescriptor, TextureDimension, TextureFormat,
    TextureUsages,
};

use crate::Error;
use crate::chip::{COLOUR, Chip, DEPTH, SAMPLES};

/// The rows of what is read back begin at multiples of so many bytes.
const ROW: u32 = 256;

pub struct Target {
    pub size: [u32; 2],
    /// Every pixel's samples, their depths, and the picture they come to.
    samples: Texture,
    depths: Texture,
    picture: Texture,
    back: Buffer,
    /// Whether there is a frame to be read, and the first of its columns that was drawn.
    drawn: bool,
    left: u32,
    /// How long the last frame was waited for.
    pub waited: Duration,
}

/// A picture as it lies in memory: red, green, blue and alpha, 255 all over.
#[derive(Clone, Copy, Debug)]
pub struct Pixels<'a> {
    /// The whole picture's columns and rows, and the first of its columns that is here: what is left
    /// of it the status bar hides.
    pub size: [u32; 2],
    pub left: u32,
    pub bytes: &'a [u8],
    /// The bytes from one row to the next, which can be more than there are pixels for.
    pub row: usize,
}

impl Target {
    pub fn new(chip: &Chip, size: [u32; 2]) -> Target {
        let texture = |format: TextureFormat, samples: u32, usage: TextureUsages| {
            chip.device.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: TextureDimension::D2,
                format,
                usage: usage | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let none = TextureUsages::empty();
        Target {
            size,
            samples: texture(COLOUR, SAMPLES, none),
            depths: texture(DEPTH, SAMPLES, none),
            picture: texture(COLOUR, 1, TextureUsages::COPY_SRC),
            back: chip.buffer(
                u64::from(row(size[0])) * u64::from(size[1]),
                BufferUsages::MAP_READ,
            ),
            drawn: false,
            left: 0,
            waited: Duration::ZERO,
        }
    }

    /// Draws a frame after what the `commands` have already, all of colour `far` before `draw` draws into it from column `left` on.
    pub fn draw(
        &mut self,
        chip: &Chip,
        mut commands: CommandEncoder,
        (far, left): ([f32; 3], u32),
        draw: impl FnOnce(&mut RenderPass),
    ) {
        let [samples, depths, picture] = [&self.samples, &self.depths, &self.picture]
            .map(|texture| texture.create_view(&Default::default()));
        let [r, g, b] = far.map(f64::from);
        {
            let mut pass = commands.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &samples,
                    depth_slice: None,
                    resolve_target: Some(&picture),
                    ops: Operations {
                        load: LoadOp::Clear(Color { r, g, b, a: 1.0 }),
                        store: StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &depths,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.0),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            let [width, height] = self.size.map(|side| side as f32);
            let left = left as f32;
            pass.set_viewport(left, 0.0, width - left, height, 0.0, 1.0);
            draw(&mut pass);
        }
        self.left = left.min(self.size[0] - 1);
        let across = self.size[0] - self.left;
        commands.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                origin: Origin3d {
                    x: self.left,
                    y: 0,
                    z: 0,
                },
                ..self.picture.as_image_copy()
            },
            TexelCopyBufferInfo {
                buffer: &self.back,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row(across)),
                    rows_per_image: None,
                },
            },
            Extent3d {
                width: across,
                height: self.size[1],
                depth_or_array_layers: 1,
            },
        );
        chip.queue.submit([commands.finish()]);
        self.drawn = true;
    }

    /// Waits for the frame and gives it to `take`.
    pub fn read<T>(&mut self, chip: &Chip, take: impl FnOnce(Pixels) -> T) -> Result<T, Error> {
        if !std::mem::replace(&mut self.drawn, false) {
            return Err(Error::Failed("nothing was drawn".to_owned()));
        }
        let failed = |what: &dyn std::fmt::Display| Error::Failed(what.to_string());
        let start = Instant::now();
        let (tell, told) = mpsc::channel();
        self.back.slice(..).map_async(MapMode::Read, move |done| {
            // Nobody listens any more only once this has failed.
            let _ = tell.send(done);
        });
        let waited = chip.device.poll(PollType::wait_indefinitely());
        waited.map_err(|error| failed(&error))?;
        let done = told.recv().map_err(|error| failed(&error))?;
        done.map_err(|error| failed(&error))?;
        self.waited = start.elapsed();
        let taken = {
            let bytes = self.back.slice(..).get_mapped_range();
            let bytes = bytes.map_err(|error| failed(&error))?;
            take(Pixels {
                size: self.size,
                left: self.left,
                bytes: &bytes,
                row: row(self.size[0] - self.left) as usize,
            })
        };
        self.back.unmap();
        chip.sound().map(|()| taken)
    }
}

fn row(width: u32) -> u32 {
    (width * 4).next_multiple_of(ROW)
}
