//! The cars of a frame: which model each has, where its wheels have got to, what light it is in, and
//! the shadow under it.

use std::ops::Range;

use deadrally_core::world::{Car, Ghost, Track3d, World};
use wgpu::{BindGroup, Buffer, BufferUsages, IndexFormat, RenderPass, RenderPipeline};
use wgpu::{VertexBufferLayout, VertexStepMode, vertex_attr_array};

use crate::SUN;
use crate::bonnet::with_bonnet;
use crate::chip::{COLOUR, Chip, Over, PLAIN, bytes};
use crate::colours::{copies_of, light};
use crate::flat;
use crate::maths::{Mat4, Vec3};
use crate::model::{FLOATS, Model, Models, Wheel};
use crate::simple;

/// How much of a practice's ghost shows: one of a pixel's four samples, so that it has no grain.
const GHOST: f32 = 0.25;
/// The front wheels turn so far, in degrees.
const STEERS: f64 = 24.0;
/// How much of the light a car has left in a painted shadow.
const SHADED: f32 = 0.45;
/// A car's half length and half width, for the light it is in and the shadow under it; how much
/// further that reaches, and how dark it is.
const HALF: [f32; 2] = [2.0, 0.85];
const ROUND: f32 = 1.8;
const DARK: f32 = 0.93;
/// How far the light throws it, for each metre that goes along the ground.
const AWAY: f32 = 0.8;
/// The numbers of one that is drawn: where, in which paint, and in which state.
const EACH: usize = 24;
/// So many cars there may be, the ghost among them, each with so many parts.
const MOST: usize = 5 * 8;
/// What further than this in a frame, in metres, has been put there and not driven.
const PUT: f32 = 15.0;

/// A model on the chip.
struct OnChip {
    corners: Buffer,
    order: Buffer,
    parts: Vec<(Range<u32>, Vec3, Option<Wheel>)>,
    skin: BindGroup,
}

/// How far a car's wheels have rolled, in metres, and where it was then.
#[derive(Clone, Copy, Debug, Default)]
struct Rolled {
    at: Vec3,
    far: f32,
}

pub struct Cars {
    models: Vec<OnChip>,
    /// Where the player's eye is in each.
    seats: Vec<[f32; 2]>,
    /// By the car's number.
    which: Vec<usize>,
    each: Buffer,
    rolled: Vec<Rolled>,
    /// What to draw: which model, which of its parts, and which of `each`.
    drawn: Vec<(usize, usize, u32)>,
}

impl OnChip {
    fn new(chip: &Chip, model: &Model) -> OnChip {
        let mut corners = Vec::new();
        let mut order: Vec<u32> = Vec::new();
        let mut parts = Vec::new();
        for part in &model.parts {
            let (first, from) = ((corners.len() / FLOATS) as u32, order.len() as u32);
            corners.extend_from_slice(&part.corners);
            order.extend(part.order.iter().map(|at| at + first));
            parts.push((from..order.len() as u32, part.at, part.wheel));
        }
        let texture = |picture, format| {
            let levels = copies_of(picture);
            let size = [picture.width as u32, picture.height as u32];
            let texture = chip.texture(size, (levels.len() as u32, format));
            for (level, copy) in (0..).zip(&levels) {
                chip.put((&texture, level), (0, 0), (&copy.pixels, copy.width as u32));
            }
            texture
        };
        let order_bytes: Vec<u8> = order.iter().flat_map(|at| at.to_le_bytes()).collect();
        let order = chip.buffer(order_bytes.len() as u64, BufferUsages::INDEX);
        chip.queue.write_buffer(&order, 0, &order_bytes);
        OnChip {
            corners: chip.numbers(&corners, BufferUsages::VERTEX),
            order,
            parts,
            skin: chip.skin(
                &texture(&model.colour, COLOUR),
                &texture(&model.finish, PLAIN),
                false,
            ),
        }
    }
}

/// A car as it is drawn.
struct Shown {
    kind: usize,
    at: Vec3,
    ahead: Vec3,
    steering: f64,
    paint: [f32; 4],
    state: [f32; 4],
    rolled: f32,
}

impl Cars {
    pub fn new(chip: &Chip, models: &Models) -> Cars {
        let (mut on_chip, mut seats) = (Vec::new(), Vec::new());
        let mut add = |model: &Model| {
            let (model, seat) = with_bonnet(model);
            on_chip.push(OnChip::new(chip, &model));
            seats.push(seat);
            on_chip.len() - 1
        };
        let simple = add(&simple::car());
        let which = models.0.iter();
        let which = which.map(|model| model.as_ref().map_or(simple, &mut add));
        Cars {
            which: which.collect(),
            models: on_chip,
            seats,
            each: chip.buffer((MOST * EACH * 4) as u64, BufferUsages::VERTEX),
            rolled: Vec::new(),
            drawn: Vec::new(),
        }
    }

    fn model(&self, kind: usize) -> usize {
        self.which.get(kind).copied().unwrap_or(0)
    }

    /// Where the player's eye is in the car of this number: so far before its middle, and so high.
    pub fn seat(&self, kind: usize) -> [f32; 2] {
        self.seats[self.model(kind)]
    }

    /// The cars of `world`, and the shadow under each. Where the camera is in the player's, only the
    /// bonnet of that, at `bonnet`.
    pub fn take(&mut self, chip: &Chip, world: &World, bonnet: Option<Vec3>) -> Vec<Vec<f32>> {
        self.rolled.resize(world.cars.len(), Rolled::default());
        let cars = world.cars.iter().zip(&mut self.rolled);
        let cars = cars.filter(|(car, _)| car.shows);
        let own = world.cars.get(world.view.player);
        let own = own.zip(bonnet).map(|(car, _)| Vec3::on_track(car.at));
        let mut shown: Vec<Shown> = cars
            .map(|(car, rolled)| car_shown(car, rolled, &world.track))
            .collect();
        let shadows = shown.iter().map(shadow).collect();
        shown.extend(world.ghost.as_ref().map(ghost_shown));
        let mut numbers = Vec::new();
        self.drawn.clear();
        for car in &shown {
            let model = self.model(car.kind);
            let is_own = own == Some(car.at);
            let body = Mat4::model(car.ahead, bonnet.filter(|_| is_own).unwrap_or(car.at));
            let parts = &self.models[model].parts;
            for (part, (_, at, wheel)) in parts.iter().enumerate() {
                // The bonnet is the last.
                if is_own != (part + 1 == parts.len()) {
                    continue;
                }
                if self.drawn.len() == MOST {
                    break;
                }
                let own = wheel.map_or(Mat4::model(X, *at), |wheel| turned(wheel, *at, car));
                let placed = body * own;
                numbers.extend(placed.0.as_flattened());
                numbers.extend(car.paint);
                numbers.extend(car.state);
                self.drawn.push((model, part, self.drawn.len() as u32));
            }
        }
        chip.queue.write_buffer(&self.each, 0, &bytes(&numbers));
        shadows
    }

    pub fn draw(&self, pass: &mut RenderPass) {
        pass.set_vertex_buffer(1, self.each.slice(..));
        // What is drawn after the cars has any skin, also where none of them shows.
        pass.set_bind_group(1, &self.models[0].skin, &[]);
        for &(model, part, each) in &self.drawn {
            let model = &self.models[model];
            pass.set_bind_group(1, &model.skin, &[]);
            pass.set_vertex_buffer(0, model.corners.slice(..));
            pass.set_index_buffer(model.order.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(model.parts[part].0.clone(), 0, each..each + 1);
        }
    }
}

const X: Vec3 = Vec3([1.0, 0.0, 0.0]);

/// Where a wheel at `at` of its car is, steering and rolling.
fn turned(wheel: Wheel, at: Vec3, car: &Shown) -> Mat4 {
    let steers = if wheel.front {
        car.steering * STEERS
    } else {
        0.0
    };
    let (sin, cos) = (steers.to_radians() as f32).sin_cos();
    // To the right is along z.
    let ahead = Vec3::new(cos, 0.0, sin);
    let (sin, cos) = (car.rolled / wheel.radius).sin_cos();
    let x = ahead * cos - Vec3::UP * sin;
    let y = ahead * sin + Vec3::UP * cos;
    Mat4::placed([x, y, ahead.cross(Vec3::UP)], at)
}

fn car_shown(car: &Car, rolled: &mut Rolled, track: &Track3d) -> Shown {
    let (at, ahead) = (Vec3::on_track(car.at), Vec3::ahead(car.angle));
    let step = (at - rolled.at).dot(ahead);
    rolled.at = at;
    if step.abs() < PUT {
        // So much that no more than a few turns are added up: the numbers would lose their ends.
        rolled.far = (rolled.far + step) % 1000.0;
    }
    let paint = light(car.paint);
    let sun = 1.0 - (1.0 - SHADED) * in_shadow(at, ahead, track);
    Shown {
        kind: car.kind,
        at,
        ahead,
        steering: car.steering.into(),
        paint: [paint[0], paint[1], paint[2], 1.0],
        state: [sun, f32::from(u8::from(car.braking)), 0.0, 0.0],
        rolled: rolled.far,
    }
}

fn ghost_shown(ghost: &Ghost) -> Shown {
    let paint = light(ghost.paint);
    Shown {
        kind: ghost.kind,
        at: Vec3::on_track(ghost.at),
        ahead: Vec3::ahead(ghost.angle),
        steering: 0.0,
        paint: [paint[0], paint[1], paint[2], GHOST * ghost.shows],
        state: [1.0, 0.0, 0.0, 0.0],
        rolled: 0.0,
    }
}

/// How much of a car is in the ground's painted shadows.
fn in_shadow(at: Vec3, ahead: Vec3, track: &Track3d) -> f32 {
    const ALONG: [f32; 4] = [-1.0, -0.33, 0.33, 1.0];
    let right = ahead.cross(Vec3::UP);
    let places = ALONG.map(|along| [-0.6, 0.6].map(|across| (along, across)));
    let places = places.as_flattened().iter().filter(|(along, across)| {
        let at = at + ahead * (along * HALF[0]) + right * (across * HALF[1]);
        let place = at.to_track();
        track.shadows.iter().any(|corners| holds(corners, place))
    });
    places.count() as f32 / (2 * ALONG.len()) as f32
}

/// Whether the triangle has this place in it.
fn holds(corners: &[[f32; 2]; 3], [x, y]: [f32; 2]) -> bool {
    let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
    let [a, b, c] = *corners;
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|&side| side >= 0.0) || sides.iter().all(|&side| side <= 0.0)
}

/// The shadow under a car: a soft one round it, further on the side away from the light.
fn shadow(car: &Shown) -> Vec<f32> {
    let right = car.ahead.cross(Vec3::UP);
    let away = Vec3::new(-SUN.0[0], 0.0, -SUN.0[2]) * AWAY;
    let reach = [HALF[0] * ROUND * 0.78, HALF[1] * ROUND];
    let corner = |[across, along]: [f32; 2]| {
        car.at
            + away
            + Vec3::UP * 0.02
            + right * ((across * 2.0 - 1.0) * reach[1])
            + car.ahead * ((along * 2.0 - 1.0) * reach[0])
    };
    flat::square(corner, DARK)
}

pub fn pipeline(chip: &Chip) -> RenderPipeline {
    let corner = VertexBufferLayout {
        array_stride: FLOATS as u64 * 4,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
    };
    let each = VertexBufferLayout {
        array_stride: EACH as u64 * 4,
        step_mode: VertexStepMode::Instance,
        attributes: &vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4
        ],
    };
    let source = include_str!("shaders/car.wgsl");
    chip.pipeline(source, &[corner, each], Over::Hides { one_sided: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wheels that roll backwards as the car goes ahead, or steer against the bend, are seen at once
    /// from behind.
    #[test]
    fn the_wheels_roll_ahead_and_steer_the_way_the_car_turns() {
        let car = |rolled, steering| Shown {
            kind: 0,
            at: Vec3::default(),
            ahead: X,
            steering,
            paint: [1.0; 4],
            state: [1.0; 4],
            rolled,
        };
        let wheel = Wheel {
            front: true,
            radius: 0.5,
        };
        let top = turned(wheel, Vec3::default(), &car(0.1, 0.0)).apply(Vec3::UP);
        assert!(top[0] > 0.15 && top[1] > 0.9, "its top goes ahead: {top:?}");
        let nose = turned(wheel, Vec3::default(), &car(0.0, 1.0)).apply(X);
        assert!(nose[0] > 0.8 && nose[2] > 0.3, "to the right: {nose:?}");
    }
}
