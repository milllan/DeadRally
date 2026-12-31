//! The rain over an HD race: drops that fall towards the ground as the view sees them from above,
//! and splash where they land. Each drop's place and time are numbers of its own and the
//! weather's clock, so there is nothing to keep, and it is where it should be at any moment
//! between two ticks.

use super::super::HEIGHT;
use super::super::picture::Picture;
use super::super::slick::{mixed, part};
use super::ground::Ground;
use crate::layer::{CELL, PUDDLE, Point, Raindrop};

/// How far outside the view drops still fall, in the picture's pixels: they lean in from there.
const MARGIN: i32 = 220;
/// Of the way from the ground to the eye: where a drop comes into view, and how much of it a
/// streak is long.
const FROM: f32 = 0.5;
const LONG: f32 = 0.085;
/// The part of a drop's time it falls; the rest it splashes.
const FALLS: f32 = 0.62;
/// How far the wind blows a drop over the whole height, in pixels.
const WIND: Point = (-330.0, 190.0);
/// How far a splash's ring gets, on the road and in a puddle.
const RINGS: (f32, f32) = (4.0, 17.0);

/// What the rain falls through: the view on the track, its middle, how fast it goes, and the
/// time.
pub(super) struct View {
    /// The track's place at the picture's first pixel.
    pub(super) corner: (i32, i32),
    /// The picture's column the view starts at.
    pub(super) left: i32,
    /// The view's way in a tick, in pixels.
    pub(super) goes: Point,
    pub(super) time: f32,
}

impl Picture {
    /// The rain, `heavy` 1 or more, over the picture.
    pub(super) fn rain(&mut self, view: &View, heavy: f32, ground: &Ground) {
        let (width, height) = (self.width as i32, HEIGHT as i32);
        let area = (width + 2 * MARGIN, height + 2 * MARGIN);
        let count = (area.0 as f32 * area.1 as f32 / 4400.0 * heavy) as i32;
        let middle = ((width + view.left) as f32 / 2.0, height as f32 / 2.0);
        let left = self.left;
        let mut drops = std::mem::take(self.layer.rain(left));
        for drop in 0..count {
            let own = mixed(drop, 91);
            let lasts = 24.0 + 9.0 * part(own, 1);
            let time = view.time / lasts + part(own, 2);
            let round = time as i32;
            let gone = time - round as f32;
            let seed = mixed(drop, round);
            // The same place on the track while the view goes over it.
            let place = |which: i32, corner: i32, size: i32| {
                let at = (part(seed, which) * size as f32) as i32;
                ((at - corner).rem_euclid(size) - MARGIN) as f32
            };
            let land = (
                place(1, view.corner.0, area.0),
                place(2, view.corner.1, area.1),
            );
            if gone >= FALLS {
                let age = (gone - FALLS) / (1.0 - FALLS);
                drops.extend(self.splash(land, age, view, ground));
                continue;
            }
            // Where it shows so high up, as the view goes on: from the middle outwards.
            let seen = |high: f32, ago: f32| {
                let at = |land: f32, wind: f32, goes: f32, middle: f32| {
                    middle + (land + wind * high + goes * ago - middle) / (1.0 - high)
                };
                (
                    at(land.0, WIND.0, view.goes.0, middle.0),
                    at(land.1, WIND.1, view.goes.1, middle.1),
                )
            };
            let high = FROM * (1.0 - gone / FALLS);
            let ticks = LONG / FROM * FALLS * lasts;
            let (head, tail) = (seen(high, 0.0), seen(high + LONG, ticks * 0.6));
            let bright = (gone / FALLS * 5.0).min(1.0) * (60.0 + 80.0 * part(seed, 3));
            let shows = (1.1 + 1.5 * high, bright * (1.0 - 0.7 * high));
            drops.extend(self.streak_of_rain(head, tail, shows));
        }
        *self.layer.rain(left) = drops;
    }

    /// A line from `head`, where it is brightest, to `tail`, so wide to each side; if any of it is in
    /// the picture.
    fn streak_of_rain(
        &self,
        head: Point,
        tail: Point,
        (wide, bright): (f32, f32),
    ) -> Option<Raindrop> {
        let is_in = |a: f32, b: f32, from: usize, to: usize| {
            a.max(b) >= from as f32 && a.min(b) < to as f32
        };
        let is_there =
            is_in(head.0, tail.0, self.left, self.width) && is_in(head.1, tail.1, 0, self.height());
        is_there.then(|| Raindrop::streak(head, tail, (wide, bright), self.height()))
    }

    /// A drop that has landed at `at`, `age` of its splash gone; if that is on the ground in the
    /// picture.
    fn splash(&self, at: Point, age: f32, view: &View, ground: &Ground) -> Option<Raindrop> {
        let square = |at: f32, corner: i32| (at as i32 + corner).div_euclid(CELL as i32);
        let place = (square(at.0, view.corner.0), square(at.1, view.corner.1));
        let place = ground.square(place).filter(|&place| !ground.walls[place])?;
        let deep = ground.water.deep[place] > PUDDLE + 6;
        let (far, wide) = if deep {
            (2.0 + RINGS.1 * age, 1.3)
        } else {
            (1.0 + RINGS.0 * age, 1.1)
        };
        let bright = (1.0 - age) * (1.0 - age) * if deep { 105.0 } else { 80.0 };
        let out = far + wide;
        let from = |at: f32| (at - out).max(self.left as f32) as usize;
        let columns = from(at.0)..((at.0 + out).max(0.0) as usize + 1).min(self.width);
        let middle = (at.0 as usize, at.1.max(0.0) as usize);
        let is_there = columns.contains(&middle.0) && middle.1 < self.height();
        let is_out = columns.is_empty() || is_there && self.layer.is_high(middle.0, middle.1);
        (!is_out).then(|| Raindrop::ring(at, far, (wide, bright), self.height()))
    }
}
