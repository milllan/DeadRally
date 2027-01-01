//! What is on the track besides the cars: people, power-ups and mines. As the player's own models where
//! there are any; else people and mines are simple bodies, and power-ups the original's pictures turned to
//! the camera. All of it matters to who drives, so nothing hides it for the camera's sake.

use deadrally_core::world::{Person, Pickup, World};

use crate::bodies::{Bodies, Lamps, State};
use crate::camera::Seen;
use crate::chip::Chip;
use crate::flat::{self, How, Stands};
use crate::maths::{Mat4, Vec3};
use crate::model::{Model, Models};
use crate::{people, simple};

/// A power-up goes up and down by so much, in metres. What looks the same from all sides turns round, so
/// many degrees a tick; the others would be a bar from the side, so they swing, so many degrees each way
/// and once in so many ticks.
const TURNS: f32 = 1.7;
const ROUND: [usize; 3] = [1, 4, 6];
const SWINGS: (f32, f32) = (50.0, 214.0);
const BOBS: f32 = 0.09;
/// The ticks in which somebody shifts from one foot to the other and back, and the poses they have for
/// that.
const SHIFTS: f32 = 50.0;
const POSES: usize = 8;
/// Nothing of them or of their shadows is further from their place, in metres.
const REACH: f32 = 3.0;
/// How long the shadows under them reach from the middle, in metres, and how dark they are.
const UNDER_PERSON: (f32, f32) = (0.55, 0.6);
const UNDER_PICKUP: (f32, f32) = (0.8, 0.62);
/// A mine's lamp blinks as those of the picture from above by night: once in so many ticks.
const BLINKS: f32 = 72.0;

/// Somebody's model: their poses, and the poses of one who falls, if it has any.
struct Someone {
    model: usize,
    poses: Vec<usize>,
    falls: Vec<usize>,
    pool: Option<usize>,
}

pub struct Things {
    people: [Option<Someone>; 3],
    pickups: [Option<usize>; 8],
    mine: usize,
    /// The mine's lamp among its parts.
    lamp: Option<usize>,
}

impl Someone {
    /// None if the model has not all of the poses.
    fn new(bodies: &Bodies, model: usize) -> Option<Someone> {
        let part = |name: &str| bodies.part(model, name);
        let poses: Option<Vec<usize>> = (0..POSES).map(|at| part(&format!("step_{at}"))).collect();
        Some(Someone {
            model,
            poses: poses?,
            falls: ["fall_0", "fall_1", "fallen"]
                .iter()
                .filter_map(|name| part(name))
                .collect(),
            pool: part("pool"),
        })
    }
}

impl Things {
    pub fn new(chip: &Chip, bodies: &mut Bodies, models: &Models) -> Things {
        let pickups = bodies.add(chip, &models.pickups.each_ref().map(Option::as_ref));
        let pickups = std::array::from_fn(|kind| pickups[kind]);
        let mine = bodies.add_one(chip, models.mine.as_ref().unwrap_or(&simple::mine()));
        let given = models.people.each_ref().map(Option::as_ref);
        // Made only for those that are not given.
        let simple: [Option<Model>; 3] =
            std::array::from_fn(|kind| given[kind].is_none().then(|| people::person(kind)));
        let given: [_; 3] = std::array::from_fn(|kind| given[kind].or(simple[kind].as_ref()));
        let people = bodies.add(chip, &given);
        let people: [Option<usize>; 3] = std::array::from_fn(|kind| people[kind]);
        Things {
            people: people.map(|model| model.and_then(|model| Someone::new(bodies, model))),
            pickups,
            lamp: bodies.part(mine, "lamp"),
            mine,
        }
    }

    /// The things of `world` among the frame's `bodies`, or among what `stands` there as a picture, and
    /// the shadow under each, where it is `seen`.
    pub fn take(
        &self,
        bodies: &mut Bodies,
        (world, seen): (&World, &Seen),
        stands: &mut Vec<Stands>,
    ) -> Vec<Vec<f32>> {
        let ticks = world.ticks as f32;
        let mut shadows = Vec::new();
        for person in &world.people {
            let at = Vec3::on_track(person.at.map(f64::from));
            if !seen.shows(at, REACH) {
                continue;
            }
            if !person.lies {
                shadows.push(shadow(at, UNDER_PERSON));
            }
            let kind = self.people.get(person.kind).and_then(Option::as_ref);
            let drawn = kind.is_some_and(|kind| put_person(bodies, kind, (person, at), ticks));
            if !drawn {
                let how = if person.lies { How::Lies } else { How::Up };
                stands.push(Stands::small(person.picture, at, how));
            }
        }
        for pickup in &world.pickups {
            let at = Vec3::on_track(pickup.at.map(f64::from));
            if !seen.shows(at, REACH) {
                continue;
            }
            shadows.push(shadow(at, UNDER_PICKUP));
            self.put_pickup(bodies, (pickup, at), (ticks, seen.eye), stands);
        }
        let blinks = (ticks / BLINKS * std::f32::consts::TAU).sin();
        for mine in &world.mines {
            let at = Vec3::on_track(mine.map(f64::from));
            if !seen.shows(at, REACH) {
                continue;
            }
            let placed = Mat4::model(Vec3::ahead(0.0), at);
            for part in 0..bodies.parts(self.mine).len() {
                let lamps = Lamps {
                    burn: if Some(part) == self.lamp {
                        2.2 + 1.8 * blinks
                    } else {
                        0.0
                    },
                    ..Lamps::default()
                };
                let state = State {
                    lamps,
                    ..State::PLAIN
                };
                bodies.put((self.mine, part), placed, &state);
            }
        }
        shadows
    }

    fn put_pickup(
        &self,
        bodies: &mut Bodies,
        (pickup, at): (&Pickup, Vec3),
        (ticks, eye): (f32, Vec3),
        stands: &mut Vec<Stands>,
    ) {
        // Not all of them the same way at the same time.
        let own = pickup.at[0] * 7.0 + pickup.at[1] * 3.0;
        let at = at + Vec3::UP * (BOBS * (ticks * 0.07 + own).sin());
        let model = pickup.kind.checked_sub(1);
        let model = model.and_then(|kind| self.pickups.get(kind).copied().flatten());
        let Some(model) = model else {
            stands.push(Stands::small(pickup.picture, at, How::Hovers));
            return;
        };
        let turned = if ROUND.contains(&pickup.kind) {
            Vec3::ahead(f64::from((ticks * TURNS + own) % 360.0))
        } else {
            let to_eye = eye - at;
            let ahead = Vec3::new(to_eye.0[0], 0.0, to_eye.0[2]).unit();
            let turn = ticks / SWINGS.1 * std::f32::consts::TAU + own;
            let (sin, cos) = (turn.sin() * SWINGS.0.to_radians()).sin_cos();
            ahead * cos + Vec3::UP.cross(ahead) * sin
        };
        let state = State {
            lamps: Lamps {
                burn: 1.5,
                ..Lamps::default()
            },
            ..State::PLAIN
        };
        bodies.put_whole(model, Mat4::model(turned, at), &state);
    }
}

/// Whether the model has this pose.
fn put_person(
    bodies: &mut Bodies,
    kind: &Someone,
    (person, at): (&Person, Vec3),
    ticks: f32,
) -> bool {
    let placed = Mat4::model(Vec3::ahead(person.angle.into()), at);
    let poses = if person.lies {
        let fallen = kind.falls.get(person.step.min(2)).copied();
        fallen.map(|pose| ([pose, pose], 0.0))
    } else {
        // Each in their own time.
        let round = (ticks / SHIFTS + person.at[0] * 0.13).rem_euclid(1.0) * POSES as f32;
        let pose = |at: usize| kind.poses[at % POSES];
        let at = round as usize;
        Some(([pose(at), pose(at + 1)], round.fract()))
    };
    let Some((poses, gone)) = poses else {
        return false;
    };
    bodies.put_between((kind.model, poses, gone), placed, &State::PLAIN);
    if let Some(pool) = kind.pool.filter(|_| person.lies) {
        // It grows for as long as the original's picture of it does.
        let size = 0.35 + 0.65 / 7.0 * person.step.min(7) as f32;
        let sides = [
            Vec3::new(size, 0.0, 0.0),
            Vec3::UP,
            Vec3::new(0.0, 0.0, size),
        ];
        let above = at + Vec3::UP * 0.015;
        bodies.put(
            (kind.model, pool),
            Mat4::placed(sides, above),
            &State::PLAIN,
        );
    }
    true
}

fn shadow(at: Vec3, (reach, dark): (f32, f32)) -> Vec<f32> {
    let corner = |[across, along]: [f32; 2]| {
        let off = [across, along].map(|part| (part * 2.0 - 1.0) * reach);
        at + Vec3::new(off[0], 0.02 - at.0[1], off[1])
    };
    flat::square(corner, dark)
}
