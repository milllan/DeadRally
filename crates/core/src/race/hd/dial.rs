//! The speed gauge: a band of green and red, lit from its left up to the original's mark.

use super::super::driving::RADIANS;
use super::picture::Picture;
use super::shapes::{ACROSS, DOWN, Spot, blend, inside};
use crate::trig::{cos, sin};

/// The band's middle, and its radii on the screen.
const MIDDLE: Spot = (31.4, 36.0);
const OUTER: f32 = 600.0;
const INNER: f32 = 368.0;
/// The columns and rows it is in.
const AREA: [f32; 4] = [4.0, 9.0, 60.0, 28.5];
/// Where the original's marks run to, and the marks.
const APEX: Spot = (32.5, 33.5);
const MARKS: usize = 162;
/// Its first red mark, and the marks the band starts and ends at.
const RED: f32 = 135.5;
const ENDS: (f32, f32) = (3.0, 159.0);
/// How many marks an edge is wide.
const EDGE: f32 = 0.8;

/// A pixel of the band: where it is in the picture, its mark, and how far out it is (0 to 1) and
/// how much of it is the band.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pixel {
    mark: f32,
    at: (u16, u16),
    out: f32,
    band: f32,
}

/// The band's pixels by their marks, so that only those the needle has passed are drawn again.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Dial {
    pixels: Vec<Pixel>,
    under: Vec<(u8, [u8; 3])>,
}

/// The mark `at` lies on, seen from [`APEX`].
fn mark(at: Spot, ends: &[Spot]) -> f32 {
    let (x, y) = ((at.0 - APEX.0) * ACROSS, (at.1 - APEX.1) * DOWN);
    let side = |end: &Spot| x * end.1 - y * end.0;
    let after = ends.partition_point(|end| side(end) < 0.0);
    if after == 0 || after == ends.len() {
        return after as f32;
    }
    let (before, past) = (side(&ends[after - 1]), side(&ends[after]));
    (after - 1) as f32 + before / (before - past)
}

impl Dial {
    /// The rows of the picture it is in.
    pub(super) const ROWS: std::ops::Range<usize> = 36..114;

    /// The gauge's bezel drawn into `picture`, over which it is lit.
    pub(super) fn new(picture: &mut Picture, ramp: f32) -> Dial {
        // The original's marks: degrees 11 to 172 of 26 across and 25 up.
        let ends: Vec<Spot> = (0..MARKS)
            .map(|mark| {
                let turn = (mark as f64 + 11.0) * RADIANS;
                let end = (31.5 - 26.0 * cos(turn), 27.5 - 25.0 * sin(turn));
                (
                    (end.0 as f32 - APEX.0) * ACROSS,
                    (end.1 as f32 - APEX.1) * DOWN,
                )
            })
            .collect();
        let far = |(x, y): Spot| {
            let (x, y) = ((x - MIDDLE.0) * ACROSS, (y - MIDDLE.1) * DOWN);
            (x * x + y * y).sqrt()
        };
        // How far a place is from the band's edge.
        let edge = |at: Spot, wider: f32| {
            let far_out = far(at);
            let along = mark(at, &ends);
            let sides = (ENDS.0 - along).max(along - ENDS.1) * 8.0;
            (far_out - OUTER).max(INNER - far_out).max(sides) - wider
        };
        picture.draw(AREA, |at| (super::letters::BLACK, inside(edge(at, 7.0))));
        // A light rim over it.
        picture.draw(AREA, |at| {
            let distance = edge(at, 7.0);
            let rim = inside(distance - 4.5) * inside(-distance);
            let top = 1.0 - ((at.1 - 9.0) / 14.0).clamp(0.0, 1.0);
            (ramp + 4.0 + 3.0 * top, rim * (0.35 + 0.65 * top))
        });
        let mut pixels = Vec::new();
        let first = |from: f32| (from * super::SCALE as f32) as u16;
        for y in first(AREA[1])..first(AREA[3]) {
            for x in first(AREA[0])..first(AREA[2]) {
                let middle = |at: u16| (f32::from(at) + 0.5) / super::SCALE as f32;
                let at = (middle(x), middle(y));
                let band = inside(edge(at, 0.0));
                if band > 0.0 {
                    pixels.push(Pixel {
                        mark: mark(at, &ends),
                        at: (x, y),
                        out: (far(at) - INNER) / (OUTER - INNER),
                        band,
                    });
                }
            }
        }
        pixels.sort_by(|a, b| a.mark.total_cmp(&b.mark));
        let under = pixels.iter().map(|pixel| picture.pixel(pixel.at)).collect();
        let dial = Dial { pixels, under };
        dial.light(picture, 0..dial.pixels.len(), 0.0);
        dial
    }

    /// The gauge in `picture`, which shows `was`, lit up to mark `lit`.
    pub(super) fn show(&self, picture: &mut Picture, was: f32, lit: f32) {
        let place = |mark: f32| self.pixels.partition_point(|pixel| pixel.mark < mark);
        let near = place(was.min(lit) - 3.0)..place(was.max(lit) + 3.0);
        self.light(picture, near, lit);
    }

    fn light(&self, picture: &mut Picture, near: std::ops::Range<usize>, lit: f32) {
        for (pixel, &under) in self.pixels[near.clone()].iter().zip(&self.under[near]) {
            let Pixel {
                mark,
                at,
                out,
                band,
            } = *pixel;
            picture.set(at, under);
            let at = (usize::from(at.0), usize::from(at.1));
            let red = mark > RED;
            let (dark, bright) = if red { (72.0, 76.0) } else { (64.0, 67.6) };
            // Twelve pieces with dark lines between them.
            let piece = (ENDS.1 - ENDS.0) / 12.0;
            let off = (mark - ENDS.0).rem_euclid(piece);
            let gap = (1.0 - off.min(piece - off) * 1.4).clamp(0.0, 1.0);
            let on = ((lit - mark) / EDGE + 0.5).clamp(0.0, 1.0);
            picture.lay(at, dark, band * (1.0 - gap));
            let gloss = if out > 0.55 {
                blend(0.1, 2.2, (out - 0.55) * 2.4)
            } else {
                blend(-0.2, -1.3, (0.55 - out) * 1.9)
            };
            picture.lay(at, bright + gloss, band * on * (1.0 - 0.85 * gap));
            let needle = (1.5 - (mark - lit).abs() * 1.1).clamp(0.0, 1.0);
            if lit > ENDS.0 {
                picture.lay(at, 14.0, band * needle);
            }
        }
    }
}
