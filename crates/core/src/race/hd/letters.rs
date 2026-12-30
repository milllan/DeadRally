//! The letters and digits of the HD races, DeadRally's own: strokes of one width, their corners
//! rounded, drawn at the size asked for with soft edges. They stand in cells as wide as the
//! original's letters, so what is written ends where the original's does.

use std::collections::BTreeMap;

use super::letter_shapes::strokes;
use super::picture::Picture;
use super::shapes::{ACROSS, DOWN, Spot, inside};
use super::{SCALE, TIMES};

/// How a size of letters is drawn: the cell's columns in the HD picture, where the middles of
/// the strokes start in it, how far apart the shapes' units are, half a stroke's width on the
/// screen, how far a corner is rounded, how much a row leans to the right of the next, and how
/// far its dark edge reaches past it on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Size {
    pub(super) cell: i32,
    pub(super) from: Spot,
    pub(super) unit: Spot,
    pub(super) half: f32,
    pub(super) round: f32,
    pub(super) lean: f32,
    pub(super) edge: f32,
}

const fn size(cell: i32, from: Spot, unit: Spot, (half, round, lean): (f32, f32, f32)) -> Size {
    Size {
        cell,
        from,
        unit,
        half,
        round,
        lean,
        edge: EDGE,
    }
}

/// The original's small font: names, the time, the race's messages.
pub(super) const SMALL: &Size = &size(24, (2.4, 1.8), (2.1, 1.62), (9.0, 22.0, 0.0));
/// What is written on the boards.
pub(super) const LABEL: &Size = &size(20, (2.4, 2.0), (1.62, 1.6), (8.0, 18.0, 0.0));
/// The damage and the laps.
pub(super) const DIGITS: &Size = &size(32, (4.0, 2.6), (2.2, 2.95), (15.0, 34.0, 0.1));
/// The player's place and the others', and the small letters after them.
pub(super) const PLACE: &Size = &size(52, (7.0, 5.0), (3.6, 5.3), (33.0, 70.0, 0.12));
pub(super) const OTHER_PLACE: &Size = &size(42, (6.0, 4.4), (2.8, 4.2), (26.0, 56.0, 0.12));
pub(super) const AFTER: &Size = &size(21, (2.6, 2.4), (1.85, 2.6), (9.5, 22.0, 0.1));
pub(super) const OTHER_AFTER: &Size = &size(18, (2.2, 2.0), (1.6, 2.15), (8.0, 19.0, 0.1));
/// A practice race's lap as it ends, and its gap to the best: with a wide dark edge, as they
/// stand on any track and are read at speed.
pub(super) const LAP: &Size = &Size {
    edge: 26.0,
    ..size(28, (2.8, 2.1), (2.45, 1.9), (11.5, 25.0, 0.0))
};
pub(super) const GAP: &Size = &Size {
    edge: 28.0,
    ..size(40, (5.6, 3.6), (2.8, 3.8), (22.0, 46.0, 0.1))
};
/// The gap to the ghost's lap within a practice's lap: smaller than at its end.
pub(super) const WITHIN: &Size = &Size {
    edge: 26.0,
    ..size(30, (4.2, 2.7), (2.1, 2.7), (16.0, 34.0, 0.1))
};
/// What a key has changed ([`crate::host::Note`]).
const NOTE: &Size = &Size {
    edge: 26.0,
    ..size(25, (2.6, 1.9), (2.15, 1.7), (10.0, 23.0, 0.0))
};
/// "DEATH RALLY" on the pause's box.
pub(super) const LOGO: &Size = &size(100, (12.0, 9.0), (7.4, 7.2), (62.0, 70.0, 0.24));

/// How far most letters' dark edge reaches past them on the screen, and the pixels left for it
/// round the cell.
const EDGE: f32 = 13.0;
const MARGIN: i32 = 6;
/// The shapes are drawn on 8 units across and 10 down.
const UNITS: Spot = (8.0, 10.0);

/// A letter at a size: for each pixel how much of it is the letter, and its dark edge.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    width: usize,
    pixels: Vec<(f32, f32)>,
}

/// A straight piece of a stroke; its ends are square where the stroke ends, else round.
struct Piece {
    from: Spot,
    along: Spot,
    length: f32,
    ends: (bool, bool),
}

impl Piece {
    /// How far `at` is from its edge.
    fn distance(&self, at: Spot, half: f32) -> f32 {
        let (x, y) = (at.0 - self.from.0, at.1 - self.from.1);
        let along = x * self.along.0 + y * self.along.1;
        let beside = (x * self.along.1 - y * self.along.0).abs();
        let (past, square) = if along < 0.0 {
            (-along, self.ends.0)
        } else {
            (along - self.length, self.ends.1)
        };
        if past <= 0.0 {
            beside - half
        } else if square {
            beside.max(past) - half
        } else {
            (beside * beside + past * past).sqrt() - half
        }
    }
}

/// The straight pieces of a stroke through `points` on the screen, its corners cut `round` from
/// them and turned in a curve.
fn pieces(points: &[Spot], round: f32) -> Vec<Piece> {
    const STEPS: usize = 6;
    let mix = |a: Spot, b: Spot, part: f32| (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
    let length = |a: Spot, b: Spot| {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        (x * x + y * y).sqrt()
    };
    let mut path = vec![points[0]];
    for corner in points.windows(3) {
        let [before, at, after] = [corner[0], corner[1], corner[2]];
        let cut = |to: Spot| mix(at, to, (round / length(at, to)).min(0.5));
        let (start, end) = (cut(before), cut(after));
        path.extend((0..=STEPS).map(|step| {
            let part = step as f32 / STEPS as f32;
            mix(mix(start, at, part), mix(at, end, part), part)
        }));
    }
    path.push(points[points.len() - 1]);
    let last = path.len() - 2;
    let two = path.windows(2).enumerate();
    two.filter_map(|(number, two)| {
        let length = length(two[0], two[1]);
        let along = (
            (two[1].0 - two[0].0) / length,
            (two[1].1 - two[0].1) / length,
        );
        (length > 0.0).then_some(Piece {
            from: two[0],
            along,
            length,
            ends: (number == 0, number == last),
        })
    })
    .collect()
}

fn drawn(letter: u8, size: &Size) -> Drawn {
    let pixel = (ACROSS / SCALE as f32, DOWN / SCALE as f32);
    let place = |&(x, y): &Spot| {
        let lean = (UNITS.1 - y) * size.unit.1 * pixel.1 * size.lean;
        (
            (size.from.0 + x * size.unit.0) * pixel.0 + lean,
            (size.from.1 + y * size.unit.1) * pixel.1,
        )
    };
    let pieces: Vec<Piece> = strokes(letter)
        .iter()
        .flat_map(|stroke| {
            let points: Vec<Spot> = stroke.iter().map(place).collect();
            pieces(&points, size.round)
        })
        .collect();
    // Nothing of a slanting stroke's square end past the letter's sides.
    let (top, foot) = (place(&(0.0, 0.0)).1, place(&UNITS).1);
    let sides = [size.from.0, size.from.0 + UNITS.0 * size.unit.0].map(|x| x * pixel.0);
    let height = ((foot + size.half) / pixel.1).ceil() as i32 + 2 * MARGIN;
    let width = size.cell + 2 * MARGIN;
    let middle = |at: i32| (at - MARGIN) as f32 + 0.5;
    let pixels = (0..height * width).map(|at| {
        let at = (middle(at % width) * pixel.0, middle(at / width) * pixel.1);
        let nearest = pieces.iter().map(|piece| piece.distance(at, size.half));
        let distance = nearest.fold(f32::INFINITY, f32::min);
        let upright = at.0 - (foot - at.1) * size.lean;
        let past = (top - at.1)
            .max(at.1 - foot)
            .max(sides[0] - upright)
            .max(upright - sides[1]);
        let distance = distance.max(past - size.half);
        let edge = (1.0 - distance / size.edge).clamp(0.0, 1.0);
        (inside(distance), edge * edge * (3.0 - 2.0 * edge))
    });
    Drawn {
        width: width as usize,
        pixels: pixels.collect(),
    }
}

/// The letters drawn so far, each when it is first written.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Letters {
    /// By the cell's columns, no two sizes' the same, and the letter.
    drawn: BTreeMap<(i32, u8), Drawn>,
}

/// How text is coloured: from its first row's colour to its last's, and how dark its edge is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ink {
    pub(super) top: f32,
    pub(super) foot: f32,
    pub(super) edge: f32,
    /// How much of it shows.
    pub(super) by: f32,
}

impl Ink {
    /// The original's small letters.
    pub(super) const WHITE: Ink = Ink {
        top: 14.0,
        foot: 12.6,
        edge: 1.0,
        by: 1.0,
    };
}

/// Black, an entry that every track has so.
pub(super) const BLACK: f32 = 4.0;

impl Letters {
    /// Writes `text` into `picture`, its first cell's top left at `at` of its pixels; what falls
    /// outside or on a status bar that stays is left out.
    pub(super) fn write(
        &mut self,
        picture: &mut Picture,
        text: &[u8],
        at: (i32, i32),
        size: &Size,
        ink: Ink,
    ) {
        for &letter in text {
            self.drawn
                .entry((size.cell, letter))
                .or_insert_with(|| drawn(letter, size));
        }
        let cells = || (at.0..).step_by(size.cell as usize).zip(text);
        for under in [true, false] {
            for (left, letter) in cells() {
                let drawn = &self.drawn[&(size.cell, *letter)];
                let rows = drawn.pixels.chunks(drawn.width);
                let last = (rows.len() as i32 - 2 * MARGIN).max(1) as f32;
                for (row, line) in (0..).zip(rows) {
                    let y = at.1 + row - MARGIN;
                    let down = ((row - MARGIN) as f32 / last).clamp(0.0, 1.0);
                    let colour = ink.top + (ink.foot - ink.top) * down;
                    for (x, &(letter, edge)) in (left - MARGIN..).zip(line) {
                        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
                            continue;
                        };
                        if x < picture.left
                            || x >= picture.width
                            || y >= picture.pixels.len() / picture.width
                        {
                            continue;
                        }
                        if under {
                            if letter >= 1.0 && ink.by >= 1.0 {
                                // The letter itself comes over it.
                                continue;
                            }
                            picture.lay((x, y), BLACK, edge * ink.edge * ink.by);
                        } else {
                            picture.lay((x, y), colour, letter * ink.by);
                        }
                    }
                }
            }
        }
    }
}

/// The letters of what is laid over a frame, not painted into it, each drawn when it first shows.
#[derive(Clone, Debug, Default)]
pub(crate) struct NoteLetters {
    drawn: BTreeMap<u8, Drawn>,
}

impl NoteLetters {
    /// `text` in one line: its width, and for each pixel how much of it is a letter, and how much
    /// the dark edge under them.
    pub(crate) fn line(&mut self, text: &[u8]) -> (usize, Vec<(f32, f32)>) {
        let width = NOTE.cell as usize * text.len() + 2 * MARGIN as usize;
        let mut pixels: Vec<(f32, f32)> = Vec::new();
        for (left, &letter) in (0..).step_by(NOTE.cell as usize).zip(text) {
            let cell = self.drawn.entry(letter);
            let cell = cell.or_insert_with(|| drawn(letter, NOTE));
            pixels.resize(cell.pixels.len() / cell.width * width, (0.0, 0.0));
            let rows = pixels.chunks_mut(width).zip(cell.pixels.chunks(cell.width));
            for (row, line) in rows {
                for (pixel, &(letter, edge)) in row[left..].iter_mut().zip(line) {
                    *pixel = (pixel.0.max(letter), pixel.1.max(edge));
                }
            }
        }
        (width, pixels)
    }

    /// The column of a line its letter `number` starts at.
    pub(crate) fn column(number: usize) -> usize {
        NOTE.cell as usize * number + MARGIN as usize
    }
}

/// `at` of the original's pixels in the HD picture's.
pub(super) const fn at(x: i32, y: i32) -> (i32, i32) {
    (x * TIMES, y * TIMES)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &[u8], size: &Size, width: usize) -> Picture {
        let mut picture = Picture::new(width, 200);
        picture.pixels.fill(8);
        let at = (MARGIN, MARGIN);
        Letters::default().write(&mut picture, text, at, size, Ink::WHITE);
        picture
    }

    /// Every letter a player can type into a name (`menu/licence.rs`), and all else the race
    /// writes, has a shape of its own: one missing or like another would be another name. The
    /// space alone is empty.
    #[test]
    fn every_letter_shows_and_is_its_own() {
        let shapes: Vec<Vec<u8>> = (b' '..=b'_')
            .map(|letter| written(&[letter], SMALL, 40).pixels)
            .collect();
        let empty = written(b"", SMALL, 40).pixels;
        for (at, shape) in shapes.iter().enumerate() {
            assert_eq!(*shape == empty, at == 0, "{at}");
            assert!(!shapes[..at].contains(shape), "{at}");
        }
        assert_eq!(
            written(&[7, 200], SMALL, 60).pixels,
            written(b"", SMALL, 60).pixels
        );
    }

    /// The longest name typed, ten letters, ends on the board, wherever its letters are wide,
    /// and no letter reaches into the next one's cell.
    #[test]
    fn a_letter_stays_in_its_cell() {
        for letter in b' '..=b'_' {
            let picture = written(&[letter], SMALL, 40);
            for (at, &pixel) in picture.pixels.iter().enumerate() {
                let x = (at % 40) as i32 - MARGIN;
                assert!(
                    pixel != 14 || (0..SMALL.cell).contains(&x),
                    "{letter} at {x}"
                );
            }
        }
        // From column 3 of the board's 64.
        assert!(4 * 3 + 10 * SMALL.cell <= 4 * 64);
    }

    /// Written over the picture's sides, a note is cut there.
    #[test]
    fn a_text_across_the_picture_s_sides_is_cut() {
        for at in [(-20, 5), (30, -10), (30, 195), (-400, 0), (90, 190)] {
            let mut picture = Picture::new(100, 200);
            Letters::default().write(&mut picture, b"$500", at, SMALL, Ink::WHITE);
        }
    }
}
