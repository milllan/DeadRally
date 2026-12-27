//! Where a layer may have something: which blocks of each of its rows. The soft edges in an HD race
//! are all over the picture and take a few pixels in each row; what lies between them must cost
//! nothing.

use std::ops::Range;

/// How many pixels are cleared, copied and blended together.
pub(super) const BLOCK: usize = 16;
const BITS: usize = u64::BITS as usize;

/// A bit for each block of each row.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Used {
    bits: Vec<u64>,
    /// How many of those a row has.
    words: usize,
}

/// The words these columns are in, which are some, and what of the first and of the last word is
/// theirs.
#[inline(always)]
fn words(columns: &Range<usize>) -> (Range<usize>, u64, u64) {
    let (first, last) = (columns.start / BLOCK, (columns.end - 1) / BLOCK);
    let from = u64::MAX << (first % BITS);
    let to = u64::MAX >> (BITS - 1 - last % BITS);
    (first / BITS..last / BITS + 1, from, to)
}

/// The bits of word `word` that are in `words`' columns.
#[inline(always)]
fn within(word: usize, (words, from, to): &(Range<usize>, u64, u64)) -> u64 {
    let first = if word == words.start { *from } else { u64::MAX };
    first & if word + 1 == words.end { *to } else { u64::MAX }
}

impl Used {
    pub(super) fn new(width: usize, height: usize) -> Used {
        let words = width.div_ceil(BLOCK * BITS);
        Used {
            bits: vec![0; words * height],
            words,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.bits.iter().all(|&bits| bits == 0)
    }

    pub(super) fn clone_from(&mut self, from: &Used) {
        self.bits.clone_from(&from.bits);
        self.words = from.words;
    }

    /// Whether block `block` of row `y` may have something.
    #[inline]
    pub(super) fn has(&self, y: usize, block: usize) -> bool {
        self.bits[y * self.words + block / BITS] & 1 << (block % BITS) != 0
    }

    /// Block `block` of row `y` has something now; whether it had nothing.
    #[inline]
    pub(super) fn add(&mut self, y: usize, block: usize) -> bool {
        let bits = &mut self.bits[y * self.words + block / BITS];
        let bit = 1 << (block % BITS);
        let is_new = *bits & bit == 0;
        *bits |= bit;
        is_new
    }

    /// Calls `clear` with the columns of `columns` in row `y` that may have something, block after
    /// block; whether the block has nothing then.
    #[inline]
    pub(super) fn empty(
        &mut self,
        y: usize,
        columns: Range<usize>,
        mut clear: impl FnMut(Range<usize>) -> bool,
    ) {
        if columns.is_empty() {
            return;
        }
        let of_columns = words(&columns);
        let row = &mut self.bits[y * self.words..][..self.words];
        for word in of_columns.0.clone() {
            let mut bits = row[word] & within(word, &of_columns);
            while bits != 0 {
                let first = (word * BITS + bits.trailing_zeros() as usize) * BLOCK;
                if clear(first.max(columns.start)..(first + BLOCK).min(columns.end)) {
                    row[word] &= !bits.isolate_lowest_one();
                }
                bits &= bits - 1;
            }
        }
    }

    /// The columns of `columns` in row `y` that may have something, block after block.
    #[inline]
    pub(super) fn of(&self, y: usize, columns: Range<usize>) -> Blocks<'_> {
        let of_columns = if columns.is_empty() {
            (0..0, 0, 0)
        } else {
            words(&columns)
        };
        let row = &self.bits[y * self.words..][..self.words];
        let word = of_columns.0.start;
        let bits = if columns.is_empty() {
            0
        } else {
            row[word] & within(word, &of_columns)
        };
        Blocks {
            row,
            columns,
            of_columns,
            word,
            bits,
        }
    }
}

/// See [`Used::of`].
pub(super) struct Blocks<'a> {
    row: &'a [u64],
    columns: Range<usize>,
    of_columns: (Range<usize>, u64, u64),
    /// The word it is at, and what is left of it.
    word: usize,
    bits: u64,
}

impl Iterator for Blocks<'_> {
    type Item = Range<usize>;

    #[inline]
    fn next(&mut self) -> Option<Range<usize>> {
        while self.bits == 0 {
            self.word += 1;
            if self.word >= self.of_columns.0.end {
                return None;
            }
            self.bits = self.row[self.word] & within(self.word, &self.of_columns);
        }
        let first = (self.word * BITS + self.bits.trailing_zeros() as usize) * BLOCK;
        self.bits &= self.bits - 1;
        Some(first.max(self.columns.start)..(first + BLOCK).min(self.columns.end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block that is used and not found leaves the last frame's edges in the picture; one found
    /// and not used costs its time in every frame.
    #[test]
    fn the_blocks_found_are_those_used() {
        let mut used = Used::new(2300, 3);
        let found = |used: &Used, y, columns| used.of(y, columns).collect::<Vec<_>>();
        for block in [63, 64, 143] {
            assert!(used.add(1, block) && !used.add(1, block));
        }
        assert_eq!(
            found(&used, 1, 0..2300),
            [1008..1024, 1024..1040, 2288..2300]
        );
        assert_eq!(found(&used, 1, 1010..1025), [1010..1024, 1024..1025]);
        assert_eq!(found(&used, 1, 1040..2288), []);
        assert!(found(&used, 0, 0..2300).is_empty() && found(&used, 2, 0..2300).is_empty());
        used.empty(1, 1000..2290, |part| part.start != 1024);
        assert_eq!(
            found(&used, 1, 0..2300),
            std::slice::from_ref(&(1024..1040))
        );
        used.empty(1, 1030..1040, |_| true);
        assert!(used.is_empty());
    }
}
