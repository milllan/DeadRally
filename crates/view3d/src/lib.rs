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
mod kit;
mod looks;
mod maths;
mod model;
mod panes;
mod people;
mod place;
mod plain;
mod screen;
mod sharp;
mod signs;
mod simple;
mod sway;
mod target;
mod things;
mod together;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use deadrally_core::world::{Picture, Small, Track3d, World};
use wgpu::{RenderPass, Texture, TextureFormat};

use self::air::Air;
use self::camera::Follower;
use self::chip::Chip;
use self::course::{Coming, Course};
use self::effects::Earth;
use self::frame::Frame;
use self::ground::Metres;
use self::kit::{Kit, Packing};
use self::looks::{Shown, TrackLooks};
use self::maths::Vec3;
use self::screen::Sheets;
use self::sway::Sway;
use self::target::Target;

pub use self::camera::View;
pub use self::chip::Adapters;
pub use self::error::Error;
pub use self::ground::Tiles;
pub use self::screen::{Lay, Screen, Sheet};
pub use self::target::Pixels;
pub use wgpu::rwh;

/// How long a frame that still shows something else may give to the track's ground, some of whose tiles go to
/// the chip with each.
const SPARE: Duration = Duration::from_millis(3);
/// So many of them before it is looked at the clock again.
const TILES: usize = 16;
/// No car goes faster, nor the camera with it, in metres a second.
const FASTEST: f32 = 150.0;

pub struct View3d {
    chip: Chip,
    blank: Texture,
    /// What it draws with, which is being got together at first.
    packing: Option<Packing>,
    kit: Option<Box<Kit>>,
    /// Whether the race has what it takes besides its track: its cars, and something of its size to draw on.
    has_rest: bool,
    /// The race's track, which is being made at first, and the looks of the last one.
    coming: Option<Coming>,
    course: Option<Course>,
    known: Option<Arc<TrackLooks>>,
    camera: Follower,
    sway: Sway,
    /// Where the camera was in the last frame, and how far that was turned.
    was: Option<Vec3>,
    turned: f32,
    target: Option<Target>,
    /// Of the chip's own screen, if that is where its frames go.
    sheets: Option<Sheets>,
    coming_target: Option<Receiver<Result<Target, Error>>>,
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
    /// Whether it is to come back into memory ([`View3d::read`]), and not only to be laid on the chip's own
    /// screen ([`View3d::sheet`]).
    pub goes_back: bool,
}

impl View3d {
    /// Finds a chip, which takes some hundredths of a second, and begins to get everything ready on it: that
    /// and the tracks of races ([`View3d::take_ground`]) go on at the same time. The player's own models are
    /// the `.glb` files in the folder `models`.
    ///
    /// # Errors
    ///
    /// If there is none that will do, or it fails.
    pub fn new(adapters: Adapters, models: Option<PathBuf>) -> Result<View3d, Error> {
        Chip::find(adapters).map(|chip| View3d::on(chip, models, None))
    }

    /// The same on a `chip` that is there, which has a screen of its own if that has given its `sheets`.
    fn on(chip: Chip, models: Option<PathBuf>, sheets: Option<Sheets>) -> View3d {
        let blank = chip.texture([1, 1], (1, TextureFormat::Rgba8Unorm));
        chip.put((&blank, 0), (&[[255; 4]], 1));
        View3d {
            packing: Some(Packing::new(&chip, models)),
            kit: None,
            has_rest: false,
            blank,
            coming: None,
            course: None,
            known: None,
            camera: Follower::new(View::Tilted),
            sway: Sway::default(),
            was: None,
            turned: 0.0,
            target: None,
            sheets,
            coming_target: None,
            stand: None,
            chip,
        }
    }

    /// What the chip is called.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.chip.name
    }

    /// Gets ready what a race takes besides its track: its cars, by their numbers, and something to draw
    /// frames of this size on. To be called with each frame from when it is known who races.
    ///
    /// # Errors
    ///
    /// If the chip fails.
    pub fn take_cars(&mut self, cars: &[usize], size: [u32; 2]) -> Result<(), Error> {
        if let Some(packing) = &self.packing
            && let Some(kit) = packing.done()?
        {
            (self.packing, self.kit) = (None, Some(Box::new(kit)));
        }
        let Some(kit) = &mut self.kit else {
            return Ok(());
        };
        match self.coming_target.as_ref().map(Receiver::try_recv) {
            Some(Ok(target)) => (self.coming_target, self.target) = (None, Some(target?)),
            Some(Err(TryRecvError::Disconnected)) => {
                return Err(Error::Failed("there is nothing to draw on".to_owned()));
            }
            None | Some(Err(TryRecvError::Empty)) => {}
        }
        let fits = self.target.as_ref().is_some_and(|known| known.size == size);
        if !fits && self.coming_target.is_none() {
            let (tell, told) = channel();
            let (chip, gather) = (self.chip.clone(), kit.gather.clone());
            let sheets = self.sheets.clone();
            std::thread::spawn(move || {
                // Nobody listens once the game has ended.
                let _ = tell.send(Target::used(&chip, (&gather, sheets.as_ref()), size));
            });
            self.coming_target = Some(told);
        }
        // A frame would make one for itself else, while that thread makes the same.
        self.has_rest = kit.cars.fetch(&self.chip, &mut kit.bodies, cars)? && fits;
        Ok(())
    }

    /// Takes over the `track` of a race and some of its ground, while something else still shows; best
    /// called with each frame. Whether all of it is there, and the cars and what else there is to draw with
    /// too.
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
        let start = Instant::now();
        let mut any = false;
        while start.elapsed() < SPARE && course.ground.take(chip, tiles, TILES) {
            any = true;
        }
        if any {
            chip.hand_over()?;
        }
        let made = course.make(chip)?;
        let looks = course.looks().cloned();
        if looks.is_some() {
            self.known = looks;
        }
        Ok(made && self.has_rest)
    }

    /// Whether all of that is there for the race on this `track`.
    #[must_use]
    pub fn has(&self, track: &Arc<Track3d>) -> bool {
        let of_track = self.course.as_ref().is_some_and(|course| {
            let whole = course.ground.is_whole() && course.looks().is_some();
            whole && Arc::ptr_eq(&course.ground.track, track)
        });
        of_track && self.has_rest
    }

    /// The things of this race, which get made if they are another's; none until they are.
    fn course(&mut self, track: &Arc<Track3d>) -> Result<Option<(&Chip, &mut Course)>, Error> {
        let here = self.course.as_ref().map(|course| &course.ground.track);
        let of = self.coming.as_ref().map(|coming| &coming.track).or(here);
        if !of.is_some_and(|of| Arc::ptr_eq(of, track)) {
            (self.course, self.has_rest) = (None, false);
            if let Some(kit) = &mut self.kit {
                kit.forget();
            }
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
        self.course(&world.track)?;
        let (Some(course), Some(kit)) = (&mut self.course, &mut self.kit) else {
            return Err(Error::Failed("the track is not there".to_owned()));
        };
        let (chip, kit) = (&self.chip, &mut **kit);
        let mut commands = chip.device.create_command_encoder(&Default::default());
        let how = (shape.view, shape.elapsed);
        let seat = |kind| kit.cars.seat(kind);
        let of = (world, &*course.cameras);
        let Some(mut seen) = self.camera.follow(of, how, seat, (across, left)) else {
            // A race with nobody in it is not begun yet.
            return Err(Error::Failed("there is no car to look at".to_owned()));
        };
        if let Some(over) = self.sway.over(world, shape.elapsed, across) {
            seen.projection = over * seen.projection;
        }
        self.turned = seen.turned;
        self.stand = Some(Stand {
            eye: seen.eye.0,
            to: seen.to.0,
            projection: seen.projection.0,
            in_car: seen.hides_car,
            see_through: seen.see_through,
        });
        let on_chip = (chip, &mut commands);
        course.ground.take_frame(on_chip, tiles, (world, &seen));
        kit.cars.sharpen(chip, &mut kit.bodies, world);
        kit.bodies.begin(seen.eye);
        let mut stands = Vec::new();
        let mut shadows = kit.cars.take(&mut kit.bodies, (world, &seen));
        shadows.extend(
            kit.things
                .take(&mut kit.bodies, (world, &seen), &mut stands),
        );
        kit.bodies.send(chip);
        kit.flats.take(
            (chip, &self.blank),
            &shadows,
            (stands, seen.eye),
            (world, picture),
        );
        let target = self.target.take().filter(|known| known.size == shape.size);
        let target = target.unwrap_or_else(|| {
            let way = (&kit.gather, self.sheets.as_ref());
            Target::new(chip, way, shape.size)
        });
        let target = self.target.insert(target);
        let track = course.looks().cloned();
        let group = course
            .group((chip, &kit.shared), world.weather.water.as_ref())
            .cloned();
        let (Some(track), Some(group)) = (track, group) else {
            return Err(Error::Failed("the track is not ready".to_owned()));
        };
        let number = world.track.number;
        let air = Air::of(&world.track, track.land, &world.weather);
        let was = self.was.replace(seen.eye).unwrap_or(seen.eye);
        let goes = (seen.eye - was) * (1.0 / shape.elapsed.max(0.001));
        kit.shared.write(
            chip,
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
                share: course.ground.share(),
                air: &air,
                pictures: world.signs,
                ticks: world.weather.ticks,
            },
        );
        let ground = &course.ground;
        let new = || Earth::new(&world.track, ground.means());
        let earth = *course.earth.get_or_insert_with(new);
        kit.effects.take(
            (chip, &kit.lamps, &kit.shared),
            &mut commands,
            (world, ground, earth),
            (&seen, &air, &kit.cars.bodies(&kit.bodies, world)),
        );
        let kit = &*kit;
        let left = (left * width as f32) as u32;
        let shown = Shown::new(&track, &seen);
        let shapes = |pass: &mut RenderPass| {
            pass.set_bind_group(0, &group, &[]);
            kit.looks.draw_shapes(pass, &track, &shown);
        };
        target.draw(
            (chip, &kit.gather),
            commands,
            (air.far, left, shape.goes_back),
            shapes,
            |pass| {
                pass.set_bind_group(0, &group, &[]);
                kit.bodies.draw(pass);
                kit.looks.draw_colours(pass, &track, &shown);
                if world.signs {
                    course.signs.draw(pass, &kit.signs, signs::Part::InPits);
                }
                kit.looks.draw_ground(pass, &track, &shown);
                if world.signs {
                    course.signs.draw(pass, &kit.embers, signs::Part::Embers);
                }
                pass.set_pipeline(&kit.flat);
                course.signs.bind(pass);
                kit.flats.draw(pass);
                if world.signs {
                    course.signs.draw(pass, &kit.signs, signs::Part::Above);
                }
                kit.looks.draw_lamps(pass, &track, &air);
                kit.effects.draw(pass);
                kit.looks.draw_rain(pass, &air);
                pass.set_pipeline(&kit.flat);
                kit.flats.draw_written(pass);
            },
        );
        course.ground.take_next(chip, tiles, world);
        chip.sound()
    }

    /// Whether the camera is on its way to another view: it moves then also while the race stands.
    #[must_use]
    pub fn is_changing(&self) -> bool {
        self.camera.is_changing()
    }

    /// How far the last frame is turned, in degrees as a car's angle: that way is up in it.
    #[must_use]
    pub fn turned(&self) -> f32 {
        self.turned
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
        if let (Some(kit), Some(other)) = (&mut self.kit, &other.kit) {
            kit.cars.roll_as(&other.cars);
            kit.effects.go_on_as(&other.effects);
        }
    }

    /// Takes over all of the race's track anew, and with `looks` makes those anew too, for the same tools.
    pub fn forget_race(&mut self, looks: bool) {
        (self.coming, self.course) = (None, None);
        if looks {
            self.known = None;
        }
    }

    /// Whether the last frame was without something the race has left on the ground: while the race stands
    /// another one has to be drawn for it.
    #[must_use]
    pub fn is_behind(&self) -> bool {
        let course = self.course.as_ref();
        course.is_some_and(|course| course.ground.is_behind())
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

    /// The picture drawn last as it lies on the chip, for the screen this view was made by
    /// ([`Screen::view3d`]).
    #[must_use]
    pub fn sheet(&self) -> Option<&Sheet> {
        self.target.as_ref().and_then(Target::sheet)
    }

    /// How long the last [`View3d::read`] waited for the chip.
    #[must_use]
    pub fn waited(&self) -> Duration {
        self.target
            .as_ref()
            .map_or(Duration::ZERO, |target| target.waited)
    }
}
