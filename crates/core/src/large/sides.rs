//! What shows left and right of the menus on a screen wider than 4:3. The original's 640 columns
//! stay as they are, in the middle; only what is background there runs on past their edges, and
//! nothing that can be read or recognised is shown twice, mirrored or drawn out:
//!
//! - The menus' background is light in rays from one point. So the rays run on from it as they
//!   leave the picture, and how light it is at a height falls off into the dark ([`rays`]). The
//!   logo's streaks, lines of light in the original too, end past the edge as they fade there.
//! - The two lines at the foot run on to the edges of the screen ([`line`]).
//! - The logos, the title and the credits are pictures that end where they end: their edge goes
//!   out into black, or on where it is of one colour ([`soft`]). So does the flag of a race's
//!   preview, into the background ([`flag`]).
//!
//! All is in the palette entries the original has there, dithered, as its background is: so a
//! fade, a pulse and the background's turning colour go over the old edge without a seam.

use std::sync::Arc;

use super::shades::{Found, Look};
use super::{Made, TIMES, WHOLE};
use crate::canvas::{HEIGHT, WIDTH};

/// How many of the original's columns a side has at the most: what 21:9 takes, as in a race.
pub(super) const SIDE: usize = 240;
/// The large pixels of a side, and of both: a row of a [`Made`] pair of sides, the left one first.
const ACROSS: usize = SIDE * TIMES;
pub(super) const ROW: usize = 2 * ACROSS;
/// A side of the original's picture.
const EDGES: [Edge; 2] = [Edge::Left, Edge::Right];

/// What a picture has beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Beside {
    /// It is not background, or not at the edges.
    Nothing,
    Rays,
    Line,
    Soft,
    Flag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
}

impl Edge {
    /// The column of a large picture `inside` columns from this edge.
    fn column(self, inside: usize) -> usize {
        match self {
            Edge::Left => inside,
            Edge::Right => WIDTH * TIMES - 1 - inside,
        }
    }

    /// Where the pixel `outside` columns past it is in a row of the sides.
    fn place(self, outside: usize) -> usize {
        match self {
            Edge::Left => ACROSS - 1 - outside,
            Edge::Right => ACROSS + outside,
        }
    }
}

/// How many of a side's large columns show beside a menu, where a race would have so many of the
/// original's columns ([`crate::host::race_columns`]).
pub(super) fn columns(race: Option<u32>) -> u32 {
    // A race's pixel is two of a menu's, and half of what is more is on each side.
    let more = race.map_or(0, |race| race.saturating_sub(320));
    more.min(SIDE as u32) * TIMES as u32
}

/// Gives `made`, which `look` is for, what is `beside` it.
pub(super) fn add(made: &mut Made, beside: Beside, look: &Look, found: &mut Found) {
    let sides = match beside {
        Beside::Nothing => return,
        Beside::Rays => rays(made),
        Beside::Line => line(made),
        Beside::Soft => soft(made, look, found),
        Beside::Flag => flag(made, look, found),
    };
    made.sides = Some(Arc::new(sides));
}

/// The part of 1 above which the pixel at (`x`, `y`) takes the next step: as many of 64 pixels
/// take it as the shade between two steps is far from the lower one.
fn threshold(x: usize, y: usize) -> f32 {
    let mut order = 0;
    for bit in 0..3 {
        let (x, y) = (x >> bit & 1, y >> bit & 1);
        order = order << 2 | (x ^ y) << 1 | y;
    }
    1.0 - (order as f32 + 0.5) / 64.0
}

/// How far a large column `outside` an edge is from it, in the original's columns.
fn distance(outside: usize) -> f32 {
    (outside as f32 + 0.5) / TIMES as f32
}

/// The point the background's rays come from, in the original's pixels.
const FROM: (f32, f32) = (533.0, 360.5);
/// The background's ramp and the logo's, and the row the logo's box ends at.
const BACKGROUND: u8 = 192;
const FIRE: u8 = 96;
const LOGO_ROWS: usize = 66 * TIMES;
/// How many columns inside the edge a ray's light is measured over: the background is dithered.
const MEASURED: usize = 10;
/// How much of the light goes with each column, as it does inside the edges, and how many rows of
/// it are taken together for how light it is at a height.
const FALL: f32 = 0.006;
const HEIGHTS: f32 = 14.0;

/// The menus' background past its edges.
fn rays(made: &Made) -> Made {
    let rows = HEIGHT * TIMES;
    let mut pixels = vec![BACKGROUND; ROW * rows];
    let times = TIMES as f32;
    let from = (FROM.0 * times, FROM.1 * times);
    let level = |x: usize, y: f32| {
        let at = |y: usize| {
            let entry = made.pixels[y.min(rows - 1) * WIDTH * TIMES + x];
            f32::from(entry.saturating_sub(BACKGROUND)) * f32::from(u8::from(y >= LOGO_ROWS))
        };
        let above = y.clamp(0.0, (rows - 1) as f32);
        let part = above.fract();
        at(above as usize) * (1.0 - part) + at(above as usize + 1) * part
    };
    for edge in EDGES {
        let from_edge = edge.column(0) as f32 - from.0;
        let mean = |of: &dyn Fn(usize) -> f32| {
            let inside = (0..MEASURED * TIMES).map(|inside| of(edge.column(inside)));
            inside.sum::<f32>() / (MEASURED * TIMES) as f32
        };
        // How light it is about each height, and how much more or less the ray that leaves there.
        let light: Vec<f32> = (0..rows).map(|y| mean(&|x| level(x, y as f32))).collect();
        let around = smooth(&light, HEIGHTS * times);
        let ray = |y: usize| {
            mean(&|x| {
                let y = from.1 + (y as f32 - from.1) * (x as f32 - from.0) / from_edge;
                level(x, y) / between(&around, y).max(0.3)
            })
        };
        let ray: Vec<f32> = (0..rows).map(ray).collect();
        for outside in 0..ACROSS {
            let away = distance(outside);
            let far = away / SIDE as f32;
            // Measured inside the edge, it is as light there as in the middle of that.
            let gone = FALL * (away + MEASURED as f32 / 2.0);
            let fall = (1.0 - far * far) / (1.0 + gone + gone * gone / 2.0);
            let part = from_edge.abs() / (from_edge.abs() + outside as f32 + 1.0);
            let x = edge.place(outside);
            for y in LOGO_ROWS..rows {
                let leaves = from.1 + (y as f32 - from.1) * part;
                let ray = between(&ray, leaves);
                let light = around[y] * ray * fall;
                pixels[y * ROW + x] = BACKGROUND + (light + threshold(x, y)) as u8;
            }
        }
        for y in 0..LOGO_ROWS + 2 * TIMES {
            streak(made, edge, y, &mut pixels[y * ROW..][..ROW]);
        }
    }
    Made {
        pixels: pixels.into(),
        there: None,
        sides: None,
    }
}

/// The value between two of `values`, those at the ends past them.
fn between(values: &[f32], at: f32) -> f32 {
    let at = at.clamp(0.0, (values.len() - 1) as f32);
    let first = at as usize;
    let next = values[(first + 1).min(values.len() - 1)];
    values[first] + (next - values[first]) * at.fract()
}

/// The logo's streak of light at row `y`, if one reaches the edge: the brighter the longer, and
/// darker to its end.
fn streak(made: &Made, edge: Edge, y: usize, row: &mut [u8]) {
    let line = &made.pixels[y * WIDTH * TIMES..][..WIDTH * TIMES];
    let last = line[edge.column(0)];
    let first = if (FIRE..FIRE + 32).contains(&last) {
        FIRE - 1
    } else if last > BACKGROUND && y < LOGO_ROWS {
        BACKGROUND
    } else {
        return;
    };
    let light = f32::from(last - first);
    let reach = 18.0 + 9.0 * light;
    for outside in 0..ACROSS {
        let left = light * (1.0 - distance(outside) / reach);
        if left <= 0.0 {
            break;
        }
        let x = edge.place(outside);
        let step = (left + threshold(x, y)) as u8;
        if step > 0 {
            row[x] = first + step;
        }
    }
}

/// Where the lines at the foot are nothing but line, and where the right one's end has its shadow,
/// which the line goes over: the piece left of it touches the edge.
const PLAIN: usize = 320;
const SHADOW: usize = 638;

/// The lines at the foot, on to the edges of the screen.
fn line(made: &mut Made) -> Made {
    let across = WIDTH * TIMES;
    let rows = made.pixels.len() / across;
    let mut sides = [vec![0; ROW * rows], vec![0; ROW * rows]];
    let there = made.there.as_mut().expect("the lines have clear pixels");
    let mut whole = [Arc::make_mut(&mut made.pixels), Arc::make_mut(there)];
    for y in 0..rows {
        let plain = whole.each_ref().map(|all| all[y * across + PLAIN * TIMES]);
        if plain[1] == 0 {
            continue;
        }
        let parts = whole.iter_mut().zip(&mut sides).zip(plain);
        for ((all, sides), plain) in parts {
            all[y * across..][SHADOW * TIMES..across].fill(plain);
            sides[y * ROW..][..ROW].fill(plain);
        }
    }
    let [pixels, there] = sides;
    Made {
        pixels: pixels.into(),
        there: Some(there.into()),
        sides: None,
    }
}

/// How far the edge of a picture reaches as it goes out, and the flag's, in the original's columns;
/// and how much softer a picture gets with each of them.
const SOFT: usize = 40;
const FLAG: usize = 32;
const SOFTER: f32 = 0.1;
/// The columns an edge's colours are the means of.
const EDGE: usize = 2 * TIMES;

/// A picture's edges going out into black.
fn soft(made: &Made, look: &Look, found: &mut Found) -> Made {
    let across = WIDTH * TIMES;
    let rows = made.pixels.len() / across;
    let mut pixels = vec![look.nearest_to_black(); ROW * rows];
    for edge in EDGES {
        let inside = |y: usize, inside: usize| made.pixels[y * across + edge.column(inside)];
        let one = inside(0, 0);
        if (0..rows).all(|y| (0..EDGE).all(|x| inside(y, x) == one)) {
            for row in pixels.chunks_mut(ROW) {
                (0..ACROSS).for_each(|outside| row[edge.place(outside)] = one);
            }
            continue;
        }
        let colour = |y: usize| {
            let colours = (0..EDGE).map(|x| look.colour(inside(y, x)));
            let sum = colours.fold([0.0; 3], |sum, colour| plus(sum, colour, 1.0));
            sum.map(|sum| sum / EDGE as f32)
        };
        let colours: Vec<[f32; 3]> = (0..rows).map(colour).collect();
        go_out(
            &colours,
            (SOFT, SOFTER),
            (look, found),
            |outside, y, entry| {
                pixels[y * ROW + edge.place(outside)] = entry;
            },
        );
    }
    Made {
        pixels: pixels.into(),
        there: None,
        sides: None,
    }
}

/// The flag of a race's preview going out into the background.
fn flag(made: &Made, look: &Look, found: &mut Found) -> Made {
    let across = WIDTH * TIMES;
    let rows = made.pixels.len() / across;
    let there = made.there.as_deref().unwrap_or(&[]);
    let mut sides = [vec![0; ROW * rows], vec![0; ROW * rows]];
    let [pixels, all_there] = &mut sides;
    for edge in EDGES {
        // Above the flag the banner is a piece of the background.
        let colour = |y: usize| {
            let last = y * across + edge.column(0);
            let is_flag = there[last] == WHOLE && made.pixels[last] < BACKGROUND;
            is_flag.then(|| look.colour(made.pixels[last]))
        };
        let colours: Vec<[f32; 3]> = (0..rows).map(|y| colour(y).unwrap_or_default()).collect();
        go_out(&colours, (FLAG, 0.0), (look, found), |outside, y, entry| {
            // Where nothing is left of it the background is.
            if entry != 0 {
                let at = y * ROW + edge.place(outside);
                (pixels[at], all_there[at]) = (entry, WHOLE);
            }
        });
    }
    let [pixels, there] = sides;
    Made {
        pixels: pixels.into(),
        there: Some(there.into()),
        sides: None,
    }
}

fn plus(colour: [f32; 3], other: [f32; 3], part: f32) -> [f32; 3] {
    std::array::from_fn(|k| colour[k] + other[k] * part)
}

/// An edge whose rows have these `colours` going out into black over `reach` of the original's
/// columns, each as much `softer`: `put` gets the entry for each column outside it and each row.
/// A palette has few dark entries of a hue: how far each is off goes on to the pixels round it.
fn go_out(
    colours: &[[f32; 3]],
    (reach, softer): (usize, f32),
    (look, found): (&Look, &mut Found),
    mut put: impl FnMut(usize, usize, u8),
) {
    let (rows, columns) = (colours.len(), reach * TIMES);
    let of = |k: usize| colours.iter().map(|colour| colour[k]).collect();
    let colours: [Vec<f32>; 3] = std::array::from_fn(of);
    let columns: Vec<[Vec<f32>; 3]> = (0..columns)
        .map(|outside| {
            let away = distance(outside);
            let part = away / reach as f32;
            let left = 1.0 - part * part * (3.0 - 2.0 * part);
            colours.each_ref().map(|colour| {
                let mut colour = smooth(colour, softer * away * TIMES as f32);
                colour.iter_mut().for_each(|value| *value *= left);
                colour
            })
        })
        .collect();
    let mut off = vec![[0.0; 3]; columns.len() + 2];
    for y in 0..rows {
        let mut below = vec![[0.0; 3]; columns.len() + 2];
        for (outside, colour) in columns.iter().enumerate() {
            let place = outside + 1;
            let wanted = colour.each_ref().map(|colour| colour[y]);
            let wanted = plus(wanted, off[place], 1.0);
            let entry = found.nearest(look, look.steady(), wanted);
            put(outside, y, entry);
            let left = plus(wanted, look.colour(entry), -1.0);
            let left = left.map(|left| left.clamp(-MOST_OFF, MOST_OFF));
            off[place + 1] = plus(off[place + 1], left, 7.0 / 16.0);
            for (to, part) in below[place - 1..].iter_mut().zip([3.0, 5.0, 1.0]) {
                *to = plus(*to, left, part / 16.0);
            }
        }
        off = below;
    }
}

/// The most that goes on: a colour no two entries make must not add up.
const MOST_OFF: f32 = 24.0;

/// Each of `values` the mean of those round it, over about as far as `spread` says on each side.
fn smooth(values: &[f32], spread: f32) -> Vec<f32> {
    // Two means of a stretch, one of the other, fall off to both sides, and take as long however
    // long it is.
    let once = |values: &[f32]| {
        let mut sums = vec![0.0; values.len() + 1];
        for (at, value) in values.iter().enumerate() {
            sums[at + 1] = sums[at] + value;
        }
        let half = 0.5 + spread * 1.2;
        let ends = (values[0], values[values.len() - 1]);
        // The sum up to `at`, the ends going on for ever.
        let up_to = |at: f32| {
            let last = values.len() as f32;
            let past = at.min(0.0) * ends.0 + (at - last).max(0.0) * ends.1;
            between(&sums, at) + past
        };
        let mean = |at: usize| {
            let at = at as f32 + 0.5;
            (up_to(at + half) - up_to(at - half)) / (2.0 * half)
        };
        (0..values.len()).map(mean).collect::<Vec<f32>>()
    };
    once(&once(values))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::race_columns;

    /// A menu is as wide as the races are, and there is enough beside it for the widest screen.
    #[test]
    fn the_sides_fill_the_screen_the_races_fill() {
        for ((width, height), side) in [((2560, 1600), 64), ((640, 480), 0), ((3440, 1440), SIDE)] {
            let shown = columns(Some(race_columns(width, height)));
            assert_eq!(shown as usize, side * TIMES, "{width}x{height}");
        }
        assert_eq!(columns(None), 0);
    }
}
