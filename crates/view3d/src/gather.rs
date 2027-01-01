//! From the samples on the chip to a picture in memory that the processor reads, in one pass
//! (`shaders/gather.wgsl`). A chip that shares the computer's memory writes it right there; one with
//! memory of its own has it copied over after that, for which it is made.

use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, Buffer, BufferBindingType, BufferUsages,
    CommandEncoder, ComputePipeline, ComputePipelineDescriptor, PipelineLayoutDescriptor,
    ShaderModuleDescriptor, ShaderSource, ShaderStages, Texture, TextureSampleType,
    TextureViewDimension,
};

use crate::chip::Chip;

/// A pixel's bytes.
const PIXEL: u32 = 4;
/// What one call of the shader sees to, as it has it.
const GROUP: [u32; 2] = [16, 4];

/// All its parts are handles.
#[derive(Clone)]
pub struct Gather {
    layout: BindGroupLayout,
    pipeline: ComputePipeline,
}

/// The way of one picture's samples.
pub struct Way {
    size: [u32; 2],
    wanted: Buffer,
    /// Where the chip writes, if that is not what the processor reads.
    own: Option<Buffer>,
    pub back: Buffer,
    group: BindGroup,
}

impl Gather {
    pub fn new(chip: &Chip) -> Gather {
        let buffer = |ty| BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let samples = BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: false },
            view_dimension: TextureViewDimension::D2,
            multisampled: true,
        };
        let bytes = buffer(BufferBindingType::Storage { read_only: false });
        let all = [samples, bytes, buffer(BufferBindingType::Uniform)];
        let entries = (0..).zip(all).map(|(binding, ty)| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::COMPUTE,
            ty,
            count: None,
        });
        let device = &chip.device;
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &entries.collect::<Vec<_>>(),
        });
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(include_str!("shaders/gather.wgsl").into()),
        });
        let of_pipeline = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        Gather {
            pipeline: device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: None,
                layout: Some(&of_pipeline),
                module: &module,
                entry_point: Some("gather"),
                compilation_options: Default::default(),
                cache: None,
            }),
            layout,
        }
    }

    /// The way of these `samples`, a picture of so many columns and rows.
    pub fn way(&self, chip: &Chip, samples: &Texture) -> Way {
        let size = [samples.width(), samples.height()];
        let bytes = u64::from(size[0] * PIXEL) * u64::from(size[1]);
        let wanted = chip.buffer(16, BufferUsages::UNIFORM);
        let (own, back) = if chip.shares {
            let usage = BufferUsages::STORAGE | BufferUsages::MAP_READ;
            (None, chip.buffer(bytes, usage))
        } else {
            let usage = BufferUsages::STORAGE | BufferUsages::COPY_SRC;
            let own = chip.buffer(bytes, usage);
            (Some(own), chip.buffer(bytes, BufferUsages::MAP_READ))
        };
        let samples = samples.create_view(&Default::default());
        let resources = [
            BindingResource::TextureView(&samples),
            own.as_ref().unwrap_or(&back).as_entire_binding(),
            wanted.as_entire_binding(),
        ];
        let entries = (0..).zip(resources);
        let entries = entries.map(|(binding, resource)| BindGroupEntry { binding, resource });
        let group = chip.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries.collect::<Vec<_>>(),
        });
        Way {
            size,
            wanted,
            own,
            back,
            group,
        }
    }

    /// Brings together what the `commands` have drawn, from column `left` on: the picture is as wide as
    /// what is left of it, one row right after the other.
    pub fn bring(&self, chip: &Chip, commands: &mut CommandEncoder, (way, left): (&Way, u32)) {
        let [width, height] = way.size;
        let across = width - left;
        let wanted = [left, across, height, 0].map(u32::to_le_bytes);
        chip.queue
            .write_buffer(&way.wanted, 0, wanted.as_flattened());
        {
            let mut pass = commands.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &way.group, &[]);
            pass.dispatch_workgroups(across.div_ceil(GROUP[0]), height.div_ceil(GROUP[1]), 1);
        }
        if let Some(own) = &way.own {
            let bytes = u64::from(across * PIXEL) * u64::from(height);
            commands.copy_buffer_to_buffer(own, 0, &way.back, 0, bytes);
        }
    }
}

/// The bytes of a row of such a picture.
pub fn row(across: u32) -> usize {
    (across * PIXEL) as usize
}
