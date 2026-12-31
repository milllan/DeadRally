//! The mark of the driver under contract on the boards of an HD race
//! (docs/design/2026-12-31-stakes-design.md): a gun's sight in the place's box, under the "st" of
//! "1st", where that is empty; crossed out once the car is a wreck. For the original's own boards it
//! is of their pixels and goes into the HD picture's copy of them, and is made sharp with them.

use super::super::hud::Shown;
use super::super::intro::HUD;
use super::blank::{BOARD, BOARDS};
use super::picture::Picture;
use super::shapes::{ACROSS, DOWN, blend, inside};

/// Its first column, and its first row on an opponent's board.
const LEFT: usize = 53;
const TOP: usize = 21;
/// The race's entries: the brightest red and, for a contract that is over, one darker; white; and
/// black.
const RED: u8 = 76;
const DARK_RED: u8 = 75;
const WHITE: u8 = 14;
const BLACK: u8 = 4;

/// The sight in the original's pixels, and the cross over it.
type Dots = [&'static [u8; 9]; 7];
const SIGHT: Dots = [
    b"....#....",
    b"..##.##..",
    b".#.....#.",
    b"##..#..##",
    b".#.....#.",
    b"..##.##..",
    b"....#....",
];
const CROSS: Dots = [
    b"##.....##",
    b".##...##.",
    b"..##.##..",
    b"...###...",
    b"..##.##..",
    b".##...##.",
    b"##.....##",
];

/// Puts it on the status bar's `pixels`, the original's.
pub(super) fn mark(pixels: &mut [u8], shown: &Shown) {
    for (index, board) in shown.boards.iter().enumerate().skip(1) {
        if !board.hunted {
            continue;
        }
        let first = (BOARDS + BOARD * (index - 1) + TOP) * HUD + LEFT;
        let mut lay = |dots: &Dots, entry: u8| {
            for (y, row) in dots.iter().enumerate() {
                for (x, _) in row.iter().enumerate().filter(|(_, dot)| **dot == b'#') {
                    pixels[first + y * HUD + x] = entry;
                }
            }
        };
        if board.damage_bar > 0 {
            lay(&SIGHT, RED);
        } else {
            lay(&SIGHT, DARK_RED);
            lay(&CROSS, WHITE);
        }
    }
}

/// The same on the board drawn anew whose first row is `top`.
pub(super) fn draw(picture: &mut Picture, top: usize, wrecked: bool) {
    let middle = (LEFT as f32 + 4.5, (top + TOP) as f32 + 3.5);
    let off = |(x, y): (f32, f32)| ((x - middle.0) * ACROSS, (y - middle.1) * DOWN);
    // How far a place is from the ring, its four ticks and its dot, and from the cross.
    let sight = |at: (f32, f32)| {
        let (x, y) = off(at);
        let far = (x * x + y * y).sqrt();
        let ring = (far - 60.0).abs() - 7.0;
        let tick = (x.abs().min(y.abs()) - 7.0).max((far - 66.0).abs() - 20.0);
        ring.min(tick).min(far - 11.0)
    };
    let cross = |at: (f32, f32)| {
        let (x, y) = off(at);
        let across = (x + y).abs().min((x - y).abs()) / std::f32::consts::SQRT_2;
        (across - 7.0).max(x.abs().max(y.abs()) - 72.0)
    };
    let mut lay = |shape: &dyn Fn((f32, f32)) -> f32, light: u8, dark: u8| {
        let (left, top) = (middle.0 - 5.5, middle.1 - 4.5);
        let area = [left, top, middle.0 + 5.5, middle.1 + 4.5];
        let [light, dark, black] = [light, dark, BLACK].map(f32::from);
        // Dark round it, as round the letters.
        picture.draw(area, |at| (black, 0.8 * inside(shape(at) - 9.0)));
        picture.draw(area, |at| {
            let down = (off(at).1 + 84.0) / 168.0;
            (blend(light, dark, down), inside(shape(at)))
        });
    };
    if wrecked {
        lay(&sight, DARK_RED, DARK_RED);
        lay(&cross, WHITE, WHITE - 3);
    } else {
        lay(&sight, RED, DARK_RED);
    }
}
