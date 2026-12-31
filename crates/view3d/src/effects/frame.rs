//! What of the effects shows at a moment: every family's pictures and lights, worked out of what has
//! been born and the race as it is. It knows no graphics chip.

use deadrally_core::world::Births;

use super::colours::Colours;
use super::ground::Ground;
use super::lights::Lights;
use super::space::{Vec3, ahead, on, place, right_of};
use super::sprites::Sprite;
use super::ways::{CarNow, Way};

/// The air the race is seen in: the light on everything, and how much a lamp shows in it, from 0 on a
/// bright day to 1 at night.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    pub light: Vec3,
    pub lamps: f32,
}

impl Air {
    pub const DAY: Air = Air {
        light: [1.1, 1.08, 1.04],
        lamps: 0.0,
    };
}

/// Where on a car its lamps, its exhaust and its guns are, in metres from its middle on the ground:
/// ahead, to each side, and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub head: [f32; 3],
    pub tail: [f32; 3],
    pub exhaust: [f32; 3],
    pub gun_high: f32,
}

pub struct Frame<'a> {
    /// The moment, by the clock of the births.
    pub time: f32,
    pub births: &'a Births,
    pub mines: &'a [[f32; 2]],
    /// By their places on the grid, as `ways` and `bodies` are; and which is the player's.
    pub cars: &'a [CarNow],
    pub ways: &'a [Way],
    pub bodies: &'a [Body],
    pub player: usize,
    pub colours: &'a Colours,
    pub air: Air,
    pub ground: &'a Ground<'a>,
    pub eye: Vec3,
    pub sprites: Vec<Sprite>,
    pub lights: Lights,
}

impl Frame<'_> {
    /// All of them.
    pub fn work_out(&mut self) {
        // The day outshines most of a light.
        self.lights.strong = self.ground.earth.needs * (0.45 + 0.55 * self.air.lamps);
        self.tires();
        self.dust();
        self.damage();
        self.lamps();
        self.fires();
        self.jets();
        self.shots();
        self.sparks();
        self.hits();
        self.mines();
        self.blasts();
    }

    pub(super) fn body(&self, slot: usize) -> Body {
        self.bodies[slot]
    }
}

/// A place of a car's body: `ahead` of its middle, to its right, and up.
pub fn of_car(car: &CarNow, [forward, aside, up]: [f32; 3]) -> Vec3 {
    let front = ahead(car.angle);
    let at = place([car.x, car.y], up);
    on(on(at, front, forward), right_of(front), aside)
}
