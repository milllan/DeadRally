//! The power-up that has the picture from above waver: here all of the view sways, as after a drink too
//! many. The original pulls its picture apart by waves of 120 ticks for some eight seconds; this goes
//! by the same time.

use std::f32::consts::TAU;

use deadrally_core::world::World;

use crate::maths::Mat4;

const ROUND: f32 = 120.0;
/// How far it leans to each side, as an angle; how much it is pulled across; and how much it is larger
/// and smaller.
const LEANS: f32 = 0.09;
const PULLS: f32 = 0.13;
const SWELLS: f32 = 0.07;
/// How long it takes to come and to go, in seconds.
const COMES: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default)]
pub struct Sway(f32);

impl Sway {
    /// What to put over the camera's own picture, which is `across` times as wide as high, `elapsed`
    /// seconds after the last frame.
    pub fn over(&mut self, world: &World, elapsed: f32, across: f32) -> Option<Mat4> {
        let step = elapsed / COMES;
        let to = if world.sways { step } else { -step };
        self.0 = (self.0 + to).clamp(0.0, 1.0);
        if self.0 <= 0.0 {
            return None;
        }
        let much = self.0 * self.0 * (3.0 - 2.0 * self.0);
        let time = (world.ticks % f64::from(ROUND * 6.0)) as f32 / ROUND * TAU;
        let (sin, cos) = (time.sin() * LEANS * much).sin_cos();
        let pull = (time * 1.5).sin() * PULLS * much;
        let size = 1.0 + SWELLS * much * (1.0 + (time * 0.5).sin());
        Some(Mat4([
            [cos * size, sin * across * size, 0.0, 0.0],
            [(pull - sin) / across * size, cos * size, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]))
    }
}
