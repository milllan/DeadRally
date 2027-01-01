//! The slick look (DeadRally's, off unless asked for): another picture of the same moment of the
//! race. What the race's layers have put down for the tick ([`super::moment`]) stays as it is, and
//! where the usual look paints the original's effects enlarged ([`super::effects`]) this one paints
//! its own: fire, jets, flashes, sparks and blasts that light the ground, smoke that thins, soft
//! lamps, and buildings with light and shade on them ([`lights`]). So it can come and go between
//! any two frames, and nothing of the race knows of it.

mod blast;
mod effects;
mod ground;
mod guns;
mod hits;
mod jet;
mod lights;
mod noise;
mod ramp;
mod shapes;
mod stamp;
#[cfg(test)]
mod tests;

use deadrally_gamedata::image::Palette;

pub(super) use self::effects::{any_way, on, way};
pub(in crate::race) use self::hits::Hit;
pub(super) use self::hits::Hits;
pub(super) use self::lights::Lights;
pub(in crate::race) use self::noise::Noise;
pub(crate) use self::noise::mixed;
pub(super) use self::noise::part;
use self::ramp::Ramp;
use self::shapes::{SHAPES, Shapes};

/// The entry of the smoke, a warm light grey, the same on every track.
const SMOKE: u8 = 85;

/// What only this look shows of a tick, put down beside the usual look's pictures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::race) enum Extra {
    /// A tire's puff of smoke, its middle at this whole pixel of the original's track, and the
    /// ticks since it came.
    Puff((i32, i32), i32),
    /// A mine's blast, the same.
    Blast((i32, i32), i32),
    /// A shot of the car in this place on the grid: its muzzle, and what it hit, if anything.
    Shot(usize, (i32, i32), Option<(i32, i32)>),
    /// A shot that has hurt a car, its glow and its spray, and the ticks since then.
    Glow(Hit, i32),
    Spray(Hit, i32),
}

/// The moment that is painted, in ticks since the race began.
#[derive(Clone, Copy, Debug)]
pub(super) struct Now {
    /// The tick whose pieces show.
    pub(super) tick: u32,
    /// How far the moment is from that tick: from half a tick before to half of one after.
    pub(super) since: f32,
    /// How far it is from the last tick to the next.
    pub(super) part: f32,
}

/// What the look is painted with. What of it takes time is made when it first shows, so a race
/// loads as fast as without it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Slick {
    shapes: &'static Shapes,
    fire: Ramp,
    sparks: Ramp,
    smoke: Ramp,
    /// How much of a light each entry gives back.
    gives_back: [u8; 256],
    pub(super) lights: Lights,
}

/// How many shapes the look is painted with, whatever the race; and number `which` of them made.
pub(super) const SHAPES_IN_ALL: usize = Shapes::COUNT;

pub(super) fn make_shape(which: usize) {
    SHAPES.make(which);
}

impl Slick {
    pub(super) fn new(palette: &Palette) -> Slick {
        Slick {
            shapes: &SHAPES,
            fire: Ramp::fire(),
            sparks: Ramp::sparks(),
            smoke: Ramp::plain(SMOKE),
            gives_back: ground::gives_back(palette),
            lights: Lights::new(palette),
        }
    }

    /// One more made of what it is painted with that shows as soon as the cars drive; whether
    /// there was one left.
    pub(super) fn make_soon(&self) -> bool {
        self.shapes.make_one()
    }

    /// The same of its fires, which only a wreck shows.
    pub(super) fn make_fire(&self) -> bool {
        self.shapes.make_fire()
    }
}
