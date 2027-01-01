//! Draws a DeadRally race in 3D (docs/design/2026-12-31-3d-view-design.md): from what the core gives
//! of a moment ([`deadrally_core::world`]) a picture as large as asked for, made on the graphics chip
//! off the screen and read back, so that a frontend shows it as any other frame. The camera is here
//! too. Everything can fail, as chips do, and then says so: the race goes on in the picture from
//! above.
#![forbid(unsafe_code)]

mod air;
mod bodies;
mod bonnet;
mod camera;
mod cars;
mod chip;
mod coarser;
mod colours;
mod course;
mod effects;
mod error;
mod flat;
mod frame;
mod gather;
mod ground;
mod looks;
mod maths;
mod model;
mod people;
mod place;
mod sharp;
mod signs;
mod simple;
mod sway;
mod target;
mod things;
mod together;

use std::sync::Arc;
use std::time::Duration;

use deadrally_core::world::{Picture, Small, Track3d, World};
use wgpu::{RenderPass, RenderPipeline, Texture, TextureFormat};

use self::air::Air;
use self::bodies::Bodies;
use self::camera::Follower;
use self::cars::Cars;
use self::chip::Chip;
use self::course::{Coming, Course};
use self::effects::{Earth, Effects, Lamps};
use self::flat::Flats;
use self::frame::{Frame, Shared};
use self::gather::Gather;
use self::ground::Metres;
use self::looks::{Looks, Shown, TrackLooks};
use self::maths::Vec3;
use self::sway::Sway;
use self::target::Target;
use self::things::Things;

pub use self::camera::View;
pub use self::chip::Adapters;
pub use self::error::Error;
pub use self::ground::Tiles;
pub use self::model::{FILES, Models};
pub use self::target::Pixels;

/// How many tiles of the ground go to the chip with a frame that still shows something else: each takes
/// some 20 microseconds.
const TILES: usize = 32;
/// No car goes faster, nor the camera with it, in metres a second.
const FASTEST: f32 = 150.0;

pub struct View3d {
    chip: Chip,
    pipelines: Pipelines,
    shared: Shared,
    blank: Texture,
    bodies: Bodies,
    cars: Cars,
    things: Things,
    lamps: Lamps,
    effects: Effects,
    sway: Sway,
    flats: Flats,
    looks: Looks,
    /// The race's track, which is being made at first, and the looks of the last one.
    coming: Option<Coming>,
    course: Option<Course>,
    known: Option<Arc<TrackLooks>>,
    camera: Follower,
    /// Where the camera was in the last frame.
    was: Option<Vec3>,
    gather: Gather,
    target: Option<Target>,
    stand: Option<Stand>,
}

/// Where the camera was in the frame drawn last, for tools that look for faults in it. In metres, x and z
/// as on the track's picture and y up from the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub eye: [f32; 3],
    /// What it looked at.
    pub to: [f32; 3],
    /// From there to the picture, column by column.
    pub projection: [[f32; 4]; 4],
    /// Whether the eye was in the player's car, of which there is only the bonnet then.
    pub in_car: bool,
    /// What stood within so many metres of the line from the eye to the player's car was seen through.
    pub see_through: f32,
}

struct Pipelines {
    flat: RenderPipeline,
    signs: RenderPipeline,
}

/// How a frame is to be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Its columns and rows, which are as wide as high.
    pub size: [u32; 2],
    /// How much of its width, from 0 to 1, the status bar hides at its left: nothing is drawn there,
    /// and the view's middle is that of the rest.
    pub left: f32,
    /// The seconds since the last one.
    pub elapsed: f32,
    /// From where the race is seen.
    pub view: View,
}

impl View3d {
    /// Finds a chip and gets everything ready on it, which takes some tenths of a second.
    ///
    /// # Errors
    ///
    /// If there is none that will do, or it fails.
    pub fn new(adapters: Adapters, models: &Models) -> Result<View3d, Error> {
        let chip = Chip::find(adapters)?;
        let blank = chip.texture([1, 1], (1, TextureFormat::Rgba8Unorm));
        chip.put((&blank, 0), (0, 0), (&[[255; 4]], 1));
        let mut bodies = Bodies::new(&chip);
        // Both take long.
        let (grain, cars, things) = std::thread::scope(|scope| {
            let grain = scope.spawn(|| looks::grain(&chip));
            let cars = Cars::new(&chip, &mut bodies, models);
            let things = Things::new(&chip, &mut bodies, models);
            (grain.join(), cars, things)
        });
        let grain = grain.map_err(|_| Error::Failed("there is no grain".to_owned()))?;
        let view = View3d {
            pipelines: Pipelines {
                flat: flat::pipeline(&chip),
                signs: signs::pipeline(&chip),
            },
            cars,
            things,
            bodies,
            effects: Effects::new(&chip),
            lamps: Lamps::new(&chip),
            sway: Sway::default(),
            flats: Flats::new(&chip),
            shared: Shared::new(&chip, &grain),
            looks: Looks::new(&chip),
            blank,
            coming: None,
            course: None,
            known: None,
            camera: Follower::new(View::Tilted),
            was: None,
            gather: Gather::new(&chip),
            target: None,
            stand: None,
            chip,
        };
        view.chip.settle()?;
        Ok(view)
    }

    /// What the chip is called.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.chip.name
    }

    /// Takes over the `track` of a race and some of its ground, while something else still shows; best
    /// called with each frame. Whether all of it is there, so that it can be drawn.
    ///
    /// # Errors
    ///
    /// If the chip fails.
    pub fn take_ground(&mut self, track: &Arc<Track3d>, tiles: &dyn Tiles) -> Result<bool, Error> {
        if self.has(track) {
            return Ok(true);
        }
        let Some((chip, course)) = self.course(track)? else {
            return Ok(false);
        };
        if !course.ground.is_whole() {
            course.ground.take(chip, tiles, TILES);
        }
        let made = course.make(chip)?;
        let looks = course.looks().cloned();
        if looks.is_some() {
            self.known = looks;
        }
        self.chip.hand_over()?;
        Ok(made)
    }

    /// Whether all of that is there for the race on this `track`.
    #[must_use]
    pub fn has(&self, track: &Arc<Track3d>) -> bool {
        self.course.as_ref().is_some_and(|course| {
            let whole = course.ground.is_whole() && course.looks().is_some();
            whole && Arc::ptr_eq(&course.ground.track, track)
        })
    }

    /// The things of this race, which get made if they are another's; none until they are.
    fn course(&mut self, track: &Arc<Track3d>) -> Result<Option<(&Chip, &mut Course)>, Error> {
        let here = self.course.as_ref().map(|course| &course.ground.track);
        let of = self.coming.as_ref().map(|coming| &coming.track).or(here);
        if !of.is_some_and(|of| Arc::ptr_eq(of, track)) {
            self.course = None;
            self.flats.forget();
            self.effects.forget();
            self.sway = Sway::default();
            self.camera = Follower::new(View::Tilted);
            self.was = None;
            let known = self.known.as_ref();
            self.coming = Some(Coming::new(&self.chip, track, &self.blank, known));
        }
        if let Some(coming) = &self.coming
            && let Some(course) = coming.made()?
        {
            (self.coming, self.course) = (None, Some(course));
        }
        let chip = &self.chip;
        Ok(self.course.as_mut().map(|course| (chip, course)))
    }

    /// Has the chip draw `world`, whose ground is `tiles`, in this `shape`; `picture` gives the race's
    /// small pictures. The chip is at work on it as this returns: [`View3d::read`] waits for it.
    ///
    /// # Errors
    ///
    /// If the chip fails.
    pub fn draw(
        &mut self,
        world: &World,
        tiles: &dyn Tiles,
        picture: &dyn Fn(Small) -> Option<Picture>,
        shape: Shape,
    ) -> Result<(), Error> {
        let [width, height] = shape.size;
        let across = width as f32 / height.max(1) as f32;
        let left = shape.left.clamp(0.0, 0.9);
        let Some((chip, course)) = self.course(&world.track)? else {
            return Err(Error::Failed("the track is not there".to_owned()));
        };
        let mut commands = chip.device.create_command_encoder(&Default::default());
        let on_chip = (chip, &mut commands);
        course.ground.take_frame(on_chip, tiles, world);
        let cameras = Arc::clone(&course.cameras);
        let how = (shape.view, shape.elapsed);
        let seat = |kind| self.cars.seat(kind);
        let of = (world, &*cameras);
        let Some(mut seen) = self.camera.follow(of, how, seat, (across, left)) else {
            // A race with nobody in it is not begun yet.
            return Err(Error::Failed("there is no car to look at".to_owned()));
        };
        if let Some(over) = self.sway.over(world, shape.elapsed, across) {
            seen.projection = over * seen.projection;
        }
        self.stand = Some(Stand {
            eye: seen.eye.0,
            to: seen.to.0,
            projection: seen.projection.0,
            in_car: seen.hides_car,
            see_through: seen.see_through,
        });
        self.cars.sharpen(&self.chip, &mut self.bodies, world);
        self.bodies.begin(seen.eye);
        let mut stands = Vec::new();
        let mut shadows = self.cars.take(&mut self.bodies, (world, &seen));
        shadows.extend(
            self.things
                .take(&mut self.bodies, (world, &seen), &mut stands),
        );
        self.bodies.send(&self.chip);
        self.flats.take(
            (&self.chip, &self.blank),
            &shadows,
            (stands, seen.eye),
            (world, picture),
        );
        if self
            .target
            .as_ref()
            .is_none_or(|target| target.size != shape.size)
        {
            self.target = Some(Target::new(&self.chip, &self.gather, shape.size));
        }
        let (Some(target), Some(course)) = (&mut self.target, &mut self.course) else {
            return Err(Error::Failed("there is nothing to draw on".to_owned()));
        };
        let looks = course.looks().cloned();
        let group = course
            .group((&self.chip, &self.shared), world.weather.water.as_ref())
            .cloned();
        let (Some(track), Some(group)) = (looks, group) else {
            return Err(Error::Failed("the track is not ready".to_owned()));
        };
        let number = world.track.number;
        let air = Air::of(&world.track, track.land, &world.weather);
        let was = self.was.replace(seen.eye).unwrap_or(seen.eye);
        let goes = (seen.eye - was) * (1.0 / shape.elapsed.max(0.001));
        self.shared.write(
            &self.chip,
            &Frame {
                seen: &seen,
                width: width as f32 * (1.0 - left),
                // One that is put elsewhere does not go there.
                goes: if goes.length() < FASTEST {
                    goes
                } else {
                    Vec3::default()
                },
                track: (number, world.track.metres(), track.land),
                air: &air,
                pictures: world.signs,
                ticks: world.weather.ticks,
            },
        );
        let (pipelines, looks) = (&self.pipelines, &self.looks);
        let ground = &course.ground;
        let new = || Earth::new(&world.track, ground.means());
        let earth = *course.earth.get_or_insert_with(new);
        self.effects.take(
            (&self.chip, &self.lamps, &self.shared),
            &mut commands,
            (world, ground, earth),
            (&seen, &air, &self.cars.bodies(&self.bodies, world)),
        );
        let (bodies, flats, effects) = (&self.bodies, &self.flats, &self.effects);
        let left = (left * width as f32) as u32;
        let with = (&self.chip, &self.gather);
        let shown = Shown::new(&track, &seen);
        let shapes = |pass: &mut RenderPass| {
            pass.set_bind_group(0, &group, &[]);
            looks.draw_shapes(pass, &track, &shown);
        };
        target.draw(with, commands, (air.far, left), shapes, |pass| {
            pass.set_bind_group(0, &group, &[]);
            bodies.draw(pass);
            looks.draw(pass, &track, &shown);
            pass.set_pipeline(&pipelines.flat);
            course.signs.bind(pass);
            flats.draw(pass);
            if world.signs {
                pass.set_pipeline(&pipelines.signs);
                course.signs.draw(pass);
            }
            looks.draw_lamps(pass, &track, &air);
            effects.draw(pass);
            looks.draw_rain(pass, &air);
            pass.set_pipeline(&pipelines.flat);
            flats.draw_written(pass);
        });
        self.chip.sound()
    }

    /// Whether the camera is on its way to another view: it moves then also while the race stands.
    #[must_use]
    pub fn is_changing(&self) -> bool {
        self.camera.is_changing()
    }

    /// Where the camera was in the frame drawn last.
    #[must_use]
    pub fn stand(&self) -> Option<Stand> {
        self.stand
    }

    /// Sees the next frame as `other` would, which has had the whole race while this one may have had none
    /// of it: for tools that draw a moment twice, the second time with nothing kept from the frames before.
    pub fn see_as(&mut self, other: &View3d) {
        self.camera = other.camera.clone();
        self.sway = other.sway;
        self.was = other.was;
        self.cars.roll_as(&other.cars);
        self.effects.go_on_as(&other.effects);
    }

    /// Takes over all of the race's track anew, and with `looks` makes those anew too, for the same tools.
    pub fn forget_race(&mut self, looks: bool) {
        (self.coming, self.course) = (None, None);
        if looks {
            self.known = None;
        }
    }

    /// Waits for the picture drawn last and gives it to `take`.
    ///
    /// # Errors
    ///
    /// If the chip has failed, or nothing was drawn.
    pub fn read<T>(&mut self, take: impl FnOnce(Pixels) -> T) -> Result<T, Error> {
        let Some(target) = &mut self.target else {
            return Err(Error::Failed("nothing was drawn".to_owned()));
        };
        target.read(&self.chip, take)
    }

    /// How long the last [`View3d::read`] waited for the chip.
    #[must_use]
    pub fn waited(&self) -> Duration {
        self.target
            .as_ref()
            .map_or(Duration::ZERO, |target| target.waited)
    }
}
