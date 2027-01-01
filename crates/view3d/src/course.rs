//! What the view has of the race's track on the chip: its ground, its looks and its water, together in the
//! shaders' group 0. All that takes long is made on threads, so that the race never stands for it: the
//! course itself, whose signs alone take a fifth of a second, and then its looks, which take most of one,
//! from the ground as soon as all of it is there; another race on the same track has them at once.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use deadrally_core::world::{SCALE, Track3d, Water3d};
use wgpu::{BindGroup, Texture, TextureFormat, TextureView};

use crate::Error;
use crate::camera::{self, Cameras};
use crate::chip::Chip;
use crate::effects::Earth;
use crate::frame::{Pictures, Shared};
use crate::ground::GroundTexture;
use crate::looks::TrackLooks;
use crate::signs::Signs;

pub struct Course {
    pub ground: GroundTexture,
    pub signs: Signs,
    pub cameras: Arc<Cameras>,
    /// What the effects know of it, from the first frame on.
    pub earth: Option<Earth>,
    looks: Looks,
    water: Option<(Arc<Water3d>, TextureView)>,
    /// From when the looks are there.
    group: Option<BindGroup>,
}

enum Looks {
    /// The ground they are made from is still to come.
    Later,
    Making(Receiver<TrackLooks>),
    Made(Arc<TrackLooks>),
}

/// One that is being made.
pub struct Coming {
    pub track: Arc<Track3d>,
    told: Receiver<Result<Course, Error>>,
}

impl Coming {
    /// That of a race on `track`; `known` are the looks of the last one.
    pub fn new(
        chip: &Chip,
        track: &Arc<Track3d>,
        blank: &Texture,
        known: Option<&Arc<TrackLooks>>,
    ) -> Coming {
        let (tell, told) = channel();
        let (chip, blank, known) = (chip.clone(), blank.clone(), known.cloned());
        let of = Arc::clone(track);
        std::thread::spawn(move || {
            let course = Course::new(&chip, &of, &blank, known.as_ref());
            // Nobody listens once the race is over.
            let _ = tell.send(chip.settle().map(|()| course));
        });
        Coming {
            track: Arc::clone(track),
            told,
        }
    }

    /// It, once it is there.
    pub fn made(&self) -> Result<Option<Course>, Error> {
        match self.told.try_recv() {
            Ok(course) => course.map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err(Error::Failed("the track's course is not made".to_owned()))
            }
        }
    }
}

impl Course {
    fn new(
        chip: &Chip,
        track: &Arc<Track3d>,
        blank: &Texture,
        known: Option<&Arc<TrackLooks>>,
    ) -> Course {
        let known = known.filter(|looks| looks.track == *track);
        Course {
            ground: GroundTexture::new(chip, track, known.is_none()),
            signs: Signs::new(chip, track, blank),
            cameras: Arc::new(camera::cameras(track)),
            earth: None,
            looks: known.map_or(Looks::Later, |looks| Looks::Made(Arc::clone(looks))),
            water: None,
            group: None,
        }
    }

    pub fn looks(&self) -> Option<&Arc<TrackLooks>> {
        match &self.looks {
            Looks::Made(looks) => Some(looks),
            _ => None,
        }
    }

    /// Sees to it that the looks get made once the ground is whole; whether they are.
    pub fn make(&mut self, chip: &Chip) -> Result<bool, Error> {
        if !self.ground.is_whole() {
            return Ok(false);
        }
        if let Looks::Later = self.looks {
            let (tell, told) = channel();
            let (chip, track) = (chip.clone(), Arc::clone(&self.ground.track));
            let Some(start) = self.ground.start() else {
                return Err(Error::Failed("the track's ground is gone".to_owned()));
            };
            std::thread::spawn(move || {
                // Nobody listens once the race is over.
                let _ = tell.send(TrackLooks::new(&chip, &track, &start));
            });
            self.looks = Looks::Making(told);
        }
        if let Looks::Making(told) = &self.looks {
            match told.try_recv() {
                Ok(looks) => self.looks = Looks::Made(Arc::new(looks)),
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => {
                    return Err(Error::Failed("the track's looks are not made".to_owned()));
                }
            }
        }
        Ok(true)
    }

    /// The shaders' group 0 with this `water` on the road; none before the looks are made.
    pub fn group(
        &mut self,
        (chip, shared): (&Chip, &Shared),
        water: Option<&Arc<Water3d>>,
    ) -> Option<&BindGroup> {
        let Looks::Made(looks) = &self.looks else {
            return None;
        };
        if let Some(water) = water
            && !self
                .water
                .as_ref()
                .is_some_and(|(known, _)| Arc::ptr_eq(known, water))
        {
            let picture = water_on_chip(chip, water, &self.ground.track);
            self.water = Some((Arc::clone(water), picture));
            self.group = None;
        }
        let pictures = Pictures {
            ground: Some(&self.ground.view),
            pictured: Some(&self.ground.pictured),
            clean: Some(&looks.clean),
            edges: Some(&looks.edges),
            lamps: Some(&looks.lit),
            land: Some(&looks.colours),
            cells: Some(&looks.cells),
            water: self.water.as_ref().map(|(_, picture)| picture),
        };
        let group = self
            .group
            .get_or_insert_with(|| shared.group(chip, pictures));
        Some(group)
    }
}

/// How deep the water is on each of its squares, and whether that is a wall.
fn water_on_chip(chip: &Chip, water: &Water3d, track: &Track3d) -> TextureView {
    let [across, _] = water.size;
    // A square of the original's pixels to a side.
    let side = track.size[0] / SCALE / across.max(1);
    let square = |(at, &deep): (usize, &u8)| {
        let place = [at % across, at / across].map(|at| (at * side) as f32 + 0.5);
        [deep, if track.is_wall(place) { 255 } else { 0 }]
    };
    let squares: Vec<[u8; 2]> = water.deep.iter().enumerate().map(square).collect();
    let size = water.size.map(|side| side as u32);
    let texture = chip.texture(size, (1, TextureFormat::Rg8Unorm));
    chip.put_level((&texture, 0), (squares.as_flattened(), size), 2);
    texture.create_view(&Default::default())
}
