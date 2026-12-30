//! The status bar's boards without what changes on them: their panels, frames and labels, and
//! the bars and the gauge once lit and once dark.

use super::SCALE;
use super::letters::{BLACK, Ink, LABEL, Letters, SMALL, at};
use super::picture::Picture;
use super::shapes::{ACROSS, DOWN, Spot, blend, frame, inside, rounded_box};

/// Lays a soft light round a place, as far as `reach` on the screen.
fn glint(picture: &mut Picture, (x, y): Spot, reach: Spot, colour: f32) {
    let area = [
        x - reach.0 / ACROSS,
        y - reach.1 / DOWN,
        x + reach.0 / ACROSS,
        y + reach.1 / DOWN,
    ];
    picture.draw(area, |(px, py)| {
        let (dx, dy) = ((px - x) * ACROSS / reach.0, (py - y) * DOWN / reach.1);
        let far = (dx * dx + dy * dy).sqrt();
        let light = (1.0 - far).clamp(0.0, 1.0);
        (colour, light * light)
    });
}

/// A raised panel over the original's columns and rows `area`: greys from `top` to `foot`, a
/// light edge at its top and left that fades away from the corner, a dark one round it.
pub(super) fn raised(
    picture: &mut Picture,
    area: [f32; 4],
    (top, foot): (f32, f32),
    (round, light): (f32, f32),
) {
    let [left, up, right, down] = area;
    picture.draw(area, |at| {
        let part = (at.1 - up) / (down - up);
        (
            blend(top, foot, part * 1.15),
            inside(frame(at, area, round)),
        )
    });
    let edge = |at: Spot| {
        let distance = frame(at, area, round);
        let (x, y) = ((at.0 - left) * ACROSS, (at.1 - up) * DOWN);
        let (near, far) = (x.min(y), x.max(y));
        let across = (right - left) * ACROSS;
        let colour = if near < 0.12 * across {
            blend(light, foot - 0.6, far / across * 1.25)
        } else {
            foot - 1.4
        };
        (
            colour.max(BLACK),
            inside(distance) * inside(-distance - 9.0),
        )
    };
    // Only where it is: two of the original's pixels at each side.
    for side in [
        [left, up, right, up + 2.0],
        [left, down - 2.0, right, down],
        [left, up + 2.0, left + 2.0, down - 2.0],
        [right - 2.0, up + 2.0, right, down - 2.0],
    ] {
        picture.draw(side, edge);
    }
}

/// The panel behind the gauge, in the driver's colours from entry `ramp`, down to row `foot`.
pub(super) fn instruments(picture: &mut Picture, ramp: f32, foot: f32) {
    let area = [0.0, 0.0, 64.0, foot];
    let fades = |y: f32| 1.0 - ((y - foot + 15.0) / 9.0).clamp(0.0, 1.0);
    let all = [0.0, 0.0, 63.5, foot + 6.0];
    picture.draw(area, |at| {
        let distance = frame(at, all, 26.0);
        let down = at.1 / foot;
        (ramp + blend(3.2, 1.0, down), inside(distance) * fades(at.1))
    });
    // The grid, whose upright lines run on over the bars, as the original's.
    let lines = |at: f32, first: f32, step: f32, size: f32| {
        let off = (at - first).rem_euclid(step);
        off.min(step - off) * size
    };
    picture.draw(area, |at| {
        let across = inside(lines(at.0, 1.5, 5.0, ACROSS) - 3.2);
        let down = inside(lines(at.1, 4.5, 4.0, DOWN) - 3.2);
        let slow = 1.0 - ((at.1 - foot + 9.0) / 9.0).clamp(0.0, 1.0);
        let by = (across * slow).max(down * fades(at.1)) * inside(frame(at, all, 26.0));
        (ramp + blend(4.4, 2.6, at.1 / 24.0), by * 0.85)
    });
    // The light edge, from the corner.
    picture.draw(area, |at| {
        let distance = frame(at, all, 26.0);
        let line = inside(distance) * inside(-distance - 8.0);
        let near = (at.0 * ACROSS).min(at.1 * DOWN) < 26.0;
        let far = (at.0 / 64.0).max(at.1 / foot);
        let colour = if near {
            blend(7.5, 3.0, far * 1.2)
        } else {
            1.0
        };
        (ramp + colour, line * fades(at.1))
    });
    glint(picture, (1.2, 1.1), (50.0, 50.0), ramp + 8.6);
}

/// An opponent's board: its strip in the driver's colours from entry `ramp`, the panel with its
/// labels, and the place's.
pub(super) fn opponent(picture: &mut Picture, letters: &mut Letters, row: i32, ramp: f32) {
    let top = row as f32;
    let (panel, strip) = ([0.0, top + 7.0, 63.7, top + 32.0], strip(top));
    raised(picture, panel, (5.0, 5.0), (14.0, 8.5));
    picture.draw(strip, |at| {
        let distance = frame(at, strip, 14.0);
        let down = (at.1 - top) / 8.8;
        let line = inside(-distance - 7.0);
        let edge = if down < 0.5 { 7.4 } else { 3.4 };
        let colour = blend(5.2, 1.2, down * 1.3);
        (ramp + blend(colour, edge, line), inside(distance))
    });
    glint(picture, (1.1, top + 1.0), (40.0, 40.0), ramp + 9.0);
    label(picture, letters, b"ON", (3, row + 11), 8.8);
    label(picture, letters, b"LAP:", (18, row + 11), 8.8);
    label(picture, letters, b"OF", (15, row + 22), 8.3);
    medal(picture, [39.2, top + 8.4, 63.7, top + 32.0]);
}

fn strip(top: f32) -> [f32; 4] {
    [0.0, top, 63.7, top + 8.8]
}

/// The panel from row `row` down where a practice race has no opponents' boards.
pub(super) fn nobody(picture: &mut Picture, row: f32) {
    let foot = picture.height() as f32 / SCALE as f32;
    let area = [0.0, row, 63.7, foot];
    raised(picture, area, (6.0, 5.6), (18.0, 9.0));
}

/// The strip of an opponent's board covered by the damage.
pub(super) fn covered(picture: &mut Picture, row: i32) {
    let strip = strip(row as f32);
    picture.draw(strip, |_| (BLACK, 1.0));
    raised(picture, strip, (5.4, 4.6), (14.0, 7.5));
}

/// The panel a place stands on.
pub(super) fn medal(picture: &mut Picture, area: [f32; 4]) {
    raised(picture, area, (7.6, 5.9), (34.0, 12.0));
    glint(picture, (area[0] + 1.3, area[1] + 1.1), (60.0, 60.0), 14.0);
}

/// The player's board under the bars: the panel with its labels, the dark frame for the car's
/// picture, and the place's; "OF" only in a race, whose laps have an end.
pub(super) fn player(picture: &mut Picture, letters: &mut Letters, race: bool) {
    raised(picture, [0.0, 50.0, 63.7, 104.0], (6.0, 6.0), (18.0, 10.5));
    glint(picture, (1.2, 51.2), (44.0, 44.0), 13.0);
    let hole = [3.0, 52.4, 60.8, 69.6];
    picture.draw(hole, |at| (BLACK, inside(frame(at, hole, 18.0))));
    label(picture, letters, b"LAP:", (8, 85), 9.5);
    if race {
        label(picture, letters, b"OF", (11, 94), 9.0);
    }
    medal(picture, [30.6, 71.6, 63.7, 104.0]);
}

pub(super) fn label(
    picture: &mut Picture,
    letters: &mut Letters,
    text: &[u8],
    (x, y): (i32, i32),
    colour: f32,
) {
    let ink = Ink {
        top: colour + 0.8,
        foot: colour - 0.4,
        edge: 0.75,
        by: 1.0,
    };
    letters.write(picture, text, at(x, y), LABEL, ink);
}

/// The groove between the bars, `line` its first row.
pub(super) fn between_bars(picture: &mut Picture, line: f32) {
    let area = [0.4, line, 62.8, line + 3.0];
    picture.draw(area, |at| {
        let part = (at.1 - line) / 3.0;
        (blend(7.4, 5.0, part), inside(frame(at, area, 24.0)))
    });
}

/// "E Turbo: F" from row `y` in the driver's colours.
pub(super) fn turbo_label(picture: &mut Picture, letters: &mut Letters, ramp: f32, y: i32) {
    let ink = Ink {
        top: ramp + 7.0,
        foot: ramp + 5.0,
        edge: 0.9,
        by: 1.0,
    };
    for (text, x) in [
        (&b"E"[..], 3),
        (b"Tu", 17),
        (b"rb", 27),
        (b"o:", 37),
        (b"F", 56),
    ] {
        letters.write(picture, text, at(x, y), LABEL, ink);
    }
}

/// The turbo bar's 58 columns from column 4 and row `y`, or empty.
pub(super) fn turbo(picture: &mut Picture, y: f32, full: bool) {
    let hole = [3.0, y - 0.7, 60.0, y + 5.4];
    picture.draw(hole, |at| (BLACK, inside(frame(at, hole, 14.0))));
    picture.draw([4.0, y, 59.0, y + 5.0], |(x, py)| {
        let column = ((x - 4.0) / 2.0).floor();
        let cell = 5.0 + column * 2.0;
        let distance = rounded_box(
            ((x - cell) * ACROSS, (py - y - 2.4) * DOWN),
            (16.0, 52.0),
            7.0,
        );
        let (dark, light) = if column < 7.0 {
            (72.0, 76.0)
        } else {
            (64.0, 68.0)
        };
        let down = (py - y) / 4.8;
        let colour = if !full {
            dark + 0.1
        } else if down < 0.45 {
            blend(light + 0.9, light - 0.2, down * 2.2)
        } else {
            blend(light - 1.3, light - 0.5, (down - 0.45) * 1.8)
        };
        (colour, inside(distance) * if full { 1.0 } else { 0.45 })
    });
}

/// The weapons bar's 55 columns from column 4 and row `y`, or empty.
pub(super) fn weapons(picture: &mut Picture, y: f32, full: bool) {
    let hole = [3.0, y - 0.5, 60.0, y + 3.3];
    picture.draw(hole, |at| (BLACK, inside(frame(at, hole, 10.0))));
    picture.draw([4.0, y, 59.0, y + 3.0], |(x, py)| {
        let column = ((x - 4.0) / 2.0).floor();
        let cell = 5.0 + column * 2.0;
        let distance = rounded_box(
            ((x - cell) * ACROSS, (py - y - 1.4) * DOWN),
            (16.0, 32.0),
            6.0,
        );
        let hot = blend(62.4, 58.2, (x - 4.0) / 22.0);
        let down = (py - y) / 2.8;
        let colour = if full {
            hot + blend(0.5, -1.0, down)
        } else {
            55.0
        };
        (colour, inside(distance) * if full { 1.0 } else { 0.35 })
    });
}

/// "TIME:" and the time's two colons from row `y`, in a race without weapons.
pub(super) fn time_label(picture: &mut Picture, letters: &mut Letters, y: i32) {
    let area = [0.4, y as f32 - 2.6, 62.8, y as f32 + 5.6];
    raised(picture, area, (6.8, 5.0), (14.0, 8.0));
    label(picture, letters, b"TIME", (2, y), 11.0);
    label(picture, letters, b":", (21, y), 9.5);
    for x in [31, 45] {
        label(picture, letters, b":", (x, y), 9.5);
    }
}

pub(super) fn name(picture: &mut Picture, letters: &mut Letters, name: &[u8], (x, y): (i32, i32)) {
    letters.write(picture, name, at(x, y), SMALL, Ink::WHITE);
}

/// "DAMAGE" from (`x`, `y`), in the ramp of `lit`, the original's entry for its brightest parts.
pub(super) fn damage_label(
    picture: &mut Picture,
    letters: &mut Letters,
    (x, y): (i32, i32),
    lit: f32,
) {
    let ink = Ink {
        top: lit + 1.0,
        foot: lit - 0.8,
        edge: 1.0,
        by: 1.0,
    };
    letters.write(picture, b"DAMAGE", at(x, y), LABEL, ink);
}
