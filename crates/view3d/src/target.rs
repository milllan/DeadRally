//! The picture the chip draws on, and the way back from there.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use wgpu::{
    Color, CommandEncoder, Extent3d, LoadOp, MapMode, Operations, PollType, RenderPass,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp,
    SubmissionIndex, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
    TextureView,
};

use crate::Error;
use crate::chip::{COLOUR, Chip, DEPTH, PLAIN, SAMPLES};
use crate::gather::{Gather, Way, row};
use crate::screen::{Sheet, Sheets};

pub struct Target {
    pub size: [u32; 2],
    /// Every pixel's samples, their depths, and their way back.
    samples: Texture,
    depths: Texture,
    way: Way,
    /// The same on the chip alone, each pixel's samples brought together, for a screen of its own.
    sheet: Option<(TextureView, Sheet)>,
    /// What the chip has been given last, if there is a frame to be read, and the first of its columns that
    /// was drawn.
    drawn: Option<SubmissionIndex>,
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
    /// One for a screen of the chip's own if that has given its `sheets`.
    pub fn new(
        chip: &Chip,
        (gather, sheets): (&Gather, Option<&Sheets>),
        size: [u32; 2],
    ) -> Target {
        let texture = |samples: u32, format: TextureFormat, usage: TextureUsages| {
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
                view_formats: if samples == 1 { &[PLAIN] } else { &[] },
                texture_binding_view_dimension: None,
            })
        };
        let samples = texture(SAMPLES, COLOUR, TextureUsages::TEXTURE_BINDING);
        let sheet = sheets.map(|sheets| {
            let whole = texture(1, COLOUR, TextureUsages::TEXTURE_BINDING);
            let view = whole.create_view(&Default::default());
            (view, sheets.of(chip, whole))
        });
        Target {
            size,
            way: gather.way(chip, &samples),
            samples,
            depths: texture(SAMPLES, DEPTH, TextureUsages::empty()),
            sheet,
            drawn: None,
            left: 0,
            waited: Duration::ZERO,
        }
    }

    /// One with an empty frame behind it, for a thread of its own: what it is made of is some 60 MB, which
    /// the system only gets together as they are first used, and that takes as long as a frame.
    pub fn used(
        chip: &Chip,
        (gather, sheets): (&Gather, Option<&Sheets>),
        size: [u32; 2],
    ) -> Result<Target, Error> {
        let mut target = Target::new(chip, (gather, sheets), size);
        let commands = chip.device.create_command_encoder(&Default::default());
        let empty = ([0.0; 3], 0, true);
        target.draw((chip, gather), commands, empty, |_| (), |_| ());
        target.drawn = None;
        chip.settle().map(|()| target)
    }

    /// Draws a frame after what the `commands` have already, all of colour `far` before `draw` draws into it from column `left` on.
    /// First come the `shapes` of some of it, in a pass of their own that has no colours: in one with
    /// them, drivers of Intel's lose all that is drawn after something that has none. It is for
    /// [`Target::read`] if it `goes_back`, and for [`Target::sheet`] if there is one.
    pub fn draw(
        &mut self,
        (chip, gather): (&Chip, &Gather),
        mut commands: CommandEncoder,
        (far, left, goes_back): ([f32; 3], u32, bool),
        shapes: impl FnOnce(&mut RenderPass),
        draw: impl FnOnce(&mut RenderPass),
    ) {
        let [samples, depths] =
            [&self.samples, &self.depths].map(|texture| texture.create_view(&Default::default()));
        let depths = |load, store| {
            Some(RenderPassDepthStencilAttachment {
                view: &depths,
                depth_ops: Some(Operations { load, store }),
                stencil_ops: None,
            })
        };
        let [width, height] = self.size.map(|side| side as f32);
        let from = left as f32;
        {
            let mut pass = commands.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: depths(LoadOp::Clear(1.0), StoreOp::Store),
                ..Default::default()
            });
            pass.set_viewport(from, 0.0, width - from, height, 0.0, 1.0);
            shapes(&mut pass);
        }
        // The chip begins with those while the rest is written down for it, which takes a while.
        chip.queue.submit([commands.finish()]);
        let mut commands = chip.device.create_command_encoder(&Default::default());
        let [r, g, b] = far.map(f64::from);
        {
            let mut pass = commands.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &samples,
                    depth_slice: None,
                    resolve_target: self.sheet.as_ref().map(|(view, _)| view),
                    ops: Operations {
                        load: LoadOp::Clear(Color { r, g, b, a: 1.0 }),
                        store: if goes_back {
                            StoreOp::Store
                        } else {
                            StoreOp::Discard
                        },
                    },
                })],
                depth_stencil_attachment: depths(LoadOp::Load, StoreOp::Discard),
                ..Default::default()
            });
            pass.set_viewport(from, 0.0, width - from, height, 0.0, 1.0);
            draw(&mut pass);
        }
        self.left = left.min(self.size[0] - 1);
        if goes_back {
            gather.bring(chip, &mut commands, (&self.way, self.left));
        }
        let drawn = chip.queue.submit([commands.finish()]);
        self.drawn = drawn.filter(|_| goes_back);
    }

    /// The frame as it lies on the chip.
    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref().map(|(_, sheet)| sheet)
    }

    /// Waits for the frame and gives it to `take`.
    pub fn read<T>(&mut self, chip: &Chip, take: impl FnOnce(Pixels) -> T) -> Result<T, Error> {
        let Some(drawn) = self.drawn.take() else {
            return Err(Error::Failed("nothing was drawn".to_owned()));
        };
        let failed = |what: &dyn std::fmt::Display| Error::Failed(what.to_string());
        let start = Instant::now();
        let (tell, told) = mpsc::channel();
        let back = &self.way.back;
        back.slice(..).map_async(MapMode::Read, move |done| {
            // Nobody listens any more only once this has failed.
            let _ = tell.send(done);
        });
        // Not for what it has been given since.
        let waited = chip.device.poll(PollType::Wait {
            submission_index: Some(drawn),
            timeout: None,
        });
        waited.map_err(|error| failed(&error))?;
        let done = told.recv().map_err(|error| failed(&error))?;
        done.map_err(|error| failed(&error))?;
        self.waited = start.elapsed();
        let taken = {
            let bytes = back.slice(..).get_mapped_range();
            let bytes = bytes.map_err(|error| failed(&error))?;
            take(Pixels {
                size: self.size,
                left: self.left,
                bytes: &bytes,
                row: row(self.size[0] - self.left),
            })
        };
        back.unmap();
        chip.sound().map(|()| taken)
    }
}
