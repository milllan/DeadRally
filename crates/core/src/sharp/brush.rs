//! A picture of the original's enlarged square by square, each square as it is in the whole.

use super::angles::{Kernels, Line};
use super::edges::Order;
use super::original::{CLEAR, Original};
use super::sharper::{BORDER, Colour, Manner, Places, Sharper};

/// How much a pixel that is there counts beside its colour, in a picture with clear ones.
const THERE: f32 = 40.0;

/// What a picture is enlarged with, `S` times each way, `P` places a pixel, whichever entries show
/// it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Brush<const S: usize, const P: usize> {
    kernels: Kernels<P>,
    /// The entries' colours, there and clear.
    colours: Vec<Colour>,
    order: Order,
    manner: Manner,
}

/// What a pixel of the original's becomes.
pub(crate) enum Found<'a, const P: usize, const N: usize> {
    /// It is of one colour with those round it: its entry, and how much of it is there, all or
    /// nothing.
    Flat(u8, bool),
    Blended(Blend<'a, P, N>),
}

/// The colours at a pixel's places: `N` numbers, the fourth how much of the picture is there; with
/// the nine pixels round it, their entries, a clear one's its neighbour's, and the line there.
pub(crate) struct Blend<'a, const P: usize, const N: usize> {
    pub(crate) colours: &'a [Places<P>; N],
    pub(crate) near: &'a [u8; 9],
    pub(crate) pixels: &'a [u16; 9],
    pub(crate) line: Line,
}

/// How much of the picture is there where a blend's fourth number is `there`, from 0 to 1 and
/// past both.
#[inline(always)]
pub(crate) fn part(there: f32) -> f32 {
    there / THERE
}

/// The colours of a palette's entries where they are `there`, then where they are `clear`.
fn with_clear(
    there: impl Iterator<Item = Colour>,
    clear: impl Iterator<Item = Colour>,
) -> Vec<Colour> {
    let there = there.map(|[red, green, blue, _]| [red, green, blue, THERE]);
    let clear = clear.map(|[red, green, blue, _]| [red, green, blue, 0.0]);
    there.chain(clear).collect()
}

impl<const S: usize, const P: usize> Brush<S, P> {
    /// For pictures in a palette whose entries' colours are `colours`; a clear pixel has its
    /// neighbour's colour.
    pub(crate) fn new(colours: impl Iterator<Item = Colour> + Clone) -> Brush<S, P> {
        let clear = colours.clone();
        Brush::of(colours, clear)
    }

    /// The same, but a clear pixel is black: the colours at an edge are those over black, as much
    /// less than the picture's own as less of it is there.
    pub(crate) fn over_black(colours: impl Iterator<Item = Colour> + Clone) -> Brush<S, P> {
        let black = colours.clone().map(|_| [0.0; 4]);
        Brush::of(colours, black)
    }

    /// For a film's frames: each has a palette of its own, which [`Brush::take`] changes to.
    pub(crate) fn for_a_film() -> Brush<S, P> {
        Brush {
            manner: Manner::RENDERED,
            ..Brush::new([].into_iter())
        }
    }

    /// The pictures from now on are in a palette with these `colours`.
    pub(crate) fn take(&mut self, colours: impl Iterator<Item = Colour> + Clone) {
        self.colours = with_clear(colours.clone(), colours);
        self.order = Order::of(&self.colours);
    }

    fn of(there: impl Iterator<Item = Colour>, clear: impl Iterator<Item = Colour>) -> Brush<S, P> {
        let colours = with_clear(there, clear);
        Brush {
            kernels: Kernels::new(),
            order: Order::of(&colours),
            colours,
            manner: Manner::PAINTED,
        }
    }

    /// The colour of a pixel, and how much of it is there.
    pub(crate) fn colour(&self, pixel: u16) -> Colour {
        self.colours[usize::from(pixel)]
    }

    /// The square of `picture` whose first pixel is at `left` and `top`, so many `columns` and
    /// `rows` of it: `put` gets each pixel by its column and row. How many of the pixels are not
    /// of one colour with those round them, which take the time.
    #[inline(always)]
    pub(crate) fn paint<const N: usize>(
        &self,
        picture: &Original,
        (left, top): (usize, usize),
        size: (usize, usize),
        put: impl FnMut((usize, usize), Found<'_, P, N>),
    ) -> usize {
        self.paint_some(picture, (left, top), size, |_| true, put)
    }

    /// The same, but only of the pixels that are `wanted`, by their column and row.
    #[inline(always)]
    pub(crate) fn paint_some<const N: usize>(
        &self,
        picture: &Original,
        (left, top): (usize, usize),
        (columns, rows): (usize, usize),
        wanted: impl Fn((usize, usize)) -> bool,
        mut put: impl FnMut((usize, usize), Found<'_, P, N>),
    ) -> usize {
        let width = columns + 2 * BORDER;
        let lines = picture.pixels.chunks(picture.width).skip(top);
        let lines = lines.take(rows + 2 * BORDER);
        let pixels: Vec<u16> = lines
            .flat_map(|line| &line[left..left + width])
            .copied()
            .collect();
        let mut sharper = Sharper::<S, P>::new(
            &self.kernels,
            (&pixels, width),
            (&self.colours, &self.order),
            self.manner,
        );
        let mut count = 0;
        for y in 0..rows {
            sharper.row(y + BORDER);
            for x in 0..columns {
                let place = (left + x, top + y);
                if !wanted(place) {
                    continue;
                }
                let at = (y + BORDER) * width + x + BORDER;
                let mut near = [0; 9];
                let three = near.as_chunks_mut::<3>().0;
                for (near, at) in three.iter_mut().zip([at - width, at, at + width]) {
                    near.copy_from_slice(&pixels[at - 1..at + 2]);
                }
                let middle = near[4];
                if near.iter().all(|&pixel| pixel == middle) {
                    put(place, Found::Flat(middle as u8, middle < CLEAR));
                    continue;
                }
                count += 1;
                let entries = near.map(|pixel| pixel as u8);
                let (colours, line) = sharper.pixel::<N>((x + BORDER, y + BORDER));
                let found = Blend {
                    colours: &colours,
                    near: &entries,
                    pixels: &near,
                    line,
                };
                put(place, Found::Blended(found));
            }
        }
        count
    }
}
