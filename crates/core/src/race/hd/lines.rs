//! Values between the pixels of a picture ([`super::field`]) taken along its lines. Blended
//! evenly from all sides, a line one pixel wide that slants, such as a wrench's shine, falls
//! apart into a row of beads; between two pixels the values here are those of the two that are
//! alike, along the line and not across it.

/// Fills the place `at` of `values` from the two at each side of it, `steps` away one way and the
/// other: the mean of each two, counting the more the less the numbers change that way there and
/// at the places `near` it.
fn fill(values: &mut [f32], at: usize, steps: [usize; 2], near: &[isize]) {
    let ways = steps.map(|step| {
        let two = |at: usize| (values[at - step], values[at + step]);
        let changes = near.iter().map(|&near| {
            let (a, b) = two(at.wrapping_add_signed(near));
            (a - b).abs()
        });
        let change = changes.sum::<f32>();
        // The fifth power: one of the two ways, but both where they are as good.
        let square = change * change;
        let counts = 1.0 / (1.0 + square * square * change);
        let (a, b) = two(at);
        (counts, counts * (a + b) / 2.0)
    });
    values[at] = (ways[0].1 + ways[1].1) / (ways[0].0 + ways[1].0);
}

/// `values` in rows of `width` twice as close, one more between every two each way, rows of
/// `2 * width - 1`. The new ones by the sides, where nothing shows, are 0.
pub(super) fn doubled(values: &[f32], width: usize) -> Vec<f32> {
    let (fine, rows) = (2 * width - 1, 2 * (values.len() / width) - 1);
    let mut doubled = vec![0.0; fine * rows];
    for (to, from) in doubled.chunks_mut(2 * fine).zip(values.chunks(width)) {
        for (to, from) in to.iter_mut().step_by(2).zip(from) {
            *to = *from;
        }
    }
    let down = fine as isize;
    // In the middle of four, along the one slant or the other.
    let round = [-2, 0, 2].map(|row| [-2, 0, 2].map(|column| row * down + column));
    for y in (3..rows - 3).step_by(2) {
        for x in (3..fine - 3).step_by(2) {
            let slants = [fine + 1, fine - 1];
            fill(&mut doubled, y * fine + x, slants, round.as_flattened());
        }
    }
    // Between those and the first, across or down.
    let corners = [0, -down - 1, -down + 1, down - 1, down + 1];
    for y in 2..rows - 2 {
        for x in (2 + (y + 1) % 2..fine - 2).step_by(2) {
            fill(&mut doubled, y * fine + x, [1, fine], &corners);
        }
    }
    doubled
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shine along a wrench is a line of single bright pixels on a slant: between two of
    /// them it is as bright, and beside it as dark, whichever way it slants. Blended evenly it
    /// would be a row of dots.
    #[test]
    fn a_slanting_line_stays_whole() {
        const SIDE: usize = 9;
        let slants: [fn(usize, usize) -> bool; 2] = [|x, y| x == y, |x, y| x + y == SIDE - 1];
        for on in slants {
            let line: Vec<f32> = (0..SIDE * SIDE)
                .map(|at| if on(at % SIDE, at / SIDE) { 14.0 } else { 8.0 })
                .collect();
            let fine = doubled(&line, SIDE);
            let width = 2 * SIDE - 1;
            assert_eq!(fine.len(), width * width);
            for y in 3..width - 3 {
                let bright =
                    (0..width).find(|&x| if on(0, 0) { x == y } else { x + y == width - 1 });
                let x = bright.unwrap();
                assert!(fine[y * width + x] > 13.9, "row {y}");
                assert!(fine[y * width + x - 2] < 8.1 && fine[y * width + x + 2] < 8.1);
            }
        }
    }

    /// The original's own pixels stay as they are, and nothing between them is past them: a
    /// brighter shade there may be another colour.
    #[test]
    fn what_was_there_stays_and_nothing_is_past_it() {
        let mut seed = 7u32;
        let values: Vec<f32> = (0..10 * 7)
            .map(|_| {
                seed = seed.wrapping_mul(214_013).wrapping_add(2_531_011);
                f32::from((seed >> 16) as u8 % 9)
            })
            .collect();
        let fine = doubled(&values, 10);
        assert_eq!(fine.len(), 19 * 13);
        for (at, &value) in values.iter().enumerate() {
            assert_eq!(fine[at / 10 * 2 * 19 + at % 10 * 2], value);
        }
        assert!(fine.iter().all(|value| (0.0..=8.0).contains(value)));
    }
}
