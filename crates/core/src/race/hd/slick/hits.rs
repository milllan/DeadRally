//! The slick look's shots that hurt a car: a glow where each hits, in the place of the spark that a
//! wall gets, and a short spray of hot metal off the car's sides, on the way the shot had. Both go
//! along with the car. A gun fires every tick, and a spray for each shot would be one steady glare;
//! so there is one every few ticks, and the eye counts blows.

use super::super::moment::Between;
use super::super::{Hd, TIMES};
use super::effects::{any_way, on, way};
use super::noise::{mixed, part};
use super::shapes::KINDS;
use super::stamp::Place;
use super::{Extra, Now, Slick};
use crate::layer::{Glow, Point};
use crate::world;

/// How long a glow shows, in ticks: the original's sparks do.
const GLOWS: u32 = 3;

/// How a spray looks: how long it lasts, in ticks, how many pieces fly how far, in the picture's
/// pixels, how thick and how bright they are, and the least ticks from one to the next.
struct Kind {
    lasts: u32,
    pieces: i32,
    far: f32,
    wide: f32,
    bright: f32,
    /// How bright the light is that it throws on the car and the ground as it starts.
    light: f32,
    every: u32,
}

/// Of the player's shots, and of those that hit the player.
const PLAYERS: Kind = Kind {
    lasts: 8,
    pieces: 8,
    far: 112.0,
    wide: 2.5,
    bright: 2.2,
    light: 150.0,
    every: 6,
};
/// Of the others' among themselves.
const OTHERS: Kind = Kind {
    lasts: 6,
    pieces: 3,
    far: 48.0,
    wide: 1.8,
    bright: 1.0,
    light: 0.0,
    every: 8,
};

/// A shot that has hurt a car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::race) struct Hit {
    /// Who shot whom, by their places on the grid.
    pub(in crate::race) shooter: usize,
    pub(in crate::race) target: usize,
    /// Where on the track the original shows its spark, and where that has its middle, off the
    /// middle of the car hit; in the original's pixels.
    pub(in crate::race) spark: (i32, i32),
    pub(in crate::race) off: (f32, f32),
    /// The way the shot went, in the original's degrees.
    pub(in crate::race) angle: f32,
    /// Whether it was the player's, or hit the player.
    pub(in crate::race) players: bool,
}

impl Hit {
    fn kind(&self) -> &'static Kind {
        if self.players { &PLAYERS } else { &OTHERS }
    }
}

/// A hit that shows: the tick it came in, and whether it makes a spray.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    at: u32,
    sprays: bool,
    hit: Hit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::race::hd) struct Hits(Vec<Shown>);

impl Hd {
    /// A shot has hurt a car in the tick the race's next frame shows.
    pub(in crate::race) fn hurt(&mut self, hit: Hit) {
        let now = self.ticks.wrapping_add(1);
        let same = |of: &Hit| (of.shooter, of.target) == (hit.shooter, hit.target);
        let soon = |of: &Shown| of.sprays && now.wrapping_sub(of.at) < hit.kind().every;
        let sprays = !self.hits.0.iter().any(|of| same(&of.hit) && soon(of));
        self.hits.0.push(Shown {
            at: now,
            sprays,
            hit,
        });
        self.hit_born(world::Hit {
            born: now,
            target: hit.target,
            off: hit.off.into(),
            // That is the way the car drives, not the other one.
            angle: (hit.angle + 180.0) % 360.0,
            players: hit.players,
            sprays,
        });
    }

    /// The hits that are not over, for the race's next frame.
    pub(in crate::race) fn hits(&mut self) {
        let now = self.ticks.wrapping_add(1);
        // The last tick's frame still shows, and the next spray waits for its time.
        self.hits.0.retain(|of| {
            let Kind { lasts, every, .. } = *of.hit.kind();
            now.wrapping_sub(of.at) <= lasts.max(every)
        });
        for at in 0..self.hits.0.len() {
            let Shown { at, sprays, hit } = self.hits.0[at];
            let age = now.wrapping_sub(at);
            if age < GLOWS {
                self.extra(Extra::Glow(hit, age as i32));
            }
            if sprays && age < hit.kind().lasts {
                self.extra(Extra::Spray(hit, age as i32));
            }
        }
    }

    /// Whether the original's spark at `spark`, in this picture's pixels of the track, that came in
    /// tick `at` is of a shot that hurt a car.
    pub(super) fn hurts(&self, spark: (i32, i32), at: u32) -> bool {
        let there = |hit: &Hit| (hit.spark.0 * TIMES, hit.spark.1 * TIMES) == spark;
        self.hits.0.iter().any(|of| of.at == at && there(&of.hit))
    }

    /// Where a car was hit, wherever it is now.
    fn struck(&self, hit: &Hit, between: &Between) -> Point {
        let middle = self.middle_of_car(hit.target, between);
        let times = TIMES as f32;
        (middle.0 + hit.off.0 * times, middle.1 + hit.off.1 * times)
    }

    pub(super) fn glow(
        &mut self,
        look: &Slick,
        (hit, age): (&Hit, i32),
        between: &Between,
        now: Now,
    ) {
        let since = age as f32 + now.since + 0.5;
        let seed = mixed(now.tick as i32 - age, hit.shooter as i32);
        let half = 15.0 - 3.0 * since;
        let place = Place {
            at: self.struck(hit, between),
            turn: any_way(seed, 9),
            half: (half, half),
        };
        let ball = look.shapes.ball(seed as usize % KINDS);
        self.picture
            .stamp(ball, &look.fire.at(1.6 - 0.25 * since, 0.0), place);
    }

    pub(super) fn spray(
        &mut self,
        look: &Slick,
        (hit, age): (&Hit, i32),
        between: &Between,
        now: Now,
    ) {
        let kind = hit.kind();
        let at = self.struck(hit, between);
        // It shows from half a tick before its first.
        let since = age as f32 + now.since + 0.5;
        let gone = (since / kind.lasts as f32).clamp(0.0, 1.0);
        let left = 1.0 - gone;
        let seed = mixed(
            now.tick as i32 - age,
            hit.shooter as i32 * 4 + hit.target as i32,
        );
        let light = kind.light * (1.0 - since / 4.0);
        if light > 0.0 {
            self.picture
                .shine(at, 70.0, (Glow::Fire, light), &look.gives_back);
        }
        // Fast at first, as the air stops it.
        let flown = 1.0 - left * left;
        let ramp = look.sparks.at(kind.bright * (0.25 + 0.75 * left), 0.0);
        for piece in 0..kind.pieces {
            // To both sides in turn: straight on it would only cross the car.
            let side = if piece % 2 == 0 { 1.0 } else { -1.0 };
            let turn = side * (18.0 + 58.0 * part(seed, piece));
            let way = way(f64::from(hit.angle + turn));
            let far = kind.far * (0.45 + 0.55 * part(seed, piece + 20));
            let end = 8.0 + far * flown;
            let start = (end - 11.0 - far * 0.35 * left).max(3.0);
            self.picture
                .streak(on(at, way, start), on(at, way, end), kind.wide, &ramp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::Sheet;
    use super::super::super::moment::{At, Piece};
    use super::super::super::tests::{all_of, car, frame, smooth_or_not};
    use super::*;

    fn hit(shooter: usize, players: bool) -> Hit {
        Hit {
            shooter,
            target: 0,
            spark: (196, 146),
            off: (0.0, 0.0),
            angle: 90.0,
            players,
        }
    }

    /// How many sprays start in 48 ticks in each of which these hit, and the most that show at once.
    fn sprays(hits: &[Hit]) -> (usize, usize) {
        let mut hd = smooth_or_not(320, true);
        let (mut started, mut most) = (0, 0);
        for _ in 0..48 {
            hits.iter().for_each(|&hit| hd.hurt(hit));
            frame(&mut hd, car((200.0, 150.0), 90.0), Hd::hits);
            let ages = hd.next.pieces.iter().filter_map(|piece| match piece {
                Piece::Extra(Extra::Spray(_, age)) => Some(*age),
                _ => None,
            });
            let ages: Vec<i32> = ages.collect();
            started += ages.iter().filter(|&&age| age == 0).count();
            most = most.max(ages.len());
            hd.show(None);
        }
        (started, most)
    }

    /// Guns that hit at every tick make single blows, not a glare: the player's more of them than
    /// the others', and three cars firing at one no more than two each at a time.
    #[test]
    fn a_burst_of_hits_is_a_few_sprays() {
        assert_eq!(sprays(&[hit(1, true)]), (8, 2));
        assert_eq!(sprays(&[hit(1, false)]), (6, 1));
        let three = [hit(1, true), hit(2, false), hit(3, false)];
        assert_eq!(sprays(&three), (20, 4));
    }

    /// A fast car would leave its hits behind on the road, as the original's sparks are: seen from
    /// the car they look the same at any speed. A wall's spark stays where it is.
    #[test]
    fn a_hit_goes_along_with_its_car() {
        let seen = |speed: f32, hurts: bool| {
            let mut hd = smooth_or_not(320, true);
            all_of(&mut hd, 9);
            hd.set_slick(true);
            hd.enlarge_soft(Sheet::Sparks, &[60; 256], 2);
            for tick in 0..3 {
                let at = (200.0 + speed * tick as f32, 150.0);
                if hurts && tick == 0 {
                    hd.hurt(hit(1, true));
                }
                frame(&mut hd, car(at, 90.0), |hd| {
                    hd.next.pieces.push(Piece::Picture {
                        sheet: Sheet::Sparks,
                        which: tick,
                        at: At::Track((196 * TIMES, 146 * TIMES)),
                    });
                    hd.hits();
                });
                hd.show(None);
            }
            hd.draw_between(0.0);
            hd.layer().cloned()
        };
        assert!(seen(0.0, true) == seen(4.0, true));
        assert!(seen(0.0, false) != seen(4.0, false));
        assert!(seen(0.0, true) != seen(0.0, false));
    }
}
