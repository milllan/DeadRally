//! What is laid over the frame on the screen: in a race that moves the list of the keys that
//! change its picture, and anywhere else, or without the list, a note that answers such a key.

use std::error::Error;

use deadrally_core::TrackView;
use deadrally_core::host::{KeyList, Note, Viewport};
use sdl3::keyboard::Scancode;
use sdl3::pixels::PixelFormat;
use sdl3::render::{BlendMode, FRect, ScaleMode, Texture, TextureCreator, WindowCanvas};
use sdl3::video::WindowContext;

/// Which picture shows: whether it is the list's, and its number.
pub type Shown = Option<(bool, u64)>;

#[derive(Default)]
pub struct Overlay<'a> {
    note: Note,
    /// The key the note answers.
    key: Option<Scancode>,
    list: KeyList,
    /// The list's track, while that shows, and its picture's number.
    track: Option<(TrackView, u64)>,
    texture: Option<((bool, u64), Texture<'a>)>,
}

impl<'a> Overlay<'a> {
    /// `key` has been pressed; `lines` say what it has changed.
    pub fn answer(&mut self, key: Scancode, lines: &[&str]) {
        self.note.show(lines);
        self.key = Some(key);
    }

    /// `ticks` have gone by.
    pub fn pass(&mut self, ticks: u32) {
        self.note.pass(ticks);
    }

    /// The key pressed a moment ago.
    pub fn lit(&self) -> Option<Scancode> {
        self.key.filter(|_| self.note.shown().is_some())
    }

    /// Shows this list along the foot of its track, or none; and which picture shows now.
    pub fn choose(&mut self, list: Option<(TrackView, Vec<(String, bool)>)>) -> Shown {
        self.track = list.map(|(track, items)| (track, self.list.picture(&items).0));
        match self.track {
            Some((_, number)) => Some((true, number)),
            None => self.note.shown().map(|(number, _)| (false, number)),
        }
    }

    /// Lays it over the frame, which has just been drawn in `view`.
    pub fn draw(
        &mut self,
        canvas: &mut WindowCanvas,
        creator: &'a TextureCreator<WindowContext>,
        view: Viewport,
    ) -> Result<(), Box<dyn Error>> {
        let (shown, picture, at) = if let Some((track, number)) = self.track {
            let at = self.list.place(track, view);
            ((true, number), self.list.shown(), at)
        } else if let Some((number, picture)) = self.note.shown() {
            ((false, number), picture, picture.place(view))
        } else {
            return Ok(());
        };
        if self.texture.as_ref().is_none_or(|(of, _)| *of != shown) {
            let (width, height) = (picture.width, picture.height);
            let mut texture = creator.create_texture_static(PixelFormat::RGBA32, width, height)?;
            texture.update(None, &picture.rgba, width as usize * 4)?;
            texture.set_blend_mode(BlendMode::Blend);
            texture.set_scale_mode(ScaleMode::Linear);
            self.texture = Some((shown, texture));
        }
        if let Some((_, texture)) = &self.texture {
            let [x, y, width, height] = [at.x, at.y, at.width, at.height].map(|at| at as f32);
            canvas.copy(texture, None, Some(FRect::new(x, y, width, height)))?;
        }
        Ok(())
    }
}
