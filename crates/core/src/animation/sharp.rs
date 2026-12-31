//! A film's frames at 4 times their size each way, for an HD game: from the original's own pixels
//! and as near to them as can be ([`crate::sharp`]), as an HD race's track is, but more gently, and
//! in true colours, of which a frame's own palette has too few.
//!
//! A frame takes longer than one tick should, and shows for two at least. So each is made while
//! the one before it shows, some rows of it in every tick.

use deadrally_gamedata::assets::Picture;
use deadrally_gamedata::haf::{Animation, FRAME_HEIGHT, HafError, HafFrame};
use deadrally_gamedata::image::Palette;

use super::{FIRST_ROW, HEIGHT, LETTERBOX_COLOURS, WIDTH};
use crate::expand_6bit;
use crate::share::Helping;
use crate::sharp::{Brush, CHANNELS, Found, Original, Source, near_their_own, weighted};

pub(super) const TIMES: usize = 4;
const PLACES: usize = TIMES * TIMES;
const FRAME_ROWS: usize = FRAME_HEIGHT as usize;
/// The pixels in a row of a frame, and in one made sharp.
const ROW: usize = WIDTH as usize;
const SHARP_ROW: usize = ROW * TIMES;

/// Red, green, blue and alpha.
type Colour = [u8; 4];
type FilmBrush = Brush<TIMES, PLACES>;

/// The films' letterbox made sharp, a screen that each film begins with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Letterbox {
    screen: Vec<Colour>,
    palette: Palette,
    /// Who helps to make the films' frames.
    helpers: Helping,
}

impl Letterbox {
    pub(crate) fn new(picture: &Picture, helpers: Helping) -> Letterbox {
        let palette = letterbox_palette(&picture.palette);
        let mut brush = FilmBrush::for_a_film();
        brush.take(palette.0.iter().map(|&rgb| weighted(rgb.map(f32::from))));
        let mut screen = Vec::with_capacity(SHARP_ROW * HEIGHT as usize * TIMES);
        // The two bars each on their own: their edges at the frames stay hard.
        let frame = FIRST_ROW..FIRST_ROW + FRAME_ROWS;
        for rows in [0..frame.start, frame.clone(), frame.end..HEIGHT as usize] {
            let count = rows.len();
            let part = original(&picture.image.pixels[rows.start * ROW..rows.end * ROW]);
            let first = screen.len();
            screen.resize(first + count * TIMES * SHARP_ROW, [0; 4]);
            paint(&brush, &palette, &part, (0, count), &mut screen[first..]);
        }
        Letterbox {
            screen,
            palette,
            helpers,
        }
    }
}

/// The letterbox's entries of its `palette`, all others black.
fn letterbox_palette(palette: &Palette) -> Palette {
    let mut own = Palette::BLACK;
    own.0[..LETTERBOX_COLOURS].copy_from_slice(&palette.0[..LETTERBOX_COLOURS]);
    own
}

/// A film's screen made sharp, and the next one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sharp {
    brush: FilmBrush,
    shown: Vec<Colour>,
    next: Vec<Colour>,
    /// The letterbox's colours and those of the frame being made.
    palette: Palette,
    making: Option<Making>,
    helpers: Helping,
}

/// The frame that is being made: its number, itself, and how many of its rows are done.
#[derive(Clone, Debug, PartialEq)]
struct Making {
    index: usize,
    frame: HafFrame,
    picture: Original,
    done: usize,
}

impl Sharp {
    /// The screen before a film's first frame.
    pub(super) fn new(letterbox: &Letterbox) -> Sharp {
        Sharp {
            brush: FilmBrush::for_a_film(),
            shown: letterbox.screen.clone(),
            next: letterbox.screen.clone(),
            palette: letterbox.palette.clone(),
            making: None,
            helpers: letterbox.helpers.clone(),
        }
    }

    pub(super) fn shown(&self) -> &[Colour] {
        &self.shown
    }

    /// One of the `left` ticks before frame `index` of `animation` is due: its part of the work.
    pub(super) fn go_on(&mut self, animation: &Animation, index: usize, left: u32) {
        // A frame that cannot be read ends the film when it is due.
        if self.begin(animation, index).is_ok()
            && let Some(making) = &self.making
        {
            self.make((FRAME_ROWS - making.done).div_ceil(left.max(1) as usize));
        }
    }

    /// Shows frame `index` of `animation`, with what is not made yet of it made now, and gives
    /// the original's.
    pub(super) fn show(
        &mut self,
        animation: &Animation,
        index: usize,
    ) -> Result<HafFrame, HafError> {
        self.begin(animation, index)?;
        self.make(FRAME_ROWS);
        std::mem::swap(&mut self.shown, &mut self.next);
        let making = self.making.take().expect("begun above");
        Ok(making.frame)
    }

    /// Begins with frame `index`, unless that is the one being made.
    fn begin(&mut self, animation: &Animation, index: usize) -> Result<(), HafError> {
        if self.making.as_ref().is_some_and(|now| now.index == index) {
            return Ok(());
        }
        let frame = animation.frame(index)?;
        self.palette.0[LETTERBOX_COLOURS..].copy_from_slice(&frame.palette.0[LETTERBOX_COLOURS..]);
        let colours = self.palette.0.iter();
        self.brush
            .take(colours.map(|&rgb| weighted(rgb.map(f32::from))));
        self.making = Some(Making {
            index,
            picture: original(&frame.pixels),
            frame,
            done: 0,
        });
        Ok(())
    }

    /// The next `rows` of the frame being made, or as many as are left.
    fn make(&mut self, rows: usize) {
        let Some(making) = &mut self.making else {
            return;
        };
        let rows = rows.min(FRAME_ROWS - making.done);
        if rows == 0 {
            return;
        }
        const SIZE: usize = TIMES * SHARP_ROW;
        let first = (FIRST_ROW + making.done) * SIZE;
        // Each hand has as many: they take about as long.
        let each = rows.div_ceil(self.helpers.hands());
        let parts = self.next[first..][..rows * SIZE].chunks_mut(each * SIZE);
        let parts = (making.done..).step_by(each).zip(parts);
        self.helpers.each(parts, |(first, to)| {
            let part = (*first, to.len() / SIZE);
            paint(&self.brush, &self.palette, &making.picture, part, to);
        });
        making.done += rows;
    }
}

fn original(pixels: &[u8]) -> Original {
    Original::of(Source {
        pixels,
        width: ROW,
        height: pixels.len() / ROW,
        clear: false,
    })
}

/// `rows` rows of `picture` from row `first` on, in `palette`, whose colours `brush` has, painted at
/// the start of `to`.
fn paint(
    brush: &FilmBrush,
    palette: &Palette,
    picture: &Original,
    (first, rows): (usize, usize),
    to: &mut [Colour],
) {
    if rows == 0 {
        return;
    }
    let flat = crate::frame::colours(&palette.0);
    brush.paint::<3>(picture, (0, first), (ROW, rows), |(x, y), found| {
        let places = match found {
            Found::Flat(entry, _) => [flat[usize::from(entry)]; PLACES],
            Found::Blended(blend) => {
                // Without a line the blend is as smooth as the shades are; nearer to their own
                // colours the pixels would be seen again.
                let colours = if blend.line[0] > 0.0 {
                    near_their_own(brush, &blend)
                } else {
                    *blend.colours
                };
                std::array::from_fn(|place| {
                    let [red, green, blue] =
                        std::array::from_fn(|k| eight_bits(colours[k][place] / CHANNELS[k]));
                    [red, green, blue, 255]
                })
            }
        };
        let at = (y - first) * TIMES * SHARP_ROW + x * TIMES;
        for (row, places) in places.as_chunks::<TIMES>().0.iter().enumerate() {
            to[at + row * SHARP_ROW..][..TIMES].copy_from_slice(places);
        }
    });
}

/// A part of a colour between two steps of the palette's 6 bits, as [`expand_6bit`] has the steps.
fn eight_bits(part: f32) -> u8 {
    let most = f32::from(expand_6bit(63));
    (part * 4.0 + 0.5).clamp(0.0, most) as u8
}
