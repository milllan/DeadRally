//! The original's boards made sharp, in the way of the menus' pictures ([`crate::sharp`]). Nothing
//! is drawn anew, and only the entries the original has round a pixel show there: one of them, or
//! two mixed, the second in the layer. So the shades between two of its pixels are as fine as the
//! screen's, and the bar fades and greys as the original's does.
//!
//! What a pixel becomes is kept by the pixels round it: the needle goes over the same places again
//! and again, and the same digits and places come round.

use std::ops::Range;

use deadrally_gamedata::image::Palette;

use super::super::intro::HUD;
use super::picture::Picture;
use super::shapes::two;
use super::{PLACES, SCALE};
use crate::share::Helping;
use crate::sharp::{
    BORDER, Brush, Colour, Found, Original, Places, Source, greater, lesser, near_their_own,
    weighted,
};

/// What a pixel of the original's becomes: at each of its places an entry, the one over it, and how
/// much that hides of it.
type Square = [[u8; 3]; PLACES];

/// How many times [`WAYS`] squares are kept, in bits: twice as many in all as a race of four laps
/// has. One can be kept in any of [`WAYS`] places.
const KEPT_BITS: u32 = 15;
const WAYS: usize = 4;
/// No pixels' number.
const NOTHING: u64 = 0;
const EMPTY_SQUARE: Square = [[0; 3]; PLACES];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SharpBoard {
    brush: Brush<SCALE, PLACES>,
    /// The squares made last, and their pixels' numbers, which say where each is; none until there
    /// is one. Apart, so that both begin as empty memory, which costs nothing.
    numbers: Vec<[u64; WAYS]>,
    kept: Vec<[Square; WAYS]>,
}

/// A board's `pixels`, for [`SharpBoard::paint`].
pub(super) fn original(pixels: &[u8]) -> Original {
    Original::of(Source {
        pixels,
        width: HUD,
        height: pixels.len() / HUD,
        clear: false,
    })
}

/// For each pixel at these columns and rows a number for all those that count for it.
fn numbers(board: &Original, columns: Range<usize>, rows: Range<usize>) -> Vec<u64> {
    /// Odd, and its bits evenly spread: every bit of a pixel changes half the number's.
    const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;
    /// The pixels in a row that count for one, and the rows.
    const ACROSS: usize = 2 * BORDER + 1;
    let mix = |number: u64, word: u64| {
        let number = (number ^ word).wrapping_mul(SPREAD);
        number ^ number >> 29
    };
    // First of those in each row, then of the rows.
    let around = board.around(columns.clone(), rows.clone());
    let in_rows = around.flat_map(|row| {
        row.array_windows::<ACROSS>().map(|near| {
            let word = near[1..]
                .iter()
                .fold(0, |word, &pixel| word << 8 | u64::from(pixel));
            mix(mix(1, u64::from(near[0])), word)
        })
    });
    let in_rows: Vec<u64> = in_rows.collect();
    let width = columns.len();
    let numbers = (0..width * rows.len()).map(|at| {
        let down = in_rows[at..].iter().step_by(width).take(ACROSS);
        down.fold(1, |number, &word| mix(number, word))
    });
    numbers.collect()
}

impl SharpBoard {
    /// For a race in this `palette`.
    pub(super) fn new(palette: &Palette) -> SharpBoard {
        SharpBoard {
            brush: Brush::new(palette.0.iter().map(|rgb| weighted(rgb.map(f32::from)))),
            numbers: Vec::new(),
            kept: Vec::new(),
        }
    }

    /// Paints these `parts` of the board, some of its columns and rows each, into the `picture` of
    /// it.
    pub(super) fn paint(
        &mut self,
        picture: &mut Picture,
        board: &Original,
        parts: &[(Range<usize>, Range<usize>)],
        helpers: &Helping,
    ) {
        if self.kept.is_empty() {
            self.numbers = vec![[NOTHING; WAYS]; 1 << KEPT_BITS];
            self.kept = vec![[EMPTY_SQUARE; WAYS]; 1 << KEPT_BITS];
        }
        for parts in parts.chunks(helpers.hands()) {
            let made = parts.iter().map(|part| (part, Part::default()));
            let mut made: Vec<_> = made.collect();
            helpers.each(made.iter_mut(), |(part, made)| {
                *made = self.part(board, part)
            });
            for ((columns, rows), part) in made {
                for at in part.made {
                    // The last one there goes.
                    let number = part.numbers[at];
                    let numbers = &mut self.numbers[place(number)];
                    if !numbers.contains(&number) {
                        let kept = &mut self.kept[place(number)];
                        numbers.rotate_right(1);
                        kept.rotate_right(1);
                        (numbers[0], kept[0]) = (number, part.squares[at]);
                    }
                }
                let squares = part.squares.chunks(columns.len());
                for (y, row) in rows.clone().zip(squares) {
                    show(picture, (columns.start, y), row);
                }
            }
        }
    }

    /// The squares of these of the board's columns and rows: those that are kept, and the others
    /// made.
    fn part(&self, board: &Original, (columns, rows): &(Range<usize>, Range<usize>)) -> Part {
        let across = columns.len();
        let numbers = numbers(board, columns.clone(), rows.clone());
        let mut squares = vec![EMPTY_SQUARE; numbers.len()];
        // The columns and rows of those that are still to be made.
        let (mut left, mut right, mut top, mut foot) = (across, 0, rows.len(), 0);
        let mut to_make = vec![false; numbers.len()];
        for (at, (square, &number)) in squares.iter_mut().zip(&numbers).enumerate() {
            let place = place(number);
            if let Some(way) = self.numbers[place].iter().position(|&of| of == number) {
                *square = self.kept[place][way];
                continue;
            }
            to_make[at] = true;
            let (x, y) = (at % across, at / across);
            (left, right) = (left.min(x), right.max(x + 1));
            (top, foot) = (top.min(y), foot.max(y + 1));
        }
        let mut made = Vec::new();
        if left < right {
            let first = (columns.start + left, rows.start + top);
            let size = (right - left, foot - top);
            let brush = &self.brush;
            let place_of = |(x, y): (usize, usize)| (y - rows.start) * across + x - columns.start;
            let wanted = |at| to_make[place_of(at)];
            brush.paint_some::<3>(board, first, size, wanted, |at, found| {
                let at = place_of(at);
                squares[at] = match found {
                    Found::Flat(entry, _) => [[entry, 0, 0]; PLACES],
                    Found::Blended(blend) => {
                        mixed(brush, blend.near, &near_their_own(brush, &blend))
                    }
                };
                made.push(at);
            });
        }
        Part {
            numbers,
            squares,
            made,
        }
    }
}

/// Where the square of the pixels with this number is kept.
fn place(number: u64) -> usize {
    (number >> (u64::BITS - KEPT_BITS)) as usize
}

/// The squares of a part of a board, with their pixels' numbers, and which of them are new.
#[derive(Default)]
struct Part {
    numbers: Vec<u64>,
    squares: Vec<Square>,
    made: Vec<usize>,
}

/// Puts a row of `squares` into a board's `picture`, the first at this pixel of the original's.
fn show(picture: &mut Picture, (x, y): (usize, usize), squares: &[Square]) {
    let (left, width) = (x * SCALE, picture.width);
    let mut over = Vec::with_capacity(squares.len() * SCALE);
    for down in 0..SCALE {
        let y = y * SCALE + down;
        let line = squares
            .iter()
            .flat_map(|square| &square[down * SCALE..][..SCALE]);
        over.clear();
        for (to, &[under, entry, hides]) in picture.pixels[y * width + left..].iter_mut().zip(line)
        {
            *to = under;
            over.push([entry, hides, hides]);
        }
        picture.layer.replace((left, y), &over);
    }
}

/// The two of the entries `near` a pixel, one over the other, that come nearest to the `colours` at
/// its places.
fn mixed(
    brush: &Brush<SCALE, PLACES>,
    near: &[u8; 9],
    [red, green, blue]: &[Places<PLACES>; 3],
) -> Square {
    let mut entries = [0; 9];
    let mut count = 0;
    for &entry in near {
        if !entries[..count].contains(&entry) {
            entries[count] = entry;
            count += 1;
        }
    }
    let entries = &entries[..count];
    let mut far = [f32::INFINITY; PLACES];
    // Which two, and how much of the second.
    let (mut which, mut parts) = ([0u32; PLACES], [0.0; PLACES]);
    for (at, &one) in entries.iter().enumerate() {
        for &other in &entries[at + 1..] {
            let [from, to]: [Colour; 2] = [one, other].map(|entry| brush.colour(entry.into()));
            let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
            let length = way[0] * way[0] + way[1] * way[1] + way[2] * way[2];
            let by = 1.0 / greater(length, 0.01);
            let number = u32::from(one) << 8 | u32::from(other);
            for place in 0..PLACES {
                let off = [
                    red[place] - from[0],
                    green[place] - from[1],
                    blue[place] - from[2],
                ];
                let along = (off[0] * way[0] + off[1] * way[1] + off[2] * way[2]) * by;
                let part = lesser(greater(along, 0.0), 1.0);
                let left = [
                    off[0] - way[0] * part,
                    off[1] - way[1] * part,
                    off[2] - way[2] * part,
                ];
                let away = left[0] * left[0] + left[1] * left[1] + left[2] * left[2];
                let nearer = away < far[place];
                far[place] = if nearer { away } else { far[place] };
                which[place] = if nearer { number } else { which[place] };
                parts[place] = if nearer { part } else { parts[place] };
            }
        }
    }
    std::array::from_fn(|place| {
        let [.., one, other] = which[place].to_be_bytes();
        let (under, [over, _, hides]) = two(one, other, parts[place]);
        [under, over, hides]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pixels that differ anywhere round one have another number: with the same they would show
    /// what the others became, a piece of another digit.
    #[test]
    fn other_pixels_round_a_pixel_have_another_number() {
        const MIDDLE: usize = 10 * HUD + 10;
        let number = |changed: &[usize]| {
            let mut pixels = vec![20; HUD * 20];
            for &at in changed {
                pixels[at] ^= 1;
            }
            numbers(&original(&pixels), 10..11, 10..11)[0]
        };
        let round = (0..81).map(|at| MIDDLE + at / 9 * HUD + at % 9 - 4 * HUD - 4);
        let round: Vec<usize> = round.collect();
        let mut seen = std::collections::BTreeSet::from([number(&[])]);
        for (count, &one) in round.iter().enumerate() {
            assert!(seen.insert(number(&[one])));
            for &other in &round[..count] {
                assert!(seen.insert(number(&[one, other])), "{one} {other}");
            }
        }
        assert_eq!(number(&[MIDDLE + 5]), number(&[]), "too far off to count");
    }
}
