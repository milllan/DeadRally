//! Where a layer may have something: which blocks of each of its rows. The soft edges in an HD race
//! are all over the picture and take a few pixels in each row; what lies between them must cost
//! nothing.

use std::ops::Range;

/// How many pixels are cleared, copied and blended together.
pub(super) const BLOCK: usize = 16;
const BITS: usize = u64::BITS as usize;

/// The ends of a row that has nothing.
const NONE: (u16, u16) = (u16::MAX, 0);

/// A bit for each block of each row.
#[derive(Clone, Debug)]
pub(super) struct Used {
    bits: Vec<u64>,
    /// How many of those a row has.
    words: usize,
    /// From which block of each row to which there may be any: whatever is painted asks, and mostly
    /// it is somewhere else.
    ends: Vec<(u16, u16)>,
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
            ends: vec![NONE; height],
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.ends.iter().all(|&ends| ends == NONE)
    }

    pub(super) fn clone_from(&mut self, from: &Used) {
        self.bits.clone_from(&from.bits);
        self.words = from.words;
        self.ends.clone_from(&from.ends);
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
        if is_new {
            self.widen(y, block..block + 1);
        }
        is_new
    }

    #[inline(always)]
    fn widen(&mut self, y: usize, blocks: Range<usize>) {
        let (first, end) = self.ends[y];
        // A picture is a few hundred blocks wide at most.
        self.ends[y] = (first.min(blocks.start as u16), end.max(blocks.end as u16));
    }

    /// Whether a block that has some of `columns` of row `y` may have something.
    #[inline(always)]
    pub(super) fn has_any(&self, y: usize, columns: &Range<usize>) -> bool {
        let (first, end) = self.ends[y];
        columns.start < usize::from(end) * BLOCK
            && columns.end > usize::from(first) * BLOCK
            && !columns.is_empty()
            && self.has_some(y, columns)
    }

    #[inline]
    fn has_some(&self, y: usize, columns: &Range<usize>) -> bool {
        let of_columns = words(columns);
        let row = &self.bits[y * self.words..][..self.words];
        if of_columns.0.len() == 1 {
            // Mostly it is a small piece of a row.
            return row[of_columns.0.start] & of_columns.1 & of_columns.2 != 0;
        }
        let mut all = of_columns.0.clone();
        all.any(|word| row[word] & within(word, &of_columns) != 0)
    }

    /// The same for these `rows` and `columns`, which are some.
    #[inline]
    pub(super) fn has_some_in(&self, rows: Range<usize>, columns: &Range<usize>) -> bool {
        let of_columns = words(columns);
        let rows = &self.bits[rows.start * self.words..rows.end * self.words];
        let mut all = of_columns.0.clone();
        all.any(|word| {
            let of_rows = rows[word..].iter().step_by(self.words);
            of_rows.fold(0, |all, bits| all | bits) & within(word, &of_columns) != 0
        })
    }

    /// The blocks `columns` of row `y`, which are some, are in have something now.
    #[inline]
    pub(super) fn add_all(&mut self, y: usize, columns: &Range<usize>) {
        let of_columns = words(columns);
        let row = &mut self.bits[y * self.words..][..self.words];
        if of_columns.0.len() == 1 {
            row[of_columns.0.start] |= of_columns.1 & of_columns.2;
        } else {
            for word in of_columns.0.clone() {
                row[word] |= within(word, &of_columns);
            }
        }
        self.widen(y, columns.start / BLOCK..columns.end.div_ceil(BLOCK));
    }

    /// Nothing is in `columns` of row `y`, which are some, any more: from where to where there may
    /// have been something, to be cleared.
    pub(super) fn take_out(&mut self, y: usize, columns: &Range<usize>) -> Range<usize> {
        let of_columns = words(columns);
        // A block that is cut at an end keeps what is past it.
        let whole = columns.start.next_multiple_of(BLOCK)..columns.end / BLOCK * BLOCK;
        let of_whole = (!whole.is_empty()).then(|| words(&whole));
        let row = &mut self.bits[y * self.words..][..self.words];
        let (mut first, mut last) = (usize::MAX, 0);
        for word in of_columns.0.clone() {
            let bits = row[word] & within(word, &of_columns);
            if bits != 0 {
                first = first.min(word * BITS + bits.trailing_zeros() as usize);
                last = word * BITS + BITS - bits.leading_zeros() as usize;
                if let Some(of_whole) = of_whole.as_ref().filter(|of| of.0.contains(&word)) {
                    row[word] &= !within(word, of_whole);
                }
            }
        }
        if row.iter().all(|&bits| bits == 0) {
            self.ends[y] = NONE;
        }
        if last == 0 {
            return 0..0;
        }
        (first * BLOCK).max(columns.start)..(last * BLOCK).min(columns.end)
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
        if row.iter().all(|&bits| bits == 0) {
            self.ends[y] = NONE;
        }
    }

    /// The columns of `columns` in row `y` that may have something, as many as there are next to
    /// each other at once.
    #[inline]
    pub(super) fn runs(
        &self,
        y: usize,
        columns: Range<usize>,
    ) -> impl Iterator<Item = Range<usize>> {
        let mut parts = self.of(y, columns).peekable();
        std::iter::from_fn(move || {
            let mut run = parts.next()?;
            while let Some(next) = parts.next_if(|next| next.start == run.end) {
                run.end = next.end;
            }
            Some(run)
        })
    }

    /// Which of these `columns` of row `y`, each no further left than the one before it, may have
    /// something: their places in the list.
    pub(super) fn taken(&self, y: usize, columns: &[u32]) -> impl Iterator<Item = Range<usize>> {
        let all = columns.first().zip(columns.last());
        let all = all.map_or(0..0, |(&first, &last)| first as usize..last as usize + 1);
        self.runs(y, all).map(|run| {
            let before = |at: usize| columns.partition_point(|&column| (column as usize) < at);
            before(run.start)..before(run.end)
        })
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
        for block in [3, 63, 70, 143] {
            used.add(2, block);
        }
        assert_eq!(used.take_out(2, &(0..40)), 0..0);
        assert_eq!(used.take_out(2, &(50..2290)), 50..2290);
        assert_eq!(found(&used, 2, 0..2300), [48..64, 2288..2300]);
        assert!(used.has_any(2, &(40..49)) && !used.has_any(2, &(64..2288)));
        used.add_all(2, &(1000..1030));
        assert!(used.has_any(2, &(64..2288)));
        assert_eq!(
            found(&used, 2, 64..2200),
            [992..1008, 1008..1024, 1024..1040]
        );
        let taken = |columns: &[u32]| used.taken(2, columns).collect::<Vec<_>>();
        assert_eq!(taken(&[0, 47, 47, 48, 63, 64, 1000, 1020]), [3..5, 6..8]);
        assert!(taken(&[]).is_empty() && taken(&[70, 90]).is_empty());
        assert_eq!(used.take_out(2, &(0..2304)), 48..2304);
        assert!(used.is_empty());
    }
}
