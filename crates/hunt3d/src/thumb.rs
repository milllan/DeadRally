//! The little copies of frames that two are compared by.

/// The little copy of a frame that two are compared by.
const THUMB: [usize; 2] = [48, 30];

pub type Thumb = Vec<[f32; 3]>;

pub fn thumb(screen: &[u8], size: [u32; 2]) -> Thumb {
    let [width, height] = size.map(|side| side as usize);
    let first = bar(width);
    let cell = [(width - first) / THUMB[0], height / THUMB[1]];
    let pixels = screen.as_chunks::<4>().0;
    let mut thumb = Vec::with_capacity(THUMB[0] * THUMB[1]);
    for row in 0..THUMB[1] {
        for column in 0..THUMB[0] {
            let mut sum = [0u32; 3];
            let mut count = 0;
            for y in (row * cell[1]..(row + 1) * cell[1]).step_by(4) {
                let from = y * width + first + column * cell[0];
                for pixel in pixels[from..from + cell[0]].iter().step_by(4) {
                    (0..3).for_each(|k| sum[k] += u32::from(pixel[k]));
                    count += 1;
                }
            }
            thumb.push(sum.map(|sum| sum as f32 / count as f32));
        }
    }
    thumb
}

/// The columns that the status bar has on a screen so wide, whether it is in or not.
pub fn bar(width: usize) -> usize {
    width.min(256)
}

/// How far two are from each other, a pixel's colour all in all.
pub fn apart(a: &Thumb, b: &Thumb) -> f32 {
    let sum: f32 = a
        .iter()
        .zip(b)
        .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>() / 3.0)
        .sum();
    sum / a.len() as f32
}

/// How alike two are in where they are light and dark: 1 for the same, 0 for nothing in common.
pub fn alike(a: &Thumb, b: &Thumb) -> f32 {
    let light = |thumb: &Thumb| -> Vec<f32> {
        let light: Vec<f32> = thumb.iter().map(|c| c.iter().sum()).collect();
        let mean = light.iter().sum::<f32>() / light.len() as f32;
        light.into_iter().map(|one| one - mean).collect()
    };
    let (a, b) = (light(a), light(b));
    let sum = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    sum(&a, &b) / (sum(&a, &a) * sum(&b, &b)).sqrt().max(1e-6)
}
