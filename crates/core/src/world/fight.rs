//! What a fight is made of, for a view in 3D: what was born in the race's last ticks. A birth says
//! where and when, and how it goes on is the view's own; so one that draws only every third tick,
//! stands in a pause or begins in the middle of a race misses nothing and keeps nothing.
//!
//! Places are in the original's pixels and ways in its degrees, as all of [`super::World`]. The tick
//! `born` is by the clock of [`super::World::ticks`]; it may be the one still under way.

/// What was born and may still show, each family by itself and each birth once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Births {
    pub puffs: Vec<Puff>,
    pub shots: Vec<Shot>,
    pub hits: Vec<Hit>,
    pub sparks: Vec<Spark>,
    pub blasts: Vec<Blast>,
    pub spray: Vec<Spray>,
}

/// A skidding rear tire's puff of smoke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    pub born: u32,
    pub at: [f32; 2],
    /// How far its car went in that tick.
    pub goes: [f32; 2],
}

/// A shot of a car's gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub born: u32,
    /// Whose it is, by the place on the grid.
    pub slot: usize,
    /// Where it left the gun, from the middle of that car.
    pub muzzle: [f32; 2],
    /// The way it went.
    pub angle: f32,
    /// How far it got, if it hit a car or a wall.
    pub far: Option<f32>,
}

/// A shot that has hurt a car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub born: u32,
    /// The car hurt, and where, from its middle.
    pub target: usize,
    pub off: [f32; 2],
    /// The way the shot went.
    pub angle: f32,
    /// Whether it was the player's, or hit the player.
    pub players: bool,
    /// Whether hot metal sprays off the car: a gun that hits all the time makes it do so only every few
    /// ticks.
    pub sprays: bool,
}

/// A shot that hit a wall, or a car that it could not hurt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub born: u32,
    pub at: [f32; 2],
}

/// A mine that went off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub born: u32,
    pub at: [f32; 2],
}

/// Water that a wheel has thrown up on a wet road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spray {
    pub born: u32,
    pub at: [f32; 2],
    /// How far its car went in that tick.
    pub goes: [f32; 2],
    /// Up to 1 off the road, by how fast the car is, and more in a splash.
    pub much: f32,
    /// Whether it is a splash out of a puddle, which flies to the side.
    pub splash: bool,
}

impl Births {
    /// Only those stay that are no older at tick `now` than a view may show them.
    pub(crate) fn forget(&mut self, now: u32) {
        let young = |born: u32, ticks: u32| now.saturating_sub(born) <= ticks;
        self.puffs.retain(|puff| young(puff.born, 60));
        self.shots.retain(|shot| young(shot.born, 12));
        self.hits.retain(|hit| young(hit.born, 36));
        self.sparks.retain(|spark| young(spark.born, 36));
        self.blasts.retain(|blast| young(blast.born, 140));
        self.spray.retain(|spray| young(spray.born, 40));
    }
}
