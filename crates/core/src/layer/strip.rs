//! A few rows of a layer ([`super::Layer`]), with all that is over and under them: no strip needs
//! another one, so a frontend that has threads may have each of them paint one
//! ([`crate::Hands`]). Rows are told from the strip's first.

use std::ops::Range;

use super::blocks::Blocks;
use super::takes::Takes;
use super::under::{Shading, Under};
use super::used::BLOCK;
use super::{EMPTY, Layer, Pixel};

/// A strip's rows; the last one of a layer may have fewer. Some multiple of the rows whose drops are
/// drawn at once ([`super::dark`]).
pub(crate) const ROWS: usize = 64;

/// From the first of a `line`'s numbers that is one of those asked for up to the last; none if there
/// is none. Many are looked at together: most lines are long and have few or none.
#[inline]
pub(crate) fn ends_of(line: &[u8], is_one: impl Fn(u8) -> bool) -> Option<Range<usize>> {
    let has_one = |some: &[u8]| some.iter().fold(false, |any, &one| any | is_one(one));
    let first = line.chunks(BLOCK).position(has_one)? * BLOCK;
    let last = line.chunks(BLOCK).rposition(has_one)? * BLOCK;
    let from = line[first..].iter().position(|&one| is_one(one))?;
    let end = &line[last..(last + BLOCK).min(line.len())];
    let end = end.iter().rposition(|&one| is_one(one))?;
    Some(first + from..last + end + 1)
}

#[derive(Debug)]
pub(crate) struct Strip {
    pub(super) width: usize,
    pub(super) blocks: Blocks,
    /// The light and shade under all that; none until there is some.
    pub(super) under: Option<Box<Under>>,
    /// What its pixels do with the light in the dark; none by day.
    pub(super) takes: Option<Box<Takes>>,
}

impl Strip {
    pub(super) fn new(width: usize, height: usize) -> Strip {
        Strip {
            width,
            blocks: Blocks::new(width, height),
            under: None,
            takes: None,
        }
    }

    /// Whether nothing is in it, by its blocks.
    pub(super) fn is_empty(&self) -> bool {
        self.blocks.is_empty() && self.under.as_ref().is_none_or(|under| under.is_empty())
    }

    pub(super) fn takes(&mut self) -> &mut Takes {
        let size = (self.width, self.blocks.height());
        self.takes
            .get_or_insert_with(|| Box::new(Takes::new(size.0, size.1)))
    }

    #[inline]
    pub(super) fn under(&mut self) -> &mut Under {
        let size = (self.width, self.blocks.height());
        self.under
            .get_or_insert_with(|| Box::new(Under::new(size.0, size.1)))
    }

    /// Something opaque is painted under it over `columns` of row `y`: they are empty again.
    #[inline]
    pub(crate) fn cover(&mut self, y: usize, columns: Range<usize>) {
        if let Some(under) = &mut self.under {
            under.reset(y, columns.clone());
        }
        if let Some(takes) = &mut self.takes {
            takes.cover(y, columns.clone());
        }
        self.blocks.cover(y, columns);
    }

    /// The same where `line`, painted from column `left` of row `y`, is not 0.
    pub(crate) fn cover_by(&mut self, y: usize, left: usize, line: &[u8]) {
        let columns = left..left + line.len();
        if let Some(under) = &mut self.under {
            under.reset_by(y, left, line);
        }
        if let Some(takes) = &mut self.takes {
            takes.cover_by(y, left, line);
        }
        self.blocks.change(y, columns, |x, pixels| {
            for (pixel, &new) in pixels.iter_mut().zip(&line[x - left..]) {
                *pixel = if new == 0 { *pixel } else { EMPTY };
            }
        });
    }

    /// The same, but where `line` is `shadow` nothing is painted: at least `by` of what is under
    /// it is hidden there, and of a second shade or a soft edge as much as of the entry under it:
    /// with one of the two as it was, smoke would have rings. One shadow in another is no darker.
    pub(crate) fn darken(&mut self, (y, left): (usize, usize), line: &[u8], shadow: u8, by: u8) {
        let Some(Range { start: first, end }) = ends_of(line, |pixel| pixel == shadow) else {
            self.cover_by(y, left, line);
            return;
        };
        // Beside the shadow a car only covers what is there, which is quick.
        self.cover_by(y, left, &line[..first]);
        self.cover_by(y, left + end, &line[end..]);
        let dimmed = |of: u8| ((u32::from(of) * u32::from(255 - by) + 127) / 255) as u8;
        self.paint(y, left + first..left + end, |x, pixels, covered| {
            let line = &line[x - left..];
            for ((pixel, covered), &new) in pixels.iter_mut().zip(covered).zip(line) {
                *covered = u8::from(new != shadow && new != 0);
                let [colour, light, hides] = *pixel;
                *pixel = if new == shadow && light != 0 && light == hides {
                    // In a shadow already it hides more than its light.
                    [colour, dimmed(light), 255 - dimmed(255 - hides)]
                } else if new == shadow {
                    [colour, light, hides.max(by)]
                } else if new == 0 {
                    *pixel
                } else {
                    EMPTY
                };
            }
        });
    }

    /// A light in palette entry `colour` on row `y` from column `left` on, `line` of how bright
    /// it is, over whatever is there. One light in another is the brighter of the two.
    pub(crate) fn light(&mut self, (y, left): (usize, usize), line: &[u8], colour: u8) {
        let Some(Range { start: first, end }) = ends_of(line, |light| light != 0) else {
            return;
        };
        self.change(y, left + first..left + end, |x, pixels| {
            for (pixel, &new) in pixels.iter_mut().zip(&line[x - left..]) {
                if new > pixel[1] {
                    *pixel = [colour, new, pixel[2]];
                }
            }
        });
    }

    /// Something opaque painted at `columns` of row `y` on what has light and shade on it
    /// ([`Strip::shade`]): that falls on it too.
    #[inline]
    pub(crate) fn cover_shaded(&mut self, y: usize, columns: Range<usize>) {
        if let Some(under) = &mut self.under {
            under.reset_glows(y, columns.clone());
        }
        if let Some(takes) = &mut self.takes {
            takes.cover(y, columns.clone());
        }
        self.blocks.cover(y, columns);
    }

    /// Calls `change` with the pixels from column `x` of row `y` on, each of the `line` that goes
    /// over them, and so much of the light of that as there is in the light or shade there.
    pub(crate) fn change_shaded(
        &mut self,
        (x, y): (usize, usize),
        line: &[Pixel],
        change: impl Fn(&mut Pixel, Pixel, u8),
    ) {
        for (some, line) in (x..).step_by(BLOCK).zip(line.chunks(BLOCK)) {
            let mut lit = [0; BLOCK];
            for ((lit, x), new) in lit.iter_mut().zip(some..).zip(line) {
                let under = self.under.as_ref();
                *lit = under.map_or(new[1], |under| under.as_shaded((x, y), new[1]));
            }
            self.change(y, some..some + line.len(), |x, over| {
                let from = x - some;
                let new = line[from..].iter().zip(&lit[from..]);
                for (over, (&new, &lit)) in over.iter_mut().zip(new) {
                    change(over, new, lit);
                }
            });
        }
    }

    /// Light and shade over something opaque at `columns` of row `y`, in the place of what was
    /// there; `shading`'s first row is the strip's ([`Shading::below`]).
    #[inline]
    pub(crate) fn shade(&mut self, y: usize, columns: Range<usize>, shading: &Shading) {
        self.cover_shaded(y, columns.clone());
        self.under().shade(y, columns, shading);
    }

    /// The lights over `columns` of row `y` turned through `table` with what is under them.
    #[inline]
    pub(crate) fn turn(&mut self, y: usize, columns: Range<usize>, table: &[u8; 256]) {
        if !self.blocks.has_any(y, &columns) {
            return;
        }
        self.blocks.change(y, columns, |_, pixels| {
            for pixel in pixels {
                pixel[0] = table[usize::from(pixel[0])];
            }
        });
    }

    /// Calls `change` with the pixels at `columns` of row `y`, a few at a time, and the column of
    /// the first of those.
    #[inline]
    pub(crate) fn change(
        &mut self,
        y: usize,
        columns: Range<usize>,
        mut change: impl FnMut(usize, &mut [Pixel]),
    ) {
        let Some(takes) = self.takes.as_mut().filter(|takes| takes.is_day()) else {
            self.blocks.fill(y, columns, change);
            return;
        };
        self.blocks.fill(y, columns, |x, pixels| {
            change(x, pixels);
            // What shows through it stays as dark as it is.
            takes.show_through(y, x, pixels);
        });
    }

    /// The same, `paint` painting under them too: where it is opaque it puts 1 in the last of what
    /// it gets, which is 0.
    #[inline]
    pub(crate) fn paint(
        &mut self,
        y: usize,
        columns: Range<usize>,
        mut paint: impl FnMut(usize, &mut [Pixel], &mut [u8]),
    ) {
        let (under, takes) = (&mut self.under, &mut self.takes);
        self.blocks.fill(y, columns, |x, pixels| {
            let covered = &mut [0; BLOCK][..pixels.len()];
            paint(x, pixels, covered);
            if let Some(under) = under.as_mut().filter(|_| covered.contains(&1)) {
                under.reset_by(y, x, covered);
            }
            if let Some(takes) = takes.as_mut().filter(|_| covered.contains(&1)) {
                takes.cover_by(y, x, covered);
            }
        });
    }

    /// Something opaque at row `y` from column `x` on, with `line` over it.
    #[inline]
    pub(crate) fn replace(&mut self, (x, y): (usize, usize), line: &[Pixel]) {
        if let Some(under) = &mut self.under {
            under.reset(y, x..x + line.len());
        }
        if let Some(takes) = &mut self.takes {
            takes.cover(y, x..x + line.len());
        }
        self.blocks.replace((x, y), line);
    }

    pub(crate) fn pixel(&self, x: usize, y: usize) -> Pixel {
        self.blocks.pixel((x, y))
    }

    pub(crate) fn put(&mut self, x: usize, y: usize, pixel: Pixel) {
        if let Some(takes) = self.takes.as_mut().filter(|takes| takes.is_day()) {
            // A letter's soft edge is as bright as the letter.
            takes.cover(y, x..x + 1);
        }
        self.blocks.put((x, y), pixel);
    }

    /// What is painted from now on does this with the light ([`super::GROUND`]).
    pub(crate) fn paint_as(&mut self, takes: u8) {
        if let Some(own) = &mut self.takes {
            own.painting(takes);
        }
    }

    /// What is painted from now on takes less of the light the higher it is: as `takes` has it, as
    /// light and shade do.
    pub(crate) fn paint_evenly(&mut self, takes: Shading) {
        if let Some(own) = &mut self.takes {
            own.painting_evenly(takes);
        }
    }
}

/// Parts of a layer taken to a strip of another one, which has a sky if that has ([`Layer::begin_as`]).
impl Strip {
    /// Takes the pixel at column `from_x` of row `from_y` of `from` to column `x` of row `y`,
    /// which is empty.
    pub(crate) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Layer,
        (from_x, from_y): (usize, usize),
    ) {
        let (from, from_y) = from.at(from_y);
        let pixel = from.pixel(from_x, from_y);
        if pixel != EMPTY {
            self.put(x, y, pixel);
        }
        if let Some(from) = &from.under {
            self.under().take((x, y), from, from_y, &[from_x as u32]);
        }
        if let Some(from) = &from.takes {
            self.takes().take((x, y), from, from_y, &[from_x as u32]);
        }
    }

    /// Takes these `columns` of row `from_y` of `from`, each no further left than the one before it,
    /// to row `y` from column `x` on, over what is there.
    pub(crate) fn take_columns(
        &mut self,
        at: (usize, usize),
        from: &Layer,
        from_y: usize,
        columns: &[u32],
    ) {
        let (from, from_y) = from.at(from_y);
        self.blocks.take(at, &from.blocks, from_y, columns);
        if let Some(from) = &from.under {
            self.under().take(at, from, from_y, columns);
        } else if let Some(under) = &mut self.under {
            under.reset(at.1, at.0..at.0 + columns.len());
        }
        if let Some(from) = &from.takes {
            self.takes().take(at, from, from_y, columns);
        } else if let Some(takes) = &mut self.takes {
            takes.cover(at.1, at.0..at.0 + columns.len());
        }
    }

    /// Takes `columns` of row `from_y` of `from` whole, to row `y` from column `x` on.
    #[inline]
    pub(crate) fn take_row(
        &mut self,
        (x, y): (usize, usize),
        from: &Layer,
        from_y: usize,
        columns: Range<usize>,
    ) {
        let (from, from_y) = from.at(from_y);
        if let Some(from) = &from.under {
            self.under().take_row((x, y), from, from_y, columns.clone());
        } else if let Some(under) = &mut self.under {
            under.reset(y, x..x + columns.len());
        }
        if let Some(from) = &from.takes {
            self.takes().take_row((x, y), from, from_y, columns.clone());
        } else if let Some(takes) = &mut self.takes {
            takes.cover(y, x..x + columns.len());
        }
        self.blocks.take_row((x, y), &from.blocks, from_y, columns);
    }
}

impl PartialEq for Strip {
    fn eq(&self, other: &Strip) -> bool {
        let under = match (&self.under, &other.under) {
            (Some(ours), Some(theirs)) => ours == theirs,
            (Some(under), None) | (None, Some(under)) => under.is_usual(),
            (None, None) => true,
        };
        self.width == other.width
            && self.blocks == other.blocks
            && under
            && self.takes == other.takes
    }
}

impl Clone for Strip {
    fn clone(&self) -> Strip {
        Strip {
            width: self.width,
            blocks: self.blocks.clone(),
            under: self.under.clone(),
            takes: self.takes.clone(),
        }
    }

    /// In the memory it has.
    fn clone_from(&mut self, from: &Strip) {
        self.width = from.width;
        self.blocks.clone_from(&from.blocks);
        self.under.clone_from(&from.under);
        self.takes.clone_from(&from.takes);
    }
}
