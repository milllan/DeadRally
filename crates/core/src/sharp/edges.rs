//! What keeps the edges of an enlarged picture ([`super::sharper`]) as sharp as the original's: the
//! darkest and the brightest of the pixels round each place, which its colour is drawn towards.

use super::sharper::{Colour, Places, greater, lesser};
use super::{FINEST, means};

/// How much steeper an edge is made than the blend has it, and between which differences of colour
/// that sets in: a painted line's edge is sharp, a soft shade stays soft.
const STEEPER: f32 = 8.0;
const SOFT: f32 = 10.0;
const HARD: f32 = 30.0;

/// How much each of three pixels in a row counts for each place across the middle one.
struct By<const S: usize>;

impl<const S: usize> By<S> {
    const PARTS: [[f32; S]; 3] = {
        const FINE: [[f32; FINEST]; 3] = [
            [0.375, 0.125, 0.0, 0.0],
            [0.625, 0.875, 0.875, 0.625],
            [0.0, 0.0, 0.125, 0.375],
        ];
        [means(&FINE[0]), means(&FINE[1]), means(&FINE[2])]
    };
}

/// What lies between nine numbers round a pixel at its places, evenly.
#[inline(always)]
pub(super) fn between<const S: usize, const P: usize>(nine: &[f32; 9]) -> Places<P> {
    let by = &By::<S>::PARTS;
    let mut wide = [[0.0; S]; 3];
    for (to, row) in wide.iter_mut().zip(nine.as_chunks::<3>().0) {
        for k in 0..S {
            to[k] = row[0] * by[0][k] + row[1] * by[1][k] + row[2] * by[2][k];
        }
    }
    let mut places = [0.0; P];
    for (y, to) in places.as_chunks_mut::<S>().0.iter_mut().enumerate() {
        for k in 0..S {
            to[k] = wide[0][k] * by[0][y] + wide[1][k] * by[1][y] + wide[2][k] * by[2][y];
        }
    }
    places
}

/// `colours` nearer to the darkest or the brightest of the pixels round them, `ends` of red, green,
/// blue and what is there, than the blend has them.
#[inline(always)]
pub(super) fn steeper<const S: usize, const P: usize, const N: usize>(
    colours: &mut [Places<P>; N],
    nine: &[[[f32; 9]; 2]; N],
) {
    let mut ends = [[[0.0; P]; 2]; N];
    for (to, from) in ends.as_flattened_mut().iter_mut().zip(nine.as_flattened()) {
        *to = between::<S, P>(from);
    }
    let (mut far, mut gone) = ([0.0; P], [0.0; P]);
    for (colours, [dark, bright]) in colours.iter().zip(&ends) {
        for place in 0..P {
            let way = bright[place] - dark[place];
            far[place] += way * way;
            gone[place] += way * (colours[place] - dark[place]);
        }
    }
    let mut by = [0.0; P];
    for place in 0..P {
        let hard = (far[place].sqrt() - SOFT) / (HARD - SOFT);
        let hard = lesser(greater(hard, 0.0), 1.0);
        let part = lesser(greater(gone[place] / (far[place] + 0.01), 0.0), 1.0);
        // Most a quarter of the way in, and as good as nothing near both ends: there it is the
        // ground beside the line.
        let left = part * (1.0 - part);
        by[place] = STEEPER * hard * hard * (3.0 - 2.0 * hard) * left * left * (2.0 * part - 1.0);
    }
    for (colours, [dark, bright]) in colours.iter_mut().zip(&ends) {
        for place in 0..P {
            colours[place] += (bright[place] - dark[place]) * by[place];
        }
    }
}

/// A picture's pixels in the order from dark to bright, and the place of each in it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Order {
    order: Vec<u16>,
    places: Vec<i16>,
}

impl Order {
    /// Of all the pixels whose colours are `colours`.
    pub(super) fn of(colours: &[Colour]) -> Order {
        let light = |pixel: &u16| colours[usize::from(*pixel)][..3].iter().sum::<f32>();
        let mut order: Vec<u16> = (0..colours.len() as u16).collect();
        order.sort_by(|a, b| light(a).total_cmp(&light(b)));
        let mut places = vec![0; order.len()];
        for (place, &pixel) in (0i16..).zip(&order) {
            places[usize::from(pixel)] = place;
        }
        Order { order, places }
    }
}

/// The darkest and the brightest of the nine pixels round each.
pub(super) fn ends(pixels: &[u16], width: usize, by: &Order) -> Vec<[u16; 2]> {
    // By their places in the order, which are compared many at once.
    let Order { order, places } = by;
    let places: Vec<i16> = pixels
        .iter()
        .map(|&pixel| places[usize::from(pixel)])
        .collect();
    let mut three = vec![[0i16; 2]; places.len()];
    for (to, near) in three[1..].iter_mut().zip(places.array_windows::<3>()) {
        let [a, b, c] = *near;
        *to = [a.min(b).min(c), a.max(b).max(c)];
    }
    let mut ends = vec![[0; 2]; places.len()];
    let rows = three.iter().zip(&three[width..]).zip(&three[2 * width..]);
    for (to, ((a, b), c)) in ends[width..].iter_mut().zip(rows) {
        let dark = a[0].min(b[0]).min(c[0]);
        let bright = a[1].max(b[1]).max(c[1]);
        *to = [dark, bright].map(|place| order[place as usize]);
    }
    ends
}
