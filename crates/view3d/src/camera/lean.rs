//! The picture from above, leaned back: from there to Tilted, and every step between.
//!
//! The eye goes back to the south and much further off, with a lens so much narrower, or what is at the
//! picture's foot would be far larger than what is at its top. The ground under the car stays where the
//! picture from above has it on the screen, and nowhere is a metre of the road larger than there. So whatever
//! way the car drives, no less of the road before it is to be seen, and the look ahead, the shake and the
//! track's sides, where that picture stands still and the car goes on, are as from above without being known
//! here. Nothing is kept from one frame to the next but where it is seen through houses.

use super::going::Going;
use super::rig::Pose;
use super::road::Road;
use super::{Moment, facing};

/// The eye of the original's picture is 200 of its pixels over the ground, and sees 200 rows, each 1.2
/// pixels high; so many are a metre.
const ABOVE: f32 = 200.0 / 6.75;
/// Half of those rows, in metres on the ground.
const SEES: f32 = 100.0 * 1.2 / 6.75;

/// How far Tilted leans from straight down, in radians, and how far off its eye is. Up to 20 degrees no more of
/// the road is behind houses than from above; what stands there leans up the picture by a third of its height.
const LEANS: f32 = 20.0 * std::f32::consts::PI / 180.0;
const FAR: f32 = 160.0;
/// How near the lines from there to the car and to the road so far before it a building is see-through, in
/// metres.
const SEE_THROUGH: f32 = 4.0;
const BEFORE: f32 = 9.0;

/// From the car to the road before it that is to be seen.
pub(super) fn ahead(going: &Going, road: &Road) -> [f32; 2] {
    facing(going.aim(road, BEFORE, going.heading)).map(|ahead| ahead * BEFORE)
}

pub(super) struct Lean {
    /// How much of the way from above to Tilted.
    part: f32,
    lean: f32,
    /// From the eye to the ground in the picture's middle.
    far: f32,
}

impl Lean {
    /// None of it at 0, which is the picture from above, and all at 1.
    pub(super) fn new(part: f32) -> Lean {
        Lean {
            part,
            lean: LEANS * part,
            // By how much smaller what is further off is.
            far: 1.0 / (1.0 / ABOVE + (1.0 / FAR - 1.0 / ABOVE) * part),
        }
    }

    /// Half the picture's height at a distance of 1: at its foot a metre is as large as from above.
    fn half(&self) -> f32 {
        SEES / (self.far - SEES * self.lean.tan())
    }

    /// The ground in the picture's middle: beside the car as from above, and before or behind it so that the car
    /// is as high on the screen as there.
    fn middle(&self, moment: &Moment) -> [f32; 2] {
        let ([_, y], [across, down]) = (moment.car.at, moment.above);
        let (sin, cos) = self.lean.sin_cos();
        let up = (y - down) / SEES * self.half();
        [across, y - up * self.far / (cos - up * sin)]
    }

    /// Seeing through what hides the way `before` the car, in metres from that.
    pub(super) fn pose(&self, moment: &Moment, before: [f32; 2]) -> Pose {
        let ([x, y], (sin, cos)) = (self.middle(moment), self.lean.sin_cos());
        Pose {
            eye: [x, y - self.far * sin, self.far * cos],
            yaw: 0.0,
            down: std::f32::consts::FRAC_PI_2 - self.lean,
            lens: 2.0 * (self.half() * moment.across).atan(),
            see_through: SEE_THROUGH * self.part,
            before: before.map(|before| before * self.part),
            shakes: 0.0,
            nearer: self.far - ABOVE,
            as_above: 1.0,
            letters: 1.0,
        }
    }
}
