//! What a pixel loses of its own colour as it is blended along a line ([`super::angles`]), given
//! back to it.

use super::angles::next_along;
use super::brush::{Blend, Brush};
use super::sharper::Places;

/// How much of the way back to its own colour a pixel is drawn that has another one after the
/// blending along a line, where it does not stand out from both its neighbours on the line. All the
/// way, slopes would have their steps again.
const BACK: f32 = 0.2;

/// The colours of `blend`, made by `brush`, with their mean nearer to the pixel's own.
#[inline(always)]
pub(crate) fn near_their_own<const S: usize, const P: usize, const N: usize>(
    brush: &Brush<S, P>,
    blend: &Blend<P, N>,
) -> [Places<P>; N] {
    let own = brush.colour(blend.pixels[4]);
    let beside = next_along(blend.line)
        .map(|next| [4 - next, 4 + next].map(|at| brush.colour(blend.pixels[at])));
    let mut colours = *blend.colours;
    for (k, places) in colours.iter_mut().enumerate() {
        let off = own[k] - places.iter().sum::<f32>() / P as f32;
        let back = beside.map_or(off, |beside| {
            let out = both(own[k] - beside[0][k], own[k] - beside[1][k]);
            off * BACK + both(off, out) * (1.0 - BACK)
        });
        *places = places.map(|colour| colour + back);
    }
    colours
}

/// What two differences have in common: the lesser if they go the same way. Of a pixel's from its
/// two neighbours on a line it is how far the pixel stands out from it: a tick on a frame, a dot of
/// a dithered shade, which the blending would lose. A step in a slope is like one of the two.
fn both(a: f32, b: f32) -> f32 {
    if a * b <= 0.0 {
        0.0
    } else if a.abs() < b.abs() {
        a
    } else {
        b
    }
}
