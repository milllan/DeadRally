//! The note that answers a key which changes the picture: what it is now, for a moment, over
//! whatever is on the screen. It is a picture of its own, which the frontend lays over the frame
//! as it presents it, so neither the game nor its frames know of it.

use super::Viewport;
use crate::race::NoteLetters;

/// How long it shows, in ticks: a second and a half.
const SHOWN: u32 = 107;
/// The rows of an HD race's picture, which the note's pixels are as large as, and how much
/// narrower than high they are on the screen.
pub(super) const ROWS: u32 = 800;
pub(super) const PIXEL_ASPECT: (u32, u32) = (5, 6);
/// How far from the picture's right and bottom sides it is, in those pixels.
const BESIDE: u32 = 26;
/// The letters' brightness at their top and at their foot, as the race's white ones.
const TOP: f32 = 248.0;
const FOOT: f32 = 222.0;

/// A line's width, and for each pixel how much of it is a letter and how much a dark edge.
type Line = (usize, Vec<(f32, f32)>);

/// The note's pixels: red, green, blue and how much of it is there, 8 bits each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotePicture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl NotePicture {
    /// `lines` of letters under each other, ending at the same column, `by` telling for each
    /// column of a line how much of it is there.
    pub(super) fn of(lines: &[Line], by: impl Fn(usize) -> f32) -> NotePicture {
        let width = lines.iter().map(|(width, _)| *width).max().unwrap_or(0);
        let mut rgba = Vec::new();
        for (across, pixels) in lines {
            let rows = (pixels.len() / across).max(1) as f32;
            for (y, row) in pixels.chunks(*across).enumerate() {
                rgba.resize(rgba.len() + (width - across) * 4, 0);
                let light = TOP + (FOOT - TOP) * y as f32 / rows;
                for (x, &(letter, edge)) in row.iter().enumerate() {
                    // The letter over its dark edge.
                    let there = letter + (1.0 - letter) * edge;
                    let light = light * letter / there.max(1.0 / 255.0);
                    let [light, there] =
                        [light, there * by(x) * 255.0].map(|part| (part + 0.5) as u8);
                    rgba.extend([light, light, light, there]);
                }
            }
        }
        NotePicture {
            width: width as u32,
            height: (rgba.len() / 4 / width.max(1)) as u32,
            rgba,
        }
    }

    /// Where it goes on the screen, whose picture is in `view`: at the bottom right, away from the
    /// car, the status bar, a lap's time and the start's lights.
    #[must_use]
    pub fn place(&self, view: Viewport) -> Viewport {
        let down = |pixels: u32| pixels * view.height / ROWS;
        let across = |pixels: u32| down(pixels) * PIXEL_ASPECT.0 / PIXEL_ASPECT.1;
        let (width, height) = (across(self.width), down(self.height));
        Viewport {
            x: view.x + view.width.saturating_sub(width + across(BESIDE)),
            y: view.y + view.height.saturating_sub(height + down(BESIDE)),
            width: width.min(view.width),
            height: height.min(view.height),
        }
    }
}

/// The note, and how long it still shows.
#[derive(Clone, Debug, Default)]
pub struct Note {
    letters: NoteLetters,
    picture: NotePicture,
    left: u32,
    /// How many there have been.
    number: u64,
}

impl Note {
    /// Shows `lines` from now on, in the place of a note that is still there.
    pub fn show(&mut self, lines: &[&str]) {
        let lines = lines.iter().map(|line| self.letters.line(line.as_bytes()));
        self.picture = NotePicture::of(&lines.collect::<Vec<_>>(), |_| 1.0);
        self.left = SHOWN;
        self.number += 1;
    }

    /// `ticks` have gone by.
    pub fn pass(&mut self, ticks: u32) {
        self.left = self.left.saturating_sub(ticks);
    }

    /// Which note shows, another number for each, and its picture; none when it is over.
    #[must_use]
    pub fn shown(&self) -> Option<(u64, &NotePicture)> {
        (self.left > 0).then_some((self.number, &self.picture))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key pressed twice in a row says the second thing at once and for its whole time, and
    /// then nothing is left over the race.
    #[test]
    fn a_new_note_takes_the_old_one_s_place_and_goes_in_its_time() {
        let mut note = Note::default();
        assert!(note.shown().is_none());
        note.show(&["PANEL: SHARP"]);
        note.pass(100);
        let (first, picture) = note.shown().map(|(n, p)| (n, p.clone())).unwrap();
        note.show(&["PANEL: NEW"]);
        let (second, other) = note.shown().unwrap();
        assert!(first != second && *other != picture);
        note.pass(SHOWN - 1);
        assert!(note.shown().is_some());
        note.pass(1);
        assert!(note.shown().is_none());
    }

    /// White letters in a dark edge, which are read on snow as on asphalt, and clear between them;
    /// on any screen in the bottom right part of the picture, off the status bar and the car.
    #[test]
    fn it_is_read_on_any_track_and_in_nothing_s_way() {
        let mut note = Note::default();
        note.show(&["LOOK AHEAD 2 OF 3", "SHOWS IN HD"]);
        let picture = note.shown().unwrap().1;
        let pixels = picture.rgba.as_chunks::<4>().0;
        assert_eq!(pixels.len() as u32, picture.width * picture.height);
        let count = |is: fn(&[u8; 4]) -> bool| pixels.iter().filter(|pixel| is(pixel)).count();
        let letters = count(|&[light, .., there]| light > 200 && there == 255);
        let dark = count(|&[light, .., there]| light == 0 && there > 150);
        assert!(letters > 3_000 && dark > 3_000, "{letters} {dark}");
        assert!(count(|&[.., there]| there == 0) > pixels.len() / 10);
        for (screen, aspect) in [
            ((2560, 1600), (16, 10)),
            ((2560, 1600), (4, 3)),
            ((3440, 1440), (21, 9)),
            ((640, 480), (4, 3)),
        ] {
            let view = super::super::letterbox(screen.0, screen.1, aspect);
            let at = picture.place(view);
            assert!(at.x + at.width < view.x + view.width);
            assert!(at.y + at.height < view.y + view.height);
            assert!(at.x > view.x + view.height * 2 / 5, "{at:?}");
            assert!(at.y > view.y + view.height * 4 / 5, "{at:?}");
        }
    }
}
