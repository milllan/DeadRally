//! The ghost of a practice race ([`super::super::ghost`]) in the HD picture: the player's car in
//! the ghost's colour, so much of it in the layer that the road shows through. It lies under the
//! cars and what stands on the track, and has no shadow, soot or lamps.

use super::super::cars::FRAMES;
use super::effects::edge;
use super::moment::{Between, Piece, Place};
use super::picture::{Picture, rows};
use super::{CAR, Hd, SCALE, Sheet};

/// How much of the road it hides, of 255.
const HIDES: f32 = 0.42 * 255.0;

impl Hd {
    /// Takes how the ghost shows each entry of the player's car, 0 for what does not show.
    pub(in crate::race) fn set_ghost(&mut self, shades: [u8; 256]) {
        self.ghost_shades = shades;
    }

    /// The ghost for the race's next frame at `place`, its place on the track and the way it faces,
    /// and how much of it shows; `sprites` the player's car's in the original.
    pub(in crate::race) fn ghost(&mut self, place: [f32; 3], shows: f32, sprites: &[u8]) {
        let place = Place::at(place);
        let last = self.last.ghost.unwrap_or(place);
        self.enlarge_turn(sprites, 0, (last.picture(), place.picture()));
        self.next.ghost = Some(place);
        self.next.pieces.push(Piece::Ghost(shows));
    }

    pub(super) fn show_ghost(&mut self, shows: f32, between: &Between) {
        let Some(place) = between.ghost else {
            return;
        };
        let picture = &*self.sheets[Sheet::Cars.index()][place.picture() % FRAMES];
        let (x, y) = self.in_picture(place.quarters());
        let half = (Sheet::Cars.size().0 * SCALE / 2) as i32;
        let hides = (HIDES * shows) as u8;
        self.picture
            .paint_ghost(picture, (x - half, y - half), (&self.ghost_shades, hides));
    }
}

impl Picture {
    /// The car's `picture` with its top left at `at`, in these shades of its entries, hiding so
    /// much of what is under it.
    fn paint_ghost(&mut self, picture: &[u8], at: (i32, i32), (shades, hides): (&[u8; 256], u8)) {
        let height = self.height();
        let across = (self.left, self.width);
        for (y, left, line) in rows((picture, CAR), at, across).take_while(|(y, ..)| *y < height) {
            let shade = |pixel: &u8| shades[usize::from(*pixel)];
            let Some(first) = line.iter().position(|pixel| shade(pixel) != 0) else {
                continue;
            };
            let end = line.iter().rposition(|pixel| shade(pixel) != 0);
            let end = end.unwrap_or(first) + 1;
            self.layer.change(y, left + first..left + end, |x, over| {
                for (over, pixel) in over.iter_mut().zip(&line[x - left..]) {
                    let shade = shade(pixel);
                    if shade != 0 {
                        *over = edge(*over, [shade, hides, hides]);
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::intro::HUD;
    use super::super::tests::{all_of, car, frame, smooth_or_not};
    use super::*;
    use deadrally_gamedata::car_pictures::SHADOW;

    const SHADES: [u8; 256] = {
        let mut shades = [0; 256];
        shades[20] = 30;
        shades
    };

    /// A race whose player stands at (200, 150) and whose ghost is at each of `ghosts`, a tick
    /// apart; all cars squares of 80 with a shadow beside them.
    fn race(ghosts: &[[f32; 3]]) -> Hd {
        let mut hd = smooth_or_not(384, true);
        all_of(&mut hd, 99);
        hd.set_ghost(SHADES);
        let pixel = |at: usize| match (at % CAR, at / CAR) {
            (40..120, 40..120) => 20,
            (120..130, 40..120) => SHADOW,
            _ => 0,
        };
        for &ghost in ghosts {
            hd.show(None);
            frame(&mut hd, car((200.0, 150.0), 0.0), |_| {});
            hd.set_cars(vec![(0..CAR * CAR).map(pixel).collect(); FRAMES]);
            hd.ghost(ghost, 1.0, &[]);
            // Under the car, as the race has it.
            let pieces = &mut hd.next.pieces;
            let ghost = pieces.pop().unwrap();
            pieces.insert(0, ghost);
        }
        hd
    }

    /// The first and the last column with the ghost, and how much it hides there.
    fn seen(hd: &Hd) -> Option<(usize, usize, u8)> {
        // The row of the player's middle.
        let y = 150 * SCALE - hd.camera.1 as usize;
        let there = (0..hd.width).filter(|&x| hd.picture.layer.pixel(x, y)[0] == 30);
        let there: Vec<usize> = there.collect();
        let hides = hd.picture.layer.pixel(*there.first()?, y)[2];
        Some((*there.first()?, *there.last()?, hides))
    }

    /// See-through and without a shadow, and moving evenly between the ticks as the cars do: one
    /// that steps would shake against the track.
    #[test]
    fn it_moves_between_the_ticks_and_hides_little() {
        let mut hd = race(&[[260.0, 150.0, 0.0], [264.0, 150.0, 0.0]]);
        let mut firsts = Vec::new();
        for part in [0.0, 0.25, 0.5, 0.75, 1.0] {
            hd.draw_between(part);
            let (first, last, hides) = seen(&hd).expect("the ghost");
            assert_eq!((last - first, hides), (79, HIDES as u8));
            firsts.push(first - firsts.first().unwrap_or(&0));
        }
        assert_eq!(firsts[1..], [4, 8, 12, 16]);
    }

    /// The player's car lies over it, and nothing of it comes near a status bar that stays in the
    /// picture from frame to frame: there it would stay for good.
    #[test]
    fn it_lies_under_the_car_and_beside_the_status_bar() {
        let mut hd = race(&[[205.0, 150.0, 0.0]; 2]);
        hd.draw_between(0.0);
        let (first, last, _) = seen(&hd).expect("a part of it");
        assert_eq!(last - first, 19, "beside the car");
        // At the view's left side, on the frame that paints the bar and on one it stays in.
        let bar = |hd: &Hd| {
            let places =
                (0..hd.picture.height()).flat_map(|y| (0..HUD * SCALE).map(move |x| (x, y)));
            let pixel = |(x, y): (usize, usize)| hd.picture.pixel((x as u16, y as u16));
            places.map(pixel).collect::<Vec<_>>()
        };
        let mut hd = race(&[[45.0, 150.0, 0.0]; 3]);
        let mut without = race(&[[300.0, 150.0, 0.0]; 3]);
        for _ in 0..2 {
            hd.draw_between(0.0);
            without.draw_between(0.0);
            assert!(bar(&hd) == bar(&without));
        }
        assert!(seen(&hd).is_some_and(|(first, ..)| first == HUD * SCALE));
    }
}
