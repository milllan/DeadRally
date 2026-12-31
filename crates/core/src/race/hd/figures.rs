//! What changes on the status bar's boards: the numbers, the places, the mines, the flag and the
//! cross.

use super::super::hud::{FRAME, RED};
use super::super::rules::NO_END;
use super::letters::{AFTER, DIGITS, Ink, Letters, OTHER_AFTER, OTHER_PLACE, PLACE, SMALL, at};
use super::picture::Picture;
use super::shapes::{ACROSS, DOWN, blend, inside};

/// A number's digits, nothing past 999.
fn digits(number: i32) -> Vec<u8> {
    let text = number.clamp(0, 999).to_string();
    // The big digits have a nought without a dot.
    text.into_bytes()
        .iter()
        .map(|&digit| if digit == b'0' { b'O' } else { digit })
        .collect()
}

/// The damage right of column `end`, and its sign.
pub(super) fn damage(
    picture: &mut Picture,
    letters: &mut Letters,
    damage: i32,
    end: i32,
    row: i32,
) {
    let ink = Ink {
        top: 14.0,
        foot: 11.4,
        edge: 1.0,
        by: 1.0,
    };
    let mut text = digits(damage);
    // Three digits stand closer, as the board ends at the first's left.
    let step = if text.len() > 2 { 29 } else { DIGITS.cell };
    let (end, row) = at(end, row);
    let left = end - step * text.len() as i32;
    text.push(b'%');
    for (left, letter) in (left..).step_by(step as usize).zip(&text) {
        letters.write(picture, &[*letter], (left, row), DIGITS, ink);
    }
}

/// The time in the small letters, as the original places it from column 27.
pub(super) fn time(
    picture: &mut Picture,
    letters: &mut Letters,
    [minutes, seconds, hundredths]: [i32; 3],
    row: i32,
) {
    let ink = Ink {
        top: 14.0,
        foot: 12.4,
        edge: 0.9,
        by: 1.0,
    };
    let left = minutes.clamp(0, 99).to_string().into_bytes();
    letters.write(
        picture,
        &left,
        at(33 - 6 * left.len() as i32, row),
        SMALL,
        ink,
    );
    for (part, column) in [(seconds, 35), (hundredths, 49)] {
        let part = format!("{:02}", part.clamp(0, 99));
        letters.write(picture, part.as_bytes(), at(column, row), SMALL, ink);
    }
}

/// The mines, as many as there are, from row `row`.
pub(super) fn mines(picture: &mut Picture, count: i32, row: i32) {
    for mine in 0..count.clamp(0, 8) {
        let middle = ((8 * mine) as f32 + 3.4, row as f32 + 2.6);
        let area = [
            middle.0 - 4.0,
            middle.1 - 3.6,
            middle.0 + 4.5,
            middle.1 + 3.8,
        ];
        picture.draw(area, |(x, y)| {
            let (dx, dy) = ((x - middle.0) * ACROSS, (y - middle.1) * DOWN);
            let far = (dx * dx + dy * dy).sqrt();
            let (lx, ly) = (dx + 22.0, dy + 24.0);
            let light = 1.0 - (lx * lx + ly * ly).sqrt() / 90.0;
            (80.6 + 4.4 * light.clamp(0.0, 1.0), inside(far - 58.0))
        });
        picture.draw(area, |(x, y)| {
            let (dx, dy) = ((x - middle.0) * ACROSS, (y - middle.1) * DOWN);
            let far = (dx * dx + dy * dy).sqrt();
            (blend(62.6, 58.6, far / 26.0), inside(far - 24.0))
        });
    }
}

/// The places' medal rolling from one to the next: picture `which` of the original's, seven a
/// place.
pub(super) fn medal(
    picture: &mut Picture,
    letters: &mut Letters,
    which: usize,
    own: bool,
    (x, y): (i32, i32),
) {
    const SUFFIXES: [&[u8]; 4] = [b"st", b"nd", b"rd", b"th"];
    let (place, part) = ((which / 7).min(3), (which % 7) as f32 / 7.0);
    let (digit, suffix) = if own {
        (PLACE, AFTER)
    } else {
        (OTHER_PLACE, OTHER_AFTER)
    };
    let at_digit = if own {
        (x + 12, y + 32)
    } else {
        (x + 4, y + 22)
    };
    let at_suffix = if own {
        (x + 68, y + 28)
    } else {
        (x + 48, y + 20)
    };
    // The next comes over the last before that goes: one of them is always bright.
    for (place, by) in [(place, 2.0 - 2.0 * part), (place + 1, 2.0 * part)] {
        if by <= 0.0 || place > 3 {
            continue;
        }
        let by = by.min(1.0);
        let ink = Ink {
            top: 14.0,
            foot: 11.2,
            // While it comes, a dark edge would only dim the last.
            edge: if by < 1.0 && place > which / 7 {
                0.0
            } else {
                1.0
            },
            by,
        };
        letters.write(picture, &[b'1' + place as u8], at_digit, digit, ink);
        letters.write(picture, SUFFIXES[place], at_suffix, suffix, ink);
    }
}

/// The chequered flag of a car that has finished, 22 columns and 28 rows from (`x`, `y`).
pub(super) fn flag(picture: &mut Picture, (x, y): (f32, f32)) {
    picture.draw([x, y, x + 23.0, y + 28.0], |(px, py)| {
        let (dx, dy) = (px - x, py - y);
        // The stick from its top right to its foot.
        let stick = {
            let along = (dy - 8.0) / 17.0;
            let at = 20.6 - 7.0 * along;
            inside((dx - at).abs() * ACROSS - 9.0)
                * inside(-(dy - 7.0) * DOWN)
                * inside((dy - 25.0) * DOWN)
        };
        // The cloth: a slanting square with a wave in it.
        let u = (dx * 0.83 + (dy - 8.0) * 0.30) / 18.5;
        let v =
            ((dy - 1.5) - dx * 0.38 + 1.3 * crate::trig::sin(f64::from(dx) * 0.42) as f32) / 13.5;
        let edge = (-u).max(u - 1.0).max(-v).max(v - 1.0) * 270.0;
        let cloth = inside(edge);
        let chequer = |at: f32, count: f32| {
            let off = (at * count).rem_euclid(2.0);
            ((0.5 - (off - 0.5).abs()).max(-1.0) * 12.0).clamp(-0.5, 0.5)
        };
        let white = 0.5 + 2.0 * chequer(u, 4.0) * chequer(v, 3.0);
        let light = crate::trig::sin(f64::from(dx) * 0.42 + 0.6) as f32;
        if cloth >= stick {
            (blend(4.6, 13.0 + light, white), cloth)
        } else {
            (11.0, stick)
        }
    });
}

/// The cross over the board of a wreck.
pub(super) fn cross(picture: &mut Picture, top: f32) {
    let bars = [((10.5, 9.8), (55.0, 24.2)), ((11.5, 25.6), (52.0, 6.2))];
    let distance = |(x, y): (f32, f32), ((x0, y0), (x1, y1)): ((f32, f32), (f32, f32))| {
        let (x, y) = ((x - x0) * ACROSS, (y - y0) * DOWN);
        let (ax, ay) = ((x1 - x0) * ACROSS, (y1 - y0) * DOWN);
        let length = (ax * ax + ay * ay).sqrt();
        let along = ((x * ax + y * ay) / length).clamp(0.0, length);
        let (dx, dy) = (x - ax * along / length, y - ay * along / length);
        ((dx * dx + dy * dy).sqrt(), dy)
    };
    for (first, second) in bars {
        let bar = (first, second);
        picture.draw([0.0, top, 64.0, top + 32.0], |(x, y)| {
            let (far, _) = distance((x - 0.8, y - top - 1.4), bar);
            (4.0, (1.4 - far / 32.0).clamp(0.0, 0.85))
        });
        picture.draw([0.0, top, 64.0, top + 32.0], |(x, y)| {
            let (far, down) = distance((x, y - top), bar);
            (blend(14.0, 8.0, down / 60.0 + 0.55), inside(far - 27.0))
        });
    }
}

/// The red frame round the board of who is about to be out, its first row `top`.
pub(super) fn red_frame(picture: &mut Picture, top: f32) {
    let (foot, wide) = (top + 32.0, FRAME as f32);
    let bars = [
        [0.0, top, 64.0, top + wide],
        [0.0, foot - wide, 64.0, foot],
        [0.0, top, wide, foot],
        [64.0 - wide, top, 64.0, foot],
    ];
    for bar in bars {
        picture.draw(bar, |_| (f32::from(RED), 1.0));
    }
}

/// A count of laps from column `column`; two digits close together.
pub(super) fn lap(picture: &mut Picture, letters: &mut Letters, laps: i32, column: i32, row: i32) {
    let ink = Ink {
        top: 14.0,
        foot: 11.4,
        edge: 1.0,
        by: 1.0,
    };
    let text = if laps == NO_END {
        b"-".to_vec()
    } else {
        digits(laps)
    };
    let left = at(column, row);
    for (index, digit) in (0..).zip(&text) {
        let step = if text.len() > 1 { 22 * index - 8 } else { 0 };
        letters.write(picture, &[*digit], (left.0 + step, left.1), DIGITS, ink);
    }
}
