//! The slick look's pictures of heat ([`super::stamp`]), drawn by code: none of them is
//! the original's.

use std::sync::OnceLock;

use super::noise::Noise;
use super::stamp::Stamp;
use crate::layer::smooth;
use crate::trig;

/// A wreck's fire burns up in so many pictures and starts again.
const FIRES: usize = 32;
/// Different ones of the others, so that not all look alike.
pub(super) const KINDS: usize = 4;

/// Fire seen from above and a little from the front, its foot at the bottom.
fn fire(noise: &Noise, which: usize) -> Stamp {
    /// The noise's height, which it rises by from the first picture to the last.
    const AGAIN: i32 = 4;
    let risen = which as f32 / FIRES as f32 * AGAIN as f32;
    Stamp::of(80, 88, |x, y| {
        let up = (1.0 - y) / 2.0;
        let sway = noise.rough((x * 0.9 + 7.0, y * 1.1 + risen), AGAIN, 11) - 0.5;
        let rough = noise.rough((x * 2.4 + 3.0, y * 1.6 + risen), AGAIN, 9) - 0.5;
        let x = x + sway * 1.1 * up;
        // A bed of fire, round at its foot, that ends in tongues where the noise lets it up.
        let (across, down) = (x / 0.82, (up - 0.3) / if up < 0.3 { 0.27 } else { 0.66 });
        let body = 1.0 - (across * across + down * down);
        let heat = body * 0.92 + rough * (0.95 + 2.2 * up) + 0.02;
        heat * smooth(1.0, 0.86, up)
    })
}

/// A turbo's jet: the nozzle at the left; to the right it gets thinner and fades out.
fn jet(noise: &Noise, which: usize) -> Stamp {
    let jet = Stamp::of(112, 40, |x, y| {
        let along = (x + 1.0) / 2.0;
        let rough = noise.rough((along * 4.0 + which as f32 * 9.0, y * 1.6), 64, 23) - 0.5;
        let left = 1.0 - along;
        let wide = 0.82 * (0.3 + 0.7 * left) * smooth(-0.08, 0.12, along);
        let body = 1.0 - (y / wide) * (y / wide);
        if body <= 0.0 {
            return 0.0;
        }
        // Brighter and darker along it, as a jet is.
        let knots = trig::cos(f64::from(along) * 25.0) as f32 * 0.12 * left;
        let heat = 1.3 - 0.55 * along + knots + rough * 0.9 * along;
        body * heat * smooth(1.0, 0.3, along) * smooth(0.0, 0.08, along)
    });
    jet.within((0.9, 0.5))
}

/// A muzzle's flash, to the right: a tongue, a shorter one to each side, and the muzzle's light.
/// The muzzle is at [`MUZZLE`].
fn flash(noise: &Noise, which: usize) -> Stamp {
    let flash = Stamp::of(72, 72, |x, y| {
        let (x, y) = (x - MUZZLE, y);
        let rough = noise.rough((x * 2.5 + which as f32 * 5.0, y * 2.5 + 9.0), 64, 31) - 0.5;
        let tongue = |turn: f32, long: f32, wide: f32| {
            // The way (1, `turn`).
            let whole = (1.0 + turn * turn).sqrt();
            let (on, off) = ((x + y * turn) / whole / long, (y - x * turn) / whole);
            if !(0.0..1.0).contains(&on) {
                return 0.0;
            }
            let wide = wide * (0.25 + on).min(1.0) * (1.0 - on).sqrt() * 1.3;
            (1.0 - (off / wide) * (off / wide)).max(0.0) * (1.35 - on)
        };
        let round = 1.0 - (x * x + y * y).sqrt() / 0.42;
        let side = 1.1 + 0.25 * (which % 2) as f32;
        let tongues = tongue(0.0, 1.5, 0.24)
            .max(tongue(side, 0.75, 0.13))
            .max(tongue(-side, 0.75, 0.13));
        tongues.max(round * 1.6) + rough * 0.5 * tongues.min(1.0)
    });
    flash.within((0.8, 0.62))
}

/// Where the muzzle is in a flash, from its middle.
pub(super) const MUZZLE: f32 = -0.52;

/// A ball of fire, which comes apart as it cools.
fn ball(noise: &Noise, which: usize) -> Stamp {
    Stamp::of(80, 80, |x, y| {
        let from = (x * x + y * y).sqrt();
        let at = which as f32 * 11.0;
        let rough = noise.rough((x * 4.6 + at, y * 4.6 + 20.0), 64, 41) - 0.5;
        // It is not hottest in its very middle, and hollows in it go out first.
        let aside = ((x - 0.16) * (x - 0.16) + (y + 0.1) * (y + 0.1)).sqrt();
        smooth(1.0, 0.1, from + rough * 0.8) * (0.86 - 0.3 * aside + rough * 1.5)
    })
}

/// A puff of smoke, thin all over, with holes where it breaks up first.
fn puff(noise: &Noise, which: usize) -> Stamp {
    let puff = Stamp::of(72, 72, |x, y| {
        let from = (x * x + y * y).sqrt();
        let at = which as f32 * 13.0 + 3.0;
        let rough = noise.rough((x * 1.9 + at, y * 1.9 + 40.0), 64, 53);
        smooth(1.0, 0.3, from + (rough - 0.5) * 0.9) * (0.45 + 0.9 * rough)
    });
    puff.soft()
}

/// The light of a car's two lamps on the ground: the car at the left.
fn lamps() -> Stamp {
    let lamps = Stamp::of(120, 90, |x, y| {
        let along = (x + 1.0) / 2.0;
        let one = |lamp: f32| {
            let wide = 0.2 + 0.62 * along;
            let off = (y - lamp * (1.0 + 0.3 * along)) / wide;
            let there = (1.0 - off * off).max(0.0);
            there * there
        };
        let left = 1.0 - along;
        (one(0.24) + one(-0.24)) * 0.8 * left * (0.45 + 0.55 * left) * smooth(0.0, 0.05, along)
    });
    lamps.within((0.4, 0.86))
}

/// The first of these that is not made.
fn is_new(of: &[OnceLock<Stamp>]) -> Option<usize> {
    of.iter().position(|one| one.get().is_none())
}

/// Every one of them, the same in every race: made when it first shows or, while the look is on, one
/// in each tick before that, unless [`super::super::ahead_of_races`] has. A race need not wait for
/// them as it loads, and hardly a frame has one to make.
#[derive(Debug, PartialEq)]
pub(super) struct Shapes {
    noise: OnceLock<Noise>,
    fires: [OnceLock<Stamp>; FIRES],
    jets: [OnceLock<Stamp>; KINDS],
    flashes: [OnceLock<Stamp>; KINDS],
    balls: [OnceLock<Stamp>; KINDS],
    puffs: [OnceLock<Stamp>; KINDS],
    lamps: OnceLock<Stamp>,
}

/// Those of all races.
pub(super) static SHAPES: Shapes = Shapes::new();

impl Shapes {
    const fn new() -> Shapes {
        Shapes {
            noise: OnceLock::new(),
            fires: [const { OnceLock::new() }; FIRES],
            jets: [const { OnceLock::new() }; KINDS],
            flashes: [const { OnceLock::new() }; KINDS],
            balls: [const { OnceLock::new() }; KINDS],
            puffs: [const { OnceLock::new() }; KINDS],
            lamps: OnceLock::new(),
        }
    }

    /// How many there are, and number `which` of them made.
    pub(super) const COUNT: usize = FIRES + 4 * KINDS + 1;

    pub(super) fn make(&self, which: usize) {
        let of_kind = which % KINDS;
        match which / KINDS {
            0 => self.puff(of_kind),
            1 => self.jet(of_kind),
            2 => self.flash(of_kind),
            3 => self.ball(of_kind),
            _ if which == Shapes::COUNT - 1 => self.lamps(),
            _ => self.fire(which - 4 * KINDS),
        };
    }

    fn one<'a>(
        &self,
        of: &'a [OnceLock<Stamp>],
        which: usize,
        draw: fn(&Noise, usize) -> Stamp,
    ) -> &'a Stamp {
        of[which].get_or_init(|| draw(self.noise.get_or_init(Noise::new), which))
    }

    /// One more made that is not yet, but for the fires; whether there was one.
    pub(super) fn make_one(&self) -> bool {
        if let Some(which) = is_new(&self.puffs) {
            self.puff(which);
        } else if let Some(which) = is_new(&self.jets) {
            self.jet(which);
        } else if let Some(which) = is_new(&self.flashes) {
            self.flash(which);
        } else if let Some(which) = is_new(&self.balls) {
            self.ball(which);
        } else {
            return false;
        }
        true
    }

    /// The same of the fires, each of which takes twice as long.
    pub(super) fn make_fire(&self) -> bool {
        let new = is_new(&self.fires);
        new.inspect(|&which| {
            self.fire(which);
        })
        .is_some()
    }

    /// The fire's picture `time` pictures after its first.
    pub(super) fn fire(&self, time: usize) -> &Stamp {
        self.one(&self.fires, time % FIRES, fire)
    }

    pub(super) fn jet(&self, which: usize) -> &Stamp {
        self.one(&self.jets, which, jet)
    }

    pub(super) fn flash(&self, which: usize) -> &Stamp {
        self.one(&self.flashes, which, flash)
    }

    pub(super) fn ball(&self, which: usize) -> &Stamp {
        self.one(&self.balls, which, ball)
    }

    pub(super) fn puff(&self, which: usize) -> &Stamp {
        self.one(&self.puffs, which, puff)
    }

    pub(super) fn lamps(&self) -> &Stamp {
        self.lamps.get_or_init(lamps)
    }
}
