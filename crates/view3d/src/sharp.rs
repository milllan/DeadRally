//! The pictures of the player's own car in full. It is the one seen from near, and which it is, is known
//! only in the race: they are read then, on a thread of their own, and until they are there, or if they
//! never come, the car shows with the smaller ones that all have.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use wgpu::BindGroup;

use crate::bodies::{self, Bodies};
use crate::chip::Chip;
use crate::model::in_full;

pub struct Sharp {
    /// The folder of the models, if there is one.
    dir: Option<PathBuf>,
    /// The car's number and its model's.
    car: Option<(usize, usize)>,
    coming: Option<Receiver<BindGroup>>,
}

impl Sharp {
    pub fn new(dir: Option<PathBuf>) -> Sharp {
        Sharp {
            dir,
            car: None,
            coming: None,
        }
    }

    /// The player drives this car now, whose model is that; none if it has none.
    pub fn follow(&mut self, chip: &Chip, bodies: &mut Bodies, car: Option<(usize, usize)>) {
        if self.car != car {
            if let Some((_, model)) = self.car {
                bodies.sharpen(model, None);
            }
            self.car = car;
            self.coming = self.fetch(chip, bodies);
        }
        let Some(coming) = &self.coming else {
            return;
        };
        match coming.try_recv() {
            Ok(pictures) => {
                if let Some((_, model)) = self.car {
                    bodies.sharpen(model, Some(pictures));
                }
                self.coming = None;
            }
            Err(TryRecvError::Disconnected) => self.coming = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    fn fetch(&self, chip: &Chip, bodies: &Bodies) -> Option<Receiver<BindGroup>> {
        let (kind, _) = self.car?;
        let (dir, chip, layout) = (self.dir.clone()?, chip.clone(), bodies.layout());
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let Some(model) = in_full(&dir, kind) else {
                return;
            };
            // Nobody listens once the player has another car.
            let _ = tell.send(bodies::skin(&chip, &layout, &model));
        });
        Some(told)
    }
}
