//! Between the race's world and the cameras: these count metres with y up the track's picture and z
//! up from the ground, the view's world with z down the picture and y up.

use deadrally_core::world::{SCALE, Track3d, World};

use super::shot::Shot;
use super::{Camera, Cameras, Car, Circuit, MIDDLE, Moment, View};
use crate::maths::{Mat4, TICK, Vec3};

/// The rows of the picture from above, and half of them in metres.
const ROWS: usize = 200 * SCALE;
const ABOVE_SEES: f32 = 100.0 * 1.2 / 6.75;
/// After so many seconds in which something else showed, the camera begins anew.
const LEFT_ALONE: f32 = 0.5;
/// A car further off its last place than this, in metres and in metres a second, has been put there.
const PUT: f32 = 3.0;
const PUT_FAST: f32 = 120.0;
/// The longest a frame counts for, in seconds.
const LONGEST: f32 = 0.1;
/// What is nearer or further is not seen.
const NEAR: f32 = 0.5;
const NEAR_IN_CAR: f32 = 0.25;
const FAR: f32 = 700.0;
/// From so many metres more than others have on an eye is far off ([`Seen::nearer`]).
const FAR_OFF: f32 = 40.0;

/// So many other cars and mines are seen through what is in the way of them, as far from the player's
/// car as the picture from above shows them. They go out over the last so many metres of that, and over
/// so many before the first that has no place among them; and what is less than so many before the camera
/// counts as further off, as far as all of that where it is beside it.
const OTHERS: usize = 4;
const AROUND: f32 = 30.0;
const LAST: f32 = 5.0;
const CHANGES: f32 = 3.0;
const BESIDE: f32 = 8.0;
/// How near to the line to one something is in its way, and to the player's own: where that is
/// [`Seen::see_through`] of it, the others have as much of theirs.
const CAR_WAY: f32 = 2.2;
const MINE_WAY: f32 = 1.2;
const OWN_WAY: f32 = 2.8;

/// A frame as the camera has it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub projection: Mat4,
    pub eye: Vec3,
    /// What it looks at, and the way that is up in the picture.
    pub to: Vec3,
    pub up: Vec3,
    /// The middle of the player's car, and the road before it: what is nearer to the lines there from
    /// the eye than `see_through` metres is in the way.
    pub car: Vec3,
    pub before: Vec3,
    pub see_through: f32,
    /// The same of the others near by: where one is, and its metres, none for nothing.
    pub others: [(Vec3, f32); OTHERS],
    /// Whether the eye is in the player's car, which must not be drawn then.
    pub hides_car: bool,
    /// The way that is up in the picture, in degrees as a car's angle: 0 up the track's picture.
    pub turned: f32,
    /// So many metres before the eye count for nothing in what is less to be seen the further off it is.
    pub nearer: f32,
    /// How much its colours are to be those of the picture from above: all in that leaned back, and none in a view
    /// from near the road, which looks into the distance and into painted shadows.
    pub as_above: f32,
    /// Half of the picture's height at a distance of 1.
    pub half: f32,
    /// [`Shot::letters`].
    pub letters: f32,
    /// How the player's car goes, in metres a second.
    pub goes: Vec3,
}

impl Seen {
    /// Whether anything of what is within `reach` metres of a place can be in the picture.
    pub fn shows(&self, at: Vec3, reach: f32) -> bool {
        let row = |k: usize| {
            let row = self.projection.0.map(|column| column[k]);
            let way = Vec3([row[0], row[1], row[2]]);
            (way.dot(at) + row[3], way.length() * reach)
        };
        let ((x, wide), (y, high), (away, near)) = (row(0), row(1), row(3));
        let side = away + near;
        side > 0.0 && x.abs() < side + wide && y.abs() < side + high
    }

    /// What is drawn round the place the camera looks at, as the rain and the lamps' light are, is round this:
    /// `usual`, or for an eye far off, which looks down on it, the ground in the picture's middle.
    pub fn round(&self, usual: Vec3) -> Vec3 {
        usual + (self.middle() - usual) * self.is_far_off()
    }

    /// How much it is an eye far off that looks down.
    pub fn is_far_off(&self) -> f32 {
        (self.nearer / FAR_OFF).clamp(0.0, 1.0)
    }

    /// The ground in the picture's middle.
    fn middle(&self) -> Vec3 {
        let way = (self.to - self.eye).unit();
        self.eye + way * (self.eye.0[1] / (-way.0[1]).max(0.1))
    }

    /// Where the player's car is to be drawn if only its bonnet shows.
    pub fn bonnet(&self) -> Option<Vec3> {
        let Vec3([x, _, z]) = self.car;
        self.hides_car.then_some(Vec3([x, 0.0, z]))
    }
}

fn to_camera(at: Vec3) -> [f32; 3] {
    let [x, y, z] = at.0;
    [x, -z, y]
}

fn to_world([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3([x, z, -y])
}

/// The cameras of a race on `track`: worked out once, which takes up to a tenth of a second.
pub fn cameras(track: &Track3d) -> Cameras {
    let count = track.faces.iter().map(|face| face.object + 1).max();
    let mut objects = vec![Vec::new(); count.unwrap_or(0)];
    for face in &track.faces {
        let corners = face.corners.map(|at| to_camera(Vec3::in_scene(at)));
        objects[face.object].push(corners);
    }
    let road = track.road.iter().map(|at| {
        let [x, y, _] = to_camera(Vec3::on_track(at.map(f64::from)));
        [x, y]
    });
    Cameras::new(Circuit::new(objects, road.collect()))
}

/// The camera of a race, and where it saw the car last, and when, in the race's ticks.
#[derive(Clone)]
pub struct Follower {
    camera: Camera,
    last: Option<([f32; 2], f64)>,
}

impl Follower {
    pub fn new(view: View) -> Follower {
        Follower {
            camera: Camera::new(view),
            last: None,
        }
    }

    /// Whether it is on its way to another view.
    pub fn is_changing(&self) -> bool {
        self.camera.is_changing()
    }

    /// The race in this `view`, `elapsed` seconds after the last frame, the player's eye in their car
    /// at `seat` ([`Moment::seat`]), on a picture `across` times as wide as high, of which the part
    /// from `left` on, from 0 to 1, is free: its middle is the view's.
    pub fn follow(
        &mut self,
        (world, cameras): (&World, &Cameras),
        (view, elapsed): (View, f32),
        seat: impl FnOnce(usize) -> [f32; 2],
        (across, left): (f32, f32),
    ) -> Option<Seen> {
        let car = world.cars.get(world.view.player)?;
        let [x, y, _] = to_camera(Vec3::on_track(car.at));
        let race = |then: f64| ((world.ticks - then) * TICK) as f32;
        let since = self.last.map(|(at, then)| (at, race(then)));
        let since = since.filter(|&([a, b], race)| {
            (0.0..LEFT_ALONE).contains(&race) && (x - a).hypot(y - b) < PUT + PUT_FAST * race
        });
        self.last = Some(([x, y], world.ticks));
        // The race's speed is in its pixels a tick.
        let step = Vec3::on_track([f64::from(car.speed), 0.0]).0[0];
        let moment = Moment {
            car: Car {
                at: [x, y],
                heading: car.angle.to_radians() as f32,
                speed: step / TICK as f32,
                put: since.is_none(),
                is_out: !car.lit,
            },
            race: since.map_or(0.0, |(_, race)| race),
            time: elapsed.clamp(0.0, LONGEST),
            above: above(world, across),
            seat: seat(car.kind),
            across,
            bar: left,
        };
        self.camera.show(view);
        let shot = self.camera.follow(&moment, cameras);
        let seen = seen(&shot, world.view.shake, (across, left));
        Some(Seen {
            others: nearest(others(world), &seen),
            ..seen
        })
    }
}

/// The cars but the player's, and the mines: where each is, and how near to the line there something is
/// in its way.
fn others(world: &World) -> impl Iterator<Item = (Vec3, f32)> {
    let cars = world.cars.iter().enumerate();
    let cars = cars.filter(|(slot, car)| *slot != world.view.player && car.shows);
    let cars = cars.map(|(_, car)| (Vec3::on_track(car.at) + Vec3::UP * MIDDLE, CAR_WAY));
    let mines = world.mines.iter();
    let mines = mines.map(|at| (Vec3::on_track(at.map(f64::from)), MINE_WAY));
    cars.chain(mines)
}

/// Those of them that are [`Seen::others`]: the nearest to the player's car. Each goes out by and by as it
/// gets too far off, behind the camera or as far as the first that has no place here, so that no hole in
/// a wall is there or gone at once.
fn nearest(others: impl Iterator<Item = (Vec3, f32)>, seen: &Seen) -> [(Vec3, f32); OTHERS] {
    let part = (seen.see_through / OWN_WAY).min(1.0);
    let ahead = (seen.to - seen.eye).unit();
    // What is beside the camera counts as further off, and what is behind it as too far.
    let far = |at: Vec3| {
        let beside = (BESIDE - (at - seen.eye).dot(ahead)).max(0.0);
        (at - seen.car).length() + beside * AROUND / BESIDE
    };
    let mut all: Vec<_> = others.map(|(at, way)| (far(at), at, way)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let next = all.get(OTHERS).map_or(f32::MAX, |other| other.0);
    std::array::from_fn(|k| {
        let Some(&(far, at, way)) = all.get(k) else {
            return Default::default();
        };
        let left = ((AROUND - far) / LAST).min((next - far) / CHANGES);
        (at, way * part * left.clamp(0.0, 1.0))
    })
}

/// The middle of the picture from above on the ground: of the part the status bar leaves free.
fn above(world: &World, across: f32) -> [f32; 2] {
    // The ground's pixels are as wide as the picture's, whose rows are a fifth higher than wide.
    let wide = f64::from(across) * ROWS as f64 * 1.2;
    let free = [wide - f64::from(world.view.left), ROWS as f64];
    let [x, y] = [0, 1].map(|k| (f64::from(world.view.corner[k]) + free[k] / 2.0) / SCALE as f64);
    let [x, y, _] = to_camera(Vec3::on_track([x, y]));
    [x, y]
}

/// `shot`, jolted by `shake` so that everything in it moves as far as in the picture from above, and
/// in the car itself, where that is all there is to see, half as far; less where it has some already
/// ([`Shot::shakes`]).
fn seen(shot: &Shot, shake: [f64; 2], (across, left): (f32, f32)) -> Seen {
    let (eye, target) = (to_world(shot.eye), to_world(shot.target));
    let wide = 1.0 / (shot.lens / 2.0).tan();
    let free = (1.0 - left).max(0.1);
    let near = if shot.hides_car { NEAR_IN_CAR } else { NEAR };
    // Nothing is so near to an eye far off, not the words written over the race either, and depths are finer so.
    let near = near + (shot.nearer - FAR_OFF).max(0.0) / 8.0;
    let mut projection = Mat4::project([wide / free, wide * across], near, FAR);
    // Its way on the track is one in the picture, up being ahead.
    let ([x, y, _], up) = (to_camera(Vec3::on_track(shake)), shot.up);
    let into = [target.0[0] - eye.0[0], eye.0[2] - target.0[2]];
    let ahead = [0, 1].map(|k| into[k] + up[k] * 10.0);
    let long = ahead[0].hypot(ahead[1]).max(1e-3);
    let [sin, cos] = ahead.map(|part| part / long);
    let much = shot.shakes * if shot.hides_car { 0.5 } else { 1.0 } / ABOVE_SEES;
    let off = [(x * cos - y * sin) / across, x * sin + y * cos].map(|off| off * much);
    projection.0[2][0] += off[0] / free;
    projection.0[2][1] += off[1];
    Seen {
        projection: projection * Mat4::look(eye, target, to_world(shot.up)),
        eye,
        to: target,
        up: to_world(shot.up),
        car: to_world(shot.past[0]),
        before: to_world(shot.past[1]),
        see_through: shot.see_through,
        others: Default::default(),
        hides_car: shot.hides_car,
        turned: (-sin).atan2(cos).to_degrees(),
        nearer: shot.nearer,
        as_above: shot.as_above,
        half: 1.0 / (wide * across),
        letters: shot.letters,
        goes: to_world([shot.goes[0], shot.goes[1], 0.0]),
    }
}

#[cfg(test)]
mod tests {
    use deadrally_core::world;

    use super::*;
    use crate::flat;

    /// Straight down on the ground at `at`, as the picture from above is.
    fn down(at: [f32; 2], shakes: f32, shake: [f64; 2]) -> Seen {
        let high = 200.0 / 6.75;
        let shot = Shot {
            eye: [at[0], at[1], high],
            target: [at[0], at[1], high - 10.0],
            up: [0.0, 1.0, 0.0],
            lens: 2.0 * (ABOVE_SEES / high).atan(),
            shift: 0.0,
            see_through: 0.0,
            shakes,
            nearer: 0.0,
            as_above: 0.0,
            letters: 1.0,
            goes: [0.0; 2],
            past: [[at[0], at[1], 0.0]; 2],
            hides_car: false,
        };
        seen(&shot, shake, (1.0, 0.0))
    }

    /// Where the ground that is so far from `at`, in halves of the picture, shows in it.
    fn shows(seen: &Seen, at: [f32; 2], [x, y]: [f32; 2]) -> [f32; 2] {
        let on_ground = [at[0] + x * ABOVE_SEES, at[1] + y * ABOVE_SEES, 0.0];
        let [a, b, _, far] = seen.projection.apply(to_world(on_ground));
        [a / far, b / far]
    }

    /// The camera's flight begins and ends with the picture from above, looking straight down: the
    /// ground is to be where that has it, and not nowhere. That picture's place has the shake in it,
    /// which a 3D view adds by itself: as much, the same way, and never both.
    #[test]
    fn from_above_the_ground_is_where_the_picture_has_it() {
        let (at, shake) = ([40.0, -25.0], [6.0, -4.0]);
        let [x, y, _] = to_camera(Vec3::on_track(shake));
        let jolted = [at[0] + x, at[1] + y];
        let (own, added) = (down(jolted, 0.0, shake), down(at, 1.0, shake));
        for place in [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5], [-0.9, 0.9]] {
            for (from, seen, to) in [(jolted, &own, place), (at, &added, shows(&own, at, place))] {
                let [a, b] = shows(seen, from, place);
                let off = (a - to[0]).hypot(b - to[1]);
                assert!(off < 1e-3, "{place:?}: {a}, {b} and not {to:?}");
            }
        }
    }

    /// What the race is heard by: whatever way a camera looks, and from above whatever way the car does,
    /// the way it is turned has its own right on the picture's right side.
    #[test]
    fn the_way_it_is_turned_is_up_in_the_picture() {
        assert_eq!(down([40.0, -25.0], 0.0, [0.0; 2]).turned, 0.0);
        for degrees in [0.0f32, 35.0, 90.0, 179.0, -120.0] {
            let (sin, cos) = degrees.to_radians().sin_cos();
            let (ahead, right) = ([-sin, cos], [cos, sin]);
            let shot = Shot {
                eye: [-9.0 * ahead[0], -9.0 * ahead[1], 4.0],
                target: [0.0, 0.0, 1.0],
                up: [0.0, 0.0, 1.0],
                lens: 1.2,
                shift: 0.0,
                see_through: 0.0,
                shakes: 1.0,
                nearer: 0.0,
                as_above: 0.0,
                letters: 1.0,
                goes: [0.0; 2],
                past: [[0.0; 3]; 2],
                hides_car: false,
            };
            let seen = seen(&shot, [0.0; 2], (1.6, 0.0));
            assert!((seen.turned - degrees).abs() < 1e-3, "{}", seen.turned);
            let beside = to_world([right[0], right[1], 0.0]);
            let [x, _, _, far] = seen.projection.apply(beside);
            assert!(x / far > 0.05, "{degrees}: {x}");
        }
    }

    /// A mine before the car matters more than a car far off, and one behind the camera hides nothing. And
    /// as they drive past each other, none of the holes in the walls comes or goes at once.
    #[test]
    fn the_nearest_others_are_seen_through_walls_and_change_gently() {
        let mut seen = down([0.0, 0.0], 0.0, [0.0; 2]);
        (seen.eye, seen.to) = (Vec3::new(0.0, 3.0, 9.0), Vec3::new(0.0, 1.0, 0.0));
        (seen.car, seen.see_through) = (Vec3::default(), OWN_WAY);
        let at = |x: f32, z: f32| Vec3::new(x, 0.0, z);
        let cars = [at(0.0, -20.0), at(3.0, -22.0), at(-3.0, -24.0)].map(|at| (at, CAR_WAY));
        let mines = [at(0.0, -6.0), at(4.0, -8.0), at(0.0, 14.0)].map(|at| (at, MINE_WAY));
        let all = cars.into_iter().chain(mines);
        let found = nearest(all, &seen).map(|(at, _)| at.0[2]);
        assert_eq!(found, [-6.0, -8.0, -20.0, -22.0]);

        // One comes by from far behind the camera to far ahead, past five that stand there.
        let stand = [-4.0, -9.0, -12.0, -15.0, -21.0].map(|z| (at(2.0, z), CAR_WAY));
        let ways = |z: f32| {
            let all = stand.into_iter().chain([(at(-2.0, z), CAR_WAY)]);
            let near = nearest(all, &seen);
            let of = |which: Vec3| near.iter().filter(move |other| other.0 == which);
            let all = stand.map(|(at, _)| at).into_iter().chain([at(-2.0, z)]);
            all.map(|which| of(which).map(|other| other.1).sum())
                .collect()
        };
        let mut last: Vec<f32> = ways(20.0);
        for step in 1..=1200 {
            let now = ways(20.0 - step as f32 * 0.05);
            let most = now.iter().zip(&last).map(|(a, b)| (a - b).abs());
            assert!(most.fold(0.0, f32::max) < 0.25, "{step}: {last:?} {now:?}");
            last = now;
        }
    }

    /// A car at `at` of an empty track, both in the ground's pixels as all of the picture from above is, whose
    /// first column is `corner`'s and whose status bar takes `left` of them.
    fn world(at: [f64; 2], corner: [i32; 2], left: i32) -> World {
        World {
            track: std::sync::Arc::new(Track3d {
                number: 1,
                reversed: false,
                palette: [[0; 3]; 256],
                kinds: Vec::new(),
                size: [2048; 2],
                faces: Vec::new(),
                signs: Vec::new(),
                shadows: Vec::new(),
                road: Vec::new(),
            }),
            painting: Default::default(),
            ticks: 0.0,
            view: world::View {
                player: 0,
                corner,
                left,
                shake: [0.0; 2],
            },
            weather: world::Weather {
                sky: Default::default(),
                ticks: 0.0,
                flash: 0.0,
                water: None,
            },
            cars: vec![world::Car {
                kind: 0,
                at: at.map(|at| at / SCALE as f64),
                angle: 200.0,
                speed: 1.0,
                steering: 0.0,
                braking: false,
                damage: 0,
                wrecked: false,
                wrecked_at: None,
                lit: true,
                jet: false,
                spikes: false,
                shows: true,
                paint: [0; 3],
            }],
            ghost: None,
            people: Vec::new(),
            pickups: Vec::new(),
            mines: Vec::new(),
            births: Default::default(),
            words: Vec::new(),
            sways: false,
            signs: true,
            shadows: true,
            painted: Vec::new(),
        }
    }

    /// As a race has it, with the status bar and without, on screens of three shapes: the car is as high in
    /// what the bar leaves free as in the picture from above, and all that this shows there is in Tilted too.
    #[test]
    fn beside_the_status_bar_tilted_shows_what_is_there_from_above() {
        for (width, height) in [(4, 3), (16, 10), (21, 9)] {
            for bar in [0, 256] {
                let across = width as f32 / height as f32;
                // The rows are a fifth higher than the columns are wide.
                let columns = (ROWS as f32 * 1.2 * across).round() as i32;
                let (free, left) = (columns - bar, bar as f32 / columns as f32);
                let corner = [900, 700];
                let of_free = |x: f64, y: f64| {
                    let at = [x * f64::from(free), y * ROWS as f64];
                    [0, 1].map(|k| f64::from(corner[k]) + at[k])
                };
                for place in [
                    [0.5, 0.5],
                    [0.2, 0.2],
                    [0.8, 0.3],
                    [0.35, 0.85],
                    [0.7, 0.75],
                ] {
                    let world = world(of_free(place[0], place[1]), corner, bar);
                    let cameras = cameras(&world.track);
                    let seen = |view| {
                        let of = (&world, &cameras);
                        let seat = |_| [0.45, 1.4];
                        let shape = (across, left);
                        Follower::new(view)
                            .follow(of, (view, 0.016), seat, shape)
                            .expect("there is a car")
                    };
                    let (above, tilted) = (seen(View::Above), seen(View::Tilted));
                    let on = |seen: &Seen, x: f64, y: f64| {
                        let at = of_free(x, y).map(|at| at / SCALE as f64);
                        let [a, b, _, far] = seen.projection.apply(Vec3::on_track(at));
                        [a / far, b / far]
                    };
                    let told = format!("{width}:{height}, bar {bar}, {place:?}");
                    for (x, y) in [0.0, 0.25, 0.5, 0.75, 1.0]
                        .into_iter()
                        .flat_map(|x| [0.0, 0.5, 1.0].map(|y| (x, y)))
                    {
                        let [a, b] = on(&above, x, y);
                        let is = [x as f32 * 2.0 - 1.0, 1.0 - y as f32 * 2.0];
                        assert!((a - is[0]).abs() + (b - is[1]).abs() < 4e-3, "{told}");
                        let [a, b] = on(&tilted, x, y);
                        assert!(a.abs() < 1.004 && b.abs() < 1.004, "{told}: {a}, {b}");
                    }
                    let car = [&above, &tilted].map(|seen| on(seen, place[0], place[1]));
                    assert!((car[0][1] - car[1][1]).abs() < 2e-3, "{told}: {car:?}");
                    assert!((car[0][0] - car[1][0]).abs() < 0.07, "{told}: {car:?}");
                    assert_eq!(tilted.turned, 0.0);
                    // And what a power-up gave is written as large.
                    let row = written((&tilted, across * (1.0 - left)), world.cars[0].at);
                    assert!((row - 1.0).abs() < 1e-2, "{told}: {row}");
                }
            }
        }
    }

    /// How large a pixel of a message over this place of the track is on a screen `across` times as wide as high,
    /// in rows of the picture from above. It is as wide as high, and nowhere drawn out.
    fn written((seen, across): (&Seen, f32), at: [f64; 2]) -> f32 {
        let word = world::Word {
            text: b"$500".to_vec(),
            picture: Default::default(),
            at: at.map(|at| at as f32),
            risen: 0.0,
        };
        let size = [90.0, 30.0];
        let corners = flat::corners(&flat::Stands::word(&word), size, seen);
        let on = |corner: usize| {
            let of = &corners[corner * flat::FLOATS..];
            let [x, y, _, far] = seen.projection.apply(Vec3([of[0], of[1], of[2]]));
            [x / far * across, y / far].map(|at| at * ROWS as f32 / 2.0)
        };
        // Its upper left corner, its lower left and its lower right.
        let [a, b, c] = [0, 1, 2].map(on);
        let long = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let (high, wide) = (long(a, b) / size[1], long(b, c) / size[0]);
        assert!((wide / high - 1.0).abs() < 0.01, "{high}, {wide}");
        high
    }

    /// The next frame of a race: the car is at `at`, in metres, `ticks` ticks after its start.
    fn next(
        follower: &mut Follower,
        race: &mut World,
        view: View,
        (at, ticks): ([f64; 2], f64),
    ) -> Seen {
        race.cars[0].at = [at[0] * 6.75, at[1] * 6.75 / 1.2];
        race.ticks = ticks;
        let cameras = cameras(&race.track);
        let of = (&*race, &cameras);
        let seen = follower.follow(of, (view, 1.0 / 60.0), |_| [0.45, 1.4], (1.6, 0.0));
        seen.expect("there is a car")
    }

    const ALL: [View; 5] = [
        View::Above,
        View::Tilted,
        View::High,
        View::Chase,
        View::Bonnet,
    ];

    /// The rain leans by how the car goes. While the eye flies from one view to another it goes at a hundred
    /// metres a second, up and to the side, and turns round a car that stands: the streaks ran out from the
    /// picture's middle and lay down.
    #[test]
    fn the_rain_s_streaks_go_by_the_car_and_not_by_the_eye() {
        for speed in [0.0, 20.0] {
            for (from, to) in ALL.into_iter().flat_map(|a| ALL.map(|b| (a, b))) {
                let mut race = world([1000.0; 2], [600, 600], 0);
                let mut follower = Follower::new(from);
                for i in 0..120 {
                    let time = f64::from(i) / 60.0;
                    let place = [40.0 + speed * time, 40.0];
                    let view = if i < 40 { from } else { to };
                    race.cars[0].angle = 270.0;
                    race.cars[0].speed = (speed * TICK * 6.75) as f32;
                    let seen = next(&mut follower, &mut race, view, (place, time / TICK));
                    let off = (seen.goes - Vec3::new(speed as f32, 0.0, 0.0)).length();
                    // That is known some tenths after the first frame.
                    assert!(i < 35 || off < 0.8, "{from:?} {to:?} {i}: {off}");
                }
            }
        }
    }

    /// Back on the grid for another try: the car has not driven there, neither from far off nor from a few
    /// metres beside it, and the rain does not fall towards it.
    #[test]
    fn a_car_put_back_has_no_way_there() {
        for view in ALL {
            for from in [90.0, 43.0] {
                for later in [true, false] {
                    let mut race = world([1000.0; 2], [600, 600], 0);
                    race.cars[0].speed = 0.0;
                    let mut follower = Follower::new(view);
                    for i in 0..30 {
                        next(
                            &mut follower,
                            &mut race,
                            view,
                            ([from, 40.0], f64::from(i) * 1.2),
                        );
                    }
                    // A practice's clock begins anew with it, or goes on.
                    let start = if later { 36.0 } else { 0.0 };
                    for i in 0..30 {
                        let ticks = start + f64::from(i) * 1.2;
                        // Between two ticks it still has some of its speed.
                        race.cars[0].speed = if i == 0 { 2.5 } else { 0.0 };
                        let seen = next(&mut follower, &mut race, view, ([40.0, 40.0], ticks));
                        let fast = seen.goes.length();
                        assert!(fast < 3.0, "{view:?}, {from}, frame {i}: {fast}");
                    }
                }
            }
        }
    }

    /// What a power-up gave is there to be read while the view changes: it goes from the size it has in one to
    /// that in the other, and is never larger or smaller than both.
    #[test]
    fn a_message_goes_evenly_from_one_size_to_the_other() {
        for (from, to) in ALL.into_iter().flat_map(|a| ALL.map(|b| (a, b))) {
            let mut race = world([1000.0; 2], [600, 600], 0);
            race.cars[0].angle = 0.0;
            let mut follower = Follower::new(from);
            let sizes: Vec<f32> = (0..160)
                .map(|i| {
                    let view = if i < 20 { from } else { to };
                    let of = ([40.0, 40.0], f64::from(i) * 1.2);
                    let seen = next(&mut follower, &mut race, view, of);
                    // Before the car, where it is to be seen from in it too.
                    let [x, y] = race.cars[0].at;
                    written((&seen, 1.6), [x, y - 12.0 * 6.75 / 1.2])
                })
                .collect();
            let (first, last) = (sizes[0], sizes[159]);
            let way = (last - first).signum();
            for (i, pair) in sizes.windows(2).enumerate() {
                let step = (pair[1] - pair[0]) * way;
                assert!(step > -1e-3, "{from:?} {to:?} {i}: {pair:?}");
                assert!(step < 0.06, "{from:?} {to:?} {i}: {pair:?}");
            }
            if from == View::Above {
                assert!((first - 1.0).abs() < 1e-3, "{first}");
            }
        }
    }

    /// What is left out must not be missed: a car half in at the picture's side is still drawn, and one
    /// behind the camera is not.
    #[test]
    fn only_what_cannot_be_seen_is_left_out() {
        let (eye, to) = (Vec3::new(0.0, 15.0, 13.0), Vec3::new(0.0, 0.0, -5.0));
        let projection = Mat4::project([1.6, 2.5], NEAR, FAR) * Mat4::look(eye, to, Vec3::UP);
        let seen = Seen {
            projection,
            eye,
            to,
            up: Vec3::UP,
            car: Vec3::default(),
            before: Vec3::default(),
            see_through: 0.0,
            others: Default::default(),
            hides_car: false,
            turned: 0.0,
            nearer: 0.0,
            as_above: 0.0,
            half: 0.4,
            letters: 1.0,
            goes: Vec3::default(),
        };
        let within = |at: Vec3| {
            let [x, y, _, away] = seen.projection.apply(at);
            away > 0.0 && x.abs() <= away && y.abs() <= away
        };
        let mut left_out = 0;
        for at in (0..60 * 60).map(|at| [at % 60, at / 60].map(|at| at as f32 * 3.0 - 90.0)) {
            let at = Vec3::new(at[0], 0.0, at[1]);
            let shows = seen.shows(at, 3.0);
            left_out += usize::from(!shows);
            for off in [[3.0, 0.0], [-3.0, 0.0], [0.0, 3.0], [0.0, -3.0]] {
                assert!(
                    shows || !within(at + Vec3::new(off[0], 0.0, off[1])),
                    "{at:?}"
                );
            }
        }
        assert!(left_out > 1200, "{left_out}");
        assert!(!seen.shows(Vec3::new(0.0, 0.0, 40.0), 3.0));
    }
}
