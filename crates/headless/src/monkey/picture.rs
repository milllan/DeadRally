//! The game's own pictures of a run, by which two runs are compared.

use super::rules;

/// Of a picture that may be a shade off the sums of its squares of so many pixels a side are kept.
const SIDE: usize = 8;
/// So far a square's sum may be off in each colour, and so many squares may be: some pixels by one or two.
const A_SHADE: u32 = 12;
const SQUARES: usize = 400;
/// Where the race stands, at its end or in a pause, the picture painted anew has the glow of the power-ups at
/// the clock's time, which has gone on since: all of it by so much for each pixel.
const A_GLOW: u32 = 4 * (SIDE * SIDE) as u32;
/// The square's column beside the status bar, where the edge of a roof may be off by more in some rows.
const BESIDE_BAR: usize = 256 / SIDE;
const ROWS: u32 = 12 * 255;

/// How a picture is compared: to the pixel, or roughly as the race moves or stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closeness {
    Exactly,
    Roughly { stands: bool },
}

/// The how many-th frame of the run it is, its tick and its sum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub frame: u32,
    pub tick: u32,
    sum: u64,
    squares: Option<Squares>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Squares {
    across: usize,
    stands: bool,
    sums: Vec<[u16; 3]>,
}

impl Picture {
    /// Of `rgba`, so wide. One may be a shade off after the 3D view: the painter's light on a wall goes by
    /// blocks from where the wall's row begins, and the status bar painted anew moves that.
    pub fn new(
        (frame, tick): (u32, u32),
        rgba: &[u8],
        width: usize,
        closeness: Closeness,
    ) -> Picture {
        Picture {
            frame,
            tick,
            sum: rules::sum_of(rgba),
            squares: match closeness {
                Closeness::Exactly => None,
                Closeness::Roughly { stands } => Some(Squares::new(rgba, width, stands)),
            },
        }
    }

    pub fn is_rough(&self) -> bool {
        self.squares.is_some()
    }

    /// Whether `other` is the same picture, to the pixel where it is not a rough one.
    pub fn is_like(&self, other: &Picture) -> bool {
        let same = self.sum == other.sum;
        let rough = self.squares.as_ref().zip(other.squares.as_ref());
        self.frame == other.frame
            && self.tick == other.tick
            && (same || rough.is_some_and(|(one, other)| one.is_like(other)))
    }
}

impl Squares {
    fn new(rgba: &[u8], width: usize, stands: bool) -> Squares {
        let across = width.div_ceil(SIDE);
        let rows = rgba.chunks_exact(width * 4);
        let mut sums = vec![[0u16; 3]; across * rows.len().div_ceil(SIDE)];
        for (y, row) in rows.enumerate() {
            for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                let sum = &mut sums[y / SIDE * across + x / SIDE];
                (0..3).for_each(|k| sum[k] += u16::from(pixel[k]));
            }
        }
        Squares {
            across,
            stands,
            sums,
        }
    }

    fn is_like(&self, other: &Squares) -> bool {
        if (self.across, self.sums.len()) != (other.across, other.sums.len()) {
            return false;
        }
        let (most, squares, rows) = if self.stands && other.stands {
            let down = (self.sums.len() / self.across.max(1)) as u32;
            (A_GLOW, usize::MAX, ROWS + A_GLOW * down)
        } else {
            (A_SHADE, SQUARES, ROWS)
        };
        let (mut off, mut beside) = (0, 0);
        for (at, (one, other)) in self.sums.iter().zip(&other.sums).enumerate() {
            let far = (0..3).map(|k| u32::from(one[k].abs_diff(other[k])));
            let far = far.max().unwrap_or(0);
            off += usize::from(far > 0);
            if at % self.across == BESIDE_BAR {
                beside += far;
            } else if far > most {
                return false;
            }
        }
        off < squares && beside <= rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 320;

    const EXACTLY: Closeness = Closeness::Exactly;
    const MOVES: Closeness = Closeness::Roughly { stands: false };
    const STANDS: Closeness = Closeness::Roughly { stands: true };

    fn picture(off: &[(usize, usize, u8)], closeness: Closeness) -> Picture {
        let mut rgba = vec![100; WIDTH * 200 * 4];
        for &(x, y, by) in off {
            rgba[(y * WIDTH + x) * 4] += by;
        }
        Picture::new((7, 3), &rgba, WIDTH, closeness)
    }

    #[test]
    fn a_rough_picture_may_be_a_shade_off_and_no_more() {
        let like = |off: &[_]| picture(off, MOVES).is_like(&picture(&[], MOVES));
        assert!(like(&[]) && like(&[(12, 9, 2), (300, 150, 1)]));
        assert!(like(&[(256, 11, 36), (256, 12, 36)]), "beside the bar");
        assert!(!like(&[(12, 9, 36)]), "a pixel elsewhere");
        let all: Vec<_> = (0..1000).map(|at| (at % 40 * 8, at / 40 * 8, 1)).collect();
        assert!(!like(&all), "a shade all over");
    }

    #[test]
    fn where_the_race_stands_a_glow_may_have_gone_on() {
        let round = |by: u8| -> Vec<_> {
            let at = (0..120 * 120).map(|at| (40 + at % 120, 40 + at / 120, by));
            at.collect()
        };
        let like = |by: u8, how| picture(&round(by), how).is_like(&picture(&[], how));
        assert!(like(4, STANDS) && !like(5, STANDS));
        assert!(!like(4, MOVES) && !like(1, EXACTLY));
    }

    #[test]
    fn another_is_the_same_to_the_pixel() {
        assert!(picture(&[], EXACTLY).is_like(&picture(&[], EXACTLY)));
        assert!(!picture(&[(12, 9, 1)], EXACTLY).is_like(&picture(&[], EXACTLY)));
        assert!(!picture(&[(12, 9, 1)], MOVES).is_like(&picture(&[], EXACTLY)));
    }
}
