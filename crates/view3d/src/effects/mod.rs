//! What a fight is made of besides the cars: smoke, fire, shots, blasts, lamps and dust, and the light
//! they throw. All of it is a function of what was born and the time since
//! ([`deadrally_core::world::Births`]), but for the smoke and the dust that the cars leave behind, for
//! which their last ways are kept ([`ways`]).
//!
//! A frame's effects are worked out as flat pictures and lights ([`frame`]), which knows no graphics
//! chip, and drawn in two goes ([`gpu`]): the lights into a small picture of the ground from above,
//! which everything in the world is lit by, and the pictures in the world's own pass.

mod blast;
mod colours;
mod fire;
mod frame;
mod gpu;
mod ground;
mod guns;
mod lamps;
mod lights;
mod shapes;
mod smoke;
mod space;
mod sprites;
mod ways;

pub use self::frame::{Air, Body};
pub use self::gpu::{Effects, Lamps, light_corner};
pub use self::ground::Earth;
pub use self::lights::METRES;
