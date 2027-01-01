//! Draws a DeadRally race in 3D (docs/design/2026-12-31-3d-view-design.md): from what the core gives
//! of a moment ([`deadrally_core::world`]) a picture as large as asked for, made on the graphics chip
//! off the screen and read back, so that a frontend shows it as any other frame. The camera is here
//! too. Everything can fail, as chips do, and then says so: the race goes on in the picture from
//! above.
#![forbid(unsafe_code)]

mod bonnet;
mod camera;
mod cars;
mod chip;
mod colours;
mod error;
mod flat;
mod ground;
mod maths;
mod model;
mod scene;
mod simple;
mod target;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use deadrally_core::world::{Picture, Small, Track3d, World};
use wgpu::{BindGroup, BindGroupDescriptor, BindGroupEntry, Buffer, BufferUsages, RenderPipeline};
use wgpu::{Texture, TextureFormat};

use self::camera::{Cameras, Follower, Seen};
use self::cars::Cars;
use self::chip::{Chip, bytes};
use self::flat::Flats;
use self::ground::{GroundTexture, Metres};
use self::maths::Vec3;
use self::scene::Scene;
use self::target::Target;

pub use self::camera::View;
pub use self::chip::Adapters;
pub use self::error::Error;
pub use self::ground::Tiles;
pub use self::model::{FILES, Models};
pub use self::target::Pixels;

/// How many tiles of the ground go to the chip with a frame: each takes some 20 microseconds.
const TILES: usize = 32;
/// The way to the light: from up and to the left, as the original has it on its buildings.
const SUN: Vec3 = Vec3([-0.46, 0.74, -0.49]);
/// The numbers of a frame that the shaders get.
const FRAME: usize = 16 + 7 * 4;

/// A race's things on the chip.
struct Place {
    ground: GroundTexture,
    scene: Scene,
    /// Worked out on a thread of its own: that takes a few frames' time.
    cameras: Arc<OnceLock<Cameras>>,
}

pub struct View3d {
    chip: Chip,
    pipelines: Pipelines,
    frame: Buffer,
    of_frame: BindGroup,
    blank: Texture,
    cars: Cars,
    flats: Flats,
    place: Option<Place>,
    camera: Follower,
    target: Option<Target>,
}

struct Pipelines {
    ground: RenderPipeline,
    scene: RenderPipeline,
    cars: RenderPipeline,
    flat: RenderPipeline,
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
        let frame = chip.buffer(FRAME as u64 * 4, BufferUsages::UNIFORM);
        let of_frame = chip.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &chip.of_frame,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        let blank = chip.texture([1, 1], (1, TextureFormat::Rgba8Unorm));
        chip.put((&blank, 0), (0, 0), (&[[255; 4]], 1));
        let view = View3d {
            pipelines: Pipelines {
                ground: ground::pipeline(&chip),
                scene: scene::pipeline(&chip),
                cars: cars::pipeline(&chip),
                flat: flat::pipeline(&chip),
            },
            cars: Cars::new(&chip, models),
            flats: Flats::new(&chip),
            frame,
            of_frame,
            blank,
            place: None,
            camera: Follower::new(View::Tilted),
            target: None,
            chip,
        };
        view.chip.sound()?;
        Ok(view)
    }

    /// What the chip is called.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.chip.name
    }

    /// Takes over the `track` of a race and some of its ground, while something else still shows; best
    /// called with each frame. Whether all of it is there, and the cameras, so that it can be drawn.
    ///
    /// # Errors
    ///
    /// If the chip fails.
    pub fn take_ground(&mut self, track: &Arc<Track3d>, tiles: &dyn Tiles) -> Result<bool, Error> {
        let place = self.place(track);
        let cameras = Arc::clone(&place.cameras);
        if place.ground.is_whole() {
            return Ok(cameras.get().is_some());
        }
        let whole = {
            let (chip, place) = self.parts(track);
            place.ground.take(chip, tiles, Vec3::default(), TILES)
        };
        self.chip.sound()?;
        Ok(whole && cameras.get().is_some())
    }

    /// The things of this race, made if they are another's.
    fn place(&mut self, track: &Arc<Track3d>) -> &mut Place {
        let same = |place: &Place| Arc::ptr_eq(&place.ground.track, track);
        if !self.place.as_ref().is_some_and(same) {
            self.place = None;
            self.flats.forget();
            self.camera = Follower::new(View::Tilted);
        }
        self.place.get_or_insert_with(|| {
            let cameras = Arc::new(OnceLock::new());
            let (made, of) = (Arc::clone(&cameras), Arc::clone(track));
            std::thread::spawn(move || {
                made.get_or_init(|| camera::cameras(&of));
            });
            Place {
                ground: GroundTexture::new(&self.chip, track, &self.blank),
                scene: Scene::new(&self.chip, track, &self.blank),
                cameras,
            }
        })
    }

    fn parts(&mut self, track: &Arc<Track3d>) -> (&Chip, &mut Place) {
        self.place(track);
        let place = self.place.as_mut().expect("just made");
        (&self.chip, place)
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
        let (chip, place) = self.parts(&world.track);
        place.ground.take_frame(chip, tiles, world, TILES);
        let Some(place) = &self.place else {
            return Err(Error::Failed("there is no track".to_owned()));
        };
        let how = (shape.view, shape.elapsed);
        let seat = |kind| self.cars.seat(kind);
        let cameras = place.cameras.get_or_init(|| camera::cameras(&world.track));
        let of = (world, cameras);
        let Some(seen) = self.camera.follow(of, how, seat, (across, left)) else {
            // A race with nobody in it is not begun yet.
            return Err(Error::Failed("there is no car to look at".to_owned()));
        };
        let shadows = self.cars.take(&self.chip, world, seen.bonnet());
        let people = (world.people.as_slice(), seen.eye);
        self.flats
            .take((&self.chip, &self.blank), &shadows, people, picture);
        let numbers = self.numbers(&seen, &world.track);
        self.chip
            .queue
            .write_buffer(&self.frame, 0, &bytes(&numbers));

        if self
            .target
            .as_ref()
            .is_none_or(|target| target.size != shape.size)
        {
            self.target = Some(Target::new(&self.chip, shape.size));
        }
        let (Some(target), Some(place)) = (&mut self.target, &self.place) else {
            return Err(Error::Failed("there is nothing to draw on".to_owned()));
        };
        let far = far_colour(place.ground.beyond());
        let (of_frame, pipelines) = (&self.of_frame, &self.pipelines);
        let (cars, flats) = (&self.cars, &self.flats);
        target.draw(&self.chip, (far, (left * width as f32) as u32), |pass| {
            pass.set_bind_group(0, of_frame, &[]);
            // What is near first: what it hides need not be worked out.
            pass.set_pipeline(&pipelines.cars);
            cars.draw(pass);
            pass.set_pipeline(&pipelines.scene);
            place.scene.draw(pass);
            pass.set_pipeline(&pipelines.ground);
            place.ground.draw(pass);
            pass.set_pipeline(&pipelines.flat);
            flats.draw(pass);
            place.scene.draw_signs(pass);
        });
        self.chip.sound()
    }

    /// Whether the camera is on its way to another view: it moves then also while the race stands.
    #[must_use]
    pub fn is_changing(&self) -> bool {
        self.camera.is_changing()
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

    fn numbers(&self, seen: &Seen, track: &Track3d) -> Vec<f32> {
        let four = |[x, y, z]: [f32; 3]| [x, y, z, 1.0];
        let beyond = self
            .place
            .as_ref()
            .map_or([0.0; 3], |place| place.ground.beyond());
        let [across, down] = track.metres();
        let mut numbers = seen.projection.0.as_flattened().to_vec();
        numbers.extend(four(seen.eye.0));
        let [x, y, z] = seen.car.0;
        numbers.extend([x, y, z, seen.see_through]);
        numbers.extend(four(seen.before.0));
        numbers.extend(four(SUN.unit().0));
        numbers.extend(four(far_colour(beyond)));
        numbers.extend(four(beyond));
        numbers.extend(four([across, down, 0.0]));
        numbers
    }
}

/// The colour of what is far away: that of the ground there, in a bright haze.
fn far_colour(ground: [f32; 3]) -> [f32; 3] {
    const HAZE: [f32; 3] = [0.10, 0.12, 0.15];
    std::array::from_fn(|k| ground[k] * 0.8 + HAZE[k])
}
