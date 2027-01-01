//! The race's effects (smoke, muzzle flashes, sparks, the rockets' flames, fire and blasts) in the
//! HD picture: their pictures ([`super::effect_pictures`]) with soft edges.
//!
//! The picture has the one entry of a pixel and the layer the other: two shades of the palette
//! next to each other are the shade between them, and an effect over the ground is its edge. So
//! the fades, the intro's grey and the pause change them as they do everything else.

use super::effect_pictures::Effect;
use super::field::MARGIN;
use super::picture::Picture;
use super::{Hd, SCALE, Sheet};
use crate::layer::Pixel;
use crate::sharp::Source;

/// An effect's edge, `by` of the pixel in `entry`, over what the layer has there already.
pub(super) fn edge([colour, light, hides]: Pixel, [entry, by, alone]: Pixel) -> Pixel {
    if (light, hides) == (0, 0) {
        return [entry, by, alone];
    }
    let left = |of: u8| ((u32::from(of) * u32::from(255 - by) + 127) / 255) as u8;
    let light = left(light);
    // A pixel has one light: of two, the brighter one's colour.
    let colour = if light > by { colour } else { entry };
    [colour, light.saturating_add(by), 255 - left(255 - hides)]
}

impl Picture {
    /// `effect` over the picture, the original's top left at (`x`, `y`).
    pub(super) fn paint_effect(&mut self, effect: &Effect, (x, y): (i32, i32)) {
        const OUT: i32 = (MARGIN * SCALE) as i32;
        let height = self.height() as i32;
        let inside = |x: i32| usize::try_from(x).unwrap_or(0).clamp(self.left, self.width);
        let from = x - OUT;
        if inside(from) == inside(from + effect.width as i32) {
            // As most of the people on the track are, on every frame.
            return;
        }
        for ((row, y), runs) in (0..).zip(y - OUT..height).zip(&effect.rows) {
            let Ok(y) = usize::try_from(y) else {
                continue;
            };
            for run in runs {
                let columns =
                    inside(from + run.columns.start as i32)..inside(from + run.columns.end as i32);
                if columns.is_empty() {
                    continue;
                }
                let first = row * effect.width + (columns.start as i32 - from) as usize;
                let of_effect = first..first + columns.len();
                let new = &effect.over[of_effect.clone()];
                let to = y * self.width;
                if run.whole {
                    self.layer.replace((columns.start, y), new);
                    self.pixels[to + columns.start..to + columns.end]
                        .copy_from_slice(&effect.entries[of_effect]);
                } else {
                    self.layer.change(y, columns.clone(), |x, over| {
                        for (over, new) in over.iter_mut().zip(&new[x - columns.start..]) {
                            *over = edge(*over, *new);
                        }
                    });
                }
            }
        }
    }
}

impl Sheet {
    /// Whether its pictures have soft edges: the effects, the power-ups and the people.
    pub(super) fn is_soft(self) -> bool {
        matches!(
            self,
            Sheet::Smoke
                | Sheet::Fire
                | Sheet::Blast
                | Sheet::Flashes(_)
                | Sheet::Sparks
                | Sheet::Flames(_)
        ) || self.has_areas()
    }

    /// Picture `which` of a sheet whose pictures have soft edges, enlarged.
    fn enlarged(self, source: Source, which: usize) -> Effect {
        if self == Sheet::Smoke {
            Effect::smoke(source, which)
        } else if self.has_areas() {
            Effect::of_areas(source)
        } else {
            Effect::of(source)
        }
    }

    /// Whether its pictures have several colours side by side.
    pub(super) fn has_areas(self) -> bool {
        matches!(
            self,
            Sheet::PowerUps | Sheet::Pedestrians | Sheet::Splats(_)
        )
    }
}

impl Hd {
    /// All the `pictures` of a sheet with soft edges enlarged, while the race loads: they take
    /// long enough to be missed in a tick.
    pub(in crate::race) fn enlarge_all(&mut self, sheet: Sheet, pictures: &[u8]) {
        let (width, height) = sheet.size();
        let effects = &mut self.effects[sheet.index()];
        let count = pictures.len() / (width * height);
        effects.resize(count.max(effects.len()), Effect::default());
        let new = effects[..count].iter_mut().enumerate();
        let new = new.filter(|(_, effect)| effect.entries.is_empty());
        self.helpers.each(new, |(which, effect)| {
            **effect = sheet.enlarged(sheet.source(pictures, *which), *which);
        });
    }

    /// Picture `which` of the `pictures` of a sheet with soft edges, enlarged the first time it
    /// shows.
    pub(super) fn enlarge_soft(&mut self, sheet: Sheet, pictures: &[u8], which: usize) {
        self.enlarge_effect(sheet, pictures, which, |source| {
            sheet.enlarged(source, which)
        });
    }

    /// The same for one that is painted into the track, a mine or a crater.
    pub(super) fn enlarge_in_colours(&mut self, sheet: Sheet, pictures: &[u8], which: usize) {
        self.enlarge_effect(sheet, pictures, which, Effect::of_areas);
    }

    fn enlarge_effect(
        &mut self,
        sheet: Sheet,
        pictures: &[u8],
        which: usize,
        enlarge: impl FnOnce(Source) -> Effect,
    ) {
        let effects = &mut self.effects[sheet.index()];
        if effects.len() <= which {
            effects.resize(which + 1, Effect::default());
        }
        if effects[which].entries.is_empty() {
            effects[which] = enlarge(sheet.source(pictures, which));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::effect_pictures::Run;
    use super::*;

    /// An effect whose only row starts with an edge, 0.4 of entry 60, and goes on whole, over a
    /// shadow in a picture of 20x6 of entry 30 whose first `left` columns stay.
    fn painted(left: usize) -> Picture {
        let mut picture = Picture::new(20, 6);
        picture.pixels.fill(30);
        for column in 0..20 {
            picture.layer.put(column, 2, [0, 0, 100]);
        }
        picture.left = left;
        let mut rows = vec![Vec::new(); 12];
        rows[4] = vec![
            Run {
                columns: 4..5,
                whole: false,
            },
            Run {
                columns: 5..9,
                whole: true,
            },
        ];
        let mut effect = Effect {
            width: 12,
            rows,
            entries: vec![60; 12 * 12],
            over: vec![[61, 63, 63]; 12 * 12],
        };
        effect.over[4 * 12 + 4] = [60, 102, 102];
        picture.paint_effect(&effect, (0, 2));
        picture
    }

    /// The soft edge has the effect over the ground with the shadow on it, and the middle
    /// hides both: an edge that forgot the shadow would be a light line round a flame.
    #[test]
    fn an_edge_lies_over_the_ground_and_its_shadow() {
        let picture = painted(0);
        assert_eq!(picture.pixels[40..46], [30, 60, 60, 60, 60, 30]);
        // 0.4 of 60, and of the rest what the shadow left.
        assert_eq!(picture.layer.pixel(0, 2), [60, 102, 162]);
        assert_eq!(picture.layer.pixel(1, 2), [61, 63, 63]);
        assert_eq!(picture.layer.pixel(5, 2), [0, 0, 100]);
        // One edge over another: both show, in the brighter one's colour.
        assert_eq!(edge([70, 200, 200], [60, 51, 51]), [70, 211, 211]);
        assert_eq!(edge([70, 40, 40], [60, 204, 204]), [60, 212, 212]);
    }

    /// With the original's picture just past the side its soft edge is still in the picture: left
    /// out there, a flame that leaves the view would go a moment too early.
    #[test]
    fn an_effect_just_outside_shows_its_edge() {
        let mut hd = super::super::tests::hd(320);
        hd.enlarge_soft(Sheet::Flames(0), &[60; 256], 0);
        for (at, column) in [((1280, 100), 1279), ((-64, 100), 0)] {
            hd.picture.layer.clear();
            hd.sprite(Sheet::Flames(0), 0, at);
            assert!(hd.picture.layer.pixel(column, 130)[2] > 0, "{at:?}");
        }
    }

    /// Left of the view the status bar stays from frame to frame: nothing of an effect may get
    /// into it, nor may one at the picture's right come out in the next row.
    #[test]
    fn an_effect_across_the_picture_s_sides_is_cut() {
        let picture = painted(3);
        assert_eq!(picture.pixels[40..46], [30, 30, 30, 60, 60, 30]);
        for column in 0..3 {
            assert_eq!(picture.layer.pixel(column, 2), [0, 0, 100]);
        }
        let mut picture = Picture::new(20, 6);
        let effect = Effect::of(Source {
            pixels: &[60; 64],
            width: 8,
            height: 8,
            clear: true,
        });
        for at in [(16, 0), (-30, -29), (20, 5), (0, 6), (3, -34)] {
            picture.paint_effect(&effect, at);
        }
        let painted = |x: usize, y: usize| picture.pixels[y * 20 + x] == 60;
        assert!(painted(18, 2) && painted(0, 0) && !painted(8, 3) && !painted(3, 4));
    }
}
