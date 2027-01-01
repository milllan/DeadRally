//! What the view draws with, whatever the race: the models of all but the cars, the grain of all surfaces,
//! and how each thing is drawn. To get that together takes some tenths of a second. So does what the view has of a track
//! ([`crate::course`]), for which the chip alone is enough: each is made on threads of its own, both at the
//! same time.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wgpu::RenderPipeline;

use crate::Error;
use crate::bodies::Bodies;
use crate::cars::Cars;
use crate::chip::Chip;
use crate::effects::{Effects, Lamps};
use crate::flat::{self, Flats};
use crate::frame::Shared;
use crate::gather::Gather;
use crate::looks::{self, Looks};
use crate::model::Models;
use crate::signs;
use crate::things::Things;

pub struct Kit {
    pub flat: RenderPipeline,
    pub signs: RenderPipeline,
    pub embers: RenderPipeline,
    pub shared: Shared,
    pub bodies: Bodies,
    pub cars: Cars,
    pub things: Things,
    pub lamps: Lamps,
    pub effects: Effects,
    pub flats: Flats,
    pub looks: Looks,
    pub gather: Gather,
}

impl Kit {
    fn new(chip: &Chip, dir: Option<PathBuf>) -> Result<Kit, Error> {
        let (grain, looks, effects, others, (bodies, cars, things)) = std::thread::scope(|scope| {
            let grain = scope.spawn(|| looks::grain(chip));
            let looks = scope.spawn(|| Looks::new(chip));
            let effects = scope.spawn(|| Effects::new(chip));
            let others = scope.spawn(|| {
                let drawn = [flat::pipeline, signs::pipeline, signs::embers].map(|new| new(chip));
                (drawn, Lamps::new(chip), Gather::new(chip))
            });
            let models = dir.as_deref().map(Models::load).unwrap_or_default();
            let mut bodies = Bodies::new(chip);
            let things = Things::new(chip, &mut bodies, &models);
            let cars = Cars::new(chip, &mut bodies, dir);
            (
                grain.join(),
                looks.join(),
                effects.join(),
                others.join(),
                (bodies, cars, things),
            )
        });
        let gone = |_| Error::Failed("the 3D view did not get ready".to_owned());
        let ([flat, signs, embers], lamps, gather) = others.map_err(gone)?;
        let kit = Kit {
            flat,
            signs,
            embers,
            shared: Shared::new(chip, &grain.map_err(gone)?),
            bodies,
            cars,
            things,
            lamps,
            effects: effects.map_err(gone)?,
            flats: Flats::new(chip),
            looks: looks.map_err(gone)?,
            gather,
        };
        chip.settle().map(|()| kit)
    }

    /// Another race begins.
    pub fn forget(&mut self) {
        self.flats.forget();
        self.effects.forget();
    }
}

/// One that is got together.
pub struct Packing(Receiver<Result<Kit, Error>>);

impl Packing {
    /// The player's own models are in `dir`.
    pub fn new(chip: &Chip, dir: Option<PathBuf>) -> Packing {
        let (tell, told) = channel();
        let chip = chip.clone();
        std::thread::spawn(move || {
            // Nobody listens once the game has ended.
            let _ = tell.send(Kit::new(&chip, dir));
        });
        Packing(told)
    }

    /// It, once it is there.
    pub fn done(&self) -> Result<Option<Kit>, Error> {
        match self.0.try_recv() {
            Ok(kit) => kit.map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err(Error::Failed("the 3D view did not get ready".to_owned()))
            }
        }
    }
}
