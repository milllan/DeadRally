//! What the ground's clean picture ([`super::clean`]) has lost of more than dots. The original draws cobbles,
//! rippled sand, meshes and planks with shapes of a few pixels, and mixes its colours from dots of one: both are
//! rough, and from behind a car both are blots. From above the shapes are what one knows a place by. They can be
//! told from dots by the picture alone: next to a pixel that is brighter than its surroundings is another one, and
//! next to a bright dot there is anything.

use super::clean::each;
use super::space::smooth;

/// So far round a place its pixels are looked at.
const ROUND: usize = 6;
/// From the first of these on neighbours are as like as no dots are by chance, and at the second all of it is
/// a pattern.
const ALIKE: [f32; 2] = [0.07, 0.13];

/// How much of each pixel's detail `left` is a pattern's, from 0 to 1.
pub fn patterned(left: &[f32], width: usize, seen: &[f32]) -> Vec<f32> {
    if let Ok(dir) = std::env::var("LAB_MAP") {
        let soft = mean_by(seen, width, 3);
        let d: Vec<f32> = seen.iter().zip(&soft).map(|(a, b)| a - b).collect();
        let raw: Vec<u8> = left.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{dir}-left.f32"), raw).unwrap();
        for (name, of) in [("left", left.to_vec()), ("all", d)] {
            let like = likeness(&of, width);
            let bytes: Vec<u8> = like
                .iter()
                .map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)
                .collect();
            let mut out = format!("P5 {width} {} 255\n", left.len() / width).into_bytes();
            out.extend(bytes);
            std::fs::write(format!("{dir}-{name}.pgm"), out).unwrap();
        }
    }
    let like = likeness(left, width);
    let much: Vec<f32> = like
        .iter()
        .map(|&like| smooth(ALIKE[0], ALIKE[1], like))
        .collect();
    mean(&much, width)
}

fn likeness(left: &[f32], width: usize) -> Vec<f32> {
    let height = left.len() / width.max(1);
    let with = |dx: isize, dy: usize| {
        let both = each(width, left.len(), |x, y| {
            let on = x.saturating_add_signed(dx).min(width - 1);
            left[y * width + x] * left[(y + dy).min(height - 1) * width + on]
        });
        mean(&both, width)
    };
    let all = with(0, 0);
    let beside = [with(1, 0), with(0, 1)];
    let others: Vec<(isize, usize)> = (1..=2)
        .flat_map(|dy| (-3..=3).map(move |dx| (dx, dy)))
        .filter(|&off| off != (0, 1))
        .chain([(2, 0), (3, 0)])
        .collect();
    let mut sum = vec![0.0f32; left.len()];
    let chance = 1.0 / ((2 * ROUND + 1) * (2 * ROUND + 1)) as f32;
    let mut take = |both: &[f32]| {
        for ((sum, both), all) in sum.iter_mut().zip(both).zip(&all) {
            let like = both / (all + 2e-5);
            *sum += like * like - chance;
        }
    };
    beside.iter().for_each(|both| take(both));
    others.iter().for_each(|&(dx, dy)| take(&with(dx, dy)));
    each(width, left.len(), |x, y| {
        let here = y * width + x;
        let near = beside[0][here].max(beside[1][here]) / (all[here] + 2e-5);
        (sum[here] / 17.0).max(0.0).sqrt() * smooth(0.06, 0.18, near)
    })
}

/// Of the places round each.
fn mean(values: &[f32], width: usize) -> Vec<f32> {
    mean_by(values, width, ROUND)
}

/// The same of those so far round it.
fn mean_by(values: &[f32], width: usize, round: usize) -> Vec<f32> {
    let height = values.len() / width.max(1);
    let share = 1.0 / (2 * round + 1) as f32;
    let run = |count: usize, of: &dyn Fn(usize) -> f32, to: &mut dyn FnMut(usize, f32)| {
        let on = |n: isize| of(n.clamp(0, count as isize - 1) as usize);
        let by = round as isize;
        let mut sum: f32 = (-by..=by).map(on).sum();
        for n in 0..count as isize {
            to(n as usize, sum * share);
            sum += on(n + by + 1) - on(n - by);
        }
    };
    let mut across = vec![0.0; values.len()];
    for (row, from) in across.chunks_mut(width).zip(values.chunks(width)) {
        run(width, &|x| from[x], &mut |x, sum| row[x] = sum);
    }
    let mut out = vec![0.0; values.len()];
    for x in 0..width {
        run(height, &|y| across[y * width + x], &mut |y, sum| {
            out[y * width + x] = sum;
        });
    }
    out
}
