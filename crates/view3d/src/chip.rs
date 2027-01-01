//! The graphics chip: finding one, what goes wrong with it, and the few shapes of things made on it.
//! The rest of the crate says what it wants of it and never which system's interface is under it.

use std::pin::pin;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use deadrally_core::world::Rgba;
use wgpu::{
    Adapter, AddressMode, Backends, BindGroup, BindGroupDescriptor, BindGroupEntry,
    BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType,
    BlendState, Buffer, BufferBindingType, BufferDescriptor, BufferUsages,
    COPY_BYTES_PER_ROW_ALIGNMENT, ColorTargetState, ColorWrites, CommandEncoder, CompareFunction,
    DepthBiasState, DepthStencilState, Device, DeviceDescriptor, DeviceType, Extent3d, Face,
    Features, FilterMode, FragmentState, Instance, InstanceDescriptor, Limits, MapMode,
    MemoryHints, MipmapFilterMode, MultisampleState, Origin3d, PipelineLayoutDescriptor, PollType,
    PowerPreference, PrimitiveState, Queue, RenderPipeline, RenderPipelineDescriptor,
    RequestAdapterOptions, Sampler, SamplerBindingType, SamplerDescriptor, ShaderModuleDescriptor,
    ShaderSource, ShaderStages, Surface, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor, TextureDimension,
    TextureFormat, TextureSampleType, TextureUsages, TextureViewDimension, VertexBufferLayout,
    VertexState,
};

use crate::Error;

/// Each of the picture's pixels is worked out at so many places.
pub const SAMPLES: u32 = 4;
/// What the picture and the colours in textures are: sRGB bytes, taken for the light they stand for
/// wherever something is worked out with them.
pub const COLOUR: TextureFormat = TextureFormat::Rgba8UnormSrgb;
/// The same bytes where they are no colours.
pub const PLAIN: TextureFormat = TextureFormat::Rgba8Unorm;
pub const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// Its memory is asked for in blocks of so many bytes: the system clears a whole one as it is first used,
/// and whoever gives the chip something to do waits for that. Of the usual 128 MB that is four frames.
const BLOCK: u64 = 8 << 20;
/// How long a thread that waits for it sleeps between two looks, and one that gives it much between two
/// parts of that, and how many bytes those are.
const LOOKS: Duration = Duration::from_millis(2);
const BAND: u32 = 1 << 20;
/// The largest side of a texture wanted: the longest track's ground is 5632 pixels.
pub const LARGEST: u32 = 8192;
/// How many of a texture's pixels are looked at where it is seen at a slant.
const SLANT: u16 = 8;

/// What every shader begins with, what those have besides that draw the world, and those of a thing
/// with pictures of its own.
const FRAME: &str = include_str!("shaders/frame.wgsl");
const COMMON: &str = include_str!("shaders/common.wgsl");
const THING: &str = include_str!("shaders/thing.wgsl");

/// Which adapters will do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adapters {
    /// A graphics chip: the only thing fast enough for a race.
    Chips,
    /// A program that pretends to be one too: for tests.
    Any,
}

/// All its parts are handles, so another thread can have it too.
#[derive(Clone)]
pub struct Chip {
    pub device: Device,
    pub queue: Queue,
    /// What it is called.
    pub name: String,
    /// Whether its memory is the computer's own, so that what it writes need not be copied to be read.
    pub shares: bool,
    /// The first thing that went wrong; from then on nothing it gives is to be trusted.
    fault: Arc<Mutex<Option<String>>>,
    /// What the shaders get: what all in the world have in common ([`crate::frame`]), and a thing's own
    /// pictures.
    pub of_frame: BindGroupLayout,
    /// The frame's numbers alone, for what is drawn before there is the lamps' light.
    pub of_view: BindGroupLayout,
    pub of_thing: BindGroupLayout,
    clamped: Sampler,
    mirrored: Sampler,
}

/// What `future` comes to. The systems' own interfaces have it ready at once; only a browser's would
/// make one wait.
fn ready<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(done) = future.as_mut().poll(&mut context) {
            return done;
        }
        std::thread::yield_now();
    }
}

/// How a pipeline treats what is behind what it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// It hides it; with `one_sided` only where its front is seen.
    Hides { one_sided: bool },
    /// The same of what has its shape there already ([`Chip::shape_pipeline`]): it is drawn where that is
    /// what hides all else.
    Fills { one_sided: bool },
    /// It is see-through, its colour already less by as much, and lies on what is there.
    LiesOn,
    /// It is not seen, and hides what is drawn behind it from then on: what is there already shows.
    Keeps,
}

/// What a pipeline is made of.
struct Drawing<'a> {
    groups: &'a [Option<&'a BindGroupLayout>],
    source: String,
    /// The functions in it for a corner and, unless all of a shape is there, a pixel.
    entries: (&'a str, Option<&'a str>),
    vertices: &'a [VertexBufferLayout<'a>],
    /// Whether what is seen from behind is left out.
    culls: bool,
    /// Whether it leaves its depths there, and by what of them it is drawn, if there are any.
    depth: Option<(bool, CompareFunction)>,
    /// None of a shape.
    colour: Option<ColorTargetState>,
}

/// The same of one in the world's own pass.
struct InWorld<'a> {
    groups: &'a [Option<&'a BindGroupLayout>],
    source: &'a str,
    entries: [&'a str; 2],
    vertices: &'a [VertexBufferLayout<'a>],
    over: Over,
}

fn layout(device: &Device, entries: &[BindingType]) -> BindGroupLayout {
    let entries = (0..).zip(entries);
    let entries = entries.map(|(binding, &ty)| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    });
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: None,
        entries: &entries.collect::<Vec<_>>(),
    })
}

impl Chip {
    pub fn find(adapters: Adapters) -> Result<Chip, Error> {
        Chip::on(&Chip::instance(), None, adapters).map(|(chip, _)| chip)
    }

    /// The systems' own interfaces.
    pub fn instance() -> Instance {
        Instance::new(InstanceDescriptor {
            backends: Backends::VULKAN | Backends::DX12 | Backends::METAL,
            ..InstanceDescriptor::new_without_display_handle()
        })
    }

    /// One that can show its pictures on this `surface`, if there is one, and what it was made from.
    pub fn on(
        instance: &Instance,
        surface: Option<&Surface>,
        adapters: Adapters,
    ) -> Result<(Chip, Adapter), Error> {
        let adapter = ready(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        }));
        let adapter = adapter.map_err(|error| Error::NoChip(error.to_string()))?;
        let info = adapter.get_info();
        if adapters == Adapters::Chips && info.device_type == DeviceType::Cpu {
            return Err(Error::NoChip(format!("{} is none", info.name)));
        }
        let largest = adapter.limits().max_texture_dimension_2d.min(LARGEST);
        let shares = matches!(
            info.device_type,
            DeviceType::IntegratedGpu | DeviceType::Cpu
        ) && adapter
            .features()
            .contains(Features::MAPPABLE_PRIMARY_BUFFERS);
        let device = ready(adapter.request_device(&DeviceDescriptor {
            required_features: if shares {
                Features::MAPPABLE_PRIMARY_BUFFERS
            } else {
                Features::empty()
            },
            required_limits: Limits {
                max_texture_dimension_2d: largest,
                ..Limits::downlevel_defaults()
            },
            memory_hints: MemoryHints::Manual {
                suballocated_device_memory_block_size: BLOCK..BLOCK,
            },
            ..Default::default()
        }));
        let (device, queue) = device.map_err(|error| Error::NoChip(error.to_string()))?;
        let fault = Arc::default();
        let note = |fault: &Arc<Mutex<Option<String>>>, what: String| {
            let mut fault = fault.lock().unwrap_or_else(PoisonError::into_inner);
            fault.get_or_insert(what);
        };
        let of_errors = Arc::clone(&fault);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            note(&of_errors, error.to_string());
        }));
        let of_loss = Arc::clone(&fault);
        device.set_device_lost_callback(move |_, why| {
            note(&of_loss, format!("the graphics chip is gone: {why}"));
        });
        let sampler = |mode| {
            device.create_sampler(&SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                anisotropy_clamp: SLANT,
                ..Default::default()
            })
        };
        let (clamped, mirrored) = (
            sampler(AddressMode::ClampToEdge),
            sampler(AddressMode::MirrorRepeat),
        );
        let view = BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let picture = Chip::picture(TextureViewDimension::D2);
        let of_view = layout(&device, &[view]);
        let cells = BindingType::Texture {
            sample_type: TextureSampleType::Uint,
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        };
        let grain = Chip::picture(TextureViewDimension::D2Array);
        // `shaders/common.wgsl` says what each is.
        let of_frame = layout(
            &device,
            &[
                view,
                picture,
                Chip::SOFT,
                picture,
                picture,
                picture,
                picture,
                grain,
                cells,
                picture,
                Chip::SOFT,
                Chip::SOFT,
                picture,
                picture,
            ],
        );
        let of_thing = layout(&device, &[picture, picture, Chip::SOFT]);
        let chip = Chip {
            name: format!("{} ({:?})", info.name, info.backend),
            shares,
            device,
            queue,
            fault,
            of_frame,
            of_view,
            of_thing,
            clamped,
            mirrored,
        };
        chip.sound().map(|()| (chip, adapter))
    }

    /// How soft pictures are read.
    pub const SOFT: BindingType = BindingType::Sampler(SamplerBindingType::Filtering);

    /// A picture for a shader, or several as large on each other.
    pub fn picture(view_dimension: TextureViewDimension) -> BindingType {
        BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        }
    }

    pub fn layout(&self, entries: &[BindingType]) -> BindGroupLayout {
        layout(&self.device, entries)
    }

    /// Has the chip take over now what was put into its textures, and frees what that went through: else
    /// it all piles up until something is drawn.
    pub fn hand_over(&self) -> Result<(), Error> {
        self.queue.submit([]);
        let polled = self.device.poll(PollType::Poll);
        polled.map_err(|error| Error::Failed(error.to_string()))?;
        self.sound()
    }

    /// The same, and waits until it has: for what is made on a thread of its own, so that the race's has
    /// nothing of it left to do. That one goes on meanwhile, so this only looks now and then: while one
    /// thread waits for the chip itself, no other can give it anything to do.
    pub fn settle(&self) -> Result<(), Error> {
        self.queue.submit([]);
        let (tell, told) = channel();
        self.queue.on_submitted_work_done(move || {
            // Nobody listens any more only once the chip has failed.
            let _ = tell.send(());
        });
        while told.try_recv().is_err() {
            let polled = self.device.poll(PollType::Poll);
            polled.map_err(|error| Error::Failed(error.to_string()))?;
            self.sound()?;
            std::thread::sleep(LOOKS);
        }
        self.sound()
    }

    /// Whether all has gone well so far.
    pub fn sound(&self) -> Result<(), Error> {
        let fault = self.fault.lock().unwrap_or_else(PoisonError::into_inner);
        match &*fault {
            Some(fault) => Err(Error::Failed(fault.clone())),
            None => Ok(()),
        }
    }

    pub fn buffer(&self, bytes: u64, usage: BufferUsages) -> Buffer {
        self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: bytes,
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// A buffer with these numbers in it.
    pub fn numbers(&self, numbers: &[f32], usage: BufferUsages) -> Buffer {
        // One of no size is not allowed.
        let buffer = self.buffer((numbers.len() as u64 * 4).max(4), usage);
        self.queue.write_buffer(&buffer, 0, &bytes(numbers));
        buffer
    }

    pub fn texture(&self, size: [u32; 2], kind: (u32, TextureFormat)) -> Texture {
        self.texture_for(size, kind, TextureUsages::COPY_DST)
    }

    /// One that something else than pixels gets into.
    pub fn texture_for(
        &self,
        [width, height]: [u32; 2],
        kind: (u32, TextureFormat),
        usage: TextureUsages,
    ) -> Texture {
        self.layers([width, height, 1], kind, usage)
    }

    /// So many square pictures on each other.
    pub fn textures(&self, side: u32, count: u32, kind: (u32, TextureFormat)) -> Texture {
        self.layers([side, side, count], kind, TextureUsages::COPY_DST)
    }

    fn layers(
        &self,
        [width, height, layers]: [u32; 3],
        (levels, format): (u32, TextureFormat),
        usage: TextureUsages,
    ) -> Texture {
        self.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: layers,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Pixels, so many in a row, into a level of `texture`.
    pub fn put(&self, to: (&Texture, u32), (pixels, width): (&[Rgba], u32)) {
        let size = [width, pixels.len() as u32 / width];
        self.put_level(to, (pixels.as_flattened(), size), 4);
    }

    /// The whole of a level of `texture`, so wide and high, of `bytes`, so many for `each` pixel.
    pub fn put_level(
        &self,
        (texture, level): (&Texture, u32),
        picture: (&[u8], [u32; 2]),
        each: u32,
    ) {
        self.put_layer((texture, level, 0), picture, each);
    }

    /// The same of a layer of `texture`. A large picture goes in bands, each by itself: the chip takes all
    /// over that has come together whenever anybody gives it something to do, and that may be the
    /// race, which a model's pictures in one would keep for longer than a frame.
    pub fn put_layer(
        &self,
        (texture, level, layer): (&Texture, u32, u32),
        (bytes, [width, height]): (&[u8], [u32; 2]),
        each: u32,
    ) {
        let row = width * each;
        let rows = (BAND / row).max(1);
        for (first, band) in (0..).zip(bytes.chunks((rows * row) as usize)) {
            self.queue.write_texture(
                TexelCopyTextureInfo {
                    texture,
                    mip_level: level,
                    origin: Origin3d {
                        x: 0,
                        y: first * rows,
                        z: layer,
                    },
                    aspect: TextureAspect::All,
                },
                band,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
                Extent3d {
                    width,
                    height: band.len() as u32 / row,
                    depth_or_array_layers: 1,
                },
            );
            if height > rows {
                self.queue.submit([]);
                std::thread::sleep(LOOKS);
            }
        }
    }

    /// Pixels of four bytes, `row` of these from one row to the next, into the part of `texture` that begins at
    /// this column and row and is so wide and high.
    pub fn put_part(
        &self,
        texture: &Texture,
        [x, y, width, height]: [u32; 4],
        (bytes, row): (&[u8], usize),
    ) {
        self.queue.write_texture(
            TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: Origin3d { x, y, z: 0 },
                aspect: TextureAspect::All,
            },
            bytes,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row as u32),
                rows_per_image: None,
            },
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// All of a `texture` with four bytes for each pixel, its rows one right after the other: for tools.
    pub fn read(&self, texture: &Texture) -> Result<Vec<u8>, Error> {
        let [width, height] = [texture.width(), texture.height()];
        let row = (width * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let back = self.buffer(u64::from(row) * u64::from(height), BufferUsages::MAP_READ);
        let mut commands = self.device.create_command_encoder(&Default::default());
        commands.copy_texture_to_buffer(
            texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &back,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        self.queue.submit([commands.finish()]);
        // Whether that went well is told by asking for the bytes.
        back.slice(..).map_async(MapMode::Read, |_| ());
        let failed = |error: &dyn std::fmt::Display| Error::Failed(error.to_string());
        let polled = self.device.poll(PollType::wait_indefinitely());
        polled.map_err(|error| failed(&error))?;
        let bytes = back.slice(..).get_mapped_range();
        let bytes = bytes.map_err(|error| failed(&error))?;
        let rows = bytes.chunks(row as usize);
        Ok(rows
            .flat_map(|row| &row[..width as usize * 4])
            .copied()
            .collect())
    }

    /// A square of `side` pixels out of a buffer, whose rows are so many bytes, into a level of a texture.
    pub fn copy(
        &self,
        commands: &mut CommandEncoder,
        (from, offset, row): (&Buffer, u64, u32),
        (texture, level, [x, y]): (&Texture, u32, [u32; 2]),
        side: u32,
    ) {
        commands.copy_buffer_to_texture(
            TexelCopyBufferInfo {
                buffer: from,
                layout: TexelCopyBufferLayout {
                    offset,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: Origin3d { x, y, z: 0 },
                aspect: TextureAspect::All,
            },
            Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
    }

    /// A square picture of `bytes`, `side` wide with so many of them for each pixel, into a level of
    /// `texture` from this column, row and layer on.
    pub fn put_bytes(
        &self,
        (texture, level, [x, y, z]): (&Texture, u32, [u32; 3]),
        (bytes, side): (&[u8], u32),
        each: u32,
    ) {
        self.queue.write_texture(
            TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: Origin3d { x, y, z },
                aspect: TextureAspect::All,
            },
            bytes,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * each),
                rows_per_image: None,
            },
            Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
    }

    /// A thing's two pictures for its shader, going on past their sides in the mirror or not at all.
    pub fn skin(&self, first: &Texture, second: &Texture, mirrored: bool) -> BindGroup {
        self.skin_of(&self.of_thing, &[first, second], mirrored)
    }

    /// The same for a thing with more pictures, which come after how the first two are read.
    pub fn skin_of(
        &self,
        layout: &BindGroupLayout,
        pictures: &[&Texture],
        mirrored: bool,
    ) -> BindGroup {
        let views = pictures
            .iter()
            .map(|one| one.create_view(&Default::default()));
        let views: Vec<_> = views.collect();
        let sampler = if mirrored {
            &self.mirrored
        } else {
            &self.clamped
        };
        let mut resources: Vec<_> = views.iter().map(BindingResource::TextureView).collect();
        resources.insert(2, BindingResource::Sampler(sampler));
        let entries = (0..).zip(resources);
        let entries = entries.map(|(binding, resource)| BindGroupEntry { binding, resource });
        self.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout,
            entries: &entries.collect::<Vec<_>>(),
        })
    }

    /// Draws triangles whose corners are given as `vertices` have it, by the shader in `source`, whose
    /// functions are `corner` and `pixel`.
    pub fn pipeline(
        &self,
        source: &str,
        vertices: &[VertexBufferLayout],
        over: Over,
    ) -> RenderPipeline {
        let source = format!("{THING}\n{source}");
        self.pipeline_with(&self.of_thing, &source, vertices, over)
    }

    /// The same for a shader that has other things in its group 1.
    pub fn pipeline_with(
        &self,
        of_thing: &BindGroupLayout,
        source: &str,
        vertices: &[VertexBufferLayout],
        over: Over,
    ) -> RenderPipeline {
        let what = InWorld {
            groups: &[Some(&self.of_frame), Some(of_thing)],
            source,
            entries: ["corner", "pixel"],
            vertices,
            over,
        };
        self.world(what)
    }

    /// The same for a shader that has only what all have in common, by its functions for a corner and a
    /// pixel.
    pub fn world_pipeline(
        &self,
        (source, entries): (&str, [&str; 2]),
        vertices: &[VertexBufferLayout],
        over: Over,
    ) -> RenderPipeline {
        self.world(InWorld {
            groups: &[Some(&self.of_frame)],
            source,
            entries,
            vertices,
            over,
        })
    }

    fn world(&self, what: InWorld) -> RenderPipeline {
        let (one_sided, depth) = match what.over {
            Over::Hides { one_sided } => (one_sided, (true, CompareFunction::LessEqual)),
            Over::Fills { one_sided } => (one_sided, (false, CompareFunction::Equal)),
            Over::LiesOn => (false, (false, CompareFunction::LessEqual)),
            Over::Keeps => (false, (true, CompareFunction::LessEqual)),
        };
        let lies_on = what.over == Over::LiesOn;
        let seen = what.over != Over::Keeps;
        self.drawing(&Drawing {
            groups: what.groups,
            source: format!("{FRAME}\n{COMMON}\n{}", what.source),
            entries: (what.entries[0], Some(what.entries[1])),
            vertices: what.vertices,
            culls: one_sided,
            depth: Some(depth),
            colour: Some(ColorTargetState {
                format: COLOUR,
                blend: lies_on.then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: if seen {
                    ColorWrites::ALL
                } else {
                    ColorWrites::empty()
                },
            }),
        })
    }

    /// One that leaves only the depths of something in the world, for a pass that has nothing else
    /// ([`crate::target`]). The function for a pixel says which of its samples are covered; without
    /// one all are.
    pub fn shape_pipeline(
        &self,
        (source, entries): (&str, (&str, Option<&str>)),
        vertices: &[VertexBufferLayout],
        one_sided: bool,
    ) -> RenderPipeline {
        self.drawing(&Drawing {
            groups: &[Some(&self.of_frame)],
            source: format!("{FRAME}\n{COMMON}\n{source}"),
            entries,
            vertices,
            culls: one_sided,
            depth: Some((true, CompareFunction::LessEqual)),
            colour: None,
        })
    }

    /// One that adds light to a picture without depths.
    pub fn light_pipeline(&self, source: &str, vertices: &[VertexBufferLayout]) -> RenderPipeline {
        let what = Drawing {
            groups: &[Some(&self.of_view)],
            source: format!("{FRAME}\n{source}"),
            entries: ("corner", Some("pixel")),
            vertices,
            culls: false,
            depth: None,
            colour: Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            }),
        };
        self.drawing(&what)
    }

    fn drawing(&self, what: &Drawing) -> RenderPipeline {
        let module = self.device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(what.source.as_str().into()),
        });
        // An error by itself does not say what is wrong with it.
        for message in ready(module.get_compilation_info()).messages {
            eprintln!("warning: a shader of the 3D view: {}", message.message);
        }
        let layout = self
            .device
            .create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: what.groups,
                immediate_size: 0,
            });
        let vertices: Vec<_> = what.vertices.iter().cloned().map(Some).collect();
        let colours: Vec<_> = what.colour.iter().cloned().map(Some).collect();
        self.device
            .create_render_pipeline(&RenderPipelineDescriptor {
                label: None,
                layout: Some(&layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(what.entries.0),
                    compilation_options: Default::default(),
                    buffers: &vertices,
                },
                primitive: PrimitiveState {
                    cull_mode: what.culls.then_some(Face::Back),
                    ..Default::default()
                },
                depth_stencil: what.depth.map(|(written, seen)| DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(written),
                    depth_compare: Some(seen),
                    stencil: Default::default(),
                    bias: DepthBiasState::default(),
                }),
                multisample: MultisampleState {
                    count: what.depth.map_or(1, |_| SAMPLES),
                    ..Default::default()
                },
                fragment: what.entries.1.map(|pixel| FragmentState {
                    module: &module,
                    entry_point: Some(pixel),
                    compilation_options: Default::default(),
                    targets: &colours,
                }),
                multiview_mask: None,
                cache: None,
            })
    }
}

/// Numbers as the chip reads them.
pub fn bytes(numbers: &[f32]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}
