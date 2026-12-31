//! Draws a DeadRally race in 3D (docs/design/2026-12-31-3d-view-design.md): from what the core gives
//! of a moment ([`deadrally_core::world`]) a picture as large as asked for, made on the graphics chip
//! off the screen and read back, so that a frontend shows it as any other frame. The camera is here
//! too. Everything can fail, as chips do, and then says so: the race goes on in the picture from
//! above.
#![forbid(unsafe_code)]

mod bodies;
mod camera;
mod cars;
mod chip;
mod colours;
mod effects;
mod error;
mod flat;
mod ground;
mod maths;
mod model;
mod scene;
mod sway;
mod target;
mod things;

use std::sync::Arc;
use std::time::Duration;

use deadrally_core::world::{Picture, Small, Track3d, World};
use wgpu::{BindGroup, BindGroupDescriptor, BindGroupEntry, BindingResource};
use wgpu::{
    Buffer, BufferUsages, FilterMode, RenderPipeline, SamplerDescriptor, Texture, TextureFormat,
};

use self::bodies::Bodies;
use self::camera::{Seen, Tilted};
use self::cars::Cars;
use self::chip::{Chip, bytes};
use self::effects::{Air, Earth, Effects, Lamps, light_corner};
use self::flat::Flats;
use self::ground::{GroundTexture, Metres};
use self::maths::Vec3;
use self::scene::Scene;
use self::sway::Sway;
use self::target::Target;
use self::things::Things;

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
const FRAME: usize = 16 + 10 * 4;

/// A race's things on the chip.
struct Place {
    ground: GroundTexture,
    scene: Scene,
    /// What the effects know of it, from the first frame on.
    earth: Option<Earth>,
}

pub struct View3d {
    chip: Chip,
    pipelines: Pipelines,
    frame: Buffer,
    of_frame: BindGroup,
    of_view: BindGroup,
    blank: Texture,
    bodies: Bodies,
    cars: Cars,
    things: Things,
    lamps: Lamps,
    effects: Effects,
    sway: Sway,
    flats: Flats,
    place: Option<Place>,
    camera: Tilted,
    target: Option<Target>,
}

struct Pipelines {
    ground: RenderPipeline,
    scene: RenderPipeline,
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
        let lamps = Lamps::new(&chip);
        let soft = chip.device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let resources = [
            frame.as_entire_binding(),
            BindingResource::TextureView(&lamps.picture),
            BindingResource::Sampler(&soft),
        ];
        let entries = (0..).zip(resources);
        let entries: Vec<_> = entries
            .map(|(binding, resource)| BindGroupEntry { binding, resource })
            .collect();
        let group = |layout, entries| {
            let label = None;
            chip.device.create_bind_group(&BindGroupDescriptor {
                label,
                layout,
                entries,
            })
        };
        let of_frame = group(&chip.of_frame, &entries);
        let of_view = group(&chip.of_view, &entries[..1]);
        let blank = chip.texture([1, 1], (1, TextureFormat::Rgba8Unorm));
        chip.put((&blank, 0), (0, 0), (&[[255; 4]], 1));
        let mut bodies = Bodies::new(&chip);
        let view = View3d {
            pipelines: Pipelines {
                ground: ground::pipeline(&chip),
                scene: scene::pipeline(&chip),
                flat: flat::pipeline(&chip),
            },
            cars: Cars::new(&chip, &mut bodies, models),
            things: Things::new(&chip, &mut bodies, models),
            bodies,
            effects: Effects::new(&chip),
            lamps,
            sway: Sway::default(),
            flats: Flats::new(&chip),
            frame,
            of_frame,
            of_view,
            blank,
            place: None,
            camera: Tilted::default(),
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
    /// called with each frame. Whether all of it is there, so that it can be drawn.
    ///
    /// # Errors
    ///
    /// If the chip fails.
    pub fn take_ground(&mut self, track: &Arc<Track3d>, tiles: &dyn Tiles) -> Result<bool, Error> {
        let place = self.place(track);
        if place.ground.is_whole() {
            return Ok(true);
        }
        let whole = {
            let (chip, place) = self.parts(track);
            place.ground.take(chip, tiles, Vec3::default(), TILES)
        };
        self.chip.sound()?;
        Ok(whole)
    }

    /// The things of this race, made if they are another's.
    fn place(&mut self, track: &Arc<Track3d>) -> &mut Place {
        let same = |place: &Place| Arc::ptr_eq(&place.ground.track, track);
        if !self.place.as_ref().is_some_and(same) {
            self.place = None;
            self.flats.forget();
            self.effects.forget();
            self.sway = Sway::default();
            self.camera = Tilted::default();
        }
        self.place.get_or_insert_with(|| Place {
            ground: GroundTexture::new(&self.chip, track, &self.blank),
            scene: Scene::new(&self.chip, track, &self.blank),
            earth: None,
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
        let Some(mut seen) = self.camera.follow(world, shape.elapsed, across, left) else {
            // A race with nobody in it is not begun yet.
            return Err(Error::Failed("there is no car to look at".to_owned()));
        };
        if let Some(over) = self.sway.over(world, shape.elapsed, across) {
            seen.projection = over * seen.projection;
        }
        self.bodies.clear();
        let mut stands = Vec::new();
        let mut shadows = self.cars.take(&mut self.bodies, world);
        shadows.extend(self.things.take(&mut self.bodies, world, &mut stands));
        self.bodies.send(&self.chip);
        self.flats.take(
            (&self.chip, &self.blank),
            &shadows,
            (stands, seen.eye),
            (world, picture),
        );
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
        let (Some(target), Some(place)) = (&mut self.target, &mut self.place) else {
            return Err(Error::Failed("there is nothing to draw on".to_owned()));
        };
        let far = far_colour(place.ground.beyond());
        let (of_frame, pipelines) = (&self.of_frame, &self.pipelines);
        let earth = place.earth;
        let earth = earth.unwrap_or_else(|| Earth::new(&world.track, place.ground.means()));
        place.earth = Some(earth);
        let mut commands = self.chip.device.create_command_encoder(&Default::default());
        self.effects.take(
            (&self.chip, &self.lamps),
            (&mut commands, &self.of_view),
            (world, &place.ground, earth),
            (&seen, &self.cars.bodies(&self.bodies, world)),
        );
        let (bodies, flats, effects) = (&self.bodies, &self.flats, &self.effects);
        let left = (left * width as f32) as u32;
        target.draw(&self.chip, commands, (far, left), |pass| {
            pass.set_bind_group(0, of_frame, &[]);
            // What is near first: what it hides need not be worked out.
            bodies.draw(pass);
            pass.set_pipeline(&pipelines.scene);
            place.ground.bind(pass);
            place.scene.draw(pass);
            pass.set_pipeline(&pipelines.ground);
            place.ground.draw(pass);
            pass.set_pipeline(&pipelines.flat);
            flats.draw(pass);
            place.scene.draw_signs(pass);
            effects.draw(pass);
            pass.set_pipeline(&pipelines.flat);
            flats.draw_written(pass);
        });
        self.chip.sound()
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
        numbers.extend(four(seen.car.0));
        numbers.extend(four(SUN.unit().0));
        numbers.extend(four(far_colour(beyond)));
        numbers.extend(four(beyond));
        numbers.extend(four([across, down, 0.0]));
        let ahead = (seen.to - seen.eye).unit();
        let right = ahead.cross(Vec3::UP).unit();
        numbers.extend(four(right.0));
        numbers.extend(four(right.cross(ahead).0));
        numbers.extend(four(Air::DAY.light));
        let [x, z] = light_corner(seen);
        numbers.extend(four([x, z, 1.0 / effects::METRES]));
        numbers
    }
}

/// The colour of what is far away: that of the ground there, in a bright haze.
fn far_colour(ground: [f32; 3]) -> [f32; 3] {
    const HAZE: [f32; 3] = [0.10, 0.12, 0.15];
    std::array::from_fn(|k| ground[k] * 0.8 + HAZE[k])
}
