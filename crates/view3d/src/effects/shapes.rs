//! The effects' pictures, drawn by code as the race loads: how thick or hot each is at a place, and
//! how light. None of them is the original's; their colours come from its palette ([`super::colours`]).

use super::space::{mixed, part, smooth};

/// A picture's side in pixels, and its levels.
pub const SIDE: usize = 128;
pub const LEVELS: u32 = 6;

/// The pictures one after another: the first of each kind, and how many there are.
pub const PUFFS: (u32, u32) = (0, 6);
pub const BALLS: (u32, u32) = (6, 4);
pub const JETS: (u32, u32) = (10, 4);
pub const FLASHES: (u32, u32) = (14, 4);
pub const GLOW: u32 = 18;
pub const STREAK: u32 = 19;
pub const RING: u32 = 20;
pub const BEAM: u32 = 21;
pub const DROPS: (u32, u32) = (22, 3);
pub const CLOD: u32 = 25;
pub const FIRES: (u32, u32) = (26, 24);
pub const COUNT: u32 = FIRES.0 + FIRES.1;

const NUMBERS: i32 = 64;

/// Hills and hollows of 0 to 1, about one to each whole step (`race/hd/slick/noise.rs`).
struct Noise(Vec<f32>);

impl Noise {
    fn new() -> Noise {
        let numbers = (0..NUMBERS * NUMBERS).map(|at| part(mixed(at, 1), 0));
        Noise(numbers.collect())
    }

    /// They come again after `again` steps down.
    fn hills(&self, (x, y): (f32, f32), again: i32, seed: i32) -> f32 {
        let (left, top) = (x.floor(), y.floor());
        let (right, down) = (smooth(0.0, 1.0, x - left), smooth(0.0, 1.0, y - top));
        let row = |dy: i32| {
            let row = (top as i32 + dy).rem_euclid(again) + seed;
            let height = |dx: i32| {
                let column = left as i32 + dx + seed * 7;
                self.0[((row & (NUMBERS - 1)) * NUMBERS + (column & (NUMBERS - 1))) as usize]
            };
            height(0) + (height(1) - height(0)) * right
        };
        let above = row(0);
        above + (row(1) - above) * down
    }

    fn rough(&self, (x, y): (f32, f32), again: i32, seed: i32) -> f32 {
        let sizes = [(1.0, 1, 0.55), (2.0, 2, 0.3), (4.0, 4, 0.15)];
        let sum = sizes.map(|(finer, times, much)| {
            self.hills((x * finer, y * finer), again * times, seed + 5 * times) * much
        });
        sum.iter().sum()
    }
}

/// A place in a picture: `x` to its right and `y` up, -1 to 1.
type At = (f32, f32);
/// How thick it is there, and how light.
type Shade = (f32, f32);

/// Smoke: round heaps on each other, lit from above, thin at its edge and with holes in it.
fn puff(noise: &Noise, which: i32) -> impl Fn(At) -> Shade {
    let seed = mixed(which, 77);
    let heaps: Vec<[f32; 3]> = (0..15)
        .map(|heap| {
            let round = part(seed, heap) * std::f32::consts::TAU;
            let far = 0.56 * part(seed, heap + 40).sqrt();
            let size = 0.2 + 0.2 * part(seed, heap + 80) + 0.12 * (0.56 - far);
            [round.cos() * far, round.sin() * far, size]
        })
        .collect();
    move |(x, y)| {
        let sway = noise.rough((x * 2.2 + 9.0 + which as f32 * 3.0, y * 2.2 + 5.0), 64, 3) - 0.5;
        let fine = noise.rough((x * 5.5 + which as f32, y * 5.5 + 17.0), 64, 21) - 0.5;
        let (px, py) = (x + sway * 0.34, y + fine * 0.22);
        let (mut thick, mut light, mut whole) = (0.0, 0.0, 0.0);
        for [hx, hy, size] in &heaps {
            let (dx, dy) = ((px - hx) / size, (py - hy) / size);
            let left = 1.0 - dx * dx - dy * dy;
            if left > 0.0 {
                let high = left.sqrt();
                thick += high * size;
                // From the upper left, as the original's buildings are lit.
                let facing = 0.5 + 0.5 * (-0.42 * dx + 0.72 * dy + 0.5 * high);
                let near = high * high * high;
                light += facing * near;
                whole += near;
            }
        }
        let edge = smooth(1.0, 0.72, (x * x + y * y).sqrt());
        let light = if whole > 0.0 { light / whole } else { 0.5 };
        let body = smooth(1.0, 0.25, (x * x + y * y).sqrt() + sway * 0.7);
        let thick =
            (0.62 * smooth(0.0, 0.9, thick * 1.1) + 0.38 * body) * edge * (0.86 + 0.8 * fine);
        (thick, light + fine * 0.35)
    }
}

/// Fire on its foot, licking up into tongues (`race/hd/slick/shapes.rs`, a little slimmer).
fn fire(noise: &Noise, which: i32) -> impl Fn(At) -> Shade {
    const AGAIN: i32 = 4;
    let risen = which as f32 / FIRES.1 as f32 * AGAIN as f32;
    move |(x, y)| {
        let up = (y + 1.0) / 2.0;
        let sway = noise.rough((x * 0.9 + 7.0, risen - y * 1.1), AGAIN, 11) - 0.5;
        let rough = noise.rough((x * 2.4 + 3.0, risen - y * 1.6), AGAIN, 9) - 0.5;
        let x = x + sway * 1.25 * up;
        let (across, down) = (x / 0.72, (up - 0.27) / if up < 0.27 { 0.27 } else { 0.7 });
        let body = 1.0 - (across * across + down * down);
        let heat = body * 0.9 + rough * (0.95 + 2.3 * up) + 0.02;
        let heat = heat * smooth(1.0, 0.84, up) * smooth(1.0, 0.8, x.abs());
        (heat, 0.5)
    }
}

/// A ball of fire that comes apart as it cools.
fn ball(noise: &Noise, which: i32) -> impl Fn(At) -> Shade {
    move |(x, y)| {
        let from = (x * x + y * y).sqrt();
        let at = which as f32 * 11.0;
        let rough = noise.rough((x * 4.6 + at, y * 4.6 + 20.0), 64, 41) - 0.5;
        let aside = ((x - 0.16) * (x - 0.16) + (y - 0.1) * (y - 0.1)).sqrt();
        let heat = smooth(0.98, 0.1, from + rough * 0.75) * (0.86 - 0.3 * aside + rough * 1.6);
        (heat, 0.5 + rough)
    }
}

/// A jet up from its nozzle.
fn jet(noise: &Noise, which: i32) -> impl Fn(At) -> Shade {
    move |(x, y)| {
        let along = (y + 1.0) / 2.0;
        let rough = noise.rough((x * 1.6 + 8.0, along * 4.0 + which as f32 * 9.0), 64, 23) - 0.5;
        let left = 1.0 - along;
        let wide = 0.8 * (0.12 + 0.88 * left * (0.55 + 0.45 * left)) * smooth(-0.1, 0.1, along);
        let body = 1.0 - (x / wide) * (x / wide);
        if body <= 0.0 {
            return (0.0, 0.5);
        }
        let knots = (along * 25.0).cos() * 0.14 * left;
        let heat = 1.25 - 0.6 * along + knots + rough * 1.1 * along;
        (
            body * heat * smooth(1.0, 0.25, along) * smooth(0.0, 0.06, along),
            0.5,
        )
    }
}

/// A muzzle's flash up from the muzzle: a tongue, ragged, and what comes out to its sides.
fn flash(noise: &Noise, which: i32) -> impl Fn(At) -> Shade {
    move |(x, y)| {
        let on = (y + 1.0) / 2.0;
        let sway = noise.rough((on * 2.6 + which as f32 * 5.0, 4.0), 64, 31) - 0.5;
        let rough = noise.rough((x * 3.4 + 9.0, y * 2.2 + which as f32 * 5.0), 64, 37) - 0.5;
        let off = x + sway * 0.5 * on;
        // Wide just off the muzzle, then thin.
        let wide = 0.13 + 0.42 * (-(on - 0.2) * (on - 0.2) / 0.016).exp() + 0.2 * (1.0 - on);
        let tongue = 1.0 - (off / wide) * (off / wide);
        let heat = tongue * (1.25 - 0.95 * on) + rough * (0.7 + 0.9 * on);
        (
            heat * smooth(0.0, 0.07, on) * smooth(1.0, 0.75, on) * smooth(1.0, 0.85, x.abs()),
            0.5,
        )
    }
}

/// Water thrown up out of a puddle: a torn sheet that opens upwards, and drops off its rim.
fn drops(noise: &Noise, which: i32) -> impl Fn(At) -> Shade {
    let seed = mixed(which, 991);
    let dots: Vec<[f32; 3]> = (0..70)
        .map(|dot| {
            let aside = part(seed, dot) * 2.0 - 1.0;
            let high =
                0.95 * (1.0 - 0.4 * aside * aside) * part(seed, dot + 100).sqrt() * 1.6 - 0.75;
            let size = 0.012 + 0.034 * part(seed, dot + 200) * part(seed, dot + 300);
            [aside * 0.9, high, size]
        })
        .collect();
    move |(x, y)| {
        let up = (y + 1.0) / 2.0;
        // Along the ways it flies, out from its foot.
        let ray = x / (0.35 + 0.65 * up);
        let rays = noise.rough((ray * 7.0 + which as f32 * 7.0, up * 1.6 + 30.0), 64, 13);
        let fine = noise.rough((ray * 19.0 + 3.0, up * 5.0 + which as f32 * 3.0), 64, 29);
        let rim = 0.72 * (1.0 - 0.5 * ray * ray) * (0.45 + 1.0 * rays);
        let sheet = smooth(rim + 0.12, rim - 0.4, up) * smooth(1.0, 0.7, ray.abs());
        let torn = sheet * (0.25 + 1.1 * fine) * (0.35 + 0.65 * smooth(0.0, 0.5, up));
        let drop = |[dx, dy, size]: &[f32; 3]| {
            let (ax, ay) = ((x - dx) / size, (y - dy) / size / 2.2);
            (1.4 - (ax * ax + ay * ay).sqrt()).clamp(0.0, 1.0)
        };
        let drop = dots.iter().map(drop).fold(0.0, f32::max) * smooth(0.98, 0.9, x.abs());
        let thick = (torn * 0.8).max(drop * 0.85) * smooth(0.0, 0.05, up);
        (thick, 0.35 + 0.5 * fine + 0.3 * drop)
    }
}

/// One number for a place from its middle out.
fn round(of: impl Fn(f32) -> f32) -> impl Fn(At) -> Shade {
    move |(x, y)| (of((x * x + y * y).sqrt()), 0.5)
}

/// All of them, each with its levels, two bytes a pixel.
pub fn all() -> Vec<Vec<Vec<u8>>> {
    let noise = Noise::new();
    let mut pictures = Vec::with_capacity(COUNT as usize);
    let mut draw = |of: &dyn Fn(At) -> Shade| pictures.push(levels(of));
    let kinds = |(_, count): (u32, u32)| 0..count as i32;
    kinds(PUFFS).for_each(|which| draw(&puff(&noise, which)));
    kinds(BALLS).for_each(|which| draw(&ball(&noise, which)));
    kinds(JETS).for_each(|which| draw(&jet(&noise, which)));
    kinds(FLASHES).for_each(|which| draw(&flash(&noise, which)));
    draw(&round(|far| {
        let left = (1.0 - far).max(0.0);
        left * left * (0.35 + 0.65 * left * left)
    }));
    // A streak is brightest at its head, which is up.
    draw(&|(x, y)| {
        let along = (y + 1.0) / 2.0;
        let wide = smooth(0.0, 0.35, along) * smooth(1.0, 0.86, along).max(0.05);
        let aside = (1.0 - (x / wide.max(0.05)) * (x / wide.max(0.05))).max(0.0);
        (aside * along.powf(1.4) * smooth(1.0, 0.94, along), 0.5)
    });
    draw(&round(|far| {
        let off = (far - 0.8) / if far < 0.8 { 0.3 } else { 0.13 };
        (1.0 - off * off).max(0.0)
    }));
    // A lamp's light in the air.
    draw(&|(x, y)| {
        let along = (y + 1.0) / 2.0;
        let wide = 0.1 + 0.86 * along;
        let off = (1.0 - (x / wide) * (x / wide)).max(0.0);
        let left = 1.0 - along;
        (off * off * left * left * smooth(0.0, 0.03, along), 0.5)
    });
    kinds(DROPS).for_each(|which| draw(&drops(&noise, which)));
    draw(&|(x, y)| {
        let rough = noise.rough((x * 1.8 + 3.0, y * 1.8 + 3.0), 64, 5) - 0.5;
        let far = (x * x + y * y).sqrt() + rough * 0.9;
        (smooth(0.75, 0.6, far), 0.5 + 0.4 * (y - x) + rough)
    });
    kinds(FIRES).for_each(|which| draw(&fire(&noise, which)));
    pictures
}

fn levels(of: &dyn Fn(At) -> Shade) -> Vec<Vec<u8>> {
    let middle = |at: usize| (at as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
    let mut shades: Vec<Shade> = (0..SIDE * SIDE)
        .map(|at| of((middle(at % SIDE), -middle(at / SIDE))))
        .map(|(thick, light)| (thick.clamp(0.0, 1.0), light.clamp(0.0, 1.0)))
        .collect();
    let mut side = SIDE;
    let mut all = Vec::with_capacity(LEVELS as usize);
    for _ in 0..LEVELS {
        let byte = |part: f32| (part * 255.0 + 0.5) as u8;
        all.push(
            shades
                .iter()
                .flat_map(|&(a, b)| [byte(a), byte(b)])
                .collect(),
        );
        let half = side / 2;
        let quarter = |at: usize| {
            let (x, y) = (at % half * 2, at / half * 2);
            let four =
                [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| shades[(y + dy) * side + x + dx]);
            let mean = |of: fn(&Shade) -> f32| four.iter().map(of).sum::<f32>() / 4.0;
            (mean(|shade| shade.0), mean(|shade| shade.1))
        };
        shades = (0..half * half).map(quarter).collect();
        side = half;
    }
    all
}
