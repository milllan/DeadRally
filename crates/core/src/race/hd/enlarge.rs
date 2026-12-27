//! The pictures of an HD race: the original's enlarged 4 times each way, every pixel one of
//! the palette indices the original has there or next to it, never a colour between them. The
//! fades, the headlights, the shadows and the skid marks work through tables of indices, so
//! they go on working.
//!
//! Each new pixel lies between four of the original's. Their colours are blended by how near
//! they are, and of the four indices the one nearest to that colour is taken. Where two colours
//! meet, the change comes where the blend is halfway: a staircase becomes a slope, and a line
//! one pixel wide stays one. (A wider blend, a quadratic B-spline over nine pixels, made the
//! slopes no smoother and ran the status bar's small letters together.)

use deadrally_gamedata::image::Palette;

use super::SCALE;

/// For each of the 4 places across a pixel, whether its other neighbour is the pixel before (0)
/// or after (2), and that one's share of the blend, in eighths.
const NEXT: [(usize, f32); SCALE] = [(0, 3.0), (0, 1.0), (2, 1.0), (2, 3.0)];
const WHOLE: f32 = 8.0;
/// How much a difference in red, green and blue counts.
const CHANNELS: [f32; 3] = [1.4, 1.9, 1.0];

/// A palette's colours as the enlarging compares them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Enlarger {
    colours: Vec<[f32; 3]>,
}

/// A picture to enlarge: its pixels, its size, and whether its 0 bytes are clear, as in the
/// original's sprites, or colour 0.
#[derive(Clone, Copy, Debug)]
pub(super) struct Source<'a> {
    pub(super) pixels: &'a [u8],
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) clear: bool,
}

impl Source<'_> {
    /// The pixel at (`x`, `y`); past the picture's sides clear, or the pixel at the side.
    fn at(&self, x: isize, y: isize) -> u8 {
        let (width, height) = (self.width as isize, self.height as isize);
        let outside = x < 0 || y < 0 || x >= width || y >= height;
        if outside && self.clear {
            return 0;
        }
        let (x, y) = (x.clamp(0, width - 1), y.clamp(0, height - 1));
        let at = y as usize * self.width + x as usize;
        self.pixels.get(at).copied().unwrap_or(0)
    }
}

impl Enlarger {
    pub(super) fn new(palette: &Palette) -> Enlarger {
        let colour = |rgb: &[u8; 3]| std::array::from_fn(|k| f32::from(rgb[k]) * CHANNELS[k]);
        Enlarger {
            colours: palette.0.iter().map(colour).collect(),
        }
    }

    /// The index whose colour is nearest to colour 0's, for a picture whose 0 is clear.
    pub(super) fn like_0(&self) -> u8 {
        let nothing = self.colours[0];
        let distance =
            |colour: &[f32; 3]| -> f32 { (0..3).map(|c| (colour[c] - nothing[c]).abs()).sum() };
        let others = (1..=u8::MAX).zip(&self.colours[1..]);
        others
            .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)))
            .map_or(0, |(index, _)| index)
    }

    /// The whole of `source` enlarged.
    pub(super) fn whole(&self, source: Source) -> Vec<u8> {
        let mut out = vec![0; source.width * source.height * SCALE * SCALE];
        let all = (0..source.width, 0..source.height);
        self.part(source, all, &mut out);
        out
    }

    /// The columns and rows of `source` enlarged into their place in `out`, the whole picture's.
    pub(super) fn part(
        &self,
        source: Source,
        (columns, rows): (std::ops::Range<usize>, std::ops::Range<usize>),
        out: &mut [u8],
    ) {
        let stride = source.width * SCALE;
        for y in rows {
            for x in columns.clone() {
                let near: [u8; 9] = std::array::from_fn(|k| {
                    source.at(
                        x as isize + (k % 3) as isize - 1,
                        y as isize + (k / 3) as isize - 1,
                    )
                });
                let square = self.pixel(&near, source.clear);
                for (row, line) in square.iter().enumerate() {
                    let to = (y * SCALE + row) * stride + x * SCALE;
                    out[to..to + SCALE].copy_from_slice(line);
                }
            }
        }
    }

    /// The pixel in the middle of `near` (three rows of three) enlarged.
    fn pixel(&self, near: &[u8; 9], clear: bool) -> [[u8; SCALE]; SCALE] {
        let middle = near[4];
        if near.iter().all(|&index| index == middle) {
            return [[middle; SCALE]; SCALE];
        }
        let mut square = [[middle; SCALE]; SCALE];
        for (line, (down, below)) in square.iter_mut().zip(NEXT) {
            for (out, (across, beside)) in line.iter_mut().zip(NEXT) {
                // The pixel's own index first, so that it wins a tie.
                let four = [
                    (middle, (WHOLE - below) * (WHOLE - beside)),
                    (near[3 + across], (WHOLE - below) * beside),
                    (near[3 * down + 1], below * (WHOLE - beside)),
                    (near[3 * down + across], below * beside),
                ];
                if four.iter().any(|&(index, _)| index != middle) {
                    *out = self.nearest(four, clear);
                }
            }
        }
        square
    }

    /// Of four indices and their shares the one nearest to their blend; clear when more than
    /// half of the blend is.
    fn nearest(&self, four: [(u8, f32); 4], clear: bool) -> u8 {
        let four = four.map(|(index, share)| {
            let share = if clear && index == 0 { 0.0 } else { share };
            (index, share, self.colours[usize::from(index)])
        });
        let there: f32 = four.iter().map(|&(_, share, _)| share).sum();
        if there * 2.0 < WHOLE * WHOLE {
            return 0;
        }
        let blend: [f32; 3] =
            std::array::from_fn(|c| four.iter().map(|(_, share, rgb)| rgb[c] * share).sum());
        let mut best = (f32::INFINITY, 0);
        for (index, share, rgb) in four {
            let off: [f32; 3] = std::array::from_fn(|c| blend[c] - rgb[c] * there);
            let distance = off[0] * off[0] + off[1] * off[1] + off[2] * off[2];
            if share > 0.0 && distance < best.0 {
                best = (distance, index);
            }
        }
        best.1
    }
}

/// A small picture that changes a little from frame to frame (the status bar), and itself
/// enlarged: only what has changed is enlarged again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Kept {
    width: usize,
    clear: bool,
    source: Vec<u8>,
    enlarged: Vec<u8>,
}

/// The side of the squares a [`Kept`] picture is enlarged again by.
const SQUARE: usize = 8;

impl Kept {
    pub(super) fn new(width: usize, height: usize, clear: bool) -> Kept {
        Kept {
            width,
            clear,
            source: vec![0; width * height],
            enlarged: vec![0; width * height * SCALE * SCALE],
        }
    }

    /// `pixels` enlarged.
    pub(super) fn enlarged(&mut self, enlarger: &Enlarger, pixels: &[u8]) -> &[u8] {
        let (width, height) = (self.width, self.source.len() / self.width);
        let source = Source {
            pixels,
            width,
            height,
            clear: self.clear,
        };
        for top in (0..height).step_by(SQUARE) {
            for left in (0..width).step_by(SQUARE) {
                let bottom = (top + SQUARE).min(height);
                let right = (left + SQUARE).min(width);
                // A pixel's enlarging looks at those next to it.
                let columns = left.saturating_sub(1)..(right + 1).min(width);
                let changed = (top.saturating_sub(1)..(bottom + 1).min(height)).any(|y| {
                    let row = y * width + columns.start..y * width + columns.end;
                    pixels[row.clone()] != self.source[row]
                });
                if changed {
                    enlarger.part(source, (left..right, top..bottom), &mut self.enlarged);
                }
            }
        }
        self.source.copy_from_slice(pixels);
        &self.enlarged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Greys rising with the index.
    fn enlarger() -> Enlarger {
        let mut palette = Palette::BLACK;
        for (index, entry) in palette.0.iter_mut().enumerate() {
            *entry = [(index / 4) as u8; 3];
        }
        Enlarger::new(&palette)
    }

    fn whole(pixels: &[u8], width: usize, clear: bool) -> Vec<u8> {
        enlarger().whole(Source {
            pixels,
            width,
            height: pixels.len() / width,
            clear,
        })
    }

    /// The headlights, the fades and the skid marks look indices up in tables: an index the
    /// original does not have there would light up or fade in a colour of its own.
    #[test]
    fn every_pixel_is_an_index_of_the_original_s_round_it() {
        let mut seed = 7u32;
        let pixels: Vec<u8> = (0..12 * 9)
            .map(|_| {
                seed = seed.wrapping_mul(214_013).wrapping_add(2_531_011);
                (seed >> 16) as u8
            })
            .collect();
        for clear in [false, true] {
            let out = whole(&pixels, 12, clear);
            for (at, &index) in out.iter().enumerate() {
                let (x, y) = (at % 48 / 4, at / 48 / 4);
                let near = (y.saturating_sub(1)..(y + 2).min(9))
                    .flat_map(|y| (x.saturating_sub(1)..(x + 2).min(12)).map(move |x| (x, y)));
                let known = near.into_iter().any(|(x, y)| pixels[y * 12 + x] == index);
                assert!(known || clear && index == 0, "{index} at ({x}, {y})");
            }
        }
    }

    /// A picture of one colour stays whole, and a sprite's clear bytes stay clear: a car must
    /// not get a hole or a box round it.
    #[test]
    fn flat_and_clear_parts_stay_as_they_are() {
        assert_eq!(whole(&[90; 9], 3, false), [90; 9 * 16]);
        assert_eq!(whole(&[0; 9], 3, true), [0; 9 * 16]);
    }

    /// A diagonal edge comes out as a slope: along it each new row starts further on by one
    /// pixel or so, where doubled pixels would jump four at once.
    #[test]
    fn a_staircase_becomes_a_slope() {
        let side = 12;
        let pixels: Vec<u8> = (0..side * side)
            .map(|at| if at % side > at / side { 200 } else { 40 })
            .collect();
        let out = whole(&pixels, side, false);
        let edge: Vec<usize> = out[16 * 48..32 * 48]
            .chunks(48)
            .map(|row| row.iter().position(|&index| index == 200).unwrap())
            .collect();
        assert!(
            edge.windows(2)
                .all(|two| (0..=2).contains(&(two[1] - two[0])))
        );
        assert_eq!(edge[12] - edge[0], 12);
    }

    /// A line one pixel wide (a road marking, a digit's stroke) keeps its width and is not
    /// smoothed away.
    #[test]
    fn a_thin_line_keeps_its_width() {
        let pixels: Vec<u8> = (0..81)
            .map(|at| if at % 9 == 4 { 200 } else { 40 })
            .collect();
        let out = whole(&pixels, 9, false);
        let row = &out[18 * 36..19 * 36];
        assert_eq!(row.iter().filter(|&&index| index == 200).count(), 4);
        assert!(row[16..20].iter().all(|&index| index == 200));
    }

    /// The status bar enlarged only where it changed is the status bar enlarged whole.
    #[test]
    fn a_kept_picture_is_the_whole_one_after_every_change() {
        let mut pixels = vec![40; 16 * 24];
        let mut kept = Kept::new(16, 24, false);
        for at in [0, 7, 8, 135, 200, 383] {
            pixels[at] = 200;
            assert_eq!(
                kept.enlarged(&enlarger(), &pixels),
                whole(&pixels, 16, false),
                "{at}"
            );
        }
    }
}
