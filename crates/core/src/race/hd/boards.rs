//! The HD race's boards in its picture: the status bar and the small board.

use deadrally_gamedata::RacePanel;
use deadrally_gamedata::image::Palette;

use super::super::buffer::{Buffer, HEIGHT as ORIGINAL_HEIGHT};
use super::super::hud::{Instruments, SMALL_ROWS, Shown};
use super::super::intro::HUD;
use super::moment::Piece;
use super::screens::Screen;
use super::status_bar::Moving;
use super::{HEIGHT, Hd, SCALE, TIMES, contract, side_car};

/// The status bar's columns.
pub(super) const BAR: usize = HUD * SCALE;

impl Buffer {
    /// The status bar just drawn, `left` columns of it in, for the HD race's next frame.
    pub(in crate::race) fn show_status_bar(&mut self, shown: Shown, left: i32) {
        if self.hd.is_some() {
            let mut original = self.top_part(left - HUD as i32, (HUD, ORIGINAL_HEIGHT));
            contract::mark(&mut original, &shown);
            if let Some(hd) = &mut self.hd {
                hd.status_bar(shown, original);
            }
        }
    }

    /// The same for the small board.
    pub(in crate::race) fn show_small_board(&mut self, shown: Instruments) {
        if self.hd.is_some() {
            let original = self.top_part(0, (HUD, SMALL_ROWS));
            if let Some(hd) = &mut self.hd {
                hd.small_board(shown, original);
            }
        }
    }
}

impl Hd {
    /// Takes the six pictures of the player's car on the status bar, the original's; `own` the
    /// player's picture of this car from the side, if there is one, which shows in their place.
    pub(in crate::race) fn set_status_bar_car(
        &mut self,
        pictures: &[u8],
        slot: usize,
        (car, own): (usize, Option<&[u8]>),
    ) {
        let own = own.and_then(|own| side_car::states(own, car, (pictures, slot), &self.helpers));
        self.original_boards.set_car(own.clone());
        self.status_bar.set_cars(pictures, own);
        self.small_board.set_slot(slot);
    }

    /// The boards of the race's next frame drawn, while the race loads: the first time takes as
    /// long as a few ticks.
    pub(in crate::race) fn draw_boards(&mut self) {
        for piece in &self.next.pieces {
            let Piece::StatusBar(shown, original) = piece else {
                continue;
            };
            if self.panel != RacePanel::New {
                self.original_boards.bar(original, self.panel, shown.car);
                let small = &original[..HUD * SMALL_ROWS];
                self.original_boards.small(small, self.panel);
                continue;
            }
            let moving = Moving::of(&shown.instruments);
            self.status_bar.draw(&mut self.letters, shown, moving);
            let letters = &mut self.letters;
            self.small_board.draw(letters, &shown.instruments, moving);
        }
    }

    /// Works the status bar's colours out ahead in `palette`, the one shown, while the race's
    /// picture shows as painted, or wavering beside the bar, with all of the bar in.
    pub(in crate::race) fn work_ahead(&mut self, palette: &Palette) {
        let shows = self.screen == Screen::Race && !self.world_shows();
        if self.moving && shows && self.left == HUD as i32 * TIMES {
            let (picture, other) = if self.as_painted {
                (&mut self.picture, &mut self.shown)
            } else {
                (&mut self.shown, &mut self.picture)
            };
            picture.layer.take_ahead(&mut other.layer);
            picture
                .layer
                .work_ahead(&picture.pixels, &palette.0, &self.changed);
            self.changed.clear();
        }
    }

    /// The race with this panel from now on, at once: wherever it stands, as with
    /// [`Hd::set_slick`].
    pub(in crate::race) fn set_panel(&mut self, panel: RacePanel) {
        if self.panel != panel {
            self.panel = panel;
            self.original_boards.forget();
            self.bar_stays = false;
            self.changed.clear();
            self.changed.push(0..HEIGHT);
            self.paint_again();
        }
    }

    /// The status bar for the race's next frame, showing what the original's does, whose pixels are
    /// `original`.
    pub(super) fn status_bar(&mut self, shown: Shown, original: Vec<u8>) {
        let piece = Piece::StatusBar(shown, original.into());
        self.next.pieces.push(piece);
    }

    /// The small board over the track for the race's next frame, showing what the original's
    /// does.
    pub(super) fn small_board(&mut self, shown: Instruments, original: Vec<u8>) {
        let piece = Piece::SmallBoard(shown, original.into());
        self.next.pieces.push(piece);
    }

    pub(super) fn show_small_board(
        &mut self,
        (shown, moving): (&Instruments, Moving),
        original: &[u8],
    ) {
        let board = match self.panel {
            RacePanel::New => self.small_board.draw(&mut self.letters, shown, moving),
            panel => self.original_boards.small(original, panel),
        };
        self.picture.paint_picture(board, (0, 0));
    }

    /// The status bar as far as it is in. All in, it stays from picture to picture, and only the
    /// rows that have changed are painted.
    pub(super) fn show_status_bar(&mut self, (shown, moving): (&Shown, Moving), original: &[u8]) {
        let (bar, changed) = match self.panel {
            RacePanel::New => self.status_bar.draw(&mut self.letters, shown, moving),
            panel => self.original_boards.bar(original, panel, shown.car),
        };
        if self.picture.left == BAR {
            for rows in &changed {
                let part = (bar, (0, rows.start), (BAR, rows.len()));
                self.picture.paint_part(part, (0, rows.start as i32));
            }
            if let Some(since) = &mut self.changed_since_wavering {
                since.extend(changed.iter().cloned());
            }
        } else {
            self.changed_since_wavering = None;
            let at = (self.left - BAR as i32, 0);
            self.picture.paint_picture(bar, at);
        }
        self.bar_stays = self.left == BAR as i32;
        self.changed.extend(changed);
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use deadrally_gamedata::car_pictures::{LAMP, SHADOW};
    use deadrally_gamedata::race::{Scene, SceneObject, SceneTexture, SceneTriangle};

    use super::super::super::marks::{Stain, Wheel};
    use super::super::super::scene::Setup;

    use super::super::tests::{bar, car, frame, shown, smooth_or_not};
    use super::super::{CAR, FRAMES, Sheet};
    use super::*;

    /// A sign of 24x16, clear all round, stuck on a wall at this place of the track.
    fn stick_a_sign(hd: &mut Hd, (x, y): (i32, i32)) {
        let picture = SceneTexture {
            width: 24,
            height: 16,
            offset: 0,
            position: (x << 8, y << 8),
            depth: 256,
            object: 0,
            triangle: 0,
        };
        let wall = SceneObject {
            points: vec![[0, 0, 256]],
            triangles: vec![SceneTriangle {
                corners: [0; 3],
                colour: 0,
            }],
            bounds: [0; 4],
            position: (x, y),
        };
        let scene = Scene {
            objects: vec![wall],
            textures: vec![picture],
            pixels: (0..24 * 16)
                .map(|at| {
                    let (x, y) = (at % 24, at / 24);
                    let inside = (1..23).contains(&x) && (1..15).contains(&y);
                    if inside { 200 + (x + y) as u8 % 3 } else { 0 }
                })
                .collect(),
        };
        let (stuck_on, which) = super::super::making::stuck_on(&scene.textures, &scene.pixels);
        (hd.stuck_on, hd.which_stuck_on) = (stuck_on, which);
        let still = Rc::make_mut(&mut hd.still);
        still.setup = Setup::new(&scene);
        still.scene = scene;
    }

    /// All in, the status bar is not painted again but where it has changed, nor its colours
    /// worked out again. What the player sees must be what painting everything gives: a car, a
    /// note, an effect or a wall left of the view's edge would stay on the bar, an old number under a new
    /// one, or the colours of a palette gone by.
    #[test]
    fn a_bar_that_stays_is_the_bar_painted_anew() {
        for panel in RacePanel::ALL {
            check_the_bar_that_stays(panel);
        }
    }

    fn check_the_bar_that_stays(panel: RacePanel) {
        let mut stays = smooth_or_not(384, true);
        stays.set_panel(panel);
        stick_a_sign(&mut stays, (36, 130));
        while stays.make_far() {}
        // The track has pixels of two entries, as a mine's edge.
        for y in 0..stays.ground.height() {
            for x in (0..stays.ground.width).step_by(5) {
                stays.ground.layer.put(x, y, [8, 90, 90]);
            }
        }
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
                    hd.note(b"$500".to_vec(), (4 * 38, 4 * 150), 100);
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
                    // And skid marks, a mine painted into the track, and the picture on the wall.
                    let wheel = Wheel {
                        number: 0,
                        at: [38.0 + f32::from(tick), 200.0],
                        step: [1.0, 0.2],
                    };
                    hd.mark(wheel, Stain::Skid, 0.4);
                    let mine = (36 + i32::from(tick), 215);
                    hd.paint_track(Sheet::Mine, &[8; 8 * 8], 0, mine);
                    hd.buildings(vec![0], true);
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
                let original = bar(&now);
                hd.status_bar(now, original);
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
                        painting: None,
                        film: None,
                        sides: None,
                    };
                    let mut rgba = vec![0; pixels.len() * 4];
                    frame.write_rgba(&mut rgba);
                    // Nothing of what one of them has kept is left for its next frame.
                    rgba
                })
            });
            anew.bar_stays = false;
            anew.picture.layer = crate::layer::Layer::split_at(1536, 800, BAR);
            // Nor is anything left of another panel.
            anew.set_panel(panel.next());
            anew.set_panel(panel);
            let [a, b] = &mut rgba;
            assert!(a == b, "{panel:?}, tick {tick}");
        }
        assert!(stays.bar_stays && stays.picture.layer.ahead(&palette.0).is_some());
    }
}
