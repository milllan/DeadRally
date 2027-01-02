//! The ground's picture without its speckles. The original mixes the colours of its road from dots of a
//! few, which from above is asphalt; from behind a car each of them is a blot as large as a plate. What
//! is drawn there, lines, kerbs, slabs and streaks, goes on in some direction, and the dots do not: so
//! each place takes the mean along those short lines through it that are the most even. In dots alone
//! all are as even, and their means together are the road's colour; on a line only the one along it is,
//! so it keeps its sides and loses their steps. How much there was of the dots is kept as a number, for
//! the grain that takes their place ([`super::noise`]).

use std::sync::Mutex;

use super::pattern::patterned;
use super::space::{Rgb, encoded_part, light, linear_part, smooth};
use crate::together::together;

/// The lines go so many ways, and so far from the middle to either side.
const WAYS: usize = 8;
const REACH: isize = 5;
/// The parts of a line that are looked at: all but its ends, and each side of the middle by itself, for
/// where something ends there.
const PARTS: [(usize, usize); 3] = [(1, 10), (0, 7), (4, 11)];
/// Two lines are as even if their variances differ by less than so many parts of the least one and of what
/// the dots there have, and this.
const AS_EVEN: [f32; 3] = [0.45, 2.0, 1.5e-4];
/// The threads' shares, in rows.
const ROWS: usize = 24;

/// A ground's colours, sRGB from 0 to 1, and as the fourth part its pattern: the root of how many times as bright
/// a place is with it ([`super::pattern`]), by [`PLAIN`].
pub struct Clean {
    width: usize,
    pixels: Vec<[f32; 4]>,
    /// How much each place was speckled.
    pub speckled: Vec<f32>,
}

/// The fourth part where there is no pattern.
pub const PLAIN: f32 = 128.0 / 255.0;

/// `of` each place, worked out on several threads, right where it stays: the largest of them is 44 MB.
fn each<T: Copy + Default + Send>(
    width: usize,
    count: usize,
    of: impl Fn(usize, usize) -> T + Sync,
) -> Vec<T> {
    let mut all = vec![T::default(); count];
    let shares = all.chunks_mut((ROWS * width).max(1)).enumerate();
    let shares: Vec<_> = shares.map(Mutex::new).collect();
    together(&shares, |share| {
        let mut share = share.lock().expect("nobody fails with it");
        let (number, places) = &mut *share;
        for (at, place) in places.iter_mut().enumerate() {
            *place = of(at % width, *number * ROWS + at / width);
        }
    });
    drop(shares);
    all
}

/// What a line sums up: its light, its colours as they are seen, and the squares of these. The eighth is
/// nothing: eight are added faster than seven.
type Sums = [f32; 8];

/// Close to e to the power of minus `x`, and much faster.
fn falls(x: f32) -> f32 {
    let part = (1.0 - x * 0.125).max(0.0);
    let part = part * part;
    let part = part * part;
    part * part
}

pub fn clean(own: &[Rgb], width: usize) -> Clean {
    let height = own.len() / width.max(1);
    let seen: Vec<Rgb> = own.iter().map(|c| c.map(encoded_part)).collect();
    let at = |x: usize, y: usize, [dx, dy]: [isize; 2]| {
        let on = |from: usize, by: isize, size: usize| from.saturating_add_signed(by).min(size - 1);
        on(y, dy, height) * width + on(x, dx, width)
    };
    let ways: [[[isize; 2]; 11]; WAYS] = std::array::from_fn(|way| {
        let (sin, cos) = (way as f32 / WAYS as f32 * std::f32::consts::PI).sin_cos();
        std::array::from_fn(|step| {
            let far = (step as isize - REACH) as f32;
            [cos, sin].map(|part| (part * far).round() as isize)
        })
    });
    // How much one pixel differs from those on both its sides, the way it does least, all in all round a
    // place: on a line or at its side that is nothing, in dots much. Of two lines through dots one may be
    // even by chance, and would be the place's colour alone.
    let squared = |[u, v, w]: Rgb| 0.3 * u * u + 0.5 * v * v + 0.2 * w * w;
    let unlike = each(width, own.len(), |x, y| {
        let here = seen[y * width + x];
        let along = |[dx, dy]: [isize; 2]| {
            let [a, b] = [[dx, dy], [-dx, -dy]].map(|off| seen[at(x, y, off)]);
            squared(std::array::from_fn(|k| here[k] - (a[k] + b[k]) * 0.5))
        };
        let ways = [[1, 0], [0, 1], [1, 1], [1, -1]].map(along);
        ways.into_iter().fold(f32::MAX, f32::min)
    });
    let near = |x: usize, y: usize, by: isize, of: &dyn Fn(usize) -> f32| {
        let places = (-by..=by).flat_map(|dy| (-by..=by).map(move |dx| [dx, dy]));
        let sum: f32 = places.map(|off| of(at(x, y, off))).sum();
        sum / ((2 * by + 1) * (2 * by + 1)) as f32
    };
    let of_place = |x: usize, y: usize| -> Rgb {
        let here = y * width + x;
        let mut lines = [[([0.0f32; 8], 0.0f32); PARTS.len()]; WAYS];
        let mut least = f32::MAX;
        for (way, lines) in ways.iter().zip(&mut lines) {
            let mut up_to: [Sums; 12] = [[0.0; 8]; 12];
            for (step, &off) in way.iter().enumerate() {
                let from = at(x, y, off);
                let ([r, g, b], [u, v, w]) = (own[from], seen[from]);
                let one = [r, g, b, u, v, w, squared([u, v, w]), 0.0];
                up_to[step + 1] = std::array::from_fn(|k| up_to[step][k] + one[k]);
            }
            for (line, &(from, to)) in lines.iter_mut().zip(&PARTS) {
                let share = 1.0 / (to - from) as f32;
                let mean: Sums = std::array::from_fn(|k| (up_to[to][k] - up_to[from][k]) * share);
                let [_, _, _, u, v, w, square, _] = mean;
                let uneven = (square - squared([u, v, w])).max(0.0);
                *line = (mean, uneven);
                least = least.min(uneven);
            }
        }
        if least == 0.0 && lines.iter().flatten().all(|line| line.1 == 0.0) {
            return seen[here];
        }
        let dots = near(x, y, 2, &|at| unlike[at]);
        let as_even = 1.0 / (AS_EVEN[0] * least + AS_EVEN[1] * dots + AS_EVEN[2]);
        let (mut sum, mut all) = ([0.0; 8], 0.0);
        for (mean, uneven) in lines.iter().flatten() {
            let much = falls((uneven - least) * as_even);
            for (sum, part) in sum.iter_mut().zip(mean) {
                *sum += part * much;
            }
            all += much;
        }
        std::array::from_fn(|k| encoded_part(sum[k] / all))
    };
    let even = each(width, own.len(), of_place);

    // What is left over are the dots; but what stands out from them over several pixels is a thing, a
    // pebble or a stud, and stays.
    let left = |at: usize| -> f32 {
        let (now, was) = (even[at], seen[at]);
        0.3 * (was[0] - now[0]) + 0.5 * (was[1] - now[1]) + 0.2 * (was[2] - now[2])
    };
    let dots = each(width, own.len(), |x, y| {
        near(x, y, 3, &|at| left(at) * left(at)).sqrt()
    });
    let pixels = each(width, own.len(), |x, y| {
        let here = y * width + x;
        let out = near(x, y, 1, &left).abs();
        let usual = (3.0 * near(x, y, 3, &|at| unlike[at])).sqrt();
        let stays = smooth(0.8, 1.5, out / (usual + 0.012));
        let of = |k: usize| even[here][k] + (seen[here][k] - even[here][k]) * stays;
        [of(0), of(1), of(2), PLAIN]
    });
    let speckled = each(width, own.len(), |x, y| {
        let here = y * width + x;
        let [u, v, w] = even[here];
        (dots[here] * 3.0 / (0.3 * u + 0.5 * v + 0.2 * w + 0.05)).min(1.0)
    });
    // What is gone now, and how much of that is a pattern.
    let gone = each(width, own.len(), |x, y| {
        let here = y * width + x;
        let [r, g, b, _] = pixels[here];
        let [u, v, w] = seen[here];
        0.3 * (u - r) + 0.5 * (v - g) + 0.2 * (w - b)
    });
    let patterned = patterned(&gone, width);
    let pixels = each(width, own.len(), |x, y| {
        let here = y * width + x;
        let [r, g, b, _] = pixels[here];
        let plain = [r, g, b].map(linear_part);
        let with: Rgb = std::array::from_fn(|k| own[here][k] - plain[k]);
        let base = light(plain) + 2e-4;
        // Leaves are drawn with lone dots too, as asphalt is, but that is never green.
        let leaves = smooth(1.15, 1.6, plain[1] / plain[0].max(plain[2]).max(1e-4));
        let times = 1.0 + light(with) * patterned[here].max(leaves) / base;
        [r, g, b, (times.max(0.0).sqrt() * PLAIN).min(1.0)]
    });
    Clean {
        width,
        pixels,
        speckled,
    }
}

impl Clean {
    /// It at twice the size, with straight lines: on a slant the original's go in steps.
    pub fn twice(&self) -> Vec<[f32; 4]> {
        /// A line's mean is taken over so many pixels of the large picture to both sides at most.
        const FAR: isize = 9;
        let smooth_one = self.enlarged();
        let (width, height) = (self.width, self.pixels.len() / self.width.max(1));
        let bright = |x: usize, y: usize| {
            let [r, g, b, _] = self.pixels[y.min(height - 1) * width + x.min(width - 1)];
            0.3 * r + 0.5 * g + 0.2 * b
        };
        // Which way it gets brighter round a place, squared, so that both sides of a line say the same.
        let ways = each(width, self.pixels.len(), |x, y| {
            let dx = bright(x + 1, y) - bright(x.saturating_sub(1), y);
            let dy = bright(x, y + 1) - bright(x, y.saturating_sub(1));
            [dx * dx, dy * dy, dx * dy]
        });
        let ways = each(width, ways.len(), |x, y| {
            let rows = y.saturating_sub(3)..(y + 4).min(height);
            let columns = x.saturating_sub(3)..(x + 4).min(width);
            let near = rows.flat_map(|y| ways[y * width..][columns.clone()].iter());
            near.fold([0.0; 3], |sum, way| {
                std::array::from_fn(|k| sum[k] + way[k])
            })
        });
        let (wide, high) = (width * 2, height * 2);
        each(wide, smooth_one.len(), |x, y| {
            let own = smooth_one[y * wide + x];
            let [xx, yy, xy] = ways[y / 2 * width + x / 2];
            let all = xx + yy;
            // How much of it goes one way: at a corner and among pebbles it does not.
            let one = smooth(0.6, 0.9, (xx - yy).hypot(2.0 * xy) / all.max(1e-6));
            if all < 0.03 || one == 0.0 {
                return own;
            }
            let (sin, cos) = (0.5 * (2.0 * xy).atan2(xx - yy)).sin_cos();
            let at = |far: f32| {
                let on = |from: usize, by: f32, size: usize| {
                    (from as f32 + by).clamp(0.0, (size - 1) as f32)
                };
                (on(x, -sin * far, wide), on(y, cos * far, high))
            };
            // No further than the line goes on the same way to both sides: a letter's stroke ends soon.
            let goes_on = |far: f32| {
                let (x, y) = at(far);
                let [xx, yy, xy] = ways[y as usize / 2 * width + x as usize / 2];
                let same = cos * cos * xx + sin * sin * yy + 2.0 * sin * cos * xy;
                xx + yy > all * 0.3 && same > (xx + yy) * 0.85
            };
            let far =
                (1..=FAR).take_while(|&far| [far, -far].iter().all(|&far| goes_on(far as f32)));
            let most = far.last().unwrap_or(0);
            let (mut sum, mut shares) = ([0.0; 4], 0.0);
            for step in -most..=most {
                let far = step as f32;
                let (px, py) = at(far);
                let (left, above) = (px as usize, py as usize);
                let share = 1.0 - (far / (most + 1) as f32).powi(2);
                for (dx, wx) in [(0, 1.0 - px.fract()), (1, px.fract())] {
                    for (dy, wy) in [(0, 1.0 - py.fract()), (1, py.fract())] {
                        let (x, y) = ((left + dx).min(wide - 1), (above + dy).min(high - 1));
                        for (sum, part) in sum.iter_mut().zip(smooth_one[y * wide + x]) {
                            *sum += part * wx * wy * share;
                        }
                    }
                }
                shares += share;
            }
            // A pattern goes every way, and is what it is.
            let of = |k: usize| own[k] + (sum[k] / shares - own[k]) * one;
            [of(0), of(1), of(2), own[3]]
        })
    }

    /// It at twice the size, smooth between its pixels.
    fn enlarged(&self) -> Vec<[f32; 4]> {
        // Half a pixel's quarter to either side, by Catmull and Rom's curve.
        const NEAR: [f32; 4] = [-0.070_312_5, 0.867_187_5, 0.226_562_5, -0.023_437_5];
        let (width, height) = (self.width, self.pixels.len() / self.width.max(1));
        let weights = |at: usize, size: usize| -> [(usize, f32); 4] {
            let way = if at.is_multiple_of(2) { -1 } else { 1 };
            std::array::from_fn(|k| {
                let by = (k as isize - 1) * way;
                ((at / 2).saturating_add_signed(by).min(size - 1), NEAR[k])
            })
        };
        let (wide, high) = (width * 2, height * 2);
        let across = each(wide, wide * height, |x, y| {
            let mut sum = [0.0; 4];
            for (from, much) in weights(x, width) {
                for (sum, part) in sum.iter_mut().zip(self.pixels[y * width + from]) {
                    *sum += part * much;
                }
            }
            sum
        });
        each(wide, wide * high, |x, y| {
            let mut sum = [0.0; 4];
            for (from, much) in weights(y, height) {
                for (sum, part) in sum.iter_mut().zip(across[from * wide + x]) {
                    *sum += part * much;
                }
            }
            sum.map(|part| part.clamp(0.0, 1.0))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::space::part;

    const SIDE: usize = 60;

    /// A road of dark and lighter dots, as the original's asphalt is, and what `drawn` gives on it.
    fn road(drawn: impl Fn(usize, usize) -> Option<f32>) -> Vec<Rgb> {
        let pixel = |at: usize| {
            let dot = if part(at as u32, 3) < 0.5 { 0.02 } else { 0.08 };
            [drawn(at % SIDE, at / SIDE).unwrap_or(dot); 3]
        };
        (0..SIDE * SIDE).map(pixel).collect()
    }

    fn green(clean: &Clean, x: usize, y: usize) -> f32 {
        clean.pixels[y * SIDE + x][1]
    }

    /// From behind a car a dot is as large as a plate: the road has to be one colour, as bright as all of
    /// them together, and a slanting line on it has to keep its light and its sides.
    #[test]
    fn the_dots_go_and_a_line_stays() {
        let line = |x: usize, y: usize| (2 * y).abs_diff(x + 30) < 5;
        let clean = clean(&road(|x, y| line(x, y).then_some(0.8)), SIDE);
        let [road, paint] = [0.05, 0.8].map(encoded_part);
        let mut offs = Vec::new();
        for y in 8..SIDE - 8 {
            for x in 8..SIDE - 8 {
                let (off, now) = ((2 * y).abs_diff(x + 30), green(&clean, x, y));
                if off < 2 {
                    assert!((now - paint).abs() < 0.08, "{x}, {y}: {now}");
                } else if off > 10 {
                    offs.push((now - road).powi(2));
                }
            }
        }
        // The dots are 0.08 off.
        let off = (offs.iter().sum::<f32>() / offs.len() as f32).sqrt();
        assert!(off < 0.03, "{off}");
        let speckled = |x: usize, y: usize| clean.speckled[y * SIDE + x];
        assert!(speckled(45, 12) > 0.5);
    }

    /// A mesh is rough as the dots are, and from above it is a mesh: the clean picture with its pattern on it has
    /// the original's light again. On the road beside it there is none.
    #[test]
    fn a_pattern_goes_along_with_the_clean_picture() {
        let mesh = |x: usize, y: usize| {
            if (x + 2 * y) % 6 < 2 || (x + 4 * y) % 6 < 2 {
                0.12
            } else {
                0.03
            }
        };
        let own = road(|x, y| Some(mesh(x, y)));
        let (with, dots) = (clean(&own, SIDE), clean(&road(|_, _| None), SIDE));
        let (mut off, mut plain) = (0.0f32, 0.0f32);
        for y in 20..40 {
            for x in 20..40 {
                let [_, green, _, pattern] = with.pixels[y * SIDE + x];
                let root = pattern / PLAIN;
                off = off.max((linear_part(green) * root * root - mesh(x, y)).abs());
                plain += (dots.pixels[y * SIDE + x][3] / PLAIN - 1.0).abs() / 400.0;
            }
        }
        assert!(off < 0.015 && plain < 0.05, "{off} {plain}");
    }

    /// Downtown's hedges are dots as its road is, and were smooth boxes of green.
    #[test]
    fn a_hedge_keeps_its_leaves() {
        // How far apart the brightest and the darkest places are, with the pattern.
        let apart = |own: &[Rgb]| {
            let clean = clean(own, SIDE);
            let with = clean
                .pixels
                .iter()
                .map(|&[_, g, _, root]| linear_part(g) * (root / PLAIN).powi(2));
            let mut with: Vec<f32> = with.collect();
            with.sort_by(f32::total_cmp);
            with[with.len() * 9 / 10] - with[with.len() / 10]
        };
        let road = road(|_, _| None);
        let hedge: Vec<Rgb> = road
            .iter()
            .map(|[_, dot, _]| [dot * 0.2, *dot, dot * 0.1])
            .collect();
        let [road, hedge] = [&road, &hedge].map(|own| apart(own));
        assert!(
            hedge > 0.045 && road < 0.035,
            "{hedge} in a hedge, {road} on the road"
        );
    }

    /// What has no dots at all stays as it is, to the last one of its 255.
    #[test]
    fn a_quite_flat_place_keeps_its_colour() {
        let clean = clean(&[[0.05, 0.02, 0.3]; SIDE * SIDE], SIDE);
        let was = [0.05, 0.02, 0.3].map(encoded_part);
        for pixel in &clean.pixels {
            assert!(
                (0..3).all(|k| (pixel[k] - was[k]).abs() < 0.002),
                "{pixel:?}"
            );
        }
    }

    /// The pebbles beside a road in the valley are four pixels wide: things, not dots.
    #[test]
    fn a_pebble_stays() {
        let pebble = |x: usize, y: usize| (28..32).contains(&x) && (28..32).contains(&y);
        let clean = clean(&road(|x, y| pebble(x, y).then_some(0.5)), SIDE);
        let now = green(&clean, 29, 30);
        assert!(now > encoded_part(0.5) - 0.1, "{now}");
    }

    /// A line that rises by one pixel in five goes in steps in the original: twice as large its side is a
    /// straight one, to a part of one of the original's pixels.
    #[test]
    fn a_line_on_a_slant_has_no_steps() {
        let line = |x: usize, y: usize| if 5 * y > x + 120 { 0.8 } else { 0.02 };
        let twice = clean(&road(|x, y| Some(line(x, y))), SIDE).twice();
        let [dark, paint] = [0.02, 0.8].map(encoded_part);
        for x in 30..90 {
            // The bright part's rows, one of the side by as much as it has.
            let column = (30..110).map(|y| twice[y * SIDE * 2 + x][1]);
            let bright: f32 = column.map(|now| (now - dark) / (paint - dark)).sum();
            let straight = 110.0 - (x as f32 + 0.5 + 2.0 * 122.5) / 5.0;
            assert!((bright - straight).abs() < 0.9, "{x}: {bright}, {straight}");
        }
    }

    /// Nothing moves as it gets twice as large: a place has what was there.
    #[test]
    fn twice_as_large_it_lies_where_it_was() {
        let slope = |x: usize, y: usize| Some((x + y) as f32 / 400.0);
        let clean = clean(&road(slope), SIDE);
        let twice = clean.twice();
        for at in [20, 33] {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
            let four = four.map(|(dx, dy)| twice[(at * 2 + dy) * SIDE * 2 + at * 2 + dx][1]);
            let mean = four.iter().sum::<f32>() / 4.0;
            assert!((mean - green(&clean, at, at)).abs() < 0.004);
            assert!(four[0] < four[3]);
        }
    }
}
