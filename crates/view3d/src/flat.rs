//! Squares with a picture that is clear in parts, laid over what is there: signs, people and power-ups
//! without a model, the shadows under what moves, and what is written over the track.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::ops::Range;

use deadrally_core::world::{Picture, Small, Word, World};
use wgpu::{BindGroup, Buffer, BufferUsages, RenderPass, RenderPipeline, Texture, VertexStepMode};
use wgpu::{VertexBufferLayout, vertex_attr_array};

use crate::camera::Seen;
use crate::chip::{COLOUR, Chip, Over, bytes};
use crate::colours::see_through;
use crate::maths::Vec3;

/// The numbers of a corner: its place, where on the picture it is, and how dark a shadow it has,
/// or [`AS_IT_IS`].
pub const FLOATS: usize = 6;
/// So many squares there may be in a frame.
const MOST: usize = 256;
/// What lies on the ground is so far above it, in metres.
const ABOVE: f32 = 0.02;
/// The original's small pictures' pixels to a metre each way, as the ground's; people are enlarged so
/// many times in theirs.
const PERSON: f32 = 1.0 / (4.0 * 6.75);
/// The same of a power-up, which is small for what it is.
const PICKUP: f32 = PERSON * 0.85;
/// What is written is drawn at this part of the way to its place, each pixel of it as large as this
/// part of how far that is: some 26 pixels of 960 are a letter.
const WRITTEN_AT: f32 = 0.2;
const WRITTEN: f32 = 0.001_35;
/// An eye far off has too narrow a lens for that: there each is one of the 800 rows of the picture from above,
/// which has the word as large.
const FROM_ABOVE: f32 = 1.0 / 400.0;
/// In the place of how dark a shadow is: a picture that is never made way for.
const AS_IT_IS: f32 = -1.0;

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
        chip.put((&texture, level), (&copy.pixels, copy.width as u32));
    }
    texture
}

/// How a picture stands in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// On its foot, turned to the eye.
    Up,
    /// Flat on the ground.
    Lies,
    /// Over the ground, turned to the eye.
    Hovers,
    /// To be read: as large wherever it is, and nothing before it.
    Written,
}

/// Which picture it is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Which {
    Small(Small),
    Word(Vec<u8>),
}

/// A picture that stands somewhere.
#[derive(Debug)]
pub struct Stands {
    which: Which,
    at: Vec3,
    how: How,
}

impl Stands {
    pub fn small(which: Small, at: Vec3, how: How) -> Stands {
        Stands {
            which: Which::Small(which),
            at,
            how,
        }
    }

    /// Over its place on the track, and rising.
    pub fn word(word: &Word) -> Stands {
        let high = Vec3::UP * (1.8 + 2.4 * word.risen);
        Stands {
            which: Which::Word(word.text.clone()),
            at: Vec3::on_track(word.at.map(f64::from)) + high,
            how: How::Written,
        }
    }
}

/// The squares of a frame: the shadows, what stands there as a picture, and what is to be read.
pub struct Flats {
    corners: Buffer,
    /// The pictures seen so far, and how large each is.
    pictures: BTreeMap<Which, (BindGroup, [f32; 2])>,
    shadows: u32,
    shown: Vec<Which>,
    /// How many of those are to be read; they come last.
    written: usize,
}

impl Flats {
    pub fn new(chip: &Chip) -> Flats {
        Flats {
            corners: chip.buffer((MOST * 6 * FLOATS * 4) as u64, BufferUsages::VERTEX),
            pictures: BTreeMap::new(),
            shadows: 0,
            shown: Vec::new(),
            written: 0,
        }
    }

    /// The pictures are another race's.
    pub fn forget(&mut self) {
        self.pictures.clear();
    }

    /// The frame's `shadows`, each the corners of a [`square`], what `stands` there as `seen`, and the words
    /// of its `world`.
    pub fn take(
        &mut self,
        (chip, blank): (&Chip, &Texture),
        shadows: &[Vec<f32>],
        (stands, seen): (Vec<Stands>, &Seen),
        (world, small): (&World, &dyn Fn(Small) -> Option<Picture>),
    ) {
        let shadows = &shadows[..shadows.len().min(MOST / 2)];
        let mut numbers: Vec<f32> = shadows.concat();
        self.shadows = shadows.len() as u32;
        self.shown.clear();
        self.written = 0;
        let words = world.words.iter().map(Stands::word);
        for one in stands.into_iter().chain(words) {
            if self.shown.len() == MOST - MOST / 2 {
                break;
            }
            let size = match self.pictures.entry(one.which.clone()) {
                Entry::Occupied(known) => known.get().1,
                Entry::Vacant(new) => {
                    let picture = match &one.which {
                        Which::Small(which) => small(*which),
                        Which::Word(text) => {
                            let mut words = world.words.iter();
                            let word = words.find(|word| word.text == *text);
                            word.map(|word| Picture::clone(&word.picture))
                        }
                    };
                    let Some(picture) = picture.filter(shows) else {
                        continue;
                    };
                    let skin = chip.skin(&texture(chip, &picture), blank, false);
                    let size = [picture.width, picture.height].map(|side| side as f32);
                    new.insert((skin, size)).1
                }
            };
            numbers.extend(corners(&one, size, seen));
            self.written += usize::from(one.how == How::Written);
            self.shown.push(one.which);
        }
        chip.queue.write_buffer(&self.corners, 0, &bytes(&numbers));
    }

    /// By [`pipeline`]'s; the shadows with any skin.
    pub fn draw(&self, pass: &mut RenderPass) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.draw(0..self.shadows * 6, 0..1);
        self.draw_shown(pass, 0..self.shown.len() - self.written);
    }

    /// What is to be read, over all there is.
    pub fn draw_written(&self, pass: &mut RenderPass) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        self.draw_shown(pass, self.shown.len() - self.written..self.shown.len());
    }

    fn draw_shown(&self, pass: &mut RenderPass, which: Range<usize>) {
        for at in which {
            pass.set_bind_group(1, &self.pictures[&self.shown[at]].0, &[]);
            let first = (self.shadows + at as u32) * 6;
            pass.draw(first..first + 6, 0..1);
        }
    }
}

/// Whether there is anything of it.
pub fn shows(picture: &Picture) -> bool {
    !picture.pixels.is_empty()
}

/// How large a pixel of what is written is at a distance of 1.
pub fn written(seen: &Seen) -> f32 {
    WRITTEN + (seen.half * FROM_ABOVE - WRITTEN) * seen.is_far_off()
}

/// Its square, of a picture so many pixels wide and high.
fn corners(one: &Stands, [width, height]: [f32; 2], seen: &Seen) -> Vec<f32> {
    let eye = seen.eye;
    let away = eye - one.at;
    let to_eye = away.unit();
    let (right, up) = if one.how == How::Lies {
        (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0))
    } else {
        let right = Vec3::UP.cross(to_eye).unit();
        (right, to_eye.cross(right))
    };
    let (at, size) = match one.how {
        How::Lies => (one.at + Vec3::UP * ABOVE, PERSON),
        // Its lower side must not go into the ground.
        How::Up => {
            let half = up.0[1] * height * PERSON * 0.5;
            (one.at + Vec3::UP * (ABOVE + half), PERSON)
        }
        How::Hovers => {
            let half = up.0[1] * height * PICKUP * 0.5;
            (one.at + Vec3::UP * (0.3 + half), PICKUP)
        }
        // On the way to it, so near the eye that nothing is before it.
        How::Written => (
            eye - away * WRITTEN_AT,
            away.length() * WRITTEN_AT * written(seen),
        ),
    };
    let corner = |[across, down]: [f32; 2]| {
        at + right * ((across - 0.5) * width * size) + up * ((0.5 - down) * height * size)
    };
    square(corner, AS_IT_IS)
}

pub fn pipeline(chip: &Chip) -> RenderPipeline {
    let corner = VertexBufferLayout {
        array_stride: FLOATS as u64 * 4,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32],
    };
    chip.pipeline(include_str!("shaders/flat.wgsl"), &[corner], Over::LiesOn)
}
