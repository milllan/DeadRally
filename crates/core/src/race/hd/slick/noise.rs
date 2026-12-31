//! Numbers that look random, the same on every system and in every run.

/// A number made of two others, for each pair another.
pub(in crate::race::hd) fn mixed(a: i32, b: i32) -> u32 {
    let mut mixed = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    mixed = (mixed ^ mixed >> 15).wrapping_mul(0x2C1B_3C6D);
    mixed = (mixed ^ mixed >> 12).wrapping_mul(0x297A_2D39);
    mixed ^ mixed >> 15
}

/// The `which`th number of 0 to 1 that belongs to `seed`.
pub(in crate::race::hd) fn part(seed: u32, which: i32) -> f32 {
    (mixed(seed as i32, which) & 0xFFFF) as f32 / 65_535.0
}

/// From 0 at `from` to 1 at `to` without a corner.
pub(in crate::race::hd) fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// How many numbers there are each way before they come again, a power of 2.
const SIDE: i32 = 64;

/// Hills and hollows. Their numbers are made once, as a fire alone asks for millions.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::race::hd) struct Noise(Vec<f32>);

impl Noise {
    pub(in crate::race::hd) fn new() -> Noise {
        let numbers = (0..SIDE * SIDE).map(|at| part(mixed(at, 1), 0));
        Noise(numbers.collect())
    }

    /// Of 0 to 1, about one to each whole step; they come again after `again` steps down.
    pub(in crate::race::hd) fn hills(&self, (x, y): (f32, f32), again: i32, seed: i32) -> f32 {
        let (left, top) = (x.floor(), y.floor());
        let (right, down) = (smooth(0.0, 1.0, x - left), smooth(0.0, 1.0, y - top));
        let row = |dy: i32| {
            let row = (top as i32 + dy).rem_euclid(again) + seed;
            let height = |dx: i32| {
                let column = left as i32 + dx + seed * 7;
                self.0[((row & (SIDE - 1)) * SIDE + (column & (SIDE - 1))) as usize]
            };
            height(0) + (height(1) - height(0)) * right
        };
        let above = row(0);
        above + (row(1) - above) * down
    }

    /// The same with smaller ones on them, three sizes in all.
    pub(in crate::race::hd) fn rough(&self, (x, y): (f32, f32), again: i32, seed: i32) -> f32 {
        let sizes = [(1.0, 1, 0.55), (2.0, 2, 0.3), (4.0, 4, 0.15)];
        let sum = sizes.map(|(finer, times, much)| {
            let place = (x * finer, y * finer);
            self.hills(place, again * times, seed + 5 * times) * much
        });
        sum.iter().sum()
    }
}
