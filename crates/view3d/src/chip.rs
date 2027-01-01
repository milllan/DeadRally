//! The graphics chip: finding one, what goes wrong with it, and the few shapes of things made on it.
//! The rest of the crate says what it wants of it and never which system's interface is under it.

use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use deadrally_core::world::Rgba;
use wgpu::{
    AddressMode, Backends, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout,
    BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, BlendState,
    Buffer, BufferBindingType, BufferDescriptor, BufferUsages, ColorTargetState, ColorWrites,
    CompareFunction, DepthBiasState, DepthStencilState, Device, DeviceDescriptor, DeviceType,
    Extent3d, Face, FilterMode, FragmentState, Instance, InstanceDescriptor, Limits,
    MipmapFilterMode, MultisampleState, Origin3d, PipelineLayoutDescriptor, PollType,
    PowerPreference, PrimitiveState, Queue, RenderPipeline, RenderPipelineDescriptor,
    RequestAdapterOptions, Sampler, SamplerBindingType, SamplerDescriptor, ShaderModuleDescriptor,
    ShaderSource, ShaderStages, TexelCopyBufferLayout, TexelCopyTextureInfo, Texture,
    TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType,
    TextureUsages, TextureViewDimension, VertexBufferLayout, VertexState,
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
/// The largest side of a texture wanted: the longest track's ground is 5632 pixels.
const LARGEST: u32 = 8192;
/// How many of a texture's pixels are looked at where it is seen at a slant.
const SLANT: u16 = 8;

/// What every shader begins with.
const COMMON: &str = include_str!("shaders/common.wgsl");

/// Which adapters will do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adapters {
    /// A graphics chip: the only thing fast enough for a race.
    Chips,
    /// A program that pretends to be one too: for tests.
    Any,
}

pub struct Chip {
    pub device: Device,
    pub queue: Queue,
    /// What it is called.
    pub name: String,
    /// The first thing that went wrong; from then on nothing it gives is to be trusted.
    fault: Arc<Mutex<Option<String>>>,
    /// What the shaders get: the view of the frame, and a thing's own pictures.
    pub of_frame: BindGroupLayout,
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
    /// It is see-through, its colour already less by as much, and lies on what is there.
    LiesOn,
}

impl Chip {
    pub fn find(adapters: Adapters) -> Result<Chip, Error> {
        let instance = Instance::new(InstanceDescriptor {
            backends: Backends::VULKAN | Backends::DX12 | Backends::METAL,
            ..InstanceDescriptor::new_without_display_handle()
        });
        let adapter = ready(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            ..Default::default()
        }));
        let adapter = adapter.map_err(|error| Error::NoChip(error.to_string()))?;
        let info = adapter.get_info();
        if adapters == Adapters::Chips && info.device_type == DeviceType::Cpu {
            return Err(Error::NoChip(format!("{} is none", info.name)));
        }
        let largest = adapter.limits().max_texture_dimension_2d.min(LARGEST);
        let device = ready(adapter.request_device(&DeviceDescriptor {
            required_limits: Limits {
                max_texture_dimension_2d: largest,
                ..Limits::downlevel_defaults()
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
        let layout = |entries: &[BindingType]| {
            let entries = (0..)
                .zip(entries)
                .map(|(binding, &ty)| BindGroupLayoutEntry {
                    binding,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty,
                    count: None,
                });
            device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: None,
                entries: &entries.collect::<Vec<_>>(),
            })
        };
        let picture = BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        };
        let of_frame = layout(&[BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        }]);
        let of_thing = layout(&[
            picture,
            picture,
            BindingType::Sampler(SamplerBindingType::Filtering),
        ]);
        let chip = Chip {
            name: format!("{} ({:?})", info.name, info.backend),
            device,
            queue,
            fault,
            of_frame,
            of_thing,
            clamped,
            mirrored,
        };
        chip.sound().map(|()| chip)
    }

    /// Has the chip take over now what was put into its textures, and frees what that went through: else
    /// it all piles up until something is drawn.
    pub fn hand_over(&self) -> Result<(), Error> {
        self.queue.submit([]);
        let polled = self.device.poll(PollType::Poll);
        polled.map_err(|error| Error::Failed(error.to_string()))?;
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

    pub fn texture(
        &self,
        [width, height]: [u32; 2],
        (levels, format): (u32, TextureFormat),
    ) -> Texture {
        self.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Pixels, so many in a row, into a level of `texture` from this column and row on.
    pub fn put(
        &self,
        (texture, level): (&Texture, u32),
        (x, y): (u32, u32),
        (pixels, width): (&[Rgba], u32),
    ) {
        self.queue.write_texture(
            TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: Origin3d { x, y, z: 0 },
                aspect: TextureAspect::All,
            },
            pixels.as_flattened(),
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            Extent3d {
                width,
                height: pixels.len() as u32 / width,
                depth_or_array_layers: 1,
            },
        );
    }

    /// A thing's two pictures for its shader, going on past their sides in the mirror or not at all.
    pub fn skin(&self, first: &Texture, second: &Texture, mirrored: bool) -> BindGroup {
        let [first, second] = [first, second].map(|one| one.create_view(&Default::default()));
        let sampler = if mirrored {
            &self.mirrored
        } else {
            &self.clamped
        };
        let resources = [
            BindingResource::TextureView(&first),
            BindingResource::TextureView(&second),
            BindingResource::Sampler(sampler),
        ];
        let entries = (0..).zip(resources);
        let entries = entries.map(|(binding, resource)| BindGroupEntry { binding, resource });
        self.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.of_thing,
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
        let module = self.device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(format!("{COMMON}\n{source}").into()),
        });
        let layout = self
            .device
            .create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(&self.of_frame), Some(&self.of_thing)],
                immediate_size: 0,
            });
        let vertices: Vec<_> = vertices.iter().cloned().map(Some).collect();
        let hides = over != Over::LiesOn;
        self.device
            .create_render_pipeline(&RenderPipelineDescriptor {
                label: None,
                layout: Some(&layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("corner"),
                    compilation_options: Default::default(),
                    buffers: &vertices,
                },
                primitive: PrimitiveState {
                    cull_mode: (over == Over::Hides { one_sided: true }).then_some(Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(hides),
                    depth_compare: Some(CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: DepthBiasState::default(),
                }),
                multisample: MultisampleState {
                    count: SAMPLES,
                    ..Default::default()
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some("pixel"),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: COLOUR,
                        blend: (!hides).then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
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
