//! What the ground's clean picture ([`super::clean`]) has lost of more than dots. The original draws cobbles,
//! rippled sand, meshes and planks with shapes of a few pixels, and mixes its colours from dots of one: both are
//! rough, and from behind a car both are blots. From above the shapes are what one knows a place by. They can be
//! told from dots by the picture alone: next to a pixel that is brighter than its surroundings is another one, and
//! next to a bright dot there is anything.

use std::sync::Mutex;

use super::space::smooth;
use crate::together::together;

/// So far round a place its pixels are looked at.
const ROUND: usize = 6;
/// So like those one way off the pixels round a place are where none of it is a pattern by itself, and where all
/// of it is: cobbles, gratings, hedges.
const PLAINLY: [f32; 2] = [0.28, 0.36];
/// Sand is fainter. All ways together say where it is, near by and, as dots are as like by chance in specks, over
/// a wider piece of ground.
const FAINTLY: [f32; 2] = [0.01, 0.03];
const NEARLY: usize = 8;
const WIDELY: [f32; 2] = [0.025, 0.036];
const WIDE: usize = 24;
/// More than this is not more of a pattern, or it would reach out over the road beside it: of all ways, and of one.
const MOST: [f32; 2] = [0.09, 0.6];
/// Asphalt is as rough as sand in places. But so much of a track's ground looks like sand where it is asphalt, and
/// where it is sand: some 0.5 to 0.6 of it, and 0.86 and more.
const MOSTLY: [f32; 2] = [0.68, 0.82];
/// What has less of dots than this, squared, is as good as plain: a hole, or paint.
const PLAIN: f32 = 4e-5;

/// How much of each pixel's detail `left` is a pattern's, from 0 to 1.
pub fn patterned(left: &[f32], width: usize) -> Vec<f32> {
    let of = |[none, all]: [f32; 2], like: f32| smooth(none, all, like);
    let Likeness { rough, all, one } = likeness(left, width);
    let [near, wide] = [NEARLY, WIDE].map(|round| mean(&all, width, round));
    let faint = near.iter().zip(&wide);
    let faint: Vec<f32> = faint
        .map(|(&near, &wide)| of(FAINTLY, near) * of(WIDELY, wide))
        .collect();
    let grounds = faint
        .iter()
        .zip(&rough)
        .filter(|(_, rough)| **rough > PLAIN);
    let (sum, count) = grounds.fold((0.0, 0), |(sum, count), (faint, _)| {
        (sum + faint, count + 1)
    });
    let sandy = of(MOSTLY, sum / count.max(1) as f32);
    let plain = mean(&one, width, ROUND);
    let both = plain.iter().zip(&faint);
    both.map(|(&one, faint)| of(PLAINLY, one).max(faint * sandy))
        .collect()
}

/// How like the pixels round each place are to their neighbours.
struct Likeness {
    /// The mean of the squares of what is there.
    rough: Vec<f32>,
    /// Over all ways: the root of the mean of the squares, less what it is by chance.
    all: Vec<f32>,
    /// To those the way off in which they are most so, or least.
    one: Vec<f32>,
}

fn likeness(left: &[f32], width: usize) -> Likeness {
    /// Nothing so faint is told from dots: a few of the 255 steps.
    const FAINT: f32 = 2e-5;
    let height = left.len() / width.max(1);
    let with = |(dx, dy): (isize, usize)| {
        let row = |y: usize| &left[y.min(height - 1) * width..][..width];
        let mut both = Vec::with_capacity(left.len());
        for y in 0..height {
            let beside = row(y + dy);
            let on = |x: usize| beside[x.saturating_add_signed(dx).min(width - 1)];
            both.extend(row(y).iter().enumerate().map(|(x, here)| here * on(x)));
        }
        mean(&both, width, ROUND)
    };
    // To the right, down, and the others: each of the two neighbours that are alike are told once.
    let mut ways = vec![(1, 0), (0, 1), (2, 0), (3, 0)];
    ways.extend((-3..=3).filter(|&dx| dx != 0).map(|dx| (dx, 1)));
    ways.extend((-3..=3).map(|dx| (dx, 2)));
    let rough = with((0, 0));
    /// Of some of the ways: the sum of the squares, the most of one, and the most to the right or down.
    type Share = Vec<[f32; 3]>;
    let shares: Vec<(usize, Mutex<Share>)> = (0..4).map(|n| (n, Mutex::new(Vec::new()))).collect();
    together(&shares, |(share, out)| {
        let mut sums = vec![[0.0f32; 3]; left.len()];
        for (number, &way) in ways.iter().enumerate().skip(*share).step_by(shares.len()) {
            for ((sum, like), rough) in sums.iter_mut().zip(with(way)).zip(&rough) {
                let like = like / (rough + FAINT);
                let beside = if number < 2 { like } else { 0.0 };
                *sum = [
                    sum[0] + like * like,
                    sum[1].max(like.abs()),
                    sum[2].max(beside),
                ];
            }
        }
        *out.lock().expect("nobody fails with it") = sums;
    });
    let shares = shares.into_iter().map(|(_, share)| share.into_inner());
    let shares: Vec<Share> = shares
        .map(|share| share.expect("nobody fails with it"))
        .collect();
    let chance = 1.0 / ((2 * ROUND + 1) * (2 * ROUND + 1)) as f32;
    let count = ways.len() as f32;
    let like = |at: usize| {
        let most = |which: usize| {
            shares
                .iter()
                .map(|share| share[at][which])
                .fold(0.0, f32::max)
        };
        let sum: f32 = shares.iter().map(|share| share[at][0]).sum();
        // A chequer of dots is regular too, but no pixel in it is like the one beside it.
        let real = smooth(0.06, 0.18, most(2));
        let all = (sum / count - chance).max(0.0).sqrt() * real;
        (all.min(MOST[0]), (most(1) * real).min(MOST[1]))
    };
    let (all, one) = (0..left.len()).map(like).unzip();
    Likeness { rough, all, one }
}

/// The mean of the places so far `round` each.
fn mean(values: &[f32], width: usize, round: usize) -> Vec<f32> {
    let height = values.len() / width.max(1);
    let share = 1.0 / (2 * round + 1) as f32;
    let on = |n: isize, count: usize| n.clamp(0, count as isize - 1) as usize;
    let by = round as isize;
    let mut across = vec![0.0; values.len()];
    for (to, from) in across.chunks_mut(width).zip(values.chunks(width)) {
        let mut sum: f32 = (-by..=by).map(|x| from[on(x, width)]).sum();
        for (x, to) in (0..).zip(to) {
            *to = sum * share;
            sum += from[on(x + by + 1, width)] - from[on(x - by, width)];
        }
    }
    // Whole rows at once.
    let row = |y: isize| &across[on(y, height) * width..][..width];
    let mut sums = vec![0.0f32; width];
    for y in -by..=by {
        sums.iter_mut()
            .zip(row(y))
            .for_each(|(sum, part)| *sum += part);
    }
    let mut out = Vec::with_capacity(values.len());
    for y in 0..height as isize {
        out.extend(sums.iter().map(|sum| sum * share));
        for ((sum, come), gone) in sums.iter_mut().zip(row(y + by + 1)).zip(row(y - by)) {
            *sum += come - gone;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::space::part;

    const SIDE: usize = 128;

    /// How much of a pattern a middling place has in this, as a part of all.
    fn much(of: impl Fn(usize, usize) -> f32) -> f32 {
        let left: Vec<f32> = (0..SIDE * SIDE)
            .map(|at| of(at % SIDE, at / SIDE))
            .collect();
        let much = patterned(&left, SIDE);
        let inside =
            |at: &usize| (32..96).contains(&(at % SIDE)) && (32..96).contains(&(at / SIDE));
        let inside = (0..SIDE * SIDE).filter(inside).map(|at| much[at]);
        inside.sum::<f32>() / 4096.0
    }

    /// From above one knows a place by its cobbles, its sand and its meshes. Asphalt is dots of chance, and a
    /// shade between two colours a chequer: neither is a thing that is there.
    #[test]
    fn a_pattern_is_told_from_dots() {
        let chance = |x: usize, y: usize| part((y * SIDE + x) as u32, 5) - 0.5;
        let dots = |x: usize, y: usize| 0.1 * chance(x, y).signum();
        let chequer = |x: usize, y: usize| {
            if (x + y).is_multiple_of(2) {
                0.05
            } else {
                -0.05
            }
        };
        // Each stone two or three pixels large, in rows that are not in line.
        let cobbles = |x: usize, y: usize| 0.1 * chance((x + y / 2 % 2) / 3, y / 2).signum();
        let mesh = |x: usize, y: usize| {
            if (x + 2 * y) % 6 < 2 || (x + 4 * y) % 6 < 2 {
                0.06
            } else {
                -0.03
            }
        };
        let ripples =
            |x: usize, y: usize| 0.04 * ((x + 2 * y) as f32 * 0.9).sin() + 0.5 * dots(x, y);
        assert!(much(dots) < 0.02, "dots {}", much(dots));
        assert!(much(chequer) < 0.05, "a chequer {}", much(chequer));
        for (name, much) in [
            ("cobbles", much(cobbles)),
            ("a mesh", much(mesh)),
            ("ripples", much(ripples)),
        ] {
            assert!(much > 0.9, "{name}: {much}");
        }
    }

    /// The Arena's road is rougher by its start than elsewhere. That was taken for sand, and the road was rough in
    /// one place and smooth in the next.
    #[test]
    fn a_rough_piece_of_a_road_is_no_sand() {
        let chance = |x: usize, y: usize| part((y * SIDE + x) as u32, 5) - 0.5;
        let dots = |x: usize, y: usize| 0.05 * chance(x, y).signum();
        let sand = |x: usize, y: usize| 0.035 * ((x + 2 * y) as f32 * 0.9).sin() + dots(x, y);
        let rough = |x: usize, y: usize| if x < 72 { sand(x, y) } else { dots(x, y) };
        let [all, piece] = [much(sand), much(rough)];
        assert!(
            all > 0.9 && piece < 0.05,
            "{all} where all is sand, {piece}"
        );
    }

    /// A pavement's mesh does not bring back the dots of the road beside it.
    #[test]
    fn a_pattern_ends_where_it_does() {
        let chance = |x: usize, y: usize| part((y * SIDE + x) as u32, 5) - 0.5;
        let left: Vec<f32> = (0..SIDE * SIDE)
            .map(|at| (at % SIDE, at / SIDE))
            .map(|(x, y)| {
                let is_mesh = x < 64;
                if is_mesh {
                    0.1 * chance(x / 3, y / 2).signum()
                } else {
                    0.1 * chance(x, y).signum()
                }
            })
            .collect();
        let much = patterned(&left, SIDE);
        let column = |x: usize| (32..96).map(|y| much[y * SIDE + x]).sum::<f32>() / 64.0;
        assert!(
            column(60) > 0.9 && column(80) < 0.2,
            "{} {}",
            column(60),
            column(80)
        );
    }
}
