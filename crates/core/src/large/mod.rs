//! The menus' pictures at twice their size each way, for an HD game: every picture and letter the
//! original has is made sharp once, from its own pixels and as near to them as can be
//! ([`crate::sharp`]), and drawn where the original's is drawn ([`canvas`]). So the menus know
//! nothing of it, and a tick costs what copying costs, whatever opens or wipes.
//!
//! The pictures stay palette indices, so the fades and all else the palette does need nothing
//! here; [`shades`] sees to it that what moves on its own in the palette stays apart.
//!
//! The core starts no threads, and making them all takes most of a second: whoever has threads
//! calls [`MenuPictures::make_all`] on them. What a menu draws before its turn is made then.

pub(crate) mod canvas;
mod cars;
mod list;
mod making;
mod mixing;
mod shades;
mod sides;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::car_pictures::MenuCars;
use deadrally_gamedata::image::{Image, Palette};

use self::making::Maker;
use self::mixing::Mixed;
use self::shades::Look;
use self::sides::Beside;
use crate::animation::Letterbox;
use crate::canvas::{HEIGHT, WIDTH};
use crate::share::Helping;
use crate::sharp::Source;
use crate::{Frame, Sides};

/// How many times as wide and as high as the original's the pictures are.
pub(crate) const TIMES: usize = 2;
/// The places in a pixel of the original's.
const FOUR: usize = TIMES * TIMES;

/// A picture made sharp, [`TIMES`] times its width in a row.
#[derive(Clone, Debug)]
pub(crate) struct Made {
    pub(crate) pixels: Arc<[u8]>,
    /// How much of each pixel is there, of [`WHOLE`], for one with clear pixels: its edges are soft.
    there: Option<Arc<[u8]>>,
    /// What shows left and right of it on a wide screen, if it goes on there ([`sides`]).
    pub(crate) sides: Option<Arc<Made>>,
}

/// The frame with a menu's large `pixels` in the middle and, on a screen as wide as a race with so
/// many columns ([`crate::Game::set_wide_race`]), what is beside them.
pub(crate) fn frame<'a>(
    pixels: &'a [u8],
    sides: Option<&'a Arc<[u8]>>,
    race: Option<u32>,
    palette: &'a Palette,
) -> Frame<'a> {
    let sides = sides.map(|pixels| Sides {
        pixels,
        columns: sides::columns(race),
    });
    let sides = sides.filter(|sides| sides.columns > 0);
    let columns = sides.map_or(0, |sides| sides.columns);
    let (width, height) = (
        (WIDTH * TIMES) as u32 + 2 * columns,
        (HEIGHT * TIMES) as u32,
    );
    Frame {
        width,
        height,
        pixels,
        palette: &palette.0,
        aspect: if columns > 0 { (width, height) } else { (4, 3) },
        layer: None,
        painting: None,
        film: None,
        sides,
    }
}

/// Which picture: its size, whether its 0 bytes are clear, and a number for its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    pixels: u64,
    size: (u32, u32),
    clear: bool,
}

impl Key {
    fn of(image: &Image, clear: bool) -> Key {
        /// Odd, and its bits evenly spread: every bit of a pixel changes half the number's.
        const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;
        let (eights, rest) = image.pixels.as_chunks::<8>();
        let rest = rest.iter().map(|&pixel| u64::from(pixel));
        let words = eights.iter().map(|eight| u64::from_le_bytes(*eight));
        let mix = |number: u64, word: u64| {
            let number = (number ^ word).wrapping_mul(SPREAD);
            number ^ number >> 29
        };
        Key {
            pixels: words.chain(rest).fold(0, mix),
            size: (image.width, image.height),
            clear,
        }
    }
}

/// One of the original's pictures and, once made, the sharp one.
#[derive(Debug)]
struct Listed {
    image: Image,
    clear: bool,
    look: usize,
    beside: Beside,
    made: OnceLock<Made>,
}

/// The menus' pictures made sharp ([`crate::Game::sharpen_menus`]).
#[derive(Debug)]
pub struct MenuPictures {
    /// Whether they go on past the original's edges, for a wide screen.
    wide: bool,
    looks: Vec<Look>,
    listed: Vec<Listed>,
    places: BTreeMap<Key, usize>,
    /// The first not taken yet by [`MenuPictures::make_all`].
    next: AtomicUsize,
    /// Those the menus put together from others as they go, in the menus' own palette.
    others: Mutex<BTreeMap<Key, Made>>,
    /// What shows where a soft edge lies over something.
    mixed: Mixed,
    /// What the films show in, for [`crate::animation`].
    letterbox: Option<Letterbox>,
}

impl MenuPictures {
    /// The pictures in `assets`, for a `wide` screen or a 4:3 one, none of them made but the cars the
    /// player has `own` ones for; the `helpers` help with the films shown in them.
    pub(crate) fn new(
        assets: &Assets,
        own: &MenuCars,
        wide: bool,
        helpers: Helping,
    ) -> MenuPictures {
        let mut pictures = MenuPictures::none(&assets.menu.palette);
        pictures.wide = wide;
        pictures.letterbox = Some(Letterbox::new(&assets.letterbox, helpers));
        pictures.list(assets);
        pictures.show_own_cars(&assets.menu, own);
        pictures
    }

    /// No pictures yet, for menus in this `palette`.
    pub(crate) fn none(palette: &Palette) -> MenuPictures {
        MenuPictures {
            wide: false,
            looks: vec![Look::menu(palette)],
            listed: Vec::new(),
            places: BTreeMap::new(),
            next: AtomicUsize::new(0),
            others: Mutex::default(),
            mixed: Mixed::new(),
            letterbox: None,
        }
    }

    pub(crate) fn letterbox(&self) -> Option<&Letterbox> {
        self.letterbox.as_ref()
    }

    pub(crate) fn wide(&self) -> bool {
        self.wide
    }

    /// `image` in `look`, unless it is there already.
    fn add(&mut self, image: &Image, clear: bool, look: usize) {
        self.add_beside(image, clear, look, Beside::Nothing);
    }

    /// The same with what is `beside` it on a wide screen.
    fn add_beside(&mut self, image: &Image, clear: bool, look: usize, beside: Beside) {
        let place = self.listed.len();
        if *self.places.entry(Key::of(image, clear)).or_insert(place) == place {
            self.listed.push(Listed {
                image: image.clone(),
                clear,
                look,
                beside,
                made: OnceLock::new(),
            });
        }
    }

    /// Makes those that are not made or being made, one after the other. Called on several threads
    /// at once each does its part. It changes nothing but when the work is done.
    pub fn make_all(&self) {
        let mut maker = Maker::default();
        while let Some(listed) = self.listed.get(self.next.fetch_add(1, Ordering::Relaxed)) {
            self.make(listed, &mut maker);
        }
        self.mixed.make_all(&self.looks[0]);
        // The races' own, which take as long to load without them.
        crate::race::ahead_of_races();
    }

    fn make(&self, listed: &Listed, maker: &mut Maker) -> Made {
        let make = || {
            let look = &self.looks[listed.look];
            let source = source(&listed.image, listed.clear);
            let mut made = maker.make(look, listed.look, source);
            if self.wide {
                maker.go_on(&mut made, listed.beside, look);
            }
            made
        };
        listed.made.get_or_init(make).clone()
    }

    /// The entry that shows `part` of [`WHOLE`] of `over`, which lies over `under`, in the menus'
    /// palette.
    fn mix(&self, over: u8, under: u8, part: u8) -> u8 {
        self.mixed.mix(&self.looks[0], (over, under), part)
    }

    /// `image` made sharp, its 0 bytes clear or a colour. One that is being made on another thread
    /// is waited for.
    pub(crate) fn get(&self, image: &Image, clear: bool) -> Made {
        let key = Key::of(image, clear);
        if let Some(&place) = self.places.get(&key) {
            let listed = &self.listed[place];
            let made = listed.made.get().cloned();
            return made.unwrap_or_else(|| self.make(listed, &mut Maker::default()));
        }
        let mut others = self.others.lock().unwrap_or_else(PoisonError::into_inner);
        let make = || Maker::default().make(&self.looks[0], 0, source(image, clear));
        others.entry(key).or_insert_with(make).clone()
    }
}

/// All of a pixel that is there.
const WHOLE: u8 = 8;

fn source(image: &Image, clear: bool) -> Source<'_> {
    Source {
        pixels: &image.pixels,
        width: image.width as usize,
        height: image.height as usize,
        clear,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Greys rising with the entry, and all else the menus' palette has.
    pub(super) fn greys() -> Palette {
        Palette(std::array::from_fn(|entry| [(entry / 4) as u8; 3]))
    }

    /// Letters of nothing in particular.
    pub(super) fn letter(
        width: usize,
        height: usize,
        there: impl Fn(usize, usize) -> bool,
    ) -> Image {
        let pixels = (0..width * height)
            .map(|at| if there(at % width, at / width) { 60 } else { 0 })
            .collect();
        Image::new(width as u32, height as u32, pixels)
    }

    /// A picture is the same whether a thread made it ahead, it was made as it showed, or the menus
    /// put it together themselves: were it not, a screen would look otherwise the second time.
    #[test]
    fn a_picture_is_the_same_whenever_it_is_made() {
        let slope = letter(20, 20, |x, y| x > y);
        let mut listed = MenuPictures::none(&greys());
        listed.add(&slope, true, 0);
        listed.add(&slope, true, 0);
        assert_eq!(listed.listed.len(), 1);
        listed.make_all();
        assert!(listed.listed[0].made.get().is_some());
        let ahead = listed.get(&slope, true);
        for pictures in [MenuPictures::none(&greys()), {
            let mut pictures = MenuPictures::none(&greys());
            pictures.add(&slope, true, 0);
            pictures
        }] {
            for _ in 0..2 {
                let made = pictures.get(&slope, true);
                assert_eq!((&made.pixels, &made.there), (&ahead.pixels, &ahead.there));
            }
        }
        assert_ne!(listed.get(&slope, false).pixels, ahead.pixels, "not clear");
    }
}
