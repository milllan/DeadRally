//! What the effects are drawn with: flat pictures in the world, each a [`Sprite`], all in one go from
//! the furthest to the nearest, whether they shine or hide.

use super::space::{Vec3, dot, sub};

/// How a picture lies: turned to the eye; along a way of its own and as wide as the eye sees it; or
/// flat on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u32)]
pub enum Lies {
    Facing = 0,
    Along = 1,
    Flat = 2,
}

/// What it is made of: heat, which shines in the palette's fire; something that hides what is behind
/// it and is lit; or light alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Of {
    Heat(u32),
    Smoke,
    Light,
}

/// Bits of a sprite's `look`, over the picture's number (8 bits), how it lies (2), what it is of (2)
/// and its row of heat (2).
pub const THINS: u32 = 1 << 16;
pub const MIRRORED: u32 = 1 << 17;
pub const WET: u32 = 1 << 18;

/// One picture. Its bytes are what the shader reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// Its middle; the foot of one that lies along a way.
    pub at: Vec3,
    /// Half as wide as it is.
    pub wide: f32,
    /// The way it lies along, or, of one that faces the eye, how it is turned in the first number.
    pub along: Vec3,
    /// Half as long as it is, or the whole of one that lies along a way.
    pub long: f32,
    pub look: u32,
    /// Its colour as light, and how much of it there is. Heat has its own colours: the first number
    /// is how much it hides of what is behind it.
    pub tint: [f32; 4],
    /// The picture's thickness or heat times this and less that.
    pub times: f32,
    pub less: f32,
    /// It fades out so near the ground, in metres.
    pub soft: f32,
    /// It counts as so much nearer to the eye than it is, in metres, for what would cut it.
    pub before: f32,
}

pub const BYTES: usize = 68;

impl Sprite {
    pub fn new(picture: u32, lies: Lies, of: Of) -> Sprite {
        let (of, row) = match of {
            Of::Heat(row) => (0, row),
            Of::Smoke => (1, 0),
            Of::Light => (2, 0),
        };
        Sprite {
            at: [0.0; 3],
            wide: 1.0,
            along: [0.0; 3],
            long: 1.0,
            look: picture | (lies as u32) << 8 | of << 10 | row << 12,
            tint: [1.0; 4],
            times: 1.0,
            less: 0.0,
            soft: 0.0,
            before: 0.0,
        }
    }

    pub fn at(self, at: Vec3) -> Sprite {
        Sprite { at, ..self }
    }

    /// As wide as long, each way `half` of it, and turned.
    pub fn sized(self, half: f32, turned: f32) -> Sprite {
        Sprite {
            wide: half,
            long: half,
            along: [turned, 0.0, 0.0],
            ..self
        }
    }

    /// Along `way`, `long` from its foot and `wide` to each side.
    pub fn along(self, along: Vec3, long: f32, wide: f32) -> Sprite {
        Sprite {
            along,
            long,
            wide,
            ..self
        }
    }

    pub fn tint(self, [r, g, b]: Vec3, much: f32) -> Sprite {
        Sprite {
            tint: [r, g, b, much],
            ..self
        }
    }

    pub fn heat(self, times: f32, less: f32) -> Sprite {
        Sprite {
            times,
            less,
            ..self
        }
    }

    /// Heat that hides so much of what is behind it: all as thick fire does, or nothing as a spark.
    pub fn hides(self, much: f32) -> Sprite {
        Sprite {
            tint: [much, 0.0, 0.0, self.tint[3]],
            ..self
        }
    }

    pub fn soft(self, soft: f32) -> Sprite {
        Sprite { soft, ..self }
    }

    pub fn before(self, before: f32) -> Sprite {
        Sprite { before, ..self }
    }

    pub fn with(self, bits: u32) -> Sprite {
        Sprite {
            look: self.look | bits,
            ..self
        }
    }

    fn is_flat(&self) -> bool {
        self.look >> 8 & 3 == Lies::Flat as u32
    }

    fn put(&self, to: &mut Vec<u8>) {
        let numbers = [
            self.at[0],
            self.at[1],
            self.at[2],
            self.wide,
            self.along[0],
            self.along[1],
            self.along[2],
            self.long,
        ];
        numbers
            .iter()
            .for_each(|number| to.extend(number.to_le_bytes()));
        self.tint
            .iter()
            .for_each(|number| to.extend(number.to_le_bytes()));
        to.extend(self.look.to_le_bytes());
        for number in [self.times, self.less, self.soft, self.before] {
            to.extend(number.to_le_bytes());
        }
    }
}

/// The bytes of all `sprites` in the order they are drawn, seen from `eye` that way: those flat on
/// the ground first, then from the furthest to the nearest.
pub fn in_order(sprites: &[Sprite], (eye, way): (Vec3, Vec3), to: &mut Vec<u8>) {
    let mut order: Vec<(f32, u32)> = sprites
        .iter()
        .zip(0..)
        .map(|(sprite, which)| {
            let far = dot(sub(sprite.at, eye), way);
            (if sprite.is_flat() { far + 1e6 } else { far }, which)
        })
        .collect();
    order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    to.clear();
    to.reserve(sprites.len() * BYTES);
    for (_, which) in order {
        sprites[which as usize].put(to);
    }
}
