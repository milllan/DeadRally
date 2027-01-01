//! What is born in a fight, told by the race at the very tick ([`crate::world::Births`]): a picture's
//! pieces are those of its two ticks alone, and a frame may have gone by without either. Only while a
//! frontend is about to want the world; and each family from one place in the race, though its pieces
//! are put down for both of the picture's looks.

use super::super::super::driving::Car;
use super::super::super::guns;
use super::super::Hd;
use crate::world::{Births, Blast, Hit, Person, Puff, Shot, Spark, Spray};

impl Hd {
    /// Where the births go that are of the race's next frame, and the tick that is.
    fn births(&mut self) -> Option<(&mut Births, u32)> {
        let wanted = self.three_d.as_ref().is_some_and(|own| own.wanted);
        wanted.then_some((&mut self.births, self.ticks.wrapping_add(1)))
    }

    /// `car` has let out a puff of smoke at each of these places.
    pub(in crate::race) fn puffed(&mut self, car: &Car, places: impl Iterator<Item = [i32; 2]>) {
        if let Some((births, born)) = self.births() {
            births.puffs.extend(places.map(|at| Puff {
                born,
                at: at.map(|at| at as f32),
                goes: car.step,
            }));
        }
    }

    /// `car` has fired `shot`; `hurts` whether it has hurt a car, whose hit is told by itself
    /// ([`Hd::hurt`]).
    pub(in crate::race) fn fired(&mut self, car: &Car, shot: &guns::Shot, hurts: bool) {
        let Some((births, born)) = self.births() else {
            return;
        };
        let muzzle = shot.muzzle.map(|at| at as f32);
        // As long across the track as down it, where a pixel is higher.
        let far = |[x, y]: [f32; 2]| (x * x + y * y * 1.44).sqrt();
        births.shots.push(Shot {
            born,
            slot: car.slot(),
            muzzle,
            angle: car.angle,
            far: shot.hit.map(|hit| far(hit.map(|at| at as f32))),
        });
        if let Some(hit) = shot.hit.filter(|_| !hurts) {
            births.sparks.push(Spark {
                born,
                at: [
                    car.x + muzzle[0] + hit[0] as f32,
                    car.y + muzzle[1] + hit[1] as f32,
                ],
            });
        }
    }

    pub(in crate::race::hd) fn hit_born(&mut self, hit: Hit) {
        if let Some((births, born)) = self.births() {
            births.hits.push(Hit { born, ..hit });
        }
    }

    pub(in crate::race::hd) fn blast_born(&mut self, (x, y): (i32, i32)) {
        if let Some((births, born)) = self.births() {
            births.blasts.push(Blast {
                born,
                at: [x as f32, y as f32],
            });
        }
    }

    pub(in crate::race::hd) fn spray_born(&mut self, thrown: Vec<Spray>) {
        if let Some((births, born)) = self.births() {
            let thrown = thrown.into_iter();
            births
                .spray
                .extend(thrown.map(|spray| Spray { born, ..spray }));
        }
    }

    /// Somebody on the track in the race's next frame: told also while nobody wants the world, for who
    /// does in a pause has no other frame.
    pub(in crate::race) fn person(&mut self, person: Person) {
        self.next.people.push(person);
    }

    /// Those that are over are forgotten, and all of them once nobody wants the world.
    pub(in crate::race::hd) fn forget_births(&mut self) {
        if self.births == Births::default() {
            return;
        }
        if self.births().is_some() {
            self.births.forget(self.ticks);
        } else {
            self.births = Births::default();
        }
    }
}
