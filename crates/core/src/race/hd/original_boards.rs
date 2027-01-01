//! The original's own status bar and small board in the HD picture, pixel for pixel or made sharp:
//! taken as the original's drawing left them, so they show what it does whatever that is. Of a
//! board that stays only what has changed is made again.

use std::ops::Range;

use deadrally_gamedata::RacePanel;
use deadrally_gamedata::image::Palette;

use super::super::intro::HUD;
use super::picture::Picture;
use super::sharp_board::{self, SharpBoard};
use super::side_car::WithCar;
use super::{PLACES, SCALE};
use crate::share::Helping;
use crate::sharp::BORDER;

/// So many of the original's rows are looked at for changes at once.
const STRIP: usize = 8;

/// One of the two as it was last drawn: the original's pixels, none yet, and ours.
#[derive(Clone, Debug, PartialEq)]
struct Drawn {
    original: Vec<u8>,
    picture: Picture,
}

impl Drawn {
    fn nothing() -> Drawn {
        Drawn {
            original: Vec::new(),
            picture: Picture::new(HUD * SCALE, 0),
        }
    }

    /// Shows `original`, made sharp by `sharp` if there is one; and the rows that have changed.
    fn draw(
        &mut self,
        original: &[u8],
        sharp: Option<(&mut SharpBoard, &Helping)>,
    ) -> Vec<Range<usize>> {
        let fresh = self.original.len() != original.len();
        if fresh {
            self.picture = Picture::new(HUD * SCALE, original.len() / HUD * SCALE);
        } else if self.original == original {
            return Vec::new();
        }
        // A pixel made sharp has something of those round it.
        let reach = if sharp.is_some() { BORDER } else { 0 };
        let height = original.len() / HUD;
        let is_sharp = sharp.is_some();
        let (mut parts, mut changed) = (Vec::new(), Vec::new());
        for top in (0..height).step_by(STRIP) {
            let rows = top..(top + STRIP).min(height);
            let columns = if fresh {
                0..HUD
            } else {
                let near = rows.start.saturating_sub(reach)..(rows.end + reach).min(height);
                let near = near.start * HUD..near.end * HUD;
                let columns = differing(&self.original[near.clone()], &original[near]);
                if columns.is_empty() {
                    continue;
                }
                columns.start.saturating_sub(reach)..(columns.end + reach).min(HUD)
            };
            changed.push(rows.start * SCALE..rows.end * SCALE);
            if is_sharp {
                parts.push((columns, rows));
            } else {
                for (y, x) in rows.flat_map(|y| columns.clone().map(move |x| (y, x))) {
                    let square = [original[y * HUD + x]; PLACES];
                    self.picture.put_square((x * SCALE, y * SCALE), &square);
                }
            }
        }
        if let Some((sharp, helpers)) = sharp {
            let whole = sharp_board::original(original);
            sharp.paint(&mut self.picture, &whole, &parts, helpers);
        }
        self.original.clear();
        self.original.extend_from_slice(original);
        changed
    }
}

/// The columns from the first in which two parts of a board differ to the last; none when they are
/// the same.
fn differing(one: &[u8], other: &[u8]) -> Range<usize> {
    let rows = one.chunks(HUD).zip(other.chunks(HUD));
    let (first, end) = rows.fold((HUD, 0), |(first, end), (one, other)| {
        let differs = |x: &usize| one[*x] != other[*x];
        (
            (0..first).find(differs).unwrap_or(first),
            (end..HUD).rfind(differs).map_or(end, |last| last + 1),
        )
    });
    first.min(end)..end
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct OriginalBoards {
    sharp: SharpBoard,
    bar: Drawn,
    small: Drawn,
    /// A bar that does not show, for what is made ahead.
    ahead: Drawn,
    /// The sharp bar with the player's own car, if there is one.
    with_car: Option<WithCar>,
    helpers: Helping,
}

impl OriginalBoards {
    /// For a race in this `palette`.
    pub(super) fn new(palette: &Palette) -> OriginalBoards {
        OriginalBoards {
            sharp: SharpBoard::new(palette),
            bar: Drawn::nothing(),
            small: Drawn::nothing(),
            ahead: Drawn::nothing(),
            with_car: None,
            helpers: Helping::default(),
        }
    }

    /// These help to make them sharp from now on.
    pub(super) fn set_helpers(&mut self, helpers: &Helping) {
        self.helpers.clone_from(helpers);
    }

    /// Takes the player's own car for the sharp bar, its states ([`super::side_car::states`]).
    pub(super) fn set_car(&mut self, states: Option<Vec<Picture>>) {
        self.with_car = states.map(WithCar::new);
    }

    /// They are drawn whole the next time: they show another way then.
    pub(super) fn forget(&mut self) {
        (self.bar, self.small) = (Drawn::nothing(), Drawn::nothing());
        if let Some(with_car) = &mut self.with_car {
            with_car.forget();
        }
    }

    /// The status bar as the original's `pixels` have it, its car in this `state`; and the rows
    /// that have changed since it was last drawn.
    pub(super) fn bar(
        &mut self,
        pixels: &[u8],
        panel: RacePanel,
        state: usize,
    ) -> (&Picture, Vec<Range<usize>>) {
        let sharp = (&mut self.sharp, &self.helpers);
        let sharp = (panel == RacePanel::Sharp).then_some(sharp);
        match &mut self.with_car {
            Some(with_car) if sharp.is_some() => {
                let changed = self.bar.draw(&WithCar::without(pixels), sharp);
                with_car.show(&self.bar.picture, changed, state)
            }
            _ => {
                let changed = self.bar.draw(pixels, sharp);
                (&self.bar.picture, changed)
            }
        }
    }

    /// Makes a bar with these `pixels` sharp: one that shows some of them later takes no time.
    pub(super) fn make_ahead(&mut self, pixels: &[u8]) {
        let free = self.with_car.is_some().then(|| WithCar::without(pixels));
        let pixels = free.as_deref().unwrap_or(pixels);
        self.ahead
            .draw(pixels, Some((&mut self.sharp, &self.helpers)));
    }

    /// The small board.
    pub(super) fn small(&mut self, pixels: &[u8], panel: RacePanel) -> &Picture {
        let sharp = (&mut self.sharp, &self.helpers);
        let sharp = (panel == RacePanel::Sharp).then_some(sharp);
        self.small.draw(pixels, sharp);
        &self.small.picture
    }
}

#[cfg(test)]
mod tests {
    use super::super::HEIGHT;
    use super::super::side_car::tests::some;
    use super::super::tests::{bar, shown};
    use super::*;

    const WIDTH: usize = HUD * SCALE;

    fn boards() -> OriginalBoards {
        let palette = std::array::from_fn(|entry| {
            let entry = entry as u8;
            [entry / 4, 63 - entry / 5, entry % 64]
        });
        OriginalBoards::new(&Palette(palette))
    }

    /// Whatever changes on it, the bar is the one drawn at once, and tells of every row that is not
    /// as it was: a row not told of would keep an old number on the screen.
    #[test]
    fn a_changed_bar_is_the_bar_drawn_at_once() {
        let mut seed = 5u32;
        let mut next = |below: usize| {
            seed = seed.wrapping_mul(214_013).wrapping_add(2_531_011);
            (seed >> 16) as usize % below
        };
        let kinds = [
            (RacePanel::Original, false),
            (RacePanel::Sharp, false),
            (RacePanel::Sharp, true),
        ];
        for (panel, own_car) in kinds {
            let boards = || {
                let mut boards = boards();
                boards.set_car(own_car.then(|| some(0)));
                boards
            };
            let mut state = 0;
            let mut stays = boards();
            let mut pixels = bar(&shown());
            let mut before = stays.bar(&pixels, panel, state).0.clone();
            for step in 0..60 {
                let (x, y) = (next(HUD), next(200));
                let (width, height) = (next(9) + 1, next(12) + 1);
                for y in y..(y + height).min(200) {
                    pixels[y * HUD + x..y * HUD + (x + width).min(HUD)].fill(next(80) as u8);
                }
                state = if step % 7 == 0 { next(6) } else { state };
                let (now, changed) = stays.bar(&pixels, panel, state);
                let mut anew = boards();
                let (whole, _) = anew.bar(&pixels, panel, state);
                assert!(now == whole, "{panel:?}, step {step}");
                for y in (0..HEIGHT).filter(|y| !changed.iter().any(|rows| rows.contains(y))) {
                    let row = |picture: &Picture| {
                        let pixels = (0..WIDTH as u16).map(|x| picture.pixel((x, y as u16)));
                        pixels.collect::<Vec<_>>()
                    };
                    assert!(row(now) == row(&before), "{panel:?}, step {step}, row {y}");
                }
                before = now.clone();
            }
            assert!(stays.bar(&pixels, panel, state).1.is_empty(), "nothing new");
        }
    }

    /// Made sharp, a pixel shows only what the original has there: its mean stays near the
    /// original's colour, and no entry shows that is not round it. Another one would have its own
    /// colour on the next track, or stay lit in a fade.
    #[test]
    fn the_sharp_bar_has_the_original_s_entries_where_it_has_them() {
        let pixels = bar(&shown());
        let mut boards = boards();
        let (picture, _) = boards.bar(&pixels, RacePanel::Sharp, 0);
        let mut mixed = 0;
        for (y, x) in (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (y, x))) {
            let (under, [over, light, hides]) = picture.pixel((x as u16, y as u16));
            let (column, row) = (x / SCALE, y / SCALE);
            let near = |entry: u8| {
                let rows = row.saturating_sub(1)..(row + 2).min(200);
                let columns = column.saturating_sub(1)..(column + 2).min(HUD);
                rows.flat_map(|y| columns.clone().map(move |x| (y, x)))
                    .any(|(y, x)| pixels[y * HUD + x] == entry)
            };
            assert_eq!(light, hides);
            assert!(near(under) && (hides == 0 || near(over)), "({x}, {y})");
            mixed += usize::from(hides > 0);
        }
        assert!(mixed > HEIGHT * WIDTH / 4, "{mixed} soft pixels");
    }
}
