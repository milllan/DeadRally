//! Squares with a picture that is clear in parts, laid over what is there: signs, people, and the
//! shadow under each car.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use deadrally_core::world::{Person, Picture, Small};
use wgpu::{BindGroup, Buffer, BufferUsages, RenderPass, RenderPipeline, Texture, VertexStepMode};
use wgpu::{VertexBufferLayout, vertex_attr_array};

use crate::chip::{COLOUR, Chip, Over, bytes};
use crate::colours::see_through;
use crate::maths::Vec3;

/// The numbers of a corner: its place, where on the picture it is, and how dark a shadow it has.
pub const FLOATS: usize = 6;
/// So many squares there may be in a frame.
const MOST: usize = 256;
/// What lies on the ground is so far above it, in metres.
const ABOVE: f32 = 0.02;
/// The original's small pictures' pixels to a metre each way, as the ground's; people are enlarged so
/// many times in theirs.
const PERSON: f32 = 1.0 / (4.0 * 6.75);

/// The corners of a square as two triangles; `corner` has the place of each by where it is on the
/// picture.
pub fn square(corner: impl Fn([f32; 2]) -> Vec3, shadow: f32) -> Vec<f32> {
    let four = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    let mut numbers = Vec::with_capacity(6 * FLOATS);
    for at in [0, 1, 2, 0, 2, 3] {
        let on: [f32; 2] = four[at];
        numbers.extend(corner(on).0);
        // A shadow's shader counts from its middle.
        numbers.extend(if shadow > 0.0 {
            on.map(|on| on * 2.0 - 1.0)
        } else {
            on
        });
        numbers.push(shadow);
    }
    numbers
}

/// `picture` on the chip, with its smaller copies.
pub fn texture(chip: &Chip, picture: &Picture) -> Texture {
    let levels = see_through(picture);
    let size = [picture.width as u32, picture.height as u32];
    let texture = chip.texture(size, (levels.len() as u32, COLOUR));
    for (level, copy) in (0..).zip(&levels) {
        chip.put((&texture, level), (0, 0), (&copy.pixels, copy.width as u32));
    }
    texture
}

/// The squares of a frame: the shadows and the people.
pub struct Flats {
    corners: Buffer,
    /// The pictures seen so far, and how large each is.
    pictures: BTreeMap<Small, (BindGroup, [f32; 2])>,
    shadows: u32,
    people: Vec<Small>,
}

impl Flats {
    pub fn new(chip: &Chip) -> Flats {
        Flats {
            corners: chip.buffer((MOST * 6 * FLOATS * 4) as u64, BufferUsages::VERTEX),
            pictures: BTreeMap::new(),
            shadows: 0,
            people: Vec::new(),
        }
    }

    /// The pictures are another race's.
    pub fn forget(&mut self) {
        self.pictures.clear();
    }

    /// The frame's `shadows`, each the corners of a [`square`], and its `people` as seen from `eye`.
    pub fn take(
        &mut self,
        (chip, blank): (&Chip, &Texture),
        shadows: &[Vec<f32>],
        (people, eye): (&[Person], Vec3),
        picture: &dyn Fn(Small) -> Option<Picture>,
    ) {
        let shadows = &shadows[..shadows.len().min(MOST / 2)];
        let mut numbers: Vec<f32> = shadows.concat();
        self.shadows = shadows.len() as u32;
        self.people.clear();
        for person in people {
            if self.people.len() == MOST - MOST / 2 {
                break;
            }
            let size = match self.pictures.entry(person.picture) {
                Entry::Occupied(known) => known.get().1,
                Entry::Vacant(new) => {
                    let Some(picture) = picture(person.picture).filter(shows) else {
                        continue;
                    };
                    let skin = chip.skin(&texture(chip, &picture), blank, false);
                    let size = [picture.width, picture.height].map(|side| side as f32 * PERSON);
                    new.insert((skin, size)).1
                }
            };
            numbers.extend(stands(person, size, eye));
            self.people.push(person.picture);
        }
        chip.queue.write_buffer(&self.corners, 0, &bytes(&numbers));
    }

    /// By [`pipeline`]'s; the shadows with any skin.
    pub fn draw(&self, pass: &mut RenderPass) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.draw(0..self.shadows * 6, 0..1);
        for (at, person) in (self.shadows..).zip(&self.people) {
            pass.set_bind_group(1, &self.pictures[person].0, &[]);
            pass.draw(at * 6..(at + 1) * 6, 0..1);
        }
    }
}

/// Whether there is anything of it.
pub fn shows(picture: &Picture) -> bool {
    !picture.pixels.is_empty()
}

/// The square of a person: turned up towards the eye, its foot on the ground, as the picture is seen
/// from above; one who lies stays on the ground.
fn stands(person: &Person, [width, height]: [f32; 2], eye: Vec3) -> Vec<f32> {
    let at = Vec3::on_track(person.at.map(f64::from)) + Vec3::UP * ABOVE;
    let to_eye = (eye - at).unit();
    let (right, up) = if person.lies {
        (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0))
    } else {
        let right = Vec3::UP.cross(to_eye).unit();
        (right, to_eye.cross(right))
    };
    // Its lower side must not go into the ground.
    let raised = Vec3::UP * (up.0[1] * height * 0.5);
    let corner = |[across, down]: [f32; 2]| {
        at + raised + right * ((across - 0.5) * width) + up * ((0.5 - down) * height)
    };
    square(corner, 0.0)
}

pub fn pipeline(chip: &Chip) -> RenderPipeline {
    let corner = VertexBufferLayout {
        array_stride: FLOATS as u64 * 4,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32],
    };
    chip.pipeline(include_str!("shaders/flat.wgsl"), &[corner], Over::LiesOn)
}
