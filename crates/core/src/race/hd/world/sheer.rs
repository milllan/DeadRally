//! A picture that is clear but for what is painted on it. Clear is an entry of the palette that no
//! board has, [`CLEAR`]; the painters mix a letter's soft edge with what is under it, so a pixel can
//! be partly that, and is see-through by as much. What is opaque whatever its entries is remembered
//! as such.

use deadrally_gamedata::image::Palette;

use super::super::picture::Picture;
use crate::frame::colours;
use crate::world::{self, Area, Rgba};

const CLEAR: u8 = 255;
/// What a clear pixel is made of ([`Sheer::made_of`]).
pub(super) const NOTHING: [u8; 4] = [CLEAR, 0, 0, 0];
/// The cells such a picture is looked at in.
pub(super) const CELL: (usize, usize) = (64, 32);

#[derive(Clone, Debug)]
pub(super) struct Sheer {
    pub(super) picture: Picture,
    /// Where it is not clear anywhere.
    pub(super) whole: Vec<Area>,
}

impl Sheer {
    pub(super) fn new(mut picture: Picture) -> Sheer {
        picture.pixels.fill(CLEAR);
        Sheer {
            picture,
            whole: Vec::new(),
        }
    }

    /// Clear again from its picture's first column on.
    pub(super) fn clear(&mut self) {
        let Picture {
            width,
            left,
            pixels,
            layer,
        } = &mut self.picture;
        for (y, row) in pixels.chunks_mut(*width).enumerate() {
            row[*left..].fill(CLEAR);
            layer.cover(y, *left..*width);
        }
        self.whole.clear();
    }

    /// Nothing at all shows through from (`x`, `y`) on, so far as that is in its picture, `of` this size,
    /// which is lent to the painters.
    pub(super) fn cover(
        &mut self,
        of: (usize, usize),
        (x, y): (i32, i32),
        (width, height): (usize, usize),
    ) {
        let part = |at: i32, size: usize, most: usize| {
            let inside = |at: i32| usize::try_from(at).unwrap_or(0).min(most);
            (inside(at), inside(at + size as i32))
        };
        let (left, right) = part(x, width, of.0);
        let (top, foot) = part(y, height, of.1);
        if left < right && top < foot {
            self.whole.push(Area {
                x: left,
                y: top,
                width: right - left,
                height: foot - top,
            });
        }
    }

    /// Whether row `y` is opaque from column `x` on for `width` columns.
    fn is_whole(&self, (x, y): (usize, usize), width: usize) -> bool {
        self.whole.iter().any(|area| {
            (area.y..area.y + area.height).contains(&y)
                && area.x <= x
                && x + width <= area.x + area.width
        })
    }

    /// Whether an opaque part has something of this row from column `x` on for `width` columns.
    fn is_partly_whole(&self, (x, y): (usize, usize), width: usize) -> bool {
        self.whole.iter().any(|area| {
            (area.y..area.y + area.height).contains(&y)
                && area.x < x + width
                && x < area.x + area.width
        })
    }

    /// Marks in `used` which cells of a row of them have something, from column `first` on; `top` is
    /// their first row of pixels.
    pub(super) fn mark(&self, (first, top): (usize, usize), used: &mut [bool]) {
        let width = self.picture.width;
        let rows = top..(top + CELL.1).min(self.picture.height());
        for area in &self.whole {
            if area.y < rows.end && rows.start < area.y + area.height {
                let cells = area.x.max(first) / CELL.0..(area.x + area.width).div_ceil(CELL.0);
                for cell in cells {
                    used[cell] = true;
                }
            }
        }
        for y in rows {
            let row = &self.picture.pixels[y * width..][..width];
            for (cell, used) in used.iter_mut().enumerate().skip(first / CELL.0) {
                let columns = cell * CELL.0..((cell + 1) * CELL.0).min(width);
                let clear = &[CLEAR; CELL.0][..columns.len()];
                *used = *used || row[columns] != *clear;
            }
            for (at, line) in self.picture.layer.parts(y, first..width) {
                used[at / CELL.0] |= line.iter().any(|&over| over != [0; 3]);
            }
        }
    }

    /// What these pixels from (`x`, `y`) on are made of, each its entry and what is over it: as quick to
    /// have as their colours are slow.
    pub(super) fn made_of(&self, (x, y): (usize, usize), out: &mut [[u8; 4]]) {
        let columns = x..x + out.len();
        let row = &self.picture.pixels[y * self.picture.width..][columns.clone()];
        for (out, &pixel) in out.iter_mut().zip(row) {
            *out = [pixel, 0, 0, 0];
        }
        for (first, line) in self.picture.layer.parts(y, columns) {
            for (out, over) in out[first - x..].iter_mut().zip(line) {
                out[1..].copy_from_slice(over);
            }
        }
    }

    /// The colours of these `out` pixels from (`x`, `y`) on.
    pub(super) fn row(&self, (x, y): (usize, usize), palette: &[Rgba; 256], out: &mut [Rgba]) {
        let columns = x..x + out.len();
        let row = &self.picture.pixels[y * self.picture.width..][columns.clone()];
        let all = self.is_whole((x, y), out.len());
        // An opaque part may end within them.
        let some = !all && self.is_partly_whole((x, y), out.len());
        let covered = |at: usize| all || some && self.is_whole((at, y), 1);
        for (at, (out, &pixel)) in (x..).zip(out.iter_mut().zip(row)) {
            *out = if pixel != CLEAR || covered(at) {
                palette[usize::from(pixel)]
            } else {
                [0; 4]
            };
        }
        for (first, line) in self.picture.layer.parts(y, columns) {
            for (at, &over) in (first..).zip(line) {
                if over != [0; 3] {
                    out[at - x] = mixed(row[at - x], over, covered(at), palette);
                }
            }
        }
    }
}

/// The colour of a pixel of entry `under` with a light of another entry over it, and how much of it
/// there is.
fn mixed(under: u8, [over, light, hides]: [u8; 3], covered: bool, palette: &[Rgba; 256]) -> Rgba {
    let [base, add] = [under, over].map(|entry| palette[usize::from(entry)]);
    let clear = |entry: u8| entry == CLEAR && !covered;
    match (clear(under), clear(over)) {
        (false, false) => {
            let (left, light) = (255 - u32::from(hides), u32::from(light));
            let sum = |k: usize| u32::from(base[k]) * left + u32::from(add[k]) * light + 127;
            let [r, g, b] = [0, 1, 2].map(|k| (sum(k) / 255).min(255) as u8);
            [r, g, b, 255]
        }
        // What is clear has neither colour nor weight.
        (false, true) => [base[0], base[1], base[2], 255 - hides],
        (true, false) if light == hides => [add[0], add[1], add[2], hides],
        (true, false) if hides > 0 => {
            let part = |c: u8| (u32::from(c) * u32::from(light) / u32::from(hides)).min(255) as u8;
            [part(add[0]), part(add[1]), part(add[2]), hides]
        }
        _ => [0; 4],
    }
}

impl Sheer {
    /// All of it.
    pub(super) fn whole_picture(&self, palette: &Palette) -> world::Picture {
        let (width, height) = (self.picture.width, self.picture.height());
        let palette = colours(&palette.0);
        let mut pixels = vec![[0; 4]; width * height];
        for (y, row) in pixels.chunks_mut(width.max(1)).enumerate() {
            self.row((0, y), &palette, row);
        }
        world::Picture {
            width,
            height,
            pixels,
        }
    }
}
