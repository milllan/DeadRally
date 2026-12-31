//! The rain over an HD race: drops that fall towards the ground as the view sees them from above,
//! and splash where they land. Each drop's place and time are numbers of its own and the
//! weather's clock, so there is nothing to keep, and it is where it should be at any moment
//! between two ticks.

use super::super::HEIGHT;
use super::super::picture::Picture;
use super::super::slick::{Point, TALL, mixed, part};
use super::ground::Ground;
use crate::layer::{CELL, PUDDLE};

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
                self.splash(land, age, view, ground);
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
            self.streak_of_rain(head, tail, (1.1 + 1.5 * high, bright * (1.0 - 0.7 * high)));
        }
    }

    /// A line from `head`, where it is brightest, to `tail`, so wide to each side.
    fn streak_of_rain(&mut self, head: Point, tail: Point, (wide, bright): (f32, f32)) {
        let (dx, dy) = (tail.0 - head.0, tail.1 - head.1);
        let (first, height) = (self.left as f32, self.height() as f32);
        let is_out = |a: f32, b: f32, from: f32, to: f32| a.max(b) < from || a.min(b) >= to;
        if is_out(head.0, tail.0, first, self.width as f32) || is_out(head.1, tail.1, 0.0, height) {
            return;
        }
        // Row by row what of it is there: a flat one has long pieces, a steep one short ones.
        let (top, foot) = (head.1.min(tail.1) - wide, head.1.max(tail.1) + wide);
        let long = (dx * dx + dy * dy).max(1.0);
        let length = long.sqrt();
        // How far a row's piece reaches to each side of the line's middle.
        let reach = if dy.abs() < 0.01 {
            f32::MAX
        } else {
            (wide + 0.5) * length / dy.abs()
        };
        let rows = top.clamp(0.0, height) as usize..(foot.clamp(0.0, height - 1.0) as usize + 1);
        let ends = (head.0.min(tail.0) - wide, head.0.max(tail.0) + wide);
        for y in rows {
            let down = y as f32 + 0.5 - head.1;
            let middle = head.0 + if dy.abs() < 0.01 { 0.0 } else { down / dy * dx };
            let from = (middle - reach).max(ends.0).max(first);
            let to = (middle + reach).min(ends.1).min(self.width as f32 - 1.0);
            if from > to {
                continue;
            }
            let columns = from as usize..to as usize + 1;
            let first = columns.start;
            for (x, there) in (first..).zip(self.layer.rain(y, columns)) {
                let across = x as f32 + 0.5 - head.0;
                let along = ((across * dx + down * dy) / long).clamp(0.0, 1.0);
                let off = ((across * dy - down * dx) / length).abs();
                let much = (wide + 0.5 - off).clamp(0.0, 1.0) * (1.0 - along) * bright;
                *there = (*there).max(much as u8);
            }
        }
    }

    /// A drop that has landed at `at`, `age` of its splash gone.
    fn splash(&mut self, at: Point, age: f32, view: &View, ground: &Ground) {
        let square = |at: f32, corner: i32| (at as i32 + corner).div_euclid(CELL as i32);
        let place = (square(at.0, view.corner.0), square(at.1, view.corner.1));
        let Some(place) = ground.square(place).filter(|&place| !ground.walls[place]) else {
            return;
        };
        let deep = ground.water[place] > PUDDLE + 6;
        let (far, wide) = if deep {
            (2.0 + RINGS.1 * age, 1.3)
        } else {
            (1.0 + RINGS.0 * age, 1.1)
        };
        let bright = (1.0 - age) * (1.0 - age) * if deep { 105.0 } else { 80.0 };
        let out = far + wide;
        let from = |at: f32, by: f32, first: usize| (at - by).max(first as f32) as usize;
        let to = |at: f32, by: f32, size: usize| ((at + by).max(0.0) as usize + 1).min(size);
        let columns = from(at.0, out, self.left)..to(at.0, out, self.width);
        let middle = (at.0 as usize, at.1.max(0.0) as usize);
        let is_there = columns.contains(&middle.0) && middle.1 < self.height();
        if columns.is_empty() || is_there && self.layer.is_high(middle.0, middle.1) {
            return;
        }
        for y in from(at.1, out / TALL, 0)..to(at.1, out / TALL, self.height()) {
            let dy = (y as f32 + 0.5 - at.1) * TALL;
            let first = columns.start;
            for (x, there) in (first..).zip(self.layer.rain(y, columns.clone())) {
                let dx = x as f32 + 0.5 - at.0;
                let off = ((dx * dx + dy * dy).sqrt() - far).abs();
                let much = (wide - off).clamp(0.0, 1.0) * bright;
                *there = (*there).max(much as u8);
            }
        }
    }
}
