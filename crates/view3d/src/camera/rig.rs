//! One view under way: how it turns after the car, how its arm goes round buildings, and where that
//! has its eye.

use super::going::{Going, Nose};
use super::shot::Shot;
use super::solid::between;
use super::tuning::{FAST, Tuning};
use super::{Cameras, Circuit, MIDDLE, Moment, ROOF, View, eased, eye, facing, level, turned};

/// The steps the turning is worked out in, whatever the frames' rate.
const STEP: f32 = 0.004;
/// The views' lenses are for a picture so many times as wide as high; a wider one shows more to the
/// sides.
const ACROSS: f32 = 1.6;
/// Half of the picture's height at a distance of 1 is so much for letters as large as from above; through a
/// narrower lens they are larger, as all else is: some 26 pixels of 960 each.
const LETTERS: f32 = 0.54;
/// The fastest the arm goes from the usual to the steep one or back, in ways a second.
const FASTEST_LIFT: f32 = 1.6;
/// From this speed on, in metres a second, the view from the car is of the road and not of its nose.
const DRIVES: f32 = 12.0;
/// So much higher in the picture the car is at no distance at all.
const HIGHER: f32 = 0.2;
/// It looks out for buildings the arm would be in so many seconds on.
const SOON: [f32; 8] = [0.0, 0.05, 0.1, 0.16, 0.22, 0.29, 0.36, 0.44];
/// So fast it comes nearer to the car for one it sees coming, in arms a second.
const GLIDES: f32 = 1.6;

/// Half a car's length and width with a little to spare, in metres, and how far its roof is over its seat:
/// an eye within those is in the car.
const BODY: [f32; 2] = [2.2, 1.1];
const OVER_SEAT: f32 = 0.25;

/// Where a camera is and looks.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    pub(super) eye: [f32; 3],
    pub(super) yaw: f32,
    /// Down from level, and how wide it sees; radians.
    pub(super) down: f32,
    pub(super) lens: f32,
    pub(super) see_through: f32,
    /// From the car to the road before it that is to be seen too.
    pub(super) before: [f32; 2],
    /// [`Shot::shakes`], [`Shot::nearer`], [`Shot::as_above`].
    pub(super) shakes: f32,
    pub(super) nearer: f32,
    pub(super) as_above: f32,
    /// [`Shot::letters`].
    pub(super) letters: f32,
}

impl Pose {
    /// The way it looks, of length 1.
    pub(super) fn way(&self) -> [f32; 3] {
        let (f, (sin, cos)) = (facing(self.yaw), self.down.sin_cos());
        [f[0] * cos, f[1] * cos, -sin]
    }

    pub(super) fn shot(&self, going: &Going, moment: &Moment) -> Shot {
        let (f, at) = (facing(self.yaw), going.place());
        let (into, (sin, cos)) = (self.way(), self.down.sin_cos());
        let before = [0, 1].map(|k| at[k] + self.before[k]);
        // Its body where the camera has it after a knock, and where it is. From just beside it or over its
        // roof all of it is seen.
        let (ahead, high) = (facing(going.heading), moment.seat[1] + OVER_SEAT);
        let in_car = |at: [f32; 2]| {
            let off = [0, 1].map(|k| self.eye[k] - at[k]);
            let along = off[0] * ahead[0] + off[1] * ahead[1];
            let aside = off[0] * ahead[1] - off[1] * ahead[0];
            along.abs() < BODY[0] && aside.abs() < BODY[1] && self.eye[2] < high
        };
        Shot {
            eye: self.eye,
            target: [0, 1, 2].map(|k| self.eye[k] + 10.0 * into[k]),
            up: [f[0] * sin, f[1] * sin, cos],
            lens: self.lens,
            shift: moment.bar,
            see_through: self.see_through,
            shakes: self.shakes,
            nearer: self.nearer,
            as_above: self.as_above,
            letters: self.letters,
            goes: going.gone,
            past: [[at[0], at[1], MIDDLE], [before[0], before[1], 0.0]],
            hides_car: in_car(at) || in_car(going.at),
        }
    }
}

/// The way a camera looks and how fast that turns.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Turning {
    pub(super) yaw: f32,
    speed: f32,
}

impl Turning {
    /// Turns towards `aim` for so long: a damped spring, never faster nor starting harder than so
    /// much.
    pub(super) fn follow(&mut self, aim: f32, tuning: &Tuning, time: f32) {
        let steps = (time / STEP).ceil().max(1.0);
        let step = time / steps;
        let ease = tuning.ease / 2.0;
        let (fastest, hardest) = (tuning.fastest.to_radians(), tuning.hardest.to_radians());
        for _ in 0..steps as usize {
            let wanted = (turned(self.yaw, aim) / (2.0 * ease)).clamp(-fastest, fastest);
            let pull = ((wanted - self.speed) * 2.0 / ease).clamp(-hardest, hardest);
            self.speed += pull * step;
            self.yaw += self.speed * step;
        }
        self.yaw = turned(0.0, self.yaw);
    }
}

/// One view under way.
#[derive(Clone, Debug)]
pub(super) struct Rig {
    view: View,
    pub(super) turning: Turning,
    nose: Nose,
    lift: f32,
    /// How far up over the car a building at its back has it.
    over: f32,
    /// How much of its arm it has: less than 1 where a building would have the eye.
    long: f32,
    /// The same gently, for how far down it looks.
    near: f32,
}

impl Rig {
    pub(super) fn new(view: View, going: &Going, cameras: &Cameras) -> Rig {
        let tuning = cameras.tuning(view);
        let yaw = going.aim(&cameras.circuit.road, tuning.leads_by(going.speed), 0.0);
        let mut rig = Rig {
            view,
            turning: Turning { yaw, speed: 0.0 },
            nose: Nose::default(),
            lift: 0.0,
            over: 0.0,
            long: 1.0,
            near: 1.0,
        };
        rig.lift = rig.rail(going, cameras);
        rig
    }

    /// Another view goes on from here.
    pub(super) fn becomes(&mut self, view: View) {
        self.view = view;
        (self.lift, self.over, self.long, self.near) = (0.0, 0.0, 1.0, 1.0);
    }

    fn rail(&self, going: &Going, cameras: &Cameras) -> f32 {
        let rail = &cameras.rails[self.view as usize];
        going
            .along
            .map_or(0.0, |along| rail.at(along, going.round) * going.on)
    }

    pub(super) fn follow(&mut self, going: &Going, cameras: &Cameras, moment: &Moment) -> Pose {
        let time = moment.race;
        let tuning = cameras.tuning(self.view);
        let circuit = &cameras.circuit;
        let road = (&circuit.road, tuning.leads_by(going.speed));
        let mut aim = going.aim(road.0, road.1, self.turning.yaw);
        if tuning.has_arm() {
            aim = going.with_nose(aim, &mut self.nose);
        } else {
            // In the car it looks over the nose until that goes somewhere.
            let part = (going.speed / DRIVES).min(1.0);
            aim = going.heading + turned(going.heading, aim) * part;
        }
        self.turning.follow(aim, tuning, time);
        let yaw = self.turning.yaw;
        let lift = (self.rail(going, cameras) - self.lift) * eased(time, 0.12);
        self.lift += lift.clamp(-FASTEST_LIFT * time, FASTEST_LIFT * time);
        let fast = level(going.speed / FAST);
        let mix = |[slow, full]: [f32; 2]| slow + (full - slow) * fast;
        let at = going.place();
        let half = (mix(tuning.lens).to_radians() / 2.0).tan();
        let high = half / ACROSS.min(moment.across);
        let mut pose = Pose {
            eye: eye(at, yaw, tuning.usual),
            yaw,
            down: mix(tuning.row),
            lens: 2.0 * (high * moment.across).atan(),
            see_through: tuning.see_through,
            before: facing(yaw).map(|f| f * mix(tuning.before)),
            shakes: 1.0,
            nearer: 0.0,
            as_above: 0.0,
            letters: LETTERS / high,
        };
        if tuning.has_arm() {
            let arm = self.arm(going, tuning, circuit, time);
            // From near by the car is large: higher in the picture all of it shows.
            self.near += (self.long - self.near) * eased(time, 0.2);
            let row = mix(tuning.row) + tuning.row_steep * self.lift.max(0.0);
            let row = row - (1.0 - self.near) * HIGHER;
            let under = ((2.0 * row - 1.0) * high).atan();
            pose.down = (arm[1] - MIDDLE).atan2(arm[0]) - under;
            pose.eye = self.reach((going, yaw), arm, circuit, time);
        } else {
            // On the car, wherever that points: its bonnet is before it in the picture.
            let ([ahead, up], f) = (moment.seat, facing(going.heading));
            pose.eye = [at[0] + ahead * f[0], at[1] + ahead * f[1], up];
        }
        pose
    }

    /// How much of `arm` the eye may have at each of the times to come, as the car and the camera go.
    fn frees(&self, going: &Going, arm: [f32; 2], circuit: &Circuit) -> [f32; SOON.len()] {
        SOON.map(|soon| {
            let at = going.place_in(soon);
            let yaw = self.turning.yaw + self.turning.speed * soon;
            circuit.free([at[0], at[1], ROOF], eye(at, yaw, arm))
        })
    }

    /// The arm it has now, over the car where the usual one is in a building or is about to be.
    fn arm(&mut self, going: &Going, tuning: &Tuning, circuit: &Circuit, time: f32) -> [f32; 2] {
        let arm = tuning.arm(self.lift);
        let free = self.frees(going, arm, circuit);
        // Halfway there is no room at all.
        let over = ((1.0 - free.into_iter().fold(1.0, f32::min)) * 2.0).min(1.0);
        let step = (over - self.over) * eased(time, 0.25);
        self.over += step.clamp(-FASTEST_LIFT * time, FASTEST_LIFT * time);
        [0, 1].map(|k| arm[k] + (tuning.over[k] - arm[k]) * self.over)
    }

    /// The eye at the end of `arm`, looking to `yaw`: gently nearer to the car for a building that it
    /// is about to be in, at once if it is in one, and slowly back, but not through a wall.
    fn reach(
        &mut self,
        (going, yaw): (&Going, f32),
        arm: [f32; 2],
        circuit: &Circuit,
        time: f32,
    ) -> [f32; 3] {
        let at = going.place();
        let (car, eye) = ([at[0], at[1], ROOF], eye(at, yaw, arm));
        let frees = self.frees(going, arm, circuit);
        let least = frees.into_iter().fold(1.0, f32::min);
        let long = self.long + (1.0 - self.long) * eased(time, 0.4);
        self.long = long.min(least.max(self.long - GLIDES * time));
        self.long = self.long.min(frees[0]);
        self.long *= circuit.free(car, between(car, eye, self.long));
        between(car, eye, self.long)
    }
}
