//! What is laid over the frame on the screen: in a race that moves the list of the keys that
//! change its picture, and anywhere else, or without the list, a note that answers such a key;
//! what the list does not tell is in a note beside it.

use std::error::Error;

use deadrally_core::TrackView;
use deadrally_core::host::{KeyList, Note, Viewport};
use sdl3::keyboard::Scancode;
use sdl3::pixels::PixelFormat;
use sdl3::render::{BlendMode, FRect, ScaleMode, Texture, TextureCreator, WindowCanvas};
use sdl3::video::WindowContext;

/// Which pictures show: the list's number and the note's, and how much of the list is there.
pub type Shown = ([Option<u64>; 2], u8);

#[derive(Default)]
pub struct Overlay<'a> {
    note: Note,
    /// The key the note answers.
    key: Option<Scancode>,
    /// Whether it shows beside the list too, and whether it stays until what it tells of is there.
    beside: bool,
    waits: bool,
    list: KeyList,
    /// The list's track, while that shows, and its picture's number.
    track: Option<(TrackView, u64)>,
    /// How much of it is there, of 255.
    there: u8,
    /// The two pictures on the graphics card.
    textures: [Option<(u64, Texture<'a>)>; 2],
}

impl<'a> Overlay<'a> {
    /// `key` has been pressed; `lines` say what it has changed.
    pub fn answer(&mut self, key: Scancode, lines: &[&str]) {
        self.note.show(lines);
        self.key = Some(key);
        (self.beside, self.waits) = (false, false);
    }

    /// The same with lines the list does not have.
    pub fn answer_beside(&mut self, key: Scancode, lines: &[&str]) {
        self.answer(key, lines);
        self.beside = true;
    }

    /// The same, for as long as what they tell of is on its way ([`Overlay::wait`]).
    pub fn answer_until_there(&mut self, key: Scancode, lines: &[&str]) {
        self.answer_beside(key, lines);
        self.waits = true;
    }

    /// Whether that `comes` still: once it does not, nothing is left to be told.
    pub fn wait(&mut self, comes: bool) {
        if self.waits && !comes {
            self.waits = false;
            self.note.pass(u32::MAX);
        }
    }

    /// `ticks` have gone by.
    pub fn pass(&mut self, ticks: u32) {
        if !self.waits {
            self.note.pass(ticks);
        }
    }

    /// The key pressed a moment ago.
    pub fn lit(&self) -> Option<Scancode> {
        self.key.filter(|_| self.note.shown().is_some())
    }

    /// Shows this list along the foot of its track, so much of 255 of it `there`, or none; and
    /// which picture shows now.
    pub fn choose(&mut self, list: Option<(TrackView, Vec<(String, bool)>)>, there: u8) -> Shown {
        self.there = there;
        self.track = list.map(|(track, items)| (track, self.list.picture(&items).0));
        let list = self.track.map(|(_, number)| number);
        let note = self
            .note
            .shown()
            .filter(|_| list.is_none() || self.beside)
            .map(|(number, _)| number);
        ([list, note], there)
    }

    /// SDL no longer has the textures: they are made anew.
    pub fn forget_textures(&mut self) {
        self.textures = [None, None];
    }

    /// Lays it over the frame, which has just been drawn in `view`.
    pub fn draw(
        &mut self,
        canvas: &mut WindowCanvas,
        creator: &'a TextureCreator<WindowContext>,
        view: Viewport,
    ) -> Result<(), Box<dyn Error>> {
        let list = self.track.map(|(track, number)| {
            let at = self.list.place(track, view);
            (number, self.list.shown(), at)
        });
        let note = self.note.shown().filter(|_| list.is_none() || self.beside);
        let note = note.map(|(number, picture)| (number, picture, picture.place(view)));
        let much = [self.there, 255];
        let shown = [list, note].into_iter().zip(much);
        for ((shown, much), kept) in shown.zip(&mut self.textures) {
            let Some((number, picture, at)) = shown else {
                continue;
            };
            if kept.as_ref().is_none_or(|(of, _)| *of != number) {
                let (width, height) = (picture.width, picture.height);
                let mut texture =
                    creator.create_texture_static(PixelFormat::RGBA32, width, height)?;
                texture.update(None, &picture.rgba, width as usize * 4)?;
                texture.set_blend_mode(BlendMode::Blend);
                texture.set_scale_mode(ScaleMode::Linear);
                *kept = Some((number, texture));
            }
            if let Some((_, texture)) = kept {
                texture.set_alpha_mod(much);
                let [x, y, width, height] = [at.x, at.y, at.width, at.height].map(|at| at as f32);
                canvas.copy(texture, None, Some(FRect::new(x, y, width, height)))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadrally_core::host::letterbox;

    /// A busy computer may take its time to get the view in 3D ready: the note says so all the while and
    /// not a moment longer, and one that comes in its place has its own time.
    #[test]
    fn a_note_stays_until_what_it_tells_of_is_there() {
        let mut overlay = Overlay::default();
        let passes = |overlay: &mut Overlay, comes: bool| {
            overlay.pass(1000);
            overlay.wait(comes);
            overlay.lit().is_some()
        };
        overlay.answer_until_there(Scancode::V, &["TILTED VIEW", "IN A MOMENT"]);
        assert!(passes(&mut overlay, true) && passes(&mut overlay, true));
        assert!(!passes(&mut overlay, false));
        overlay.answer_until_there(Scancode::V, &["TILTED VIEW", "IN A MOMENT"]);
        overlay.answer_beside(Scancode::V, &["3D VIEW FAILED"]);
        overlay.wait(false);
        assert!(overlay.lit().is_some());
        assert!(!passes(&mut overlay, false));
    }

    /// Where the desktop is enlarged the window has more pixels than the desktop has units in it. A text that
    /// went by its pixels would be smaller to the eye there: each keeps its share of the picture.
    #[test]
    fn a_text_is_as_large_on_an_enlarged_desktop() {
        let (mut note, mut list) = (Note::default(), KeyList::default());
        note.show(&["SMART OPPONENTS"]);
        list.picture(&["K KEYS", "F8 PANEL SHARP"].map(|text| (text.to_owned(), false)));
        let track = TrackView {
            left: 256,
            columns: 1536,
            in_window: false,
            practice: false,
            retry: false,
            ghost: None,
            list_key: true,
            map: None,
            sky: None,
            stereo: None,
            world: None,
        };
        for (units, scale) in [
            ((1600, 1000), 1.6),
            ((2048, 1280), 1.25),
            ((1280, 800), 2.0),
            ((640, 480), 1.6),
        ] {
            let places = |(width, height): (u32, u32)| {
                let view = letterbox(width, height, (16, 10));
                let at = [list.place(track, view), note.shown().unwrap().1.place(view)];
                let all = at.map(|at| [at.x, at.y, at.width, at.height]);
                all.concat()
            };
            let pixels = |units: u32| (f64::from(units) * scale).round() as u32;
            let enlarged = places((pixels(units.0), pixels(units.1)));
            for (units, pixels) in places(units).into_iter().zip(enlarged) {
                let off = f64::from(pixels) / scale - f64::from(units);
                assert!(
                    off.abs() <= 3.0,
                    "{units} units are {pixels} pixels at {scale}"
                );
            }
        }
    }
}
