//! The cameras of the 3D view: Tilted, High, Chase and Bonnet, and the change from one to the next.
//!
//! Tilted is the picture from above leaned back a little ([`lean`]): its up is the track's north, and the
//! car is where that picture has it. It knows nothing but the frame, and the rest here is not for it.
//!
//! The others look along the road, not along the car: the way the car really goes, led into the
//! bend by the road ahead. So a spin turns the car in the picture and not the picture, and a bend
//! is seen before it is steered into. Off the road and the wrong way round it goes by what the car
//! does.
//!
//! Buildings: for every place on the road it is worked out beforehand how the camera has to be
//! there to see the car past them ([`rail`]), so it rises in time and gently. What is left is drawn
//! see-through ([`Shot::see_through`]), and the eye is never within a building: it comes nearer to
//! the car instead.
//!
//! Nothing here draws, and nothing reads a clock: a frame is given the time since the last one.

pub mod road;
pub mod shot;
pub mod solid;
pub mod tuning;

mod going;
mod lean;
#[cfg(test)]
mod lean_tests;
mod rail;
mod rig;
mod seen;
#[cfg(test)]
mod tests;

use std::f32::consts::{PI, TAU};

use going::Going;
use lean::Lean;
use rail::Rail;
use rig::{Pose, Rig};
use road::Road;
pub use seen::{Follower, Seen, cameras};
use shot::Shot;
use solid::{Solid, between};
use tuning::{BONNET, CHASE, HIGH, Tuning};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    High,
    Chase,
    Bonnet,
    /// As from above, leaned back a little.
    Tilted,
    /// As the picture from above has it: where the change to it ends, and the one from it begins.
    Above,
}

impl View {
    /// Whether the track's north is up in it, always: it does not turn.
    fn is_fixed(self) -> bool {
        matches!(self, View::Tilted | View::Above)
    }

    /// How much such a view is leaned.
    fn leans(self) -> f32 {
        f32::from(u8::from(self == View::Tilted))
    }
}

/// The player's car in a frame. Metres, y up the original's picture; `heading` in radians, 0 up
/// the picture and growing to the left, so that it faces (-sin, cos).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub at: [f32; 2],
    pub heading: f32,
    /// Metres a second, below 0 backwards.
    pub speed: f32,
    /// Whether it has been put here since the last frame and has not driven: on the grid again.
    pub put: bool,
    /// Whether it has finished or is a wreck: nobody has to drive it any more.
    pub is_out: bool,
}

/// What a frame goes by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub car: Car,
    /// The seconds of the race since the last frame, none while it stands, and those that have gone
    /// by for the player.
    pub race: f32,
    pub time: f32,
    /// The middle of the picture from above.
    pub above: [f32; 2],
    /// Where the player's eye is on the bonnet view: so far before the car's middle, and so high.
    pub seat: [f32; 2],
    /// How many times as wide as high the picture is, and how much of its width the status bar has.
    pub across: f32,
    pub bar: f32,
}

/// From one view to the next, in seconds; and how much longer that takes from and to a view whose up is the
/// track's north and not the way ahead, for half a turn.
const CHANGE: f32 = 0.6;
const HALF_TURN: f32 = 0.5;
/// The road before the car may be the other way from one frame to the next, as that is believed to go round the
/// other way; the strip that is seen through goes over there in some three times so many seconds.
const TURNS: f32 = 0.1;
/// On the way from one view to another what hides the car is seen through, also where one of them sees
/// through nothing, as the one from above and the one from the car: at least so near to the line, in
/// metres, but for so much of the way at that one's end.
const THROUGH: f32 = 2.8;
const SEES: f32 = 0.1;
/// And of the line from the car to its place where the eye has less than all of that ([`Camera::reach`]).
const NEARLY: f32 = 0.1;
/// Where a building has had the eye nearer to the car on such a way, it gets back to its place at so many of
/// the whole lengths a second, which may take longer than the way.
const BACK: f32 = 2.5;
/// It looks out so many seconds ahead for one the way leads into, and comes nearer before it at so many of
/// the whole lengths a second.
const AHEAD: [f32; 4] = [0.07, 0.14, 0.21, 0.28];
const COMES: f32 = 4.0;
/// What it saw ahead counts until it would be there: a wall is between two of those looks a moment later, and
/// the eye would go to and fro with each.
const COUNTS: f32 = 0.3;
/// The eye keeps this far from walls, and the car is looked at so high up.
const OFF_WALLS: f32 = 0.7;
const ROOF: f32 = 1.2;
const MIDDLE: f32 = 0.7;
/// The eye nearer to the car's middle than this would see its inside.
const IN_CAR: f32 = 2.3;

/// The turn from one heading to another, the short way.
pub(crate) fn turned(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

fn facing(heading: f32) -> [f32; 2] {
    [-heading.sin(), heading.cos()]
}

/// 0 to 1 and level at both ends.
fn level(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// How much of the way to its goal something that eases there in `ease` makes in `time`.
fn eased(time: f32, ease: f32) -> f32 {
    1.0 - (-time / ease).exp()
}

fn eye(at: [f32; 2], yaw: f32, [back, up]: [f32; 2]) -> [f32; 3] {
    let f = facing(yaw);
    [at[0] - back * f[0], at[1] - back * f[1], up]
}

fn far3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = solid::less(a, b);
    solid::dot(d, d).sqrt()
}

/// What the cameras know of a circuit.
#[derive(Clone, Debug, Default)]
pub struct Circuit {
    solid: Solid,
    road: Road,
}

impl Circuit {
    /// Of the triangles of each of the scene's objects and the road's middle ([`Road`]).
    pub fn new(objects: Vec<Vec<solid::Triangle>>, road: Vec<[f32; 2]>) -> Circuit {
        Circuit {
            solid: Solid::new(objects),
            road: Road::new(road),
        }
    }

    /// How much of the line from the car `to` where the eye is to be it may have: all of it if that
    /// is in the open, else what lies before the building it would be in. It is in one when the line
    /// has gone in there and not come out and there are walls all round: only the first is so behind
    /// what has no back, only the second in a tunnel with the car.
    fn free(&self, car: [f32; 3], to: [f32; 3]) -> f32 {
        let long = far3(car, to).max(1e-3);
        let past = between(car, to, 1.0 + OFF_WALLS / long);
        if !self.solid.is_within(to) && !self.solid.is_within(past) {
            return 1.0;
        }
        // Parts of the line to `past`.
        let end = long / (long + OFF_WALLS);
        let (mut deep, mut into) = (0, 1.0);
        for hit in self.solid.all(car, past) {
            if deep > 0 && hit.part > end {
                break;
            }
            if hit.enters {
                if deep == 0 {
                    into = hit.part;
                }
                deep += 1;
            } else if deep > 0 {
                deep -= 1;
            }
        }
        if deep > 0 {
            ((into - 1.0) / end + 1.0).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

/// The views of a circuit, worked out once a race.
#[derive(Clone, Debug)]
pub struct Cameras {
    circuit: Circuit,
    tunings: [Tuning; 3],
    rails: [Rail; 3],
}

impl Cameras {
    pub fn new(circuit: Circuit) -> Cameras {
        Cameras::tuned(circuit, [HIGH, CHASE, BONNET])
    }

    pub fn tuned(circuit: Circuit, tunings: [Tuning; 3]) -> Cameras {
        let rails = tunings.map(|tuning| Rail::new(&circuit, &tuning));
        Cameras {
            circuit,
            tunings,
            rails,
        }
    }

    fn tuning(&self, view: View) -> &Tuning {
        &self.tunings[view as usize]
    }
}

/// The camera of a race.
#[derive(Clone, Debug)]
pub struct Camera {
    view: View,
    going: Option<Going>,
    /// None where the view does not turn.
    rig: Option<Rig>,
    /// How much it is leaned from the picture from above, where the view does not turn.
    leaned: f32,
    /// From the car to the road before it that such a view sees through what hides it, none until it has one.
    strip: Option<[f32; 2]>,
    left: Option<Left>,
    /// How much of the line from the car to its place the eye had in the last frame: less than 1 where that
    /// was in a building.
    near: f32,
    /// Whether that was all it could have, and whether the eye was going through a building.
    is_out: bool,
    goes_through: bool,
    /// The last frame's.
    now: Option<Round>,
}

impl Camera {
    pub fn new(view: View) -> Camera {
        Camera {
            view,
            going: None,
            rig: None,
            leaned: view.leans(),
            strip: None,
            left: None,
            near: 1.0,
            is_out: true,
            goes_through: false,
            now: None,
        }
    }

    /// Goes over to `view`, from wherever it is.
    pub fn show(&mut self, view: View) {
        if view == self.view {
            return;
        }
        let (was, fixed) = (self.view, self.view.is_fixed() || view.is_fixed());
        self.view = view;
        if was.is_fixed() && view.is_fixed() && self.left.is_none() {
            // It only leans.
            return;
        }
        (self.leaned, self.strip) = (view.leans(), None);
        self.left = self.now.map(|now| {
            // Looking down on the track the picture turns with the camera.
            let turn = match &self.going {
                Some(going) if !view.is_fixed() => turned(now.yaw, going.heading),
                _ => now.yaw,
            };
            let longer = if fixed {
                turn.abs() / PI * HALF_TURN
            } else {
                0.0
            };
            Left {
                from: now,
                part: 0.0,
                takes: CHANGE + longer,
                turn: None,
                soon: (1.0, 0.0),
            }
        });
        // The new view starts as the old one looks, so that a change does not whirl.
        self.rig = self.rig.take().filter(|_| !view.is_fixed());
        if let Some(rig) = &mut self.rig {
            rig.becomes(view);
        }
    }

    /// Whether it is on its way from one view to another.
    pub fn is_changing(&self) -> bool {
        self.left.is_some() || (self.view.is_fixed() && self.leaned != self.view.leans())
    }

    /// The picture of this `moment`.
    pub fn follow(&mut self, moment: &Moment, cameras: &Cameras) -> Shot {
        let Moment { car, race, .. } = moment;
        match &mut self.going {
            Some(going) if !car.put => going.follow(car, &cameras.circuit, *race),
            _ => {
                self.going = Some(Going::new(car, &cameras.circuit.road));
                (self.rig, self.left, self.near) = (None, None, 1.0);
                (self.leaned, self.strip) = (self.view.leans(), None);
            }
        }
        let going = self.going.expect("set above");
        let mut pose = if self.view.is_fixed() {
            let (step, to) = (moment.time / CHANGE, self.view.leans());
            self.leaned += (to - self.leaned).clamp(-step, step);
            let to = lean::ahead(&going, &cameras.circuit.road);
            let strip = self.strip.get_or_insert(to);
            let part = eased(moment.race, TURNS);
            *strip = [0, 1].map(|k| strip[k] + (to[k] - strip[k]) * part);
            Lean::new(level(self.leaned)).pose(moment, *strip)
        } else {
            let new = || Rig::new(self.view, &going, cameras);
            let rig = self.rig.get_or_insert_with(new);
            rig.follow(&going, cameras, moment)
        };
        let at = [going.at[0], going.at[1], ROOF];
        let mut soon = 1.0f32;
        if let Some(left) = &mut self.left {
            left.part += moment.time / left.takes;
            let to = Round::new(&pose, &going);
            pose = left.on_the_way(&to, 0.0).pose(&going);
            // Until the eye is where it has to be, whatever is left of the time.
            let late = THROUGH * ((1.0 - self.near) / NEARLY).min(1.0);
            pose.see_through = pose.see_through.max(late);
            for ahead in AHEAD {
                let then = left.on_the_way(&to, ahead).pose(&going);
                soon = soon.min(cameras.circuit.free(at, then.eye));
            }
            soon = left.least(soon, moment.time);
            if left.part >= 1.0 && self.is_out {
                self.left = None;
            }
        }
        self.now = Some(Round::new(&pose, &going));
        // Neither on the way from one view to another nor after a knock in a wall. No building is as high as the
        // picture from above is seen from.
        let over = self.view.is_fixed() && self.left.is_none();
        if !over && far3(at, pose.eye) > IN_CAR {
            let near = self.reach(cameras, (at, pose.eye), soon, moment.time);
            // What of the way counts for nothing is at its far end.
            pose.nearer = (pose.nearer - far3(at, pose.eye) * (1.0 - near)).max(0.0);
            pose.eye = between(at, pose.eye, near);
        } else {
            (self.near, self.is_out, self.goes_through) = (1.0, true, false);
        }
        pose.shot(&going, moment)
    }

    /// How much of the line from the car to its place the eye has on the way to another view: gently less
    /// where it is to have less `soon`, at once if it would be in a building now, and gently back. That is
    /// not through a building while the way takes its time; where one is still between them at its end, as
    /// beside a tower, it goes through that, which is seen through, sooner than to leap past it, and out of
    /// it again also if the player wants another view meanwhile.
    fn reach(
        &mut self,
        cameras: &Cameras,
        (car, to): ([f32; 3], [f32; 3]),
        soon: f32,
        time: f32,
    ) -> f32 {
        let free = cameras.circuit.free(car, to);
        let Some(left) = &self.left else {
            (self.near, self.is_out, self.goes_through) = (free, true, false);
            return free;
        };
        let near = (self.near + BACK * time).min(soon.max(self.near - COMES * time));
        let near = near.min(if self.goes_through { 1.0 } else { free });
        let clear = cameras.circuit.free(car, between(car, to, near));
        self.goes_through = clear < 1.0 && (self.goes_through || left.part >= 1.0);
        self.near = if self.goes_through {
            near
        } else {
            near * clear
        };
        self.is_out = self.near >= free;
        self.near
    }
}

/// The view it comes from.
#[derive(Clone, Copy, Debug)]
struct Left {
    /// Where it was as it left that, how much of the change is over and how long it takes.
    from: Round,
    part: f32,
    takes: f32,
    /// How far it has to turn in all: the short way as it began, and on from there.
    turn: Option<f32>,
    /// The least of its line the eye is to have soon, and for how long that still counts.
    soon: (f32, f32),
}

impl Left {
    /// The least of its line the eye is to have `soon`, also by what was seen a moment ago.
    fn least(&mut self, soon: f32, time: f32) -> f32 {
        let (least, counts) = self.soon;
        self.soon = if soon <= least || counts <= time {
            (soon, COUNTS)
        } else {
            (least, counts - time)
        };
        self.soon.0
    }

    /// Where it is so many seconds on.
    fn on_the_way(&mut self, to: &Round, ahead: f32) -> Round {
        let turn = turned(self.from.yaw, to.yaw);
        let turn = self.turn.map_or(turn, |was| was + turned(was, turn));
        self.turn = Some(turn);
        self.from
            .to(to, turn, level(self.part + ahead / self.takes))
    }
}

/// A pose as one goes round the car from it: what it looks at, from the car's middle, and how far off.
#[derive(Clone, Copy, Debug)]
struct Round {
    at: [f32; 3],
    far: f32,
    yaw: f32,
    pose: Pose,
}

impl Round {
    fn new(pose: &Pose, going: &Going) -> Round {
        let [x, y] = going.place();
        let car = [x, y, MIDDLE];
        let into = pose.way();
        let far = solid::dot(solid::less(car, pose.eye), into).max(0.0);
        let at = [0, 1, 2].map(|k| pose.eye[k] + into[k] * far - car[k]);
        Round {
            at,
            far,
            yaw: pose.yaw,
            pose: *pose,
        }
    }

    /// `part` of the way to another, which is `turn` round from here.
    fn to(&self, to: &Round, turn: f32, part: f32) -> Round {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        let (a, b) = (&self.pose, &to.pose);
        // By how large things are, or from far off with a narrow lens to near by with a wide one they would be
        // small on the way.
        let [near, sees_to] = [a, b].map(|pose| (pose.lens / 2.0).tan());
        let half = mix(near, sees_to);
        let far = mix(self.far * near, to.far * sees_to) / half;
        let sees = |far: f32| level(far / SEES);
        let most = a.see_through.max(b.see_through).max(THROUGH);
        let through = |own: f32, far: f32| own + (most - own) * sees(far);
        let see_through = through(a.see_through, part).min(through(b.see_through, 1.0 - part));
        Round {
            at: between(self.at, to.at, part),
            far,
            yaw: self.yaw + turn * part,
            pose: Pose {
                down: mix(a.down, b.down),
                lens: 2.0 * half.atan(),
                see_through,
                before: [0, 1].map(|k| mix(a.before[k], b.before[k])),
                shakes: mix(a.shakes, b.shakes),
                letters: mix(a.letters, b.letters),
                nearer: (far - mix(self.far - a.nearer, to.far - b.nearer)).max(0.0),
                as_above: mix(a.as_above, b.as_above),
                ..*b
            },
        }
    }

    fn pose(&self, going: &Going) -> Pose {
        let [x, y] = going.place();
        let car = [x, y, MIDDLE];
        let pose = Pose {
            yaw: self.yaw,
            ..self.pose
        };
        let into = pose.way();
        Pose {
            eye: [0, 1, 2].map(|k| car[k] + self.at[k] - into[k] * self.far),
            ..pose
        }
    }
}
