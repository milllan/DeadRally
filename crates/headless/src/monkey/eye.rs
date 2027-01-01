//! Who shows a race in another way than by the game's own picture, for a program that has one:
//! `crates/hunt3d` has the 3D view, which draws on a graphics chip.

use deadrally_core::Game;
use deadrally_gamedata::Camera;

use super::Fault;
use super::host::Tally;

/// A frame to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// When it is, in nanoseconds since the run began, and so far after the last tick.
    pub moment: u64,
    pub fraction: f64,
    pub tick: u32,
    pub camera: Camera,
    /// Whether F11 has the original's picture.
    pub original: bool,
}

pub trait Eye {
    /// V: the player goes from one view to the next.
    fn step(&mut self, from: Camera, to: Camera);

    /// Draws the race as the app does for `look`. Whether it shows that, and the picture from above is not
    /// to be seen.
    ///
    /// # Errors
    ///
    /// What is wrong with it.
    fn show(&mut self, game: &mut Game, look: &Look) -> Result<bool, Fault>;

    /// What it has counted since it was asked last.
    fn take_tally(&mut self) -> Tally;
}

/// Gives the game its own, in the run of this seed and as it starts for the how many-th time in that, from 0.
pub type Opens = Box<dyn Fn(u32, u32) -> Box<dyn Eye> + Sync>;
