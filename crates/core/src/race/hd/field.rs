//! An original's picture as numbers that run on between its pixels, for the effects
//! ([`super::effects`]) and what has several colours ([`super::areas`]): how much of the picture
//! is there round a place, and the shade there.
//!
//! The original draws an effect in shades that lie next to each other in the palette, the same
//! on every track: greys (5 to 14), a fire's reds to white (55 to 63), a mine's browns (80 to 85).
//! So between two pixels there are the shades between theirs, and nothing here knows a colour.

use super::SCALE;
use super::enlarge::Source;
use super::lines::doubled;

/// How many pixels of the original's an effect's picture reaches past the original's at each
/// side: its outline's soft edge.
pub(super) const MARGIN: usize = 1;
/// The pixels round a place that count for it, each way.
const REACH: usize = 2;
const NEAR: usize = 2 * REACH + 1;
/// What is left free round the original's picture for all that.
const ROUND: usize = MARGIN + REACH;

/// How much the pixels round a place count, for each of the places across a pixel: 4, or 2 in a
/// field twice as fine.
type Weights<const PLACES: usize = SCALE> = [[f32; NEAR]; PLACES];

fn weights<const PLACES: usize>(by_distance: fn(f32) -> f32) -> Weights<PLACES> {
    std::array::from_fn(|place| {
        let at = (place as f32 + 0.5) / PLACES as f32 - 0.5;
        std::array::from_fn(|near| by_distance((near as f32 - REACH as f32 - at).abs()))
    })
}

/// A quadratic B-spline: the outline it gives has no corners where the original's has steps.
fn round(away: f32) -> f32 {
    if away < 0.5 {
        0.75 - away * away
    } else if away < 1.5 {
        0.5 * (1.5 - away) * (1.5 - away)
    } else {
        0.0
    }
}

/// Catmull and Rom's cubic: smooth, and in the middle of a pixel its own shade, so that a single
/// bright one stays as bright.
fn exact(away: f32) -> f32 {
    if away < 1.0 {
        (1.5 * away - 2.5) * away * away + 1.0
    } else if away < 2.0 {
        ((2.5 - 0.5 * away) * away - 4.0) * away + 2.0
    } else {
        0.0
    }
}

/// A number for each pixel of an original's picture and of `ROUND` more at each side.
struct Field {
    width: usize,
    values: Vec<f32>,
}

impl Field {
    /// What `value` gives for the pixels of `source`, 0 past its sides.
    fn of(source: Source, value: impl Fn(u8) -> f32) -> Field {
        let width = source.width + 2 * ROUND;
        let mut values = vec![0.0; width * (source.height + 2 * ROUND)];
        let lines = values.chunks_mut(width).skip(ROUND);
        for (to, from) in lines.zip(source.pixels.chunks(source.width).take(source.height)) {
            for (to, &from) in to[ROUND..].iter_mut().zip(from) {
                *to = value(from);
            }
        }
        Field { width, values }
    }

    /// What is 0 filled from the pixels round it, as far out as counts for a place in the
    /// picture: at its edge a shade is that of the pixels there, not darker.
    fn filled(mut self) -> Field {
        for _ in 0..ROUND {
            let before = self.values.clone();
            for (at, value) in self.values.iter_mut().enumerate() {
                if *value != 0.0 {
                    continue;
                }
                let (x, y) = (at % self.width, at / self.width);
                let columns = x.saturating_sub(1)..(x + 2).min(self.width);
                let rows = before.chunks(self.width).skip(y.saturating_sub(1));
                let near = rows
                    .take(y + 2 - y.saturating_sub(1))
                    .flat_map(|row| &row[columns.clone()])
                    .filter(|&&near| near != 0.0);
                let (sum, count) =
                    near.fold((0.0, 0.0), |(sum, count), near| (sum + near, count + 1.0));
                if count > 0.0 {
                    *value = sum / count;
                }
            }
        }
        self
    }

    /// The same 4 times as wide and high (or `PLACES` times), each place blended from those round
    /// it by `weights`, with only `MARGIN` more at each side.
    fn enlarged<const PLACES: usize>(&self, weights: &Weights<PLACES>) -> Vec<f32> {
        let stride = (self.width - 2 * REACH) * PLACES;
        let mut wide = Vec::with_capacity(self.values.len() * PLACES);
        for line in self.values.chunks(self.width) {
            for near in line.windows(NEAR) {
                wide.extend(weights.iter().map(|weights| -> f32 {
                    let near = near.iter().zip(weights);
                    near.map(|(value, by)| value * by).sum()
                }));
            }
        }
        let mut places = Vec::with_capacity(wide.len() * PLACES);
        for near in wide.windows(NEAR * stride).step_by(stride) {
            for weights in weights {
                // Row for row, which the compiler does many at once.
                let first = places.len();
                places.resize(first + stride, 0.0);
                for (line, by) in near.chunks(stride).zip(weights) {
                    for (to, value) in places[first..].iter_mut().zip(line) {
                        *to += value * by;
                    }
                }
            }
        }
        places
    }

    /// The same as [`Field::enlarged`], 4 times, along the picture's lines ([`doubled`]): sharper,
    /// since what counts for a place is half as far away.
    fn enlarged_along(&self, by_distance: fn(f32) -> f32) -> Vec<f32> {
        // The finer field has as many `REACH`s round it but twice as many pixels, so its first
        // places are before the picture's.
        const BEFORE: usize = 3;
        let fine = Field {
            width: 2 * self.width - 1,
            values: doubled(&self.values, self.width),
        };
        let places = fine.enlarged(&weights::<2>(by_distance));
        let stride = (fine.width - 2 * REACH) * 2;
        let rows = places.len() / stride;
        let rows = places.chunks(stride).take(rows - BEFORE).skip(BEFORE);
        rows.flat_map(|row| &row[BEFORE..stride - BEFORE])
            .copied()
            .collect()
    }
}

/// Which of `source`'s pixels are `there`.
fn field_of(source: Source, there: impl Fn(u8) -> bool) -> Field {
    let there = |entry| entry != 0 && there(entry);
    Field::of(source, |entry| f32::from(u8::from(there(entry))))
}

/// How much of `source` is there round each place of the picture 4 times as large, `MARGIN` more
/// at each side, counting its pixels that are `there`.
pub(super) fn cover(source: Source, there: impl Fn(u8) -> bool) -> Vec<f32> {
    field_of(source, there).enlarged::<SCALE>(&weights(round))
}

/// The same along the picture's lines.
pub(super) fn cover_along(source: Source, there: impl Fn(u8) -> bool) -> Vec<f32> {
    field_of(source, there).enlarged_along(round)
}

/// The shade at each of the same places, from those of its pixels that are `shaded`.
pub(super) fn shades(source: Source, shaded: impl Fn(u8) -> bool) -> Vec<f32> {
    shades_by(source, shaded, |field| {
        field.enlarged::<SCALE>(&weights(exact))
    })
}

/// The same along the picture's lines.
pub(super) fn shades_along(source: Source, shaded: impl Fn(u8) -> bool) -> Vec<f32> {
    shades_by(source, shaded, |field| field.enlarged_along(exact))
}

fn shades_by(
    source: Source,
    shaded: impl Fn(u8) -> bool,
    enlarged: impl Fn(&Field) -> Vec<f32>,
) -> Vec<f32> {
    let shaded = |entry| entry != 0 && shaded(entry);
    let entries = source.pixels.iter().take(source.width * source.height);
    let entries = entries.copied().filter(|&entry| shaded(entry));
    let (least, most) = entries.fold((u8::MAX, 0), |(least, most), entry| {
        (entry.min(least), entry.max(most))
    });
    let field = Field::of(
        source,
        |entry| if shaded(entry) { entry.into() } else { 0.0 },
    );
    let mut shades = enlarged(&field.filled());
    for shade in &mut shades {
        // Next to a jump the cubic goes past the shades there are.
        *shade = shade.min(most.into()).max(least.into());
    }
    shades
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dot, a ring and a block of shades 57 to 62, 8x8.
    const PICTURE: [u8; 64] = [
        0, 0, 0, 0, 0, 0, 0, 0, //
        0, 62, 0, 0, 57, 58, 57, 0, //
        0, 0, 0, 58, 0, 0, 0, 59, //
        0, 0, 0, 59, 0, 0, 0, 58, //
        0, 0, 0, 58, 0, 0, 0, 57, //
        61, 62, 60, 0, 57, 58, 57, 0, //
        62, 62, 61, 0, 0, 0, 0, 0, //
        60, 61, 60, 0, 0, 0, 0, 0, //
    ];
    const SOURCE: Source = Source {
        pixels: &PICTURE,
        width: 8,
        height: 8,
        clear: true,
    };
    const STRIDE: usize = (8 + 2 * MARGIN) * SCALE;

    /// The mean over the 4x4 places of the original's pixel (`x`, `y`).
    fn mean(values: &[f32], (x, y): (usize, usize)) -> f32 {
        let (left, top) = ((x + MARGIN) * SCALE, (y + MARGIN) * SCALE);
        let rows = values.chunks(STRIDE).skip(top).take(SCALE);
        rows.flat_map(|row| &row[left..left + SCALE]).sum::<f32>() / 16.0
    }

    /// Every pixel of the original's is there and nothing is far from one: an effect must not
    /// lose the sparks round it, nor grow over what lies beside it.
    #[test]
    fn what_is_there_is_what_the_original_has() {
        for there in [cover(SOURCE, |_| true), cover_along(SOURCE, |_| true)] {
            assert_eq!(there.len(), STRIDE * STRIDE);
            for (at, &entry) in PICTURE.iter().enumerate() {
                let there = mean(&there, (at % 8, at / 8));
                assert_eq!(there > 0.4, entry != 0, "{at}: {there}");
            }
        }
        // Counted for one shade alone, only that.
        let one = cover(SOURCE, |entry| entry == 59);
        assert!(mean(&one, (3, 3)) > 0.4 && mean(&one, (3, 2)) < 0.4);
    }

    /// The shades run on from pixel to pixel and keep to each pixel's own: a white middle stays
    /// white, an edge is not darker than the pixels at it, and there is no colour the effect
    /// does not have.
    #[test]
    fn the_shades_are_the_original_s() {
        for shades in [shades(SOURCE, |_| true), shades_along(SOURCE, |_| true)] {
            for (at, &entry) in PICTURE.iter().enumerate().filter(|(_, entry)| **entry != 0) {
                let shade = mean(&shades, (at % 8, at / 8));
                assert!((shade - f32::from(entry)).abs() < 0.6, "{at}: {shade}");
            }
            assert!(shades.iter().all(|shade| (57.0..=62.0).contains(shade)));
            // The dot is alone, so it is of one shade.
            let left = (1 + MARGIN) * SCALE;
            assert!((shades[left * STRIDE + left] - 62.0).abs() < 0.5);
        }
    }
}
