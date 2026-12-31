//! The slick look's blast of a mine: a flash that lights everything round it, a ball of fire that
//! cools and comes apart, a breath of light that goes out over the ground, and sparks flying off.

use super::super::Hd;
use super::effects::{any_way, on};
use super::noise::{mixed, part};
use super::shapes::KINDS;
use super::stamp::Place;
use super::{Now, Slick};
use crate::layer::{Glow, smooth};

/// How long it shows, in ticks: the original's.
const BLAST: f32 = 21.0;

impl Hd {
    pub(super) fn blast(&mut self, look: &Slick, at: (i32, i32), age: i32, now: Now) {
        let seed = mixed(at.0, at.1);
        let at = self.middle_of(at);
        let age = (age as f32 + now.since).clamp(0.0, BLAST);
        let left = 1.0 - age / BLAST;
        let light = (Glow::Fire, 235.0 * left * left);
        self.picture
            .shine(at, 150.0 - 40.0 * (1.0 - left), light, &look.gives_back);
        // Fast at first, as the air stops it.
        let gone = 1.0 - left * left * left;
        // The pressure's ring: thin, faint, and gone before one looks at it.
        let ring = smooth(6.0, 0.0, age);
        if ring > 0.0 {
            let (far, wide) = (24.0 + 110.0 * gone, 3.5 + 4.0 * gone);
            self.picture
                .ring(at, (far, wide), (Glow::Lamps, 36.0 * ring));
        }
        // The smoke it leaves, under the fire.
        let half = 25.0 + 23.0 * gone;
        let thin = smooth(3.0, 9.0, age) * left;
        for which in 0..2 {
            let place = Place {
                at: on(at, any_way(seed, which + 4), 26.0 * gone),
                turn: any_way(seed, which + 7),
                half: (half * 0.9, half * 0.9),
            };
            let puff = look.shapes.puff((seed as usize + which as usize) % KINDS);
            let ramp = look.smoke.at(0.55 * thin, 0.12 * (1.0 - left));
            self.picture.stamp(puff, &ramp, place);
        }
        // White for the first third, then it cools.
        let cold = smooth(3.0, BLAST, age);
        let place = Place {
            at,
            turn: any_way(seed, 1),
            half: (half, half),
        };
        let ball = look.shapes.ball(seed as usize % KINDS);
        let ramp = look.fire.at(1.9 - 0.7 * cold, 0.95 * cold);
        self.picture.stamp(ball, &ramp, place);
        let sparks = smooth(20.0, 8.0, age);
        if sparks > 0.0 {
            let ramp = look.sparks.at(sparks, 0.0);
            for spark in 0..11 {
                let way = any_way(seed, spark + 30);
                let far = 60.0 + 80.0 * part(seed, spark + 60);
                let end = 14.0 + far * gone;
                let start = end - 8.0 - 26.0 * left * left;
                self.picture
                    .streak(on(at, way, start), on(at, way, end), 2.6, &ramp);
            }
        }
    }
}
