//! Makes the original's pictures sharp at 2 or 4 times their size each way, as near to them as can be
//! ([`sharper`] says how): for an HD race's track (`race/hd/painter.rs`) and for the menus
//! (`large`). A picture's colours come from here; which palette entries show them is the choice
//! of whoever asks, who knows what the entries are turned through or how they fade.

mod angles;
mod brush;
mod edges;
mod original;
mod own;
mod sharper;

pub(crate) use self::brush::{Blend, Brush, Found, part};
pub(crate) use self::original::Original;
pub(crate) use self::own::near_their_own;
pub(crate) use self::sharper::{BORDER, Colour, Places, greater, lesser};

/// How many places across a pixel all is worked out for: the most a picture is enlarged.
const FINEST: usize = 4;

/// What numbers for the finest places across a pixel are for `S`: the means of those in each.
const fn means<const S: usize>(fine: &[f32; FINEST]) -> [f32; S] {
    let each = FINEST / S;
    let mut means = [0.0; S];
    let mut at = 0;
    while at < FINEST {
        means[at / each] += fine[at] / each as f32;
        at += 1;
    }
    means
}

/// The same for all the places in a pixel, row by row.
fn coarser<const P: usize>(fine: &[f32; FINEST * FINEST]) -> [f32; P] {
    let side = P.isqrt();
    let each = FINEST / side;
    let mut means = [0.0; P];
    for (at, fine) in fine.iter().enumerate() {
        let (x, y) = (at % FINEST / each, at / FINEST / each);
        means[y * side + x] += fine / (each * each) as f32;
    }
    means
}

/// How much a difference in red, green and blue counts.
pub(crate) const CHANNELS: [f32; 3] = [1.4, 1.9, 1.0];

/// A palette's entry as the enlarging compares colours.
pub(crate) fn weighted(rgb: [f32; 3]) -> Colour {
    let [red, green, blue] = std::array::from_fn(|k| rgb[k] * CHANNELS[k]);
    [red, green, blue, 0.0]
}

/// A picture to enlarge: its pixels, its size, and whether its 0 bytes are clear, as in the
/// original's sprites, or colour 0.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Source<'a> {
    pub(crate) pixels: &'a [u8],
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) clear: bool,
}

impl Source<'_> {
    /// The pixel at (`x`, `y`); past the picture's sides clear, or the pixel at the side. Asked
    /// nine times for each: called and not inlined, that takes three times as long.
    #[inline(always)]
    pub(crate) fn at(&self, x: isize, y: isize) -> u8 {
        let (width, height) = (self.width as isize, self.height as isize);
        let outside = x < 0 || y < 0 || x >= width || y >= height;
        if outside && self.clear {
            return 0;
        }
        let (x, y) = (x.clamp(0, width - 1), y.clamp(0, height - 1));
        let at = y as usize * self.width + x as usize;
        self.pixels.get(at).copied().unwrap_or(0)
    }
}
