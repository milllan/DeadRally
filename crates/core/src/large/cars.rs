//! The player's own cars in the menus, in the places of the original's: each is laid over the empty
//! box the original's stands in and listed as that one's sharp picture. So wherever a menu draws the
//! original's the player's shows, and no menu knows of it.

use deadrally_gamedata::assets::MenuAssets;
use deadrally_gamedata::car_pictures::{MENU_PICTURE, MENU_STEPS, MenuCars};
use deadrally_gamedata::image::Image;

use super::making::Maker;
use super::{Key, Made, MenuPictures, TIMES, source};
use crate::menu::palette::PLACE_RAMPS;

/// The row of the empty box, `CARBAS2`, that the cars' pictures begin at.
const BOX_TOP: usize = 16;
/// How far right and up the results show each standing car of the driver's box, in the original's
/// pixels.
const ON_RESULTS: [(usize, usize); 6] = [(3, 5), (3, 5), (2, 4), (3, 7), (3, 7), (3, 5)];
/// The results' boxes have their frame in the picture: the first column and row inside it, and how
/// much of it is at the right and at the bottom.
const FRAME: (usize, usize) = (2, 3);
const FRAME_AFTER: usize = 1;
/// Their grid is the same again every so many columns.
const GRID: usize = 8;
/// The first entry of the driver's colour in the shop, which has twice as many as on the results.
const COLOUR: u8 = 64;

/// A made picture and its width.
type Large = (Vec<u8>, usize);

impl MenuPictures {
    /// Lists the cars in `own` as made for the original's in `menu`; all others stay to be made.
    pub(super) fn show_own_cars(&mut self, menu: &MenuAssets, own: &MenuCars) {
        if own.is_empty() {
            return;
        }
        let (width, size) = (MENU_PICTURE.0, MENU_PICTURE.0 * MENU_PICTURE.1);
        let all = self.get(&menu.car_box, false).pixels;
        let empty = &all[BOX_TOP * TIMES * width..][..size];
        let results = &menu.results.cars;
        let place = self.empty_place(&results[0]);
        for (&car, pictures) in own {
            let (turning, standing) = pictures.split_at(MENU_STEPS * size);
            for (image, own) in menu.car_turning[car].iter().zip(turning.chunks(size)) {
                self.show(image, laid_over(empty, own));
            }
            self.show(&menu.side_cars[car], laid_over(empty, standing));
            let places = &results[car * PLACE_RAMPS.len()..];
            for (image, ramp) in places.iter().zip(PLACE_RAMPS) {
                let own = in_place(&place, standing, ON_RESULTS[car], ramp as u8);
                self.show(image, own);
            }
        }
    }

    /// `own` from now on where the original's `image` is drawn.
    fn show(&mut self, image: &Image, own: Vec<u8>) {
        let size = image.pixels.len() * TIMES * TIMES;
        assert_eq!(own.len(), size, "a picture of another size");
        let made = Made {
            sides: None,
            pixels: own.into(),
            there: None,
        };
        if let Some(&place) = self.places.get(&Key::of(image, false)) {
            self.listed[place].made.get_or_init(|| made);
        }
    }

    /// The results' box without its car, made sharp. The original has none: it is `first`, a picture
    /// of the first car, whose grid is free of it at the left, and the same all the way.
    fn empty_place(&self, first: &Image) -> Large {
        let (width, height) = (first.width as usize, first.height as usize);
        let mut empty = first.clone();
        for y in FRAME.1..height - FRAME_AFTER {
            for x in FRAME.0..width - FRAME_AFTER {
                let same = FRAME.0 + (x - FRAME.0) % GRID;
                empty.pixels[y * width + x] = first.pixels[y * width + same];
            }
        }
        let made = Maker::default().make(&self.looks[0], 0, source(&empty, false));
        (made.pixels.to_vec(), width * TIMES)
    }
}

/// `car` over the `empty` box, which shows where `car` is 0.
fn laid_over(empty: &[u8], car: &[u8]) -> Vec<u8> {
    let over = |(&empty, &car): (&u8, &u8)| if car == 0 { empty } else { car };
    empty.iter().zip(car).map(over).collect()
}

/// `car` inside the frame of a results' box, so far `right` and `up` of where it stands in its own
/// picture, in the place's colour, whose 16 entries from `ramp` on stand for the shop's 32.
fn in_place((empty, width): &Large, car: &[u8], (right, up): (usize, usize), ramp: u8) -> Vec<u8> {
    let mut place = empty.clone();
    let (left, top) = (FRAME.0 * TIMES, FRAME.1 * TIMES);
    let (end, bottom) = (
        width - FRAME_AFTER * TIMES,
        empty.len() / width - FRAME_AFTER * TIMES,
    );
    for y in top..bottom {
        let from = &car[(y + up * TIMES) * MENU_PICTURE.0..][..MENU_PICTURE.0];
        // The car's picture is narrower than the box.
        let into = &mut place[y * width..][..end];
        for (x, into) in into.iter_mut().enumerate().skip(left.max(right * TIMES)) {
            match from.get(x - right * TIMES) {
                None | Some(0) => {}
                Some(&entry @ COLOUR..=95) => *into = ramp + (entry - COLOUR) / 2,
                Some(&entry) => *into = entry,
            }
        }
    }
    place
}

const _: () = assert!(ON_RESULTS.len() == deadrally_gamedata::car_pictures::MENU_SHEETS.len());

#[cfg(test)]
mod tests {
    use super::super::tests::greys;
    use super::*;

    /// The own car is there wherever the original's picture is drawn, and only that one's.
    #[test]
    fn an_own_car_is_the_original_s_made_picture() {
        let [theirs, other] = [40, 50].map(|entry| Image::new(2, 1, vec![entry; 2]));
        let mut pictures = MenuPictures::none(&greys());
        pictures.add(&theirs, false, 0);
        pictures.add(&other, false, 0);
        pictures.show(&theirs, vec![7; 8]);
        pictures.make_all();
        assert_eq!(*pictures.get(&theirs, false).pixels, [7; 8]);
        assert_eq!(*pictures.get(&other, false).pixels, [50; 8]);
    }

    /// The results have no picture of their box alone. The car must not leave a trace of the
    /// original's round it, and the box's frame stays.
    #[test]
    fn the_results_box_is_emptied_of_the_original_s_car() {
        let (width, height) = (100, 52);
        let grid = |x: usize| if (x - FRAME.0) % GRID == 4 { 90 } else { 40 };
        let inside = |x, y| (2..99).contains(&x) && (3..51).contains(&y);
        let at = |x: usize, y: usize| match (x, y) {
            _ if !inside(x, y) => 200,
            (20..80, 10..40) => 120,
            _ => grid(x),
        };
        let pixels = (0..width * height).map(|k| at(k % width, k / width));
        let first = Image::new(width as u32, height as u32, pixels.collect());
        let (empty, across) = MenuPictures::none(&greys()).empty_place(&first);
        assert_eq!((across, empty.len()), (2 * width, 4 * width * height));
        let middle = &empty[50 * across..][..across];
        assert_eq!(middle[0], 200, "the frame");
        assert!(middle[8..190].iter().all(|&entry| entry < 100), "the car");
        assert_eq!(middle[40..56], middle[24..40], "the same grid all the way");
    }

    /// The results show the standing car a little to the right and further up than the driver's
    /// box, in 16 entries of the place's own, never over the frame, and with its greys as they are.
    #[test]
    fn a_car_on_the_results_is_in_its_place_s_colour() {
        let mut car = vec![0; MENU_PICTURE.0 * MENU_PICTURE.1];
        car[60 * MENU_PICTURE.0 + 100..][..3].copy_from_slice(&[64, 95, 9]);
        // At the left and the top, where the frame is.
        car[60 * MENU_PICTURE.0] = 9;
        car[10 * MENU_PICTURE.0 + 100] = 9;
        let empty = (vec![1; 200 * 104], 200);
        let place = in_place(&empty, &car, (3, 5), 224);
        let there: Vec<(usize, usize, u8)> = place
            .iter()
            .enumerate()
            .filter(|&(_, &entry)| entry != 1)
            .map(|(at, &entry)| (at % 200, at / 200, entry))
            .collect();
        assert_eq!(
            there,
            [(6, 50, 9), (106, 50, 224), (107, 50, 239), (108, 50, 9)]
        );
    }
}
