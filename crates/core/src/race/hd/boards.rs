//! The HD race's boards in its picture: the status bar and the small board.

use deadrally_gamedata::image::Palette;

use super::super::hud::{Instruments, Shown};
use super::super::intro::HUD;
use super::moment::Piece;
use super::status_bar::Moving;
use super::{Hd, SCALE, TIMES};

/// The status bar's columns.
const BAR: usize = HUD * SCALE;

impl Hd {
    /// Takes the six pictures of the player's car on the status bar, the original's.
    pub(in crate::race) fn set_status_bar_car(&mut self, pictures: &[u8], slot: usize) {
        self.status_bar.set_cars(pictures);
        self.small_board.set_slot(slot);
    }

    /// The boards of the race's next frame drawn, while the race loads: the first time takes as
    /// long as a few ticks.
    pub(in crate::race) fn draw_boards(&mut self) {
        for piece in &self.next.pieces {
            if let Piece::StatusBar(shown) = piece {
                let moving = Moving::of(&shown.instruments);
                self.status_bar.draw(&mut self.letters, shown, moving);
                let letters = &mut self.letters;
                self.small_board.draw(letters, &shown.instruments, moving);
            }
        }
    }

    /// Works the status bar's colours out ahead in `palette`, the one shown, while the race's
    /// picture shows as painted with all of the bar in.
    pub(in crate::race) fn work_ahead(&mut self, palette: &Palette) {
        if self.moving && self.as_painted && self.left == HUD as i32 * TIMES {
            let picture = &mut self.picture;
            picture
                .layer
                .work_ahead(&picture.pixels, &palette.0, &self.changed);
            self.changed.clear();
        }
    }

    /// The status bar for the race's next frame, showing what the original's does.
    pub(in crate::race) fn status_bar(&mut self, shown: Shown) {
        self.next.pieces.push(Piece::StatusBar(shown));
    }

    /// The small board over the track for the race's next frame, showing what the original's
    /// does.
    pub(in crate::race) fn small_board(&mut self, shown: Instruments) {
        self.next.pieces.push(Piece::SmallBoard(shown));
    }

    /// The status bar as far as it is in. All in, it stays from picture to picture, and only the
    /// rows that have changed are painted.
    pub(super) fn show_status_bar(&mut self, shown: &Shown, moving: Moving) {
        let (bar, changed) = self.status_bar.draw(&mut self.letters, shown, moving);
        if self.picture.left == BAR {
            for rows in &changed {
                let part = (bar, (0, rows.start), (BAR, rows.len()));
                self.picture.paint_part(part, (0, rows.start as i32));
            }
        } else {
            let at = (self.left - BAR as i32, 0);
            self.picture.paint_picture(bar, at);
        }
        self.bar_stays = self.left == BAR as i32;
        self.changed.extend(changed);
    }
}

#[cfg(test)]
mod tests {
    use deadrally_gamedata::car_pictures::{LAMP, SHADOW};

    use super::super::tests::{car, frame, shown, smooth_or_not};
    use super::super::{CAR, FRAMES, Sheet};
    use super::*;

    /// All in, the status bar is not painted again but where it has changed, nor its colours
    /// worked out again. What the player sees must be what painting everything gives: a car, a
    /// note, an effect or a wall left of the view's edge would stay on the bar, an old number under a new
    /// one, or the colours of a palette gone by.
    #[test]
    fn a_bar_that_stays_is_the_bar_painted_anew() {
        let mut stays = smooth_or_not(384, true);
        let mut anew = stays.clone();
        let mut palette = Palette::BLACK;
        const STRIPES: [u8; 5] = [58, 59, 0, 8, 75];
        let half_lamp: Vec<u8> = (0..CAR * CAR)
            .map(|at| if at % CAR < 80 { LAMP } else { 20 })
            .collect();
        for tick in 0..12u8 {
            for (index, entry) in palette.0.iter_mut().enumerate() {
                // It fades for the first ticks.
                *entry = [index as u8 / 4, 63 - index as u8 / 4, tick.min(4)];
            }
            let mut rgba = [&mut stays, &mut anew].map(|hd| {
                hd.show(None);
                let left = if tick == 9 { 60 } else { 64 };
                frame(hd, car((200.0 + f32::from(tick), 150.0), 270.0), |hd| {
                    hd.next.view.left = left;
                    // Its first letters are under the bar.
                    hd.note(b"$500".to_vec(), (4 * 38, 4 * 150));
                    // So is a part of another car, scorched and braking.
                    hd.sheets[0].truncate(FRAMES);
                    hd.sheets[0].resize(2 * FRAMES, half_lamp.clone());
                    let mut beside = hd.next.cars[0];
                    (beside.x, beside.y) = (44.0, 100.0);
                    hd.next.cars.push(beside);
                    hd.next.pieces.push(Piece::Car(1, true, 3));
                    // And so is a part of each effect, power-up and person, of several colours.
                    for (row, sheet) in [
                        Sheet::Smoke,
                        Sheet::Fire,
                        Sheet::Blast,
                        Sheet::Sparks,
                        Sheet::Flashes(1),
                        Sheet::Flames(0),
                        Sheet::PowerUps,
                        Sheet::Pedestrians,
                        Sheet::Splats(1),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let side = sheet.size().0;
                        let at = (45 - side as i32 / 2, 60 + 14 * row as i32);
                        let stripes: Vec<u8> = (0..side * side)
                            .map(|at| {
                                if sheet.has_areas() {
                                    STRIPES[at % 5]
                                } else {
                                    8
                                }
                            })
                            .collect();
                        hd.on_track(sheet, &stripes, 0, at);
                    }
                    // The last ones in a third car's shadow.
                    hd.sheets[0].resize(3 * FRAMES, vec![SHADOW; CAR * CAR]);
                    (beside.x, beside.y) = (44.0, 165.0);
                    hd.next.cars.push(beside);
                    hd.next.pieces.push(Piece::Car(2, false, 0));
                });
                let mut now = shown();
                now.instruments.speed = 10 * usize::from(tick);
                now.instruments.damage = i32::from(tick) / 2;
                now.boards[2].medal = usize::from(tick) / 3;
                hd.next.pieces.pop();
                hd.status_bar(now);
                [0.0, 0.3, 0.8].map(|fraction| {
                    hd.draw_between(fraction);
                    hd.work_ahead(&palette);
                    let (width, height, pixels) = hd.shown();
                    let frame = crate::Frame {
                        width: width as u32,
                        height: height as u32,
                        pixels,
                        palette: &palette.0,
                        aspect: (4, 3),
                        layer: hd.layer(),
                    };
                    let mut rgba = vec![0; pixels.len() * 4];
                    frame.write_rgba(&mut rgba);
                    // Nothing of what one of them has kept is left for its next frame.
                    rgba
                })
            });
            anew.bar_stays = false;
            anew.picture.layer = crate::layer::Layer::split_at(1536, 800, BAR);
            let [a, b] = &mut rgba;
            assert!(a == b, "tick {tick}");
        }
        assert!(stays.bar_stays && stays.picture.layer.ahead(&palette.0).is_some());
    }
}
