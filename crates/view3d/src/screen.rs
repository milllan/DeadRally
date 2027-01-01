//! The chip shows what it has drawn by itself: pictures ([`Sheet`]) laid over each other on a window, as
//! SDL's renderer lays its textures, and a frame of the race in 3D is one of them that never leaves the
//! chip. All is worked out with the bytes of the colours and not with the light they stand for, as SDL
//! does it, so that both ways show the same. Nothing here knows of SDL.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use wgpu::rwh::{HasDisplayHandle, HasWindowHandle};
use wgpu::{
    Adapter, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindingResource,
    BlendState, Buffer, BufferUsages, Color, ColorTargetState, ColorWrites, CommandEncoder,
    CurrentSurfaceTexture, FilterMode, FragmentState, LoadOp, Operations, PipelineLayoutDescriptor,
    PresentMode, PrimitiveState, PrimitiveTopology, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor, Sampler, SamplerDescriptor,
    ShaderModuleDescriptor, ShaderSource, StoreOp, Surface, SurfaceConfiguration, SurfaceTexture,
    Texture, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
    TextureViewDimension, VertexBufferLayout, VertexState, VertexStepMode, vertex_attr_array,
};

use crate::chip::{Adapters, Chip, PLAIN};
use crate::{Error, View3d};

/// What the window takes: bytes as they are, in the order that is there.
const FORMATS: [TextureFormat; 2] = [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm];
/// A laid sheet's numbers, and for how many of them there is room: a race has five.
const NUMBERS: usize = 9;
const MOST: usize = 16;
/// So long the game waits for the window at most, as SDL does: one that nobody sees may take no picture for
/// hours.
const LONGEST: Duration = Duration::from_millis(50);

/// What a sheet is for the shader.
#[derive(Clone)]
pub struct Sheets {
    layout: BindGroupLayout,
    samplers: [Sampler; 2],
}

/// A picture on the chip that can be laid on the screen.
pub struct Sheet {
    texture: Texture,
    group: BindGroup,
}

/// Where a sheet lies and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    /// Its left and upper side, width and height on the screen, in pixels.
    pub at: [f32; 4],
    /// Whether what lies between its pixels is mixed from them, and whether it is see-through.
    pub soft: bool,
    pub over: bool,
    /// How much of its light shows, and how much of it is there, from 0 to 1.
    pub light: f32,
    pub there: f32,
}

/// What is laid on.
enum Onto {
    Window(Box<Panes>),
    /// For tools that compare.
    Picture(Texture),
}

/// What a window shows one after the other. To wait for the next, and with some systems to give one back too,
/// takes as long as nobody sees the window: a thread does that, and the game goes on.
struct Panes {
    surface: Arc<Surface<'static>>,
    adapter: Adapter,
    vsync: bool,
    config: Option<SurfaceConfiguration>,
    /// The next one, once the window has one that is free.
    next: Option<SurfaceTexture>,
    /// Shows one, if it gets one, and asks the window for the next; and whether it is at that.
    ask: Option<Sender<Option<SurfaceTexture>>>,
    told: Receiver<CurrentSurfaceTexture>,
    is_asked: bool,
    thread: Option<JoinHandle<()>>,
}

pub struct Screen {
    chip: Chip,
    onto: Onto,
    sheets: Sheets,
    /// For what hides all under it, and for what is laid over it.
    pipelines: [RenderPipeline; 2],
    places: Buffer,
    /// What lies on the next picture, from the lowest up.
    laid: Vec<(BindGroup, Lay)>,
}

impl Sheets {
    fn new(chip: &Chip) -> Sheets {
        let sampler = |filter| {
            chip.device.create_sampler(&SamplerDescriptor {
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        Sheets {
            layout: chip.layout(&[
                Chip::picture(TextureViewDimension::D2),
                Chip::SOFT,
                Chip::SOFT,
            ]),
            samplers: [FilterMode::Nearest, FilterMode::Linear].map(sampler),
        }
    }

    /// The `texture` as one, whatever its colours are elsewhere.
    pub fn of(&self, chip: &Chip, texture: Texture) -> Sheet {
        let view = texture.create_view(&TextureViewDescriptor {
            format: Some(PLAIN),
            usage: Some(TextureUsages::TEXTURE_BINDING),
            ..Default::default()
        });
        let resources = [
            BindingResource::TextureView(&view),
            BindingResource::Sampler(&self.samplers[0]),
            BindingResource::Sampler(&self.samplers[1]),
        ];
        let entries = (0..).zip(resources);
        let entries = entries.map(|(binding, resource)| BindGroupEntry { binding, resource });
        let group = chip.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries.collect::<Vec<_>>(),
        });
        Sheet { texture, group }
    }
}

impl Screen {
    /// Finds a chip that can show its pictures in `window`, which they hold on to. To be called on the thread
    /// the window belongs to, and dropped there.
    ///
    /// # Errors
    ///
    /// If there is none that will do, or it fails.
    pub fn new(
        adapters: Adapters,
        window: impl HasWindowHandle + HasDisplayHandle + Send + Sync + 'static,
        vsync: bool,
    ) -> Result<Screen, Error> {
        let instance = Chip::instance();
        let surface = instance.create_surface(window);
        let surface = surface.map_err(|error| Error::NoChip(error.to_string()))?;
        let (chip, adapter) = Chip::on(&instance, Some(&surface), adapters)?;
        let format = format(&surface.get_capabilities(&adapter).formats);
        let format = format.ok_or_else(|| Error::NoChip("no colours for it".to_owned()))?;
        let panes = Panes::new(&chip, (surface, adapter), vsync);
        Ok(Screen::onto(chip, Onto::Window(Box::new(panes)), format))
    }

    /// One without a window, so large, that [`Screen::read`] reads.
    ///
    /// # Errors
    ///
    /// If there is no chip that will do, or it fails.
    pub fn off(adapters: Adapters, size: [u32; 2]) -> Result<Screen, Error> {
        let chip = Chip::find(adapters)?;
        let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
        let onto = Onto::Picture(chip.texture_for(size, (1, PLAIN), usage));
        Ok(Screen::onto(chip, onto, PLAIN))
    }

    fn onto(chip: Chip, onto: Onto, format: TextureFormat) -> Screen {
        let sheets = Sheets::new(&chip);
        let pipelines = [None, Some(BlendState::ALPHA_BLENDING)]
            .map(|blend| pipeline(&chip, &sheets.layout, (format, blend)));
        let bytes = (MOST * NUMBERS * 4) as u64;
        Screen {
            places: chip.buffer(bytes, BufferUsages::VERTEX),
            sheets,
            pipelines,
            onto,
            laid: Vec::new(),
            chip,
        }
    }

    /// What the chip is called.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.chip.name
    }

    /// The view in 3D on this chip, as [`View3d::new`] makes it on one of its own.
    pub fn view3d(&self, models: Option<PathBuf>) -> View3d {
        View3d::on(self.chip.clone(), models, Some(self.sheets.clone()))
    }

    /// Another picture to lay, of so many columns and rows.
    #[must_use]
    pub fn sheet(&self, size: [u32; 2]) -> Sheet {
        self.sheets
            .of(&self.chip, self.chip.texture(size, (1, PLAIN)))
    }

    /// Puts pixels, red, green, blue and alpha, into the part of `sheet` that begins at this column and row
    /// and is so wide and high. From one row to the next are `row` bytes.
    pub fn put(&self, sheet: &Sheet, part: [u32; 4], (bytes, row): (&[u8], usize)) {
        self.chip.put_part(&sheet.texture, part, (bytes, row));
    }

    /// Waits for the window's next picture, which is as large as the window is now. Whether there is one:
    /// nobody sees a window that gets none.
    ///
    /// # Errors
    ///
    /// If this cannot go on.
    pub fn wait(&mut self, size: [u32; 2]) -> Result<bool, Error> {
        self.chip.sound()?;
        match &mut self.onto {
            Onto::Window(panes) => panes.wait(&self.chip, size),
            Onto::Picture(_) => Ok(true),
        }
    }

    /// Lays a sheet on what lies there already.
    pub fn lay(&mut self, sheet: &Sheet, lay: Lay) {
        self.laid.push((sheet.group.clone(), lay));
    }

    /// Shows what has been laid since the last time, on black.
    ///
    /// # Errors
    ///
    /// If the chip fails.
    pub fn show(&mut self) -> Result<(), Error> {
        let laid = std::mem::take(&mut self.laid);
        let (texture, picture) = match &mut self.onto {
            Onto::Window(panes) => match panes.next.take() {
                Some(picture) => (picture.texture.clone(), Some(picture)),
                None => return self.chip.sound(),
            },
            Onto::Picture(texture) => (texture.clone(), None),
        };
        let size = [texture.width(), texture.height()].map(|side| side as f32);
        let numbers = laid.iter().take(MOST).flat_map(|(_, lay)| {
            let [x, y, width, height] = lay.at;
            let soft = f32::from(u8::from(lay.soft));
            [
                x, y, width, height, size[0], size[1], lay.light, lay.there, soft,
            ]
        });
        let bytes = numbers.flat_map(f32::to_le_bytes).collect::<Vec<_>>();
        self.chip.queue.write_buffer(&self.places, 0, &bytes);
        let mut commands = self.chip.device.create_command_encoder(&Default::default());
        let view = texture.create_view(&Default::default());
        self.draw(&mut commands, &view, &laid);
        self.chip.queue.submit([commands.finish()]);
        if let Onto::Window(panes) = &mut self.onto {
            panes.ask(picture);
        }
        self.chip.sound()
    }

    fn draw(&self, commands: &mut CommandEncoder, view: &TextureView, laid: &[(BindGroup, Lay)]) {
        let mut pass = commands.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_vertex_buffer(0, self.places.slice(..));
        for (which, (group, lay)) in (0..).zip(laid.iter().take(MOST)) {
            pass.set_pipeline(&self.pipelines[usize::from(lay.over)]);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..4, which..which + 1);
        }
    }

    /// Lets go of the window, for something else to show in it. As long as nobody sees it that may take.
    pub fn leave(mut self) {
        if let Onto::Window(panes) = &mut self.onto {
            while !panes.end(LONGEST) {}
        }
    }

    /// What a screen without a window shows, its rows one right after the other.
    ///
    /// # Errors
    ///
    /// If the chip fails, or there is a window.
    pub fn read(&self) -> Result<Vec<u8>, Error> {
        match &self.onto {
            Onto::Picture(texture) => self.chip.read(texture),
            Onto::Window(_) => Err(Error::Failed("a window is not read".to_owned())),
        }
    }
}

impl Panes {
    fn new(chip: &Chip, (surface, adapter): (Surface<'static>, Adapter), vsync: bool) -> Panes {
        let surface = Arc::new(surface);
        let (ask, asked) = channel::<Option<SurfaceTexture>>();
        let (tell, told) = channel();
        let (of_thread, queue) = (Arc::clone(&surface), chip.queue.clone());
        let thread = std::thread::spawn(move || {
            for shown in asked {
                if let Some(shown) = shown {
                    queue.present(shown);
                }
                if tell.send(of_thread.get_current_texture()).is_err() {
                    break;
                }
            }
        });
        Panes {
            surface,
            adapter,
            vsync,
            config: None,
            next: None,
            ask: Some(ask),
            told,
            is_asked: false,
            thread: Some(thread),
        }
    }

    fn ask(&mut self, shown: Option<SurfaceTexture>) {
        if let Some(ask) = &self.ask {
            // Nobody hears it only once that thread is gone, which the next answer tells.
            let _ = ask.send(shown);
            self.is_asked = true;
        }
    }

    /// Ends the thread, whose last wait has to end for that; whether it has within so long.
    fn end(&mut self, most: Duration) -> bool {
        (self.ask, self.next) = (None, None);
        let start = Instant::now();
        let goes_on = |thread: &JoinHandle<()>| !thread.is_finished();
        while self.thread.as_ref().is_some_and(goes_on) {
            if start.elapsed() > most {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.thread = None;
        true
    }

    fn wait(&mut self, chip: &Chip, size: [u32; 2]) -> Result<bool, Error> {
        if size.contains(&0) {
            return Ok(false);
        }
        let lost = || Error::Failed("the window is lost".to_owned());
        let start = Instant::now();
        loop {
            if self.is_asked {
                let left = LONGEST.saturating_sub(start.elapsed());
                let told = match self.told.recv_timeout(left) {
                    Ok(told) => told,
                    Err(RecvTimeoutError::Timeout) => return Ok(false),
                    Err(RecvTimeoutError::Disconnected) => return Err(lost()),
                };
                self.is_asked = false;
                match told {
                    CurrentSurfaceTexture::Success(next)
                    | CurrentSurfaceTexture::Suboptimal(next) => self.next = Some(next),
                    CurrentSurfaceTexture::Outdated => self.config = None,
                    CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => {
                        return Ok(false);
                    }
                    CurrentSurfaceTexture::Lost | CurrentSurfaceTexture::Validation => {
                        return Err(chip.sound().err().unwrap_or_else(lost));
                    }
                }
            }
            let known = self.config.as_ref();
            if !known.is_some_and(|known| [known.width, known.height] == size) {
                // It has to be gone before that.
                self.next = None;
                let config = self.configuration(size).ok_or_else(lost)?;
                self.surface.configure(&chip.device, &config);
                chip.sound()?;
                self.config = Some(config);
            }
            if self.next.is_some() {
                return Ok(true);
            }
            self.ask(None);
        }
    }

    /// How the window takes pictures of this size, if it does.
    fn configuration(&self, [width, height]: [u32; 2]) -> Option<SurfaceConfiguration> {
        let can = self.surface.get_capabilities(&self.adapter);
        let usual = self
            .surface
            .get_default_config(&self.adapter, width, height)?;
        // Without the wait, and without a picture torn in two where that can be had.
        let free = [PresentMode::Mailbox, PresentMode::Immediate];
        let free = free
            .into_iter()
            .find(|mode| !self.vsync && can.present_modes.contains(mode));
        Some(SurfaceConfiguration {
            format: format(&can.formats)?,
            present_mode: free.unwrap_or(PresentMode::Fifo),
            desired_maximum_frame_latency: 1,
            ..usual
        })
    }
}

impl Drop for Panes {
    /// The window belongs to this thread, so its surface goes here and not as the other one ends. If that
    /// waits for a window that nobody sees, both stay until the program has ended.
    fn drop(&mut self) {
        if !self.end(LONGEST * 20) {
            std::mem::forget(Arc::clone(&self.surface));
        }
    }
}

/// Which of them it is to be.
fn format(can: &[TextureFormat]) -> Option<TextureFormat> {
    FORMATS.into_iter().find(|format| can.contains(format))
}

fn pipeline(
    chip: &Chip,
    sheet: &BindGroupLayout,
    (format, blend): (TextureFormat, Option<BlendState>),
) -> RenderPipeline {
    let device = &chip.device;
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(include_str!("shaders/screen.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(sheet)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: VertexState {
            module: &module,
            entry_point: Some("corner"),
            compilation_options: Default::default(),
            buffers: &[Some(VertexBufferLayout {
                array_stride: (NUMBERS * 4) as u64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32],
            })],
        },
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("laid"),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend,
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
