//! The drops of the rain over a picture ([`super::sky`]). The picture is given where they are, and
//! they are drawn as its rows are turned into colours, a few rows at a time: so the drops of one
//! part of it need nothing of another, and there is no picture of them all to be cleared, written
//! and read again for each frame.

use std::ops::Range;

use super::lamps::{Point, TALL, whole};
use super::plane::Plane;

/// A drop, and the picture's rows it is in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Raindrop {
    rows: Range<usize>,
    shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// A line from its head, where it is brightest, to its tail, so wide to each side.
    Streak {
        head: Point,
        tail: Point,
        wide: f32,
        bright: f32,
    },
    /// A ring round where it has landed, so far from there and so wide to each side.
    Ring {
        at: Point,
        far: f32,
        wide: f32,
        bright: f32,
    },
}

impl Raindrop {
    /// One that falls from `tail` to `head`, `wide` to each side and so `bright`, in a picture so
    /// `high`.
    pub(crate) fn streak(
        head: Point,
        tail: Point,
        (wide, bright): (f32, f32),
        high: usize,
    ) -> Raindrop {
        let (top, foot) = (head.1.min(tail.1) - wide, head.1.max(tail.1) + wide);
        let high = high as f32;
        Raindrop {
            rows: top.clamp(0.0, high) as usize..foot.clamp(0.0, high - 1.0) as usize + 1,
            shape: Shape::Streak {
                head,
                tail,
                wide,
                bright,
            },
        }
    }

    /// The splash of one that has landed at `at`, the same.
    pub(crate) fn ring(at: Point, far: f32, (wide, bright): (f32, f32), high: usize) -> Raindrop {
        let out = (far + wide) / TALL;
        let (top, foot) = ((at.1 - out).max(0.0), (at.1 + out).max(0.0));
        Raindrop {
            rows: top as usize..(foot as usize + 1).min(high),
            shape: Shape::Ring {
                at,
                far,
                wide,
                bright,
            },
        }
    }

    /// What of it is in `rows` of the picture from column `first` on, into `rain`, whose first row
    /// is the first of those: as bright as it is there, or as what is there already.
    pub(super) fn draw(&self, rows: Range<usize>, first: usize, rain: &mut Plane) {
        let top = rows.start;
        let rows = self.rows.start.max(top)..self.rows.end.min(rows.end);
        if rows.is_empty() {
            return;
        }
        match self.shape {
            Shape::Streak {
                head,
                tail,
                wide,
                bright,
            } => {
                let (dx, dy) = (tail.0 - head.0, tail.1 - head.1);
                // Row by row what of it is there: a flat one has long pieces, a steep one short ones.
                let long = (dx * dx + dy * dy).max(1.0);
                let length = long.sqrt();
                // How far a row's piece reaches to each side of the line's middle.
                let reach = if dy.abs() < 0.01 {
                    f32::MAX
                } else {
                    (wide + 0.5) * length / dy.abs()
                };
                let ends = (head.0.min(tail.0) - wide, head.0.max(tail.0) + wide);
                for y in rows {
                    let down = y as f32 + 0.5 - head.1;
                    let middle = head.0 + if dy.abs() < 0.01 { 0.0 } else { down / dy * dx };
                    let from = (middle - reach).max(ends.0).max(first as f32);
                    let to = (middle + reach).min(ends.1).min(rain.width() as f32 - 1.0);
                    if from > to {
                        continue;
                    }
                    brighten(rain, y - top, from as usize..to as usize + 1, |x| {
                        let across = x - head.0;
                        let along = ((across * dx + down * dy) / long).clamp(0.0, 1.0);
                        let off = ((across * dy - down * dx) / length).abs();
                        (wide + 0.5 - off).clamp(0.0, 1.0) * (1.0 - along) * bright
                    });
                }
            }
            Shape::Ring {
                at,
                far,
                wide,
                bright,
            } => {
                for y in rows {
                    let dy = (y as f32 + 0.5 - at.1) * TALL;
                    // Where the row meets the ring's outside and its hole, and a pixel more.
                    let meets = |far: f32| (far * far - dy * dy).max(0.0).sqrt();
                    let (out, hole) = (meets(far + wide) + 1.0, meets((far - wide).max(0.0)) - 1.0);
                    let column = |x: f32| (x.max(first as f32) as usize).min(rain.width());
                    let sides = if hole > 1.0 {
                        [
                            column(at.0 - out)..column(at.0 - hole + 1.0),
                            column(at.0 + hole)..column(at.0 + out + 1.0),
                        ]
                    } else {
                        [column(at.0 - out)..column(at.0 + out + 1.0), 0..0]
                    };
                    for columns in sides {
                        brighten(rain, y - top, columns, |x| {
                            let dx = x - at.0;
                            let off = ((dx * dx + dy * dy).sqrt() - far).abs();
                            (wide - off).clamp(0.0, 1.0) * bright
                        });
                    }
                }
            }
        }
    }
}

/// `columns` of row `y` of `rain` at least as bright as `much` says of each pixel's middle.
#[inline]
fn brighten(rain: &mut Plane, y: usize, columns: Range<usize>, much: impl Fn(f32) -> f32) {
    if columns.is_empty() {
        return;
    }
    let first = columns.start as i32;
    for (x, there) in (first..).zip(rain.written(y, columns)) {
        *there = (*there).max(whole(much(x as f32 + 0.5)));
    }
}
