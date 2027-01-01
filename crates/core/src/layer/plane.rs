//! A number for each pixel of a picture, kept where it is not the usual one: what lies under a
//! layer ([`super::under`]). One byte a pixel, next to each other, so that many are worked out and
//! laid under the layer at once: a building, or a light on the ground, covers much of the view.

use std::ops::Range;

use super::used::{BLOCK, Used};

#[derive(Debug)]
pub(super) struct Plane {
    /// What a pixel has that nobody has changed.
    usual: u8,
    width: usize,
    values: Vec<u8>,
    /// The blocks outside of which all is as usual.
    used: Used,
}

impl Plane {
    pub(super) fn new(usual: u8, width: usize, height: usize) -> Plane {
        Plane {
            usual,
            width,
            values: vec![usual; width * height],
            used: Used::new(width, height),
        }
    }

    pub(super) fn width(&self) -> usize {
        self.width
    }

    pub(super) fn is_empty(&self) -> bool {
        self.used.is_empty()
    }

    pub(super) fn is_usual(&self) -> bool {
        self.is_empty() || self.values.iter().all(|&value| value == self.usual)
    }

    #[inline]
    pub(super) fn row(&self, y: usize) -> &[u8] {
        &self.values[y * self.width..][..self.width]
    }

    /// What is from row `y` on, row after row.
    #[inline]
    pub(super) fn rows_from(&self, y: usize) -> &[u8] {
        &self.values[y * self.width..]
    }

    /// The same, to be written: then the rows that were are to be looked over
    /// ([`Plane::look_over`]).
    #[inline]
    pub(super) fn rows_from_mut(&mut self, y: usize) -> &mut [u8] {
        &mut self.values[y * self.width..]
    }

    /// Whether there may be something in `columns` of these `rows`, which are some.
    #[inline]
    pub(super) fn has_some_in(&self, rows: Range<usize>, columns: &Range<usize>) -> bool {
        self.used.has_some_in(rows, columns)
    }

    /// Finds out in which of these `rows` there is something in this `block`.
    pub(super) fn look_over(&mut self, rows: Range<usize>, block: usize) {
        let columns = block * BLOCK..((block + 1) * BLOCK).min(self.width);
        for y in rows {
            let values = &self.values[y * self.width..][columns.clone()];
            let has_some = match values.first_chunk::<BLOCK>() {
                Some(whole) => *whole != [self.usual; BLOCK],
                None => values.iter().any(|&value| value != self.usual),
            };
            if has_some {
                self.used.add(y, block);
            }
        }
    }

    /// See [`Used::runs`].
    #[inline]
    pub(super) fn runs(
        &self,
        y: usize,
        columns: Range<usize>,
    ) -> impl Iterator<Item = Range<usize>> {
        self.used.runs(y, columns)
    }

    /// See [`Used::of`].
    #[inline]
    pub(super) fn of(&self, y: usize, columns: Range<usize>) -> impl Iterator<Item = Range<usize>> {
        self.used.of(y, columns)
    }

    /// Calls `change` with what is at `columns` of row `y`, block after block, and the column it
    /// starts at.
    #[inline]
    pub(super) fn change(
        &mut self,
        y: usize,
        columns: Range<usize>,
        mut change: impl FnMut(usize, &mut [u8]),
    ) {
        if columns.is_empty() {
            return;
        }
        let mut first = columns.start;
        let end = columns.end;
        let mut rest = self.written(y, columns);
        while first < end {
            let count = (BLOCK - first % BLOCK).min(end - first);
            let (some, after) = rest.split_at_mut(count);
            change(first, some);
            (first, rest) = (first + count, after);
        }
    }

    /// `columns` of row `y`, which are some, to be written.
    #[inline(always)]
    pub(super) fn written(&mut self, y: usize, columns: Range<usize>) -> &mut [u8] {
        self.used.add_all(y, &columns);
        &mut self.values[y * self.width..][columns]
    }

    /// `columns` of row `y` are as usual again.
    #[inline(always)]
    pub(super) fn reset(&mut self, y: usize, columns: Range<usize>) {
        if self.used.has_any(y, &columns) {
            self.clear(y, columns);
        }
    }

    fn clear(&mut self, y: usize, columns: Range<usize>) {
        // The last block of a row may go on past it.
        let end = if columns.end == self.width {
            self.width.next_multiple_of(BLOCK)
        } else {
            columns.end
        };
        let some = self.used.take_out(y, &(columns.start..end));
        let row = &mut self.values[y * self.width..][..self.width];
        row[some.start..some.end.min(self.width)].fill(self.usual);
    }

    /// The same where `line`, from column `left` on, is not 0.
    #[inline(always)]
    pub(super) fn reset_by(&mut self, y: usize, left: usize, line: &[u8]) {
        if self.used.has_any(y, &(left..left + line.len())) {
            self.clear_by(y, left, line);
        }
    }

    fn clear_by(&mut self, y: usize, left: usize, line: &[u8]) {
        let row = &mut self.values[y * self.width..][..self.width];
        for part in self.used.of(y, left..left + line.len()) {
            let new = &line[part.start - left..][..part.len()];
            for (value, &new) in row[part].iter_mut().zip(new) {
                *value = if new == 0 { *value } else { self.usual };
            }
        }
    }

    #[cfg(test)]
    pub(super) fn at(&self, x: usize, y: usize) -> u8 {
        self.values[y * self.width + x]
    }

    /// `columns` of row `from_y` of `from`, to row `y` from column `x` on, over what is there.
    #[inline]
    pub(super) fn take_row(
        &mut self,
        (x, y): (usize, usize),
        from: &Plane,
        from_y: usize,
        columns: Range<usize>,
    ) {
        self.reset(y, x..x + columns.len());
        for run in from.runs(from_y, columns.clone()) {
            let to = x + run.start - columns.start;
            self.written(y, to..to + run.len())
                .copy_from_slice(&from.row(from_y)[run]);
        }
    }

    /// These `columns` of row `from_y` of `from`, each no further left than the one before it, to
    /// row `y` from column `x` on, over what is there.
    pub(super) fn take(
        &mut self,
        (x, y): (usize, usize),
        from: &Plane,
        from_y: usize,
        columns: &[u32],
    ) {
        self.reset(y, x..x + columns.len());
        let row = from.row(from_y);
        for places in from.used.taken(from_y, columns) {
            let new = self.written(y, x + places.start..x + places.end);
            for (new, &column) in new.iter_mut().zip(&columns[places]) {
                *new = row[column as usize];
            }
        }
    }
}

impl Clone for Plane {
    fn clone(&self) -> Plane {
        Plane {
            values: self.values.clone(),
            used: self.used.clone(),
            ..*self
        }
    }

    /// In the memory it has, and only what counts.
    fn clone_from(&mut self, from: &Plane) {
        if (self.width, self.values.len()) != (from.width, from.values.len()) {
            *self = from.clone();
            return;
        }
        for y in 0..self.values.len() / self.width {
            self.take_row((0, y), from, y, 0..from.width);
        }
    }
}

impl PartialEq for Plane {
    /// By what the pixels have, not by where something may be.
    fn eq(&self, other: &Plane) -> bool {
        self.width == other.width && self.values == other.values
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: u8 = 7;

    fn plane(changes: &[(Range<usize>, u8)]) -> Plane {
        let mut plane = Plane::new(USUAL, 40, 2);
        for (columns, value) in changes {
            plane.written(1, columns.clone()).fill(*value);
        }
        plane
    }

    fn row(plane: &Plane) -> Vec<u8> {
        (0..40).map(|x| plane.at(x, 1)).collect()
    }

    /// The planes are used again for each frame: what the last one left must be gone wherever
    /// something opaque was painted, and a block that comes into use again must not bring it back.
    #[test]
    fn what_was_there_before_does_not_come_back() {
        let mut lit = plane(&[(3..38, 50)]);
        lit.reset(1, 5..36);
        let left = |x: &usize| [3, 4, 36, 37].contains(x);
        let expected: Vec<u8> = (0..40).map(|x| if left(&x) { 50 } else { USUAL }).collect();
        assert_eq!(row(&lit), expected);
        lit.reset(1, 0..40);
        assert!(lit.is_empty());
        lit.written(1, 20..21).fill(9);
        assert!(lit == plane(&[(20..21, 9)]) && lit != plane(&[]));
        lit.reset_by(1, 19, &[1, 0, 1]);
        assert_eq!(lit.at(20, 1), 9);
        lit.reset_by(1, 20, &[1]);
        assert!(lit == plane(&[]) && plane(&[]) == lit);
        // Within one block.
        let mut lit = plane(&[(0..16, 50)]);
        lit.reset(1, 2..4);
        assert!(lit == plane(&[(0..2, 50), (4..16, 50)]));
    }

    /// The race's intro and its ends take rows and columns of the picture elsewhere, and the light
    /// has to go with them.
    #[test]
    fn a_part_takes_its_light_along() {
        let from = plane(&[(10..20, 60)]);
        let mut to = plane(&[(0..40, 50)]);
        to.take_row((2, 1), &from, 1, 8..12);
        assert_eq!(row(&to)[..8], [50, 50, USUAL, USUAL, 60, 60, 50, 50]);
        let columns: Vec<u32> = (0..10).map(|x| x * 4).collect();
        to.take((1, 1), &from, 1, &columns);
        assert_eq!(row(&to)[..7], [50, USUAL, USUAL, USUAL, 60, 60, USUAL]);
        assert_eq!(row(&to)[10..12], [USUAL, 50]);
        // As the frame to be shown takes the one painted, whatever it had.
        to.clone_from(&from);
        assert!(to == from && row(&to) == row(&from));
    }
}
