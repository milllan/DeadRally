//! The light the effects throw: worked out once a frame for the ground round the view, as a small
//! picture of it from above ([`Lights`]), which the ground, the cars, the foot of the walls, the
//! smoke all read (`thrown_at` in `common.wgsl`). So a light costs the same whatever it
//! falls on, and smoke over a fire glows.

use super::space::{Vec3, right_of, smooth, times};

/// The picture's side in pixels and in metres.
pub const SIDE: u32 = 256;
pub const METRES: f32 = 96.0;
/// The rays of a car's headlights, and how far they spread to each side for each metre ahead.
const RAYS: usize = 20;
const SPREAD: f32 = 0.62;
/// How far behind the lamps the rays come together.
const BEHIND: f32 = 1.6;

/// A light all round a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub at: Vec3,
    pub far: f32,
    pub colour: Vec3,
}

/// Two headlights ahead of a car, and how far each ray gets.
#[derive(Clone, Debug, PartialEq)]
pub struct Beam {
    pub at: Vec3,
    pub ahead: Vec3,
    pub far: f32,
    pub colour: Vec3,
    pub rays: [f32; RAYS],
}

impl Beam {
    /// A wall stops it: `is_wall` tells where one is, by place in metres.
    pub fn new(
        at: Vec3,
        ahead: Vec3,
        far: f32,
        colour: Vec3,
        is_wall: impl Fn(f32, f32) -> bool,
    ) -> Beam {
        let mut beam = Beam {
            at,
            ahead,
            far,
            colour,
            rays: [far; RAYS],
        };
        for ray in 0..RAYS {
            let mut gone = 0.0;
            while gone < far {
                let [x, _, z] = beam.place(ray, gone);
                if is_wall(x, z) {
                    // The wall itself is lit.
                    gone += 0.5;
                    break;
                }
                gone += 0.4;
            }
            beam.rays[ray] = gone.min(far);
        }
        beam
    }

    fn aside(ray: usize) -> f32 {
        ray as f32 / (RAYS - 1) as f32 * 2.0 - 1.0
    }

    /// `gone` metres ahead on one of the rays.
    fn place(&self, ray: usize, gone: f32) -> Vec3 {
        let aside = Beam::aside(ray) * SPREAD * (gone + BEHIND);
        let right = right_of(self.ahead);
        std::array::from_fn(|k| self.at[k] + self.ahead[k] * gone + right[k] * aside)
    }
}

/// A corner of the lights' triangles: where, the place in the light, its colour, and its kind.
pub const BYTES: usize = 32;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lights {
    /// How strong all of them are on the race's road under its sky.
    pub strong: f32,
    pub round: Vec<Light>,
    pub beams: Vec<Beam>,
}

impl Lights {
    pub fn clear(&mut self) {
        self.round.clear();
        self.beams.clear();
    }

    pub fn add(&mut self, at: Vec3, far: f32, colour: Vec3, much: f32) {
        if much > 0.003 {
            self.round.push(Light {
                at,
                far,
                colour: times(colour, much),
            });
        }
    }

    /// Their triangles; how many corners there are.
    pub fn corners(&self, to: &mut Vec<u8>) -> u32 {
        to.clear();
        let strong = self.strong;
        let mut put = |x: f32, z: f32, u: f32, v: f32, colour: Vec3, kind: f32| {
            for number in [x, z, u, v, colour[0], colour[1], colour[2], kind] {
                to.extend(number.to_le_bytes());
            }
        };
        for light in &self.round {
            for (u, v) in [
                (-1.0, -1.0),
                (1.0, -1.0),
                (1.0, 1.0),
                (-1.0, -1.0),
                (1.0, 1.0),
                (-1.0, 1.0),
            ] {
                let (x, z) = (light.at[0] + u * light.far, light.at[2] + v * light.far);
                put(x, z, u, v, times(light.colour, strong), 0.0);
            }
        }
        for beam in &self.beams {
            let mut corner = |ray: usize, gone: f32| {
                let [x, _, z] = beam.place(ray, gone);
                put(
                    x,
                    z,
                    Beam::aside(ray),
                    gone / beam.far,
                    times(beam.colour, strong),
                    1.0,
                );
            };
            for ray in 0..RAYS - 1 {
                let (left, right) = (beam.rays[ray], beam.rays[ray + 1]);
                // Two rays that end far from each other are a wall's corner.
                let (left, right) = if (left - right).abs() > 1.5 {
                    (left.min(right), left.min(right))
                } else {
                    (left, right)
                };
                for (ray, gone) in [
                    (ray, 0.0),
                    (ray + 1, 0.0),
                    (ray + 1, right),
                    (ray, 0.0),
                    (ray + 1, right),
                    (ray, left),
                ] {
                    corner(ray, gone);
                }
            }
        }
        (to.len() / BYTES) as u32
    }
}

/// A light that blinks as the mines' do, by the weather's clock: 0 to 1 (`race/hd/weather/mod.rs`).
pub fn pulse(tick: f32) -> f32 {
    let at = tick.rem_euclid(72.0) / 72.0;
    smooth(0.0, 0.5, at) * smooth(1.0, 0.5, at)
}
