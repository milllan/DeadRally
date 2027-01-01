//! The cars of a frame: which model each has, where its wheels have got to, what light it is in, and
//! the shadow under it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use deadrally_core::world::{Car, Ghost, World};

use crate::Error;
use crate::air::SUN;
use crate::bodies::{Bodies, Lamps, OnChip, Part, State};
use crate::bonnet::with_bonnet;
use crate::camera::Seen;
use crate::chip::Chip;
use crate::colours::light;
use crate::effects::Body;
use crate::flat;
use crate::maths::{Mat4, Vec3};
use crate::model::{BURNT, FILES, OF_A_CAR, SPIKES, WHOLE, Wheel, of_a_car};
use crate::sharp::Sharp;
use crate::simple;
use crate::together::together;

/// How much of a practice's ghost shows: one of a pixel's four samples, so that it has no grain.
const GHOST: f32 = 0.25;
/// A drive is kept to so much of the original's pixels and of a degree (`deadrally_gamedata::drive`).
const KEPT: [f64; 2] = [1.0 / 16.0, 360.0 / 1024.0];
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
/// The state of one that is burnt out, one more than the most damaged that still drives.
const WRECK: usize = 4;
/// The Adversary's car.
const SPECIAL: usize = 6;
/// Nothing of a car is further from its middle, in metres.
const REACH: f32 = 4.0;
/// How bright the lamps are: the tail lamps when it brakes and when they are only on, the head lamps,
/// a jet, and what is left of a wreck's fire on its metal.
const BRAKES: f32 = 1.8;
const TAIL: f32 = 0.3;
const HEAD: f32 = 1.6;
const JET: f32 = 2.5;
const EMBERS: f32 = 0.9;
/// What further than this in a frame, in metres, has been put there and not driven.
const PUT: f32 = 15.0;

/// How far a car's wheels have rolled, in metres, and where it was then.
#[derive(Clone, Copy, Debug, Default)]
struct Rolled {
    at: Vec3,
    far: f32,
}

/// The player's own models of a car, those there are of [`OF_A_CAR`], and where the eye is in it.
#[derive(Clone, Copy, Default)]
struct Own {
    models: [Option<usize>; OF_A_CAR.len()],
    seat: Option<[f32; 2]>,
}

/// One of those on the chip, but not among the others yet: which of them it is, and of which car.
struct Made {
    kind: usize,
    which: usize,
    model: Option<(OnChip, [f32; 2])>,
}

pub struct Cars {
    /// The simple one, its spikes, and where the player's eye is in it.
    simple: usize,
    simple_spikes: usize,
    seat: [f32; 2],
    /// The folder of the player's own, and by their numbers those that have raced so far: to read all there
    /// can be takes ten times as long as one race's.
    dir: Option<PathBuf>,
    own: [Option<Own>; FILES.len()],
    coming: Option<Receiver<Result<Vec<Made>, Error>>>,
    sharp: Sharp,
    rolled: Vec<Rolled>,
}

/// A car as it is drawn.
struct Shown {
    kind: usize,
    at: Vec3,
    ahead: Vec3,
    steering: f64,
    spikes: bool,
    state: State,
    rolled: f32,
}

impl Cars {
    /// The player's own models are in `dir`.
    pub fn new(chip: &Chip, bodies: &mut Bodies, dir: Option<PathBuf>) -> Cars {
        let (simple, seat) = with_bonnet(&simple::car());
        Cars {
            simple: bodies.add_one(chip, &simple),
            simple_spikes: bodies.add_one(chip, &simple::spikes()),
            seat,
            own: std::array::from_fn(|_| None),
            coming: None,
            sharp: Sharp::new(dir.clone()),
            dir,
            rolled: Vec::new(),
        }
    }

    /// The wheels have rolled as far as those of `other`.
    pub fn roll_as(&mut self, other: &Cars) {
        self.rolled.clone_from(&other.rolled);
    }

    /// Gets the cars of these numbers ready, on threads of its own, for a race that they are in; to be called
    /// again until they are there, which comes back.
    pub fn fetch(
        &mut self,
        chip: &Chip,
        bodies: &mut Bodies,
        kinds: &[usize],
    ) -> Result<bool, Error> {
        let Some(dir) = &self.dir else {
            return Ok(true);
        };
        if let Some(coming) = &self.coming {
            let made = match coming.try_recv() {
                Ok(made) => made?,
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => {
                    return Err(Error::Failed("the cars are not made".to_owned()));
                }
            };
            self.coming = None;
            for Made { kind, which, model } in made {
                let own = self.own[kind].get_or_insert_default();
                if let Some((model, seat)) = model {
                    own.models[which] = Some(bodies.take_over(model));
                    if which == WHOLE {
                        own.seat = Some(seat);
                    }
                }
            }
        }
        let is_new = |kind: &usize| matches!(self.own.get(*kind), Some(None));
        let mut new: Vec<usize> = kinds.iter().copied().filter(is_new).collect();
        new.sort_unstable();
        new.dedup();
        if new.is_empty() {
            return Ok(true);
        }
        let of = |kind: usize| (0..OF_A_CAR.len()).map(move |which| (kind, which));
        let all: Vec<(usize, usize)> = new.into_iter().flat_map(of).collect();
        let (tell, told) = channel();
        let (chip, layout, dir) = (chip.clone(), bodies.layout(), dir.clone());
        std::thread::spawn(move || {
            let made = together(&all, |&(kind, which)| {
                let model = of_a_car(&dir, kind, which).map(|model| {
                    // Spikes are no car.
                    let (model, seat) = match which {
                        SPIKES => (model, <[f32; 2]>::default()),
                        _ => with_bonnet(&model),
                    };
                    (OnChip::new(&chip, &layout, &model), seat)
                });
                Made { kind, which, model }
            });
            // Nobody listens once the game has ended.
            let _ = tell.send(chip.settle().map(|()| made));
        });
        self.coming = Some(told);
        Ok(false)
    }

    /// The player's own model of this car, whole or another one [`OF_A_CAR`].
    fn own(&self, kind: usize, which: usize) -> Option<usize> {
        self.own.get(kind)?.as_ref()?.models[which]
    }

    fn model(&self, kind: usize) -> usize {
        self.own(kind, WHOLE).unwrap_or(self.simple)
    }

    /// The player's own car has its pictures in full, whichever it is now.
    pub fn sharpen(&mut self, chip: &Chip, bodies: &mut Bodies, world: &World) {
        let player = world.cars.get(world.view.player);
        let of = |car: &Car| Some((car.kind, self.own(car.kind, WHOLE)?));
        let own = player.and_then(of);
        self.sharp.follow(chip, bodies, own);
    }

    /// Where the player's eye is in the car of this number: so far before its middle, and so high.
    pub fn seat(&self, kind: usize) -> [f32; 2] {
        let own = self.own.get(kind).and_then(Option::as_ref);
        own.and_then(|own| own.seat).unwrap_or(self.seat)
    }

    /// The cars of `world` among the frame's `bodies`, and the shadow under each. Of the player's there
    /// is only the bonnet where the camera is in it.
    pub fn take(&mut self, bodies: &mut Bodies, (world, seen): (&World, &Seen)) -> Vec<Vec<f32>> {
        self.rolled.resize(world.cars.len(), Rolled::default());
        let cars = world.cars.iter().zip(&mut self.rolled);
        let cars = cars.filter(|(car, _)| car.shows);
        let own = world.cars.get(world.view.player);
        let bonnet = seen.bonnet();
        let own = own.zip(bonnet).map(|(car, _)| Vec3::on_track(car.at));
        let mut shown: Vec<Shown> = cars
            .map(|(car, rolled)| car_shown(car, rolled, world))
            .collect();
        // Their wheels roll on all the same. Of the player's the bonnet is where the camera has it, which a
        // knock may have left behind the eye.
        shown.retain(|car| own == Some(car.at) || seen.shows(car.at, REACH));
        let shadows = shown.iter().map(shadow).collect();
        // The ghost is the first, under the player's car as from above. Where it is in that, as when a race
        // begins, it is left out: their sides are in one place, and it would show through here and there.
        let player = world.cars.get(world.view.player);
        let ghost = world.ghost.as_ref();
        let ghost = ghost.filter(|ghost| player.is_none_or(|car| !is_in(ghost, car)));
        shown.splice(..0, ghost.map(ghost_shown));
        for car in &shown {
            let is_own = own == Some(car.at);
            let body = Mat4::model(car.ahead, bonnet.filter(|_| is_own).unwrap_or(car.at));
            let wreck = self
                .own(car.kind, BURNT)
                .filter(|_| car.state.damage == WRECK);
            let model = wreck.unwrap_or_else(|| self.model(car.kind));
            let state = State {
                // A wreck's own model is burnt as it is.
                damage: wreck.map_or(car.state.damage, |_| 0),
                ..car.state
            };
            let nose = bodies.parts(model).len() - 1;
            if is_own {
                bodies.put((model, nose), body, &state);
                continue;
            }
            // The bonnet is the last.
            for part in 0..nose {
                let Part { at, wheel, .. } = bodies.parts(model)[part];
                // One that is burnt out slides.
                let wheel = wheel.filter(|_| wreck.is_none());
                let own = wheel.map_or(Mat4::model(X, at), |wheel| turned(wheel, at, car));
                bodies.put((model, part), body * own, &state);
            }
            if wreck.is_some() {
                continue;
            }
            // The Adversary's always has some, and a model of it has them in its body.
            let has_spikes = if car.kind == SPECIAL {
                model == self.simple
            } else {
                car.spikes
            };
            if has_spikes {
                let front = Vec3::new(bodies.reach(model)[1][0], 0.0, 0.0);
                let (spikes, placed) = match self.own(car.kind, SPIKES) {
                    Some(own) => (own, body),
                    None => (self.simple_spikes, body * Mat4::model(X, front)),
                };
                bodies.put_whole(spikes, placed, &car.state);
            }
        }
        shadows
    }

    /// Where the effects have each car's lamps, exhaust and guns, by its place on the grid.
    pub fn bodies(&self, bodies: &Bodies, world: &World) -> Vec<Body> {
        let body = |car: &Car| {
            let [back, front] = bodies.reach(self.model(car.kind));
            let aside = front[2] * 0.66;
            Body {
                head: [front[0] - 0.12, aside, 0.6],
                tail: [back[0] + 0.02, aside, 0.64],
                exhaust: [back[0] + 0.02, 0.0, 0.42],
                gun_high: 0.72,
            }
        };
        world.cars.iter().map(body).collect()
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

/// The painted shadows that darken cars, as they do in the original and nothing else there: none if the
/// player has them off.
fn shadows_of(world: &World) -> &[[[f32; 2]; 3]] {
    if world.shadows {
        &world.track.shadows
    } else {
        &[]
    }
}

fn car_shown(car: &Car, rolled: &mut Rolled, world: &World) -> Shown {
    let (at, ahead) = (Vec3::on_track(car.at), Vec3::ahead(car.angle));
    let step = (at - rolled.at).dot(ahead);
    rolled.at = at;
    if step.abs() < PUT {
        // So much that no more than a few turns are added up: the numbers would lose their ends.
        rolled.far = (rolled.far + step) % 1000.0;
    }
    let paint = light(car.paint);
    let sun = 1.0 - (1.0 - SHADED) * in_shadow(at, ahead, shadows_of(world));
    Shown {
        kind: car.kind,
        at,
        ahead,
        steering: car.steering.into(),
        spikes: car.spikes,
        state: State {
            paint: [paint[0], paint[1], paint[2], 1.0],
            sun,
            lamps: if car.wrecked {
                let flickers = 1.0 + 0.5 * (world.ticks as f32 * 0.21).sin();
                Lamps {
                    burn: EMBERS * flickers,
                    ..Lamps::default()
                }
            } else {
                let on = f32::from(u8::from(car.lit));
                Lamps {
                    tail: if car.braking { BRAKES } else { TAIL * on },
                    head: HEAD * on,
                    burn: if car.jet { JET } else { 0.0 },
                }
            },
            damage: if car.wrecked { WRECK } else { car.damage },
        },
        rolled: rolled.far,
    }
}

/// Whether the ghost is where the car is, but for how its drive is kept.
fn is_in(ghost: &Ghost, car: &Car) -> bool {
    let [off, turned] = KEPT;
    let turn = (ghost.angle - car.angle).rem_euclid(360.0);
    let mut at = ghost.at.iter().zip(car.at);
    at.all(|(at, its)| (at - its).abs() <= off) && turn.min(360.0 - turn) <= turned
}

fn ghost_shown(ghost: &Ghost) -> Shown {
    let paint = light(ghost.paint);
    Shown {
        kind: ghost.kind,
        at: Vec3::on_track(ghost.at),
        ahead: Vec3::ahead(ghost.angle),
        steering: 0.0,
        spikes: false,
        state: State {
            paint: [paint[0], paint[1], paint[2], GHOST * ghost.shows],
            ..State::PLAIN
        },
        rolled: 0.0,
    }
}

/// How much of a car is in the ground's painted shadows.
fn in_shadow(at: Vec3, ahead: Vec3, shadows: &[[[f32; 2]; 3]]) -> f32 {
    const ALONG: [f32; 4] = [-1.0, -0.33, 0.33, 1.0];
    let right = ahead.cross(Vec3::UP);
    let places = ALONG.map(|along| [-0.6, 0.6].map(|across| (along, across)));
    let places = places.as_flattened().iter().filter(|(along, across)| {
        let at = at + ahead * (along * HALF[0]) + right * (across * HALF[1]);
        let place = at.to_track();
        shadows.iter().any(|corners| holds(corners, place))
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
    let away = Vec3::new(-SUN[0], 0.0, -SUN[2]) * AWAY;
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
            spikes: false,
            state: State::PLAIN,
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
