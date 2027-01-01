//! How the slick look's effects get into the picture: small pictures of heat, turned and
//! stretched to any size as they are painted, and thin streaks.

use std::ops::Range;

use super::super::picture::Picture;
use super::ramp::{self, Ramp};
use crate::layer::{Pixel, TALL};

/// The places in a stamp are in so many parts of its pixels.
const ONE: f32 = 65_536.0;

/// Whether `entry` is one of the palette's black ones, or the darkest brown, in which a crater's
/// edge is.
#[inline]
fn is_black(entry: u8) -> bool {
    entry <= 4 || entry == 80
}

/// A picture of heat, 0 to 255; its outermost pixels are cold.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stamp {
    width: usize,
    height: usize,
    /// How much of its height there is anything in at its left side and at its right one, and
    /// evenly from the one to the other in between.
    ends: (f32, f32),
    /// Whether it is so soft that the heat of the nearest of its pixels will do for a place
    /// between them.
    soft: bool,
    heat: Vec<u8>,
}

/// Where a stamp goes: its middle in the picture, the way its right points (a length of 1), and
/// half its width and height.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub(super) at: (f32, f32),
    pub(super) turn: (f32, f32),
    pub(super) half: (f32, f32),
}

/// What of a row of the picture a stamp covers: where in the stamp the row's column 0 would be, and
/// how much further each next one, in [`ONE`]ths of its pixels. Not from the first one covered, as
/// that depends on where the picture is cut, and what is painted must not.
pub(super) struct Row {
    pub(super) y: usize,
    pub(super) columns: Range<usize>,
    pub(super) from: (i32, i32),
    pub(super) step: (i32, i32),
}

impl Row {
    /// Where the pixel in column `x` is in the stamp.
    #[inline]
    pub(super) fn at(&self, x: usize) -> (i32, i32) {
        // Past 32 bits on the way it is right again at the end.
        let on = |from: i32, step: i32| from.wrapping_add(step.wrapping_mul(x as i32));
        (on(self.from.0, self.step.0), on(self.from.1, self.step.1))
    }
}

/// The whole numbers from `from` up to `to` that are in `first..end`.
pub(super) fn inside((from, to): (f32, f32), first: usize, end: usize) -> Range<usize> {
    let whole = |at: f32| at.ceil().clamp(first as f32, end as f32) as usize;
    let from = whole(from);
    from..whole(to).max(from)
}

impl Stamp {
    /// What `heat` (0 to 1) gives for each place from (-1, -1) to (1, 1).
    pub(super) fn of(width: usize, height: usize, heat: impl Fn(f32, f32) -> f32) -> Stamp {
        let place = |at: usize, size: usize| (at as f32 + 0.5) / size as f32 * 2.0 - 1.0;
        let pixel = |at: usize| {
            let (x, y) = (at % width, at / width);
            if x == 0 || y == 0 || x + 1 == width || y + 1 == height {
                return 0;
            }
            (heat(place(x, width), place(y, height)).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        };
        Stamp {
            width,
            height,
            ends: (1.0, 1.0),
            soft: false,
            heat: (0..width * height).map(pixel).collect(),
        }
    }

    /// The same, but nothing is painted past these [`Stamp::ends`].
    pub(super) fn within(self, ends: (f32, f32)) -> Stamp {
        Stamp { ends, ..self }
    }

    /// The same, but it is [`Stamp::soft`].
    pub(super) fn soft(self) -> Stamp {
        Stamp { soft: true, ..self }
    }

    /// The rows it covers at `place` of a picture so wide and high, from column `left` on.
    pub(super) fn rows(
        &self,
        Place { at, turn, half }: Place,
        (left, width, height): (usize, usize, usize),
    ) -> impl Iterator<Item = Row> + use<> {
        let reach = |a: f32, b: f32| a.abs() * half.0 + b.abs() * half.1;
        let (across, down) = (reach(turn.0, turn.1), reach(turn.1, turn.0) / TALL);
        let columns = inside((at.0 - across, at.0 + across), left, width);
        // How far a step to the right goes in the stamp, whose sides are at -1 and 1.
        let step = (turn.0 / half.0, -turn.1 / half.1);
        let size = (self.width as f32 * 0.5, self.height as f32 * 0.5);
        let ends = self.ends;
        let shown = half.0 >= 0.5 && half.1 >= 0.5 && !columns.is_empty();
        let rows = inside((at.1 - down, at.1 + down), 0, height);
        rows.filter(move |_| shown).filter_map(move |y| {
            let dy = (y as f32 + 0.5 - at.1) * TALL;
            let start = (dy * turn.1 / half.0, dy * turn.0 / half.1);
            // Where on this row it is between its sides, both ways.
            let (mut from, mut to) = (-across, across);
            // Its sides: how far inside each this row starts, and what a step to the right adds.
            let (middle, slant) = ((ends.0 + ends.1) / 2.0, (ends.1 - ends.0) / 2.0);
            let slanting = (middle + start.0 * slant, step.0 * slant);
            for (inside, more) in [
                (1.0 + start.0, step.0),
                (1.0 - start.0, -step.0),
                (slanting.0 + start.1, slanting.1 + step.1),
                (slanting.0 - start.1, slanting.1 - step.1),
            ] {
                if more.abs() < 1e-6 {
                    if inside <= 0.0 {
                        to = from;
                    }
                } else if more > 0.0 {
                    from = from.max(-inside / more);
                } else {
                    to = to.min(-inside / more);
                }
            }
            let columns = inside((at.0 + from, at.0 + to), columns.start, columns.end);
            let place = |start: f32, step: f32, size: f32| {
                let from = (start + (0.5 - at.0) * step + 1.0) * size - 0.5;
                let whole = |part: f32| (f64::from(part) * f64::from(ONE)) as i64 as i32;
                (whole(from), whole(step * size))
            };
            let (u, du) = place(start.0, step.0, size.0);
            let (v, dv) = place(start.1, step.1, size.1);
            (!columns.is_empty()).then_some(Row {
                y,
                columns,
                from: (u, v),
                step: (du, dv),
            })
        })
    }

    /// The heat at a place in it ([`Row::at`]): that of the nearest pixel.
    #[inline]
    pub(super) fn near(&self, (u, v): (i32, i32)) -> u8 {
        let on = |at: i32, size: usize| {
            let at = at.wrapping_add(0x8000) >> 16;
            at.clamp(0, size as i32 - 1)
        };
        let row = on(v, self.height).wrapping_mul(self.width as i32);
        self.heat[row.wrapping_add(on(u, self.width)) as usize]
    }

    /// The same between the four pixels round it.
    #[inline]
    fn between(&self, (u, v): (i32, i32)) -> u8 {
        let x = (u >> 16).clamp(0, self.width as i32 - 2);
        let y = (v >> 16).clamp(0, self.height as i32 - 2);
        let at = y.wrapping_mul(self.width as i32).wrapping_add(x) as usize;
        let (right, below) = (u as u32 >> 8 & 0xFF, v as u32 >> 8 & 0xFF);
        // None of these sums is past its bits; to check that takes as long as they do.
        let mix = |line: &[u8]| {
            (u32::from(line[0]).wrapping_mul(256 - right))
                .wrapping_add(u32::from(line[1]).wrapping_mul(right))
        };
        let above = mix(&self.heat[at..at + 2]).wrapping_mul(256 - below);
        let under = mix(&self.heat[at + self.width..at + self.width + 2]).wrapping_mul(below);
        (above.wrapping_add(under) >> 16) as u8
    }
}

/// `new` over what the layer has: as much of that shows as `new` does not hide, and the lights add
/// up in the brighter one's colour, as a pixel has one.
#[inline]
fn over(under: &mut Pixel, [entry, light, hides]: Pixel) {
    let [colour, lit, hidden] = *under;
    if lit | hidden == 0 {
        *under = [entry, light, hides];
        return;
    }
    // By 255, rounded to the nearest.
    let left = |of: u8| {
        let part = u16::from(of)
            .wrapping_mul(u16::from(!hides))
            .wrapping_add(128);
        (part.wrapping_add(part >> 8) >> 8) as u8
    };
    // Light in black is none: a crater's edge would show through the smoke over it.
    let lit = if is_black(colour) { 0 } else { left(lit) };
    let colour = if lit >= light { colour } else { entry };
    *under = [colour, lit.saturating_add(light), !left(!hidden)];
}

impl Picture {
    /// `stamp` at `place`, its heat shown as `ramp` has it.
    pub(super) fn stamp(&mut self, stamp: &Stamp, ramp: &Ramp, place: Place) {
        let size = (self.left, self.width, self.height());
        for row in stamp.rows(place, size) {
            if stamp.soft {
                self.shades(row.y, row.columns.clone(), ramp, |x| stamp.near(row.at(x)));
            } else {
                self.shades(row.y, row.columns.clone(), ramp, |x| {
                    stamp.between(row.at(x))
                });
            }
        }
    }

    /// `ramp`'s shade of the `heat` at each column of `columns` of row `y`.
    #[inline(always)]
    fn shades(&mut self, y: usize, columns: Range<usize>, ramp: &Ramp, heat: impl Fn(usize) -> u8) {
        /// As many as the layer keeps together.
        const AT_ONCE: usize = 16;
        let ground = &mut self.pixels[y * self.width..][..self.width];
        let mut first = columns.start;
        while first < columns.end {
            let end = (first / AT_ONCE * AT_ONCE + AT_ONCE).min(columns.end);
            let mut heats = [0; AT_ONCE];
            let heats = &mut heats[..end - first];
            for (heat_of, x) in heats.iter_mut().zip(first..) {
                *heat_of = heat(x);
            }
            // Much of it is cold, at its corners and between its flames.
            if heats.iter().any(|&heat| ramp.of(heat).shows()) {
                self.layer.paint(y, first..end, |x, pixels, covered| {
                    let shades = heats[x - first..].iter().map(|&heat| ramp.of(heat));
                    let ground = ground[x..].iter_mut().zip(shades);
                    for ((ground, shade), (pixel, covered)) in
                        ground.zip(pixels.iter_mut().zip(covered))
                    {
                        let is_less = (shade.under, shade.over[1]) <= (Some(*ground), pixel[1]);
                        if ramp::is_burning(*ground) && ramp::is_fire(shade) && is_less {
                            // What burns hotter shows, or one flame would have the other's dark
                            // edge.
                            continue;
                        }
                        if let Some(under) = shade.under {
                            (*ground, *pixel, *covered) = (under, shade.over, 1);
                        } else if shade.over[1] != 0 {
                            over(pixel, shade.over);
                        }
                    }
                });
            }
            first = end;
        }
    }

    /// A streak from `from` to `to`, `wide` to each side, hottest at its end and cold at its
    /// start.
    pub(super) fn streak(&mut self, from: (f32, f32), to: (f32, f32), wide: f32, ramp: &Ramp) {
        let (along, up) = (to.0 - from.0, (to.1 - from.1) * TALL);
        let length = (along * along + up * up).sqrt();
        if length < 0.5 {
            return;
        }
        let way = (along / length, up / length);
        let ends = |a: f32, b: f32, wide: f32| (a.min(b) - wide, a.max(b) + wide);
        let columns = inside(ends(from.0, to.0, wide), self.left, self.width);
        for y in inside(ends(from.1, to.1, wide), 0, self.height()) {
            let dy = (y as f32 + 0.5 - from.1) * TALL;
            // Where the row is near the streak's line.
            let row = if way.1.abs() < 0.05 {
                columns.clone()
            } else {
                let middle = from.0 + dy * way.0 / way.1;
                let near = wide / way.1.abs();
                inside((middle - near, middle + near), columns.start, columns.end)
            };
            self.shades(y, row, ramp, |x| {
                let dx = x as f32 + 0.5 - from.0;
                let on = dx * way.0 + dy * way.1;
                let off = (dx * way.1 - dy * way.0).abs() / wide;
                // Round at its hot end.
                let past = ((on - length) / wide).max(0.0);
                let near = (1.0 - off * off - past * past).max(0.0);
                ((on / length).clamp(0.0, 1.0) * near * 255.0) as u8
            });
        }
    }
}
