//! What all that is drawn into the world has in common: the numbers of the frame and the pictures of the
//! track and of the light on it, as the shaders' group 0 (`shaders/frame.wgsl`, `shaders/common.wgsl`).

use wgpu::{
    AddressMode, BindGroup, BindGroupDescriptor, BindGroupEntry, BindingResource, Buffer,
    BufferUsages, FilterMode, MipmapFilterMode, Sampler, SamplerDescriptor, Texture, TextureFormat,
    TextureUsages, TextureView, TextureViewDescriptor, TextureViewDimension,
};

use crate::air::{Air, Land};
use crate::camera::Seen;
use crate::chip::{Chip, bytes};
use crate::maths::{Mat4, TICK, Vec3};
use crate::place::Place;

/// The side of the picture of the lamps' and the fires' light, in pixels and in metres.
pub const LIT: (u32, f32) = (256, 96.0);
const NUMBERS: usize = 16 + 27 * 4;
/// The weather's clock is kept so short, in seconds, that the shaders' numbers stay fine.
const CLOCK: f64 = 4096.0;

/// The pictures of a track that group 0 has; [`Shared`] has blank ones for those that are not there.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pictures<'a> {
    pub ground: Option<&'a TextureView>,
    pub pictured: Option<&'a TextureView>,
    pub clean: Option<&'a TextureView>,
    pub edges: Option<&'a TextureView>,
    pub lamps: Option<&'a TextureView>,
    pub land: Option<&'a TextureView>,
    pub cells: Option<&'a TextureView>,
    pub water: Option<&'a TextureView>,
}

/// What of group 0 is the same for all tracks.
pub struct Shared {
    numbers: Buffer,
    /// The light that lamps, fires and shots throw, from above: [`LIT`], [`Shared::corner`]. It is dark
    /// until somebody draws it.
    pub lit: TextureView,
    /// The frame's numbers alone, for the pass that draws that.
    pub of_view: BindGroup,
    grain: TextureView,
    /// Black, of one pixel; and one of whole numbers.
    blank: TextureView,
    none: TextureView,
    soft: Sampler,
    held: Sampler,
    again: Sampler,
}

/// What a frame's numbers are made of.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub seen: &'a Seen,
    /// Its columns.
    pub width: f32,
    /// How the player's car goes, in metres a second.
    pub goes: Vec3,
    /// The track's number, its size in metres and its ground.
    pub track: (usize, [f32; 2], Land),
    /// How much of its pictures that takes, and how large they are ([`crate::ground::GroundTexture::share`]).
    pub share: [f32; 4],
    pub air: &'a Air,
    /// Whether the player has the pictures on what stands there.
    pub pictures: bool,
    /// The weather's clock, in ticks.
    pub ticks: f64,
}

impl Shared {
    pub fn new(chip: &Chip, grain: &Texture) -> Shared {
        let numbers = chip.buffer(NUMBERS as u64 * 4, BufferUsages::UNIFORM);
        let of_view = chip.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &chip.of_view,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: numbers.as_entire_binding(),
            }],
        });
        let lit = chip.texture_for(
            [LIT.0; 2],
            (1, TextureFormat::Rgba16Float),
            TextureUsages::RENDER_ATTACHMENT,
        );
        let sampler = |mode, slant| {
            chip.device.create_sampler(&SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                anisotropy_clamp: slant,
                ..Default::default()
            })
        };
        // A texture nobody has put anything into is all 0.
        let blank = chip.texture([1, 1], (1, TextureFormat::Rgba8Unorm));
        let none = chip.texture([1, 1], (1, TextureFormat::R8Uint));
        let view = |texture: &Texture| texture.create_view(&Default::default());
        Shared {
            of_view,
            numbers,
            lit: view(&lit),
            grain: layered(grain),
            blank: view(&blank),
            none: view(&none),
            soft: sampler(AddressMode::ClampToEdge, 1),
            held: sampler(AddressMode::ClampToEdge, 8),
            again: sampler(AddressMode::Repeat, 2),
        }
    }

    /// Group 0 with the `pictures` of a track.
    pub fn group(&self, chip: &Chip, pictures: Pictures) -> BindGroup {
        let picture = |one: Option<&'_ TextureView>| one.unwrap_or(&self.blank).clone();
        let of_track = [
            pictures.ground,
            pictures.edges,
            pictures.lamps,
            pictures.land,
        ];
        let [ground, edges, lamps, land] = of_track.map(picture);
        let others = [pictures.water, pictures.clean, pictures.pictured];
        let [water, clean, pictured] = others.map(picture);
        let view = BindingResource::TextureView;
        let resources = [
            self.numbers.as_entire_binding(),
            view(&self.lit),
            BindingResource::Sampler(&self.soft),
            view(&ground),
            view(&edges),
            view(&lamps),
            view(&land),
            view(&self.grain),
            view(pictures.cells.unwrap_or(&self.none)),
            view(&water),
            BindingResource::Sampler(&self.held),
            BindingResource::Sampler(&self.again),
            view(&clean),
            view(&pictured),
        ];
        let entries = (0..).zip(resources);
        let entries = entries.map(|(binding, resource)| BindGroupEntry { binding, resource });
        chip.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &chip.of_frame,
            entries: &entries.collect::<Vec<_>>(),
        })
    }

    /// The first corner on the ground of the picture of the light, in metres: it lies round what the view
    /// looks at, and moves by whole pixels of its own, or the lights would swim on the road.
    pub fn corner(seen: &Seen) -> [f32; 2] {
        let step = LIT.1 / LIT.0 as f32;
        let way = (seen.to - seen.eye).0;
        let far = way[0].hypot(way[2]).max(0.01);
        let usual = [0, 2].map(|k| seen.eye.0[k] + way[k] / far * LIT.1 * 0.36);
        let middle = seen.round(Vec3([usual[0], 0.0, usual[1]])).0;
        [0, 2].map(|k| {
            let middle = middle[k];
            ((middle - LIT.1 / 2.0) / step).floor() * step
        })
    }

    pub fn write(&self, chip: &Chip, frame: &Frame) {
        let numbers = frame.numbers();
        chip.queue.write_buffer(&self.numbers, 0, &bytes(&numbers));
    }
}

/// A texture's layers as the shaders take them.
pub fn layered(texture: &Texture) -> TextureView {
    texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl Frame<'_> {
    fn numbers(&self) -> Vec<f32> {
        let with = |v: Vec3, fourth: f32| [v.0[0], v.0[1], v.0[2], fourth];
        let [right, up, ahead] = sides(&self.seen.projection);
        let (wide, high) = (right.length(), up.length());
        let (number, [across, down], land) = self.track;
        let [x, z] = Shared::corner(self.seen);
        let clock = (self.ticks * TICK).rem_euclid(CLOCK) as f32;
        let view = [
            with(self.seen.eye, clock),
            with(self.seen.car, self.seen.see_through),
            with(self.seen.before, self.seen.nearer),
            with(right.unit(), wide),
            with(up.unit(), high),
            with(ahead, 2.0 * wide / self.width.max(1.0)),
            with(self.goes, self.air.rain),
            [
                across,
                down,
                f32::from(Place::of(number) as u8),
                number as f32,
            ],
        ];
        let mut numbers = self.seen.projection.0.as_flattened().to_vec();
        numbers.extend(view.as_flattened());
        numbers.extend(self.seen.others.iter().flat_map(|&(at, way)| with(at, way)));
        numbers.extend(
            self.air
                .rows(number, land, self.seen.as_above)
                .as_flattened(),
        );
        numbers.extend([x, z, 1.0 / LIT.1, f32::from(u8::from(self.pictures))]);
        numbers.extend(self.share);
        debug_assert_eq!(numbers.len(), NUMBERS);
        numbers
    }
}

/// The ways from the eye that a projection has at the picture's right side and at its top, less that in
/// its middle, and that, at a distance of 1.
fn sides(projection: &Mat4) -> [Vec3; 3] {
    let row = |k: usize| Vec3(std::array::from_fn(|column| projection.0[column][k]));
    // They are what its rows across, up and away turn into 1 and the others into 0.
    let [across, up, away] = [0, 1, 3].map(row);
    let whole = across.dot(up.cross(away));
    let part = if whole.abs() > 1e-9 { 1.0 / whole } else { 0.0 };
    [up.cross(away), away.cross(across), across.cross(up)].map(|way| way * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sky is drawn by the ways to the picture's sides and all else by the projection: were they
    /// not the same, the horizon would swim behind the houses as the view turns.
    #[test]
    fn the_ways_to_the_sides_are_the_projection_s() {
        let (eye, to) = (Vec3::new(3.0, 15.0, 20.0), Vec3::new(8.0, 0.0, 2.0));
        let projection = Mat4::project([1.6, 2.5], 0.5, 700.0) * Mat4::look(eye, to, Vec3::UP);
        let [right, up, ahead] = sides(&projection);
        for (across, high) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.3, -0.7)] {
            let way = ahead + right * across + up * high;
            let [x, y, _, away] = projection.apply(eye + way * 40.0);
            assert!((x / away - across).abs() < 1e-3, "{x} {away}");
            assert!((y / away - high).abs() < 1e-3, "{y} {away}");
        }
        assert!((ahead - (to - eye).unit()).length() < 1e-4);
    }
}
