//! What the pixels of a strip do with the light in the dark ([`super::sky`]), put down as they are
//! painted, and where they stay dry in the rain.

use std::ops::Range;

use super::Pixel;
use super::plane::Plane;
use super::sky::{DAY, GROUND, OBJECT};
use super::under::Shading;

/// The columns of a row in which nothing shows its own colours.
const NONE: (usize, usize) = (usize::MAX, 0);

/// What is painted does this with the light: all of it alike, or as light and shade run over it.
#[derive(Clone, Copy, Debug)]
enum Painting {
    All(u8),
    Evenly(Shading),
}

#[derive(Debug)]
pub(crate) struct Takes {
    width: usize,
    /// What each pixel does with the light.
    pub(super) light: Plane,
    /// What is painted from now on does.
    painting: Painting,
    /// From which column of each row to which there may be some that shows its own colours.
    pub(super) own: Vec<(usize, usize)>,
    /// Whether drops are put down over the picture, and where something has been painted over them
    /// since.
    pub(super) is_raining: bool,
    pub(super) dry: Plane,
    /// How bright the drops are at each pixel, where they are settled ([`super::Layer::settle`]).
    pub(super) rain: Plane,
}

impl Takes {
    pub(super) fn new(width: usize, height: usize) -> Takes {
        Takes {
            width,
            light: Plane::new(GROUND, width, height),
            painting: Painting::All(GROUND),
            own: vec![NONE; height],
            is_raining: false,
            dry: Plane::new(0, width, height),
            rain: Plane::new(0, width, height),
        }
    }

    pub(super) fn painting(&mut self, takes: u8) {
        self.painting = Painting::All(takes);
    }

    pub(super) fn is_day(&self) -> bool {
        matches!(self.painting, Painting::All(DAY))
    }

    pub(super) fn painting_evenly(&mut self, takes: Shading) {
        self.painting = Painting::Evenly(takes);
    }

    /// A new picture is painted: nothing in it shows its own colours yet, but the status bar if it
    /// stays, and where that is nobody asks.
    pub(super) fn begin(&mut self) {
        self.painting = Painting::All(GROUND);
        self.own.fill(NONE);
        self.dry_up();
    }

    /// There may be some of that at `columns` of row `y`.
    fn widen(&mut self, y: usize, columns: Range<usize>) {
        let (first, end) = self.own[y];
        self.own[y] = (first.min(columns.start), end.max(columns.end));
    }

    /// Something opaque is painted at `columns` of row `y`.
    #[inline]
    pub(super) fn cover(&mut self, y: usize, columns: Range<usize>) {
        if columns.is_empty() {
            return;
        }
        self.rain.reset(y, columns.clone());
        if self.is_raining {
            self.dry.written(y, columns.clone()).fill(1);
        }
        match self.painting {
            Painting::All(GROUND) => self.light.reset(y, columns),
            Painting::All(takes) => {
                if takes > GROUND {
                    self.widen(y, columns.clone());
                }
                self.light.written(y, columns).fill(takes);
            }
            Painting::Evenly(takes) => {
                takes.write(y, columns.start, self.light.written(y, columns));
            }
        }
    }

    /// The same where `line`, from column `left` on, is not 0.
    #[inline]
    pub(super) fn cover_by(&mut self, y: usize, left: usize, line: &[u8]) {
        if line.is_empty() {
            return;
        }
        self.rain.reset_by(y, left, line);
        if self.is_raining {
            let dry = self.dry.written(y, left..left + line.len());
            for (dry, &new) in dry.iter_mut().zip(line) {
                *dry |= u8::from(new != 0);
            }
        }
        let painting = match self.painting {
            Painting::All(takes) => takes,
            // Only triangles are painted so, which cover whole pieces of a row.
            Painting::Evenly(_) => OBJECT,
        };
        if painting == GROUND {
            self.light.reset_by(y, left, line);
            return;
        }
        if painting > GROUND {
            self.widen(y, left..left + line.len());
        }
        let takes = self.light.written(y, left..left + line.len());
        for (takes, &new) in takes.iter_mut().zip(line) {
            *takes = if new == 0 { *takes } else { painting };
        }
    }

    /// These `pixels` of the layer from column `first` of row `y` on are as by day as far as they
    /// hide what is under them.
    pub(super) fn show_through(&mut self, y: usize, first: usize, pixels: &[Pixel]) {
        let columns = first..first + pixels.len();
        self.widen(y, columns.clone());
        let takes = self.light.written(y, columns);
        for (takes, &[_, _, hides]) in takes.iter_mut().zip(pixels) {
            // Half of 255 and [`GROUND`] is [`DAY`].
            let shows = GROUND + hides / 2;
            *takes = if hides == 0 {
                *takes
            } else {
                shows.max(*takes)
            };
        }
    }

    /// Whether what is at column `x` of row `y` stands high.
    pub(super) fn is_high(&self, x: usize, y: usize) -> bool {
        self.light.row(y)[x] < OBJECT
    }

    /// Nothing is at `columns` of row `y` any more.
    pub(super) fn reset(&mut self, y: usize, columns: Range<usize>) {
        self.light.reset(y, columns.clone());
        self.rain.reset(y, columns);
    }

    /// What is painted from now on does what the last thing painted in `from` did.
    pub(super) fn paint_like(&mut self, from: &Takes) {
        self.painting = from.painting;
    }

    /// Finds out where something at `columns` of row `y` shows its own colours.
    pub(super) fn look_for_own(&mut self, y: usize, columns: Range<usize>) {
        let (mut first, mut end) = NONE;
        let row = self.light.row(y);
        for part in self.light.of(y, columns) {
            let most = row[part.clone()]
                .iter()
                .fold(0, |most, &takes| most.max(takes));
            if most > GROUND {
                (first, end) = (first.min(part.start), part.end);
            }
        }
        if first < end {
            self.widen(y, first..end);
        }
    }

    /// No drops any more.
    pub(super) fn dry_up(&mut self) {
        self.is_raining = false;
        if !self.dry.is_empty() {
            for y in 0..self.own.len() {
                self.dry.reset(y, 0..self.width);
            }
        }
    }

    pub(super) fn take_row(
        &mut self,
        to: (usize, usize),
        from: &Takes,
        from_y: usize,
        columns: Range<usize>,
    ) {
        debug_assert!(!from.is_raining, "not settled");
        if from.own[from_y] != NONE {
            self.widen(to.1, to.0..to.0 + columns.len());
        }
        self.light
            .take_row(to, &from.light, from_y, columns.clone());
        self.rain.take_row(to, &from.rain, from_y, columns);
    }

    pub(super) fn take(
        &mut self,
        to: (usize, usize),
        from: &Takes,
        from_y: usize,
        columns: &[u32],
    ) {
        debug_assert!(!from.is_raining, "not settled");
        if from.own[from_y] != NONE {
            self.widen(to.1, to.0..to.0 + columns.len());
        }
        self.light.take(to, &from.light, from_y, columns);
        self.rain.take(to, &from.rain, from_y, columns);
    }
}

impl PartialEq for Takes {
    fn eq(&self, other: &Takes) -> bool {
        self.is_raining == other.is_raining
            && self.dry == other.dry
            && self.rain == other.rain
            && self.light == other.light
    }
}

impl Clone for Takes {
    fn clone(&self) -> Takes {
        Takes {
            light: self.light.clone(),
            own: self.own.clone(),
            dry: self.dry.clone(),
            rain: self.rain.clone(),
            ..*self
        }
    }

    /// In the memory it has.
    fn clone_from(&mut self, from: &Takes) {
        self.light.clone_from(&from.light);
        self.dry.clone_from(&from.dry);
        self.rain.clone_from(&from.rain);
        self.own.clone_from(&from.own);
        (self.width, self.painting) = (from.width, from.painting);
        self.is_raining = from.is_raining;
    }
}
