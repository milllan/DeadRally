//! The list of the keys that change the picture, with what each is now: one line at the foot of a
//! race's track. Like a [`super::Note`] it is laid over the frame as that is presented.

use super::Viewport;
use super::note::{NotePicture, PIXEL_ASPECT, ROWS};
use crate::TrackView;
use crate::race::NoteLetters;

/// How much of a letter of the list is there, and of one that is lit.
const DIM: f32 = 0.62;
/// The letters are drawn twice as large as they show, for screens with more pixels.
const FINER: u32 = 2;
/// How far the line is from the track's sides, and from its foot, in the HD picture's pixels.
const BESIDE: u32 = 6;
const BELOW: u32 = 2;
/// The rows of the original's window, and those of them under a race's picture.
const WINDOW: u32 = 480;
const UNDER: u32 = 40;

#[derive(Clone, Debug, Default)]
pub struct KeyList {
    letters: NoteLetters,
    /// What is on it, each with whether it is lit.
    items: Vec<(String, bool)>,
    picture: NotePicture,
    /// How many there have been.
    number: u64,
}

impl KeyList {
    /// How many letters fit along the foot of the `track` without the line getting smaller.
    #[must_use]
    pub fn room(track: TrackView) -> usize {
        let columns = track.columns.saturating_sub(track.left + 2 * BESIDE) * FINER;
        (1..)
            .take_while(|&letters| NoteLetters::column(letters) < columns as usize)
            .count()
    }

    /// The list of these `items`, the lit ones bright: another number for each, and its picture.
    pub fn picture(&mut self, items: &[(String, bool)]) -> (u64, &NotePicture) {
        if self.items != items {
            self.items = items.to_vec();
            self.number += 1;
            let texts: Vec<&str> = items.iter().map(|(text, _)| text.as_str()).collect();
            let line = self.letters.line(texts.join("  ").as_bytes());
            // Where each of them ends, the space after it with it.
            let mut end = 0;
            let ends = items.iter().map(|(text, lit)| {
                end += text.len() + 2;
                (NoteLetters::column(end - 1), *lit)
            });
            let ends: Vec<(usize, bool)> = ends.collect();
            self.picture = NotePicture::of(&[line], |x| {
                let item = ends.iter().find(|(end, _)| x < *end);
                if item.is_some_and(|(_, lit)| *lit) {
                    1.0
                } else {
                    DIM
                }
            });
        }
        (self.number, &self.picture)
    }

    /// The last one's picture.
    #[must_use]
    pub fn shown(&self) -> &NotePicture {
        &self.picture
    }

    /// Where it goes on the screen, whose frame is in `view`: along the foot of the `track`, and
    /// smaller where that is too narrow for it.
    #[must_use]
    pub fn place(&self, track: TrackView, view: Viewport) -> Viewport {
        let foot = if track.in_window {
            view.height - view.height * UNDER / WINDOW
        } else {
            view.height
        };
        let left = track.left * view.width / track.columns;
        let down = |pixels: u32| pixels * view.height / ROWS;
        let across = |pixels: u32| down(pixels) * PIXEL_ASPECT.0 / PIXEL_ASPECT.1;
        let room = (view.width - left).saturating_sub(2 * across(BESIDE));
        let whole = across(self.picture.width) / FINER;
        let width = whole.min(room);
        let height = down(self.picture.height) / FINER * width / whole.max(1);
        Viewport {
            x: view.x + left + across(BESIDE),
            y: view.y + foot - height - down(BELOW),
            width,
            height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::letterbox;
    use super::*;

    fn items(lit: bool) -> Vec<(String, bool)> {
        ["K KEYS", "F7 SLICK ON", "F8 PANEL ORIGINAL", "F10 AHEAD 2"]
            .map(|text| (text.to_owned(), lit && text.starts_with("F7")))
            .to_vec()
    }

    /// The key just pressed is found at a glance, and the rest does not hide the road.
    #[test]
    fn only_the_key_just_pressed_is_bright() {
        let mut list = KeyList::default();
        let there = |picture: &NotePicture| {
            let pixels = picture.rgba.as_chunks::<4>().0.iter().enumerate();
            let bright = pixels.filter(|(_, pixel)| pixel[3] > 200);
            bright
                .map(|(at, _)| at as u32 % picture.width)
                .collect::<Vec<_>>()
        };
        let (first, picture) = list.picture(&items(false));
        assert!(there(picture).is_empty());
        assert_eq!(list.picture(&items(false)).0, first, "the same list");
        let (second, picture) = list.picture(&items(true));
        let bright = there(picture);
        // "F7 SLICK ON" are the letters 8 to 18.
        let columns = NoteLetters::column(7) as u32..NoteLetters::column(20) as u32;
        assert!(second != first && bright.len() > 500);
        assert!(bright.iter().all(|x| columns.contains(x)));
    }

    /// In the track's view alone, whatever the screen, the bar's place and the picture: over the
    /// status bar it would hide the last driver's place.
    #[test]
    fn it_stays_at_the_track_s_foot() {
        let mut list = KeyList::default();
        let long = |count: usize| vec![("F8 PANEL ORIGINAL".to_owned(), false); count];
        for (screen, columns) in [
            ((2560, 1600), 1536),
            ((1920, 1080), 1696),
            ((1600, 1200), 1280),
            ((640, 480), 1280),
        ] {
            for (left, count) in [(256, 3), (256, 9), (100, 5), (0, 9)] {
                list.picture(&long(count));
                let view = letterbox(screen.0, screen.1, (columns * 5, 800 * 6));
                for in_window in [false, columns == 1280] {
                    let track = TrackView {
                        left,
                        columns,
                        in_window,
                        practice: false,
                        retry: false,
                        ghost: None,
                        list_key: true,
                        map: None,
                        sky: None,
                        stereo: None,
                        world: None,
                    };
                    let at = list.place(track, view);
                    let foot = view.height * if in_window { 440 } else { 480 } / 480;
                    assert!(at.x >= view.x + left * view.width / columns, "{at:?}");
                    assert!(at.x + at.width <= view.x + view.width, "{at:?}");
                    let from_foot = view.y + foot - (at.y + at.height);
                    assert!(from_foot <= view.height / 100, "{at:?}");
                    assert!(at.height > 0 && at.height < view.height / 25, "{at:?}");
                }
            }
        }
    }
}
