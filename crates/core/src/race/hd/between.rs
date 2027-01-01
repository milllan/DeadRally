//! The HD picture painted for a moment: at a tick, or, with the movement between ticks on
//! (DeadRally's, [`Hd::draw_between`]), `fraction` of the way from the last tick to the next.
//! What moves is put between its places at the two ticks and rounded to the picture's pixels
//! only then, the camera and all it moves for the same moment, so nothing shakes against the
//! track. What comes, goes or changes its picture is the nearer tick's.
//!
//! The race draws each frame a tick before it shows it (`race/mod.rs`), as the original does, so
//! the next tick's is there while the last one's is on the screen: nothing is guessed ahead, and
//! the picture gets to each tick a tick sooner than without.

use std::rc::Rc;

use super::super::cars::FRAMES;
use super::super::marks::Stain;
use super::effect_pictures::Effect;
use super::letters::{Ink, SMALL};
use super::moment::{At, Between, Moment, Paint, Piece};
use super::picture::Picture;
use super::screens::Screen;
use super::slick::{Now, Slick};
use super::world::{area, whole_tiles};
use super::{Arm, CAR, HEIGHT, Hd, SCALE, Sheet, Still, TIMES, Waves, quarters};

impl Still {
    fn stain(&self, stain: Stain) -> &[u8; 256] {
        match stain {
            Stain::Skid => &self.skid,
            Stain::Blood => &self.blood,
        }
    }
}

impl Hd {
    /// What a tick has painted into the track, `what`, into a picture of it whose top left is at
    /// `corner` of the track.
    pub(super) fn put(
        (effects, still): (&[Vec<Effect>], &Still),
        what: &Paint,
        to: &mut Picture,
        corner: (i32, i32),
    ) {
        match what {
            Paint::Mark { step, stain, .. } => to.stain(step, corner, still.stain(*stain)),
            Paint::Picture { sheet, which, at } => {
                let at = (at.0 - corner.0, at.1 - corner.1);
                to.paint_effect(&effects[sheet.index()][*which], at);
            }
        }
    }

    /// What the next tick has painted into the track, into the track for good.
    pub(super) fn keep_painted(&mut self) {
        let still = Rc::clone(&self.still);
        self.wash_ground();
        let mut painted = std::mem::take(&mut self.painted);
        for what in painted.drain(..) {
            let area = area(&what);
            if let Some(tiles) = self.tiles() {
                tiles.touch(area);
            }
            if let Some(making) = &mut self.making {
                let from = |at: i32| usize::try_from(at).unwrap_or(0);
                let ((x, y), size) = whole_tiles(area);
                let part = ((from(x), from(y)), size);
                making.make_track(&mut self.ground, part, &self.helpers);
            }
            self.clean.keep(&self.ground, area);
            if let Paint::Mark { step, stain, .. } = &what {
                let table = still.stain(*stain);
                self.stain_ground(step.area(), |ground| ground.stain(step, (0, 0), table));
            } else {
                let pictures = (&*self.effects, &*still);
                Hd::put(pictures, &what, &mut self.ground, (0, 0));
                let size = [self.ground.width, self.ground.height()];
                let put = |to: &mut Picture, corner| Hd::put(pictures, &what, to, corner);
                self.clean.paint((area, size), put);
            }
        }
        // Its memory for the next tick's.
        self.painted = painted;
    }

    /// The tick's frame shown, the next to be drawn from here; wavering when `waves` pull it
    /// ([`Waves`]). With the movement between ticks on, it is painted when it is asked for.
    pub(in crate::race) fn show(&mut self, waves: Option<Waves>) {
        self.keep_painted();
        self.throw_up();
        self.last.clone_from(&self.next);
        self.ticks = self.ticks.wrapping_add(1);
        self.waves = waves;
        self.forget_births();
        self.moving = true;
        // Not what the intro or a box has shown until now.
        self.screen = Screen::Race;
        self.moves_again();
        if !self.smooth {
            self.show_between(0.0);
        }
    }

    /// The race's picture `fraction` of the way to the next tick, if the movement between them
    /// shows and the race does: the pause, the help and the race's ends stand as they are.
    pub(in crate::race) fn draw_between(&mut self, fraction: f64) {
        if self.smooth && self.moving {
            self.show_between(fraction);
        }
    }

    pub(super) fn show_between(&mut self, fraction: f64) {
        self.paint_between(fraction.clamp(0.0, 1.0));
        self.painted_at = fraction;
        self.show_painted();
    }

    /// The picture painted shown as the race does.
    pub(super) fn show_painted(&mut self) {
        self.paints();
        if self.screen != Screen::Race {
            // That was made in the place of the wavering picture.
            self.changed_since_wavering = None;
        }
        self.screen = Screen::Race;
        self.as_painted = true;
        if let Some(waves) = self
            .waves
            .take_if(|_| !self.three_d.as_ref().is_some_and(|own| own.shows()))
        {
            self.waver(&waves);
            self.waves = Some(waves);
        } else {
            self.changed_since_wavering = None;
        }
    }

    /// The race in the slick look from now on when `on`, or in the usual one, at once: also where
    /// it stands tilted, under the pause's box or behind the help.
    pub(in crate::race) fn set_slick(&mut self, on: bool) {
        if self.slick != on {
            self.slick = on;
            if !on {
                self.picture.layer.forget_under();
                self.shown.layer.forget_under();
            }
            self.paint_again();
        }
    }

    /// The picture painted anew as something else shows on it, and shown as it was.
    pub(super) fn paint_again(&mut self) {
        self.paint_between(self.painted_at);
        self.show_as(self.screen);
    }

    /// The frame the race drew last shown, for the screens made of it: the race stands.
    pub(in crate::race) fn stop(&mut self) {
        self.show_between(1.0);
        self.moving = false;
    }

    pub(super) fn paint_between(&mut self, fraction: f64) {
        let last = std::mem::take(&mut self.last);
        let next = std::mem::take(&mut self.next);
        self.paint_moment(&Between::new(&last, &next, fraction), fraction);
        (self.last, self.next) = (last, next);
    }

    pub(super) fn paint_moment(&mut self, between: &Between, fraction: f64) {
        let Moment { view, pieces, .. } = between.shown;
        let Some(player) = between.cars.get(view.player) else {
            // Nothing drawn yet.
            return;
        };
        self.paints();
        self.stands = false;
        let (lead, left) = between.view();
        let off = self.shake.off(self.ticks, fraction);
        self.look(player.quarters(), (lead, off), left);
        let look = self.slick.then(|| Rc::clone(&self.slick_look));
        // The last tick's pieces show in the first half of the way to the next.
        let now = if fraction < 0.5 {
            Now {
                tick: self.ticks,
                since: fraction as f32,
                part: fraction as f32,
            }
        } else {
            Now {
                tick: self.ticks.wrapping_add(1),
                since: fraction as f32 - 1.0,
                part: fraction as f32,
            }
        };
        let in_3d = self.world_can_show();
        self.change_to_world(in_3d);
        if in_3d {
            self.paint_world(between, fraction);
            return;
        }
        self.light_up(between, now);
        self.picture.layer.begin();
        self.track();
        let still = Rc::clone(&self.still);
        let corner = (self.camera.0 - self.left, self.camera.1);
        for what in self.painted.iter().filter(|what| what.when() <= fraction) {
            Hd::put((&self.effects, &still), what, &mut self.picture, corner);
        }
        let has_air = self.has_air();
        let mut dry = has_air;
        for piece in pieces {
            let look = look.as_deref();
            if has_air {
                if dry && piece.is_over_the_view() {
                    self.let_it_rain(between, now);
                    dry = false;
                }
                self.paint_as_piece(piece);
            }
            if !look.is_some_and(|look| self.slick_piece(look, piece, between, now)) {
                self.piece(piece, between, &still, look);
            }
        }
        if dry {
            self.let_it_rain(between, now);
        }
    }

    pub(super) fn piece(
        &mut self,
        piece: &Piece,
        between: &Between,
        still: &Still,
        look: Option<&Slick>,
    ) {
        match piece {
            Piece::Picture { sheet, which, at } => {
                let place = self.top_left(*sheet, *at, between);
                self.sprite(*sheet, *which, place);
            }
            Piece::Car(slot, braking, damage) => {
                let which = slot * FRAMES + between.cars[*slot].picture();
                let place = self.top_left(Sheet::Cars, At::Car(*slot, Arm::MIDDLE), between);
                self.sprite(Sheet::Cars, which, place);
                let picture = &*self.sheets[Sheet::Cars.index()][which];
                let soot = (&self.soot, *damage, slot % 2 == 1);
                self.picture.scorch((picture, which), place, soot);
                if *braking {
                    self.picture.light_lamps((picture, CAR), place);
                }
            }
            // In the dark the weather has a light of its own.
            Piece::Light(..) if !self.is_day() => {}
            Piece::Light(slot, far) => {
                let car = &between.cars[*slot];
                let far = far.map(|arm| arm.end(car.angle));
                self.light(self.in_picture(car.quarters()), far, &still.lit);
            }
            Piece::Shadows => self.shadows_on_track(still),
            Piece::Scene(order, pictures) => {
                self.scene(still, order, (*pictures, look.map(|look| &look.lights)));
            }
            Piece::Note(text, at, _) => {
                // It is read, so it stands still on a view that is jolted.
                let (x, y) = self.in_picture(*at);
                let at = (x + self.jolted.0, y + self.jolted.1);
                let picture = &mut self.picture;
                self.letters.write(picture, text, at, SMALL, Ink::WHITE);
            }
            Piece::Ghost(shows) => self.show_ghost(*shows, between),
            Piece::Told(told) => self.show_told(told, &between.shown.pieces),
            Piece::Map(looks) => self.show_map(looks, between),
            Piece::StatusBar(shown, original) => {
                let moving = between.moving(&shown.instruments);
                self.show_status_bar((shown, moving), original);
            }
            Piece::SmallBoard(shown, original) => {
                let moving = between.moving(shown);
                self.show_small_board((shown, moving), original);
            }
            Piece::Extra(_) | Piece::Mine(..) => {}
        }
    }

    /// Where a picture of `sheet` that is `at` goes: its top left in the picture.
    pub(super) fn top_left(&self, sheet: Sheet, at: At, between: &Between) -> (i32, i32) {
        match at {
            At::Track(at) => self.in_picture(at),
            At::Car(slot, arm) => {
                let car = &between.cars[slot];
                let (x, y) = self.in_picture(car.quarters());
                let off = arm.end(car.angle);
                let half = (sheet.size().0 * SCALE / 2) as i32;
                (x + quarters(off.0) - half, y + quarters(off.1) - half)
            }
            At::Beside(slot, (x, y)) => {
                let (dx, dy) = between.moved(slot);
                self.in_picture((x + dx, y + dy))
            }
            At::Corner(slide) => {
                let width = (sheet.size().0 * SCALE) as i32;
                let slide = between.slide(sheet, slide);
                (self.width as i32 - width + slide, 0)
            }
        }
    }

    /// The camera over a car at `car`, in quarters of the original's pixels, with this lead
    /// ahead of it and so far `off` its place, but never past the track, for a view from the picture's column `left`: as the original's
    /// (`recalculateCircuitImageOffset` 0x40D560), but nothing is rounded before the end.
    fn look(&mut self, car: (i32, i32), (lead, off): ([f64; 2], [f64; 2]), left: i32) {
        self.left = left;
        let (x, y) = self.corner(car, lead, left);
        let (width, height) = (self.ground.width as i32, self.ground.height() as i32);
        let moved = |at: i32, off: f64, shown: i32, size: i32| {
            let off = (off * f64::from(TIMES)).round() as i32;
            (at + off).clamp(0, (size - shown).max(0))
        };
        self.camera = (
            moved(x, off[0], self.width as i32 - left, width),
            moved(y, off[1], HEIGHT as i32, height),
        );
        self.jolted = (self.camera.0 - x, self.camera.1 - y);
    }

    /// Where that view's corner is on the track.
    pub(super) fn corner(&self, car: (i32, i32), lead: [f64; 2], left: i32) -> (i32, i32) {
        let across = self.width as i32 - left;
        let down = HEIGHT as i32;
        let size = (self.ground.width as i32, self.ground.height() as i32);
        let corner = |car: i32, lead: f64, shown: i32, size: i32| {
            (car - (shown >> 1) + quarters(lead)).clamp(0, (size - shown).max(0))
        };
        (
            corner(car.0, lead[0], across, size.0),
            corner(car.1, lead[1], down, size.1),
        )
    }
}

#[cfg(test)]
mod tests {
    use deadrally_gamedata::car_pictures::LAMP;
    use deadrally_gamedata::image::Palette;

    use super::super::super::intro::HUD;
    use super::super::super::marks::Wheel;
    use super::super::tests::{all_of, car, find, frame, places, smooth_or_not};
    use super::*;

    /// A wheel's skid mark at `at`, `long` of the original's pixels to the right.
    fn skid(hd: &mut Hd, at: [f32; 2], long: f32, when: f64) {
        let wheel = Wheel {
            number: 0,
            at,
            step: [long, 0.0],
        };
        hd.mark(wheel, Stain::Skid, when);
    }

    /// A race of a few ticks, everything in it moving or coming and going, on two pictures:
    /// one that shows the ticks, and one that shows the movement between them too.
    fn race(mut each: impl FnMut(usize, &mut Hd, &mut Hd)) {
        let (mut ticks, mut smooth) = (smooth_or_not(384, false), smooth_or_not(384, true));
        for tick in 0..12u8 {
            let step = f32::from(tick);
            for hd in [&mut ticks, &mut smooth] {
                if tick > 0 {
                    hd.show(None);
                }
                skid(hd, [190.0 + step, 160.0], 0.5, 0.4);
                skid(hd, [190.5 + step, 160.0], 0.5, 1.0);
                let car = car(
                    (200.3 + 3.1 * step, 150.6 + 1.7 * step),
                    (350.0 + 2.5 * step) % 360.0,
                );
                frame(hd, car, |hd| {
                    let arm = Arm {
                        degrees: 180.0,
                        across: -20.0,
                        down: -17.0,
                    };
                    hd.headlight(
                        0,
                        [
                            arm,
                            Arm {
                                degrees: 190.0,
                                ..arm
                            },
                        ],
                    );
                    hd.picture(Sheet::Fire, &[8; 256], 0, At::Car(0, arm));
                    if tick % 3 == 1 {
                        hd.on_track(Sheet::Smoke, &[7; 64], 0, (210, 140));
                    }
                    let slide = At::Corner(i32::from(20 - tick));
                    hd.picture(Sheet::Lights, &[11; 80 * 60], 0, slide);
                });
            }
            each(usize::from(tick), &mut ticks, &mut smooth);
        }
    }

    /// The picture at a tick is the one without the movement, to the bit, however the ones
    /// before it were asked for; and the way to the next tick ends on that tick's. Anything else
    /// would jump once a tick, or show a race the player does not have.
    #[test]
    fn the_movement_starts_and_ends_on_the_ticks_own_pictures() {
        let mut ended: Option<Vec<u8>> = None;
        race(|tick, ticks, smooth| {
            if tick == 0 {
                return;
            }
            let shown = ticks.shown().2;
            if let Some(ended) = &ended {
                assert!(ended == shown, "the way to tick {tick}");
            }
            // Backwards too: a picture must not depend on the one before it.
            for fraction in [0.7, 0.3, 0.999, 0.0] {
                smooth.draw_between(fraction);
            }
            assert!(smooth.shown().2 == shown, "tick {tick}");
            smooth.draw_between(0.5);
            assert!(smooth.shown().2 != shown, "tick {tick}");
            smooth.draw_between(1.0);
            ended = Some(smooth.shown().2.to_vec());
        });
    }

    /// The brake lights are the nearer tick's, as all that comes and goes, and go out with it.
    #[test]
    fn the_brake_lights_are_the_nearer_tick_s() {
        let mut hd = smooth_or_not(320, true);
        all_of(&mut hd, 1);
        for braking in [false, true, false] {
            let mut lamp = vec![0; CAR * CAR];
            lamp[80 * CAR + 80] = LAMP;
            frame(&mut hd, car((200.0, 150.0), 0.0), |_| {});
            hd.set_cars(vec![lamp; FRAMES]);
            hd.next.pieces[0] = Piece::Car(0, braking, 0);
            for (fraction, lit) in [(0.4, !braking), (0.6, braking)] {
                hd.draw_between(fraction);
                let lights = hd.picture.layer.lit();
                let shine = |at: usize| at % hd.width >= HUD * SCALE && lights[at] > 0;
                let shines = (0..lights.len()).any(shine);
                assert_eq!(shines, lit && hd.moving, "{fraction}");
            }
            hd.show(None);
        }
    }

    /// Without the movement, asking for it changes nothing.
    #[test]
    fn a_race_without_the_movement_shows_the_ticks() {
        race(|_, ticks, _| {
            let shown = ticks.shown().2.to_vec();
            ticks.draw_between(0.6);
            assert!(ticks.shown().2 == shown);
        });
    }

    /// The marks come as the wheels get there: all at once, they would run ahead of the car's
    /// front wheels and pull back under them at each tick.
    #[test]
    fn a_skid_mark_grows_with_the_tick() {
        let mut hd = smooth_or_not(320, true);
        all_of(&mut hd, 1);
        for x in [190.0, 200.0] {
            frame(&mut hd, car((x, 150.0), 0.0), |_| {});
            hd.show(None);
            for (at, when) in [(0.0, 0.25), (4.0, 0.5), (8.0, 1.0)] {
                skid(&mut hd, [x + at, 170.0], 1.0, when);
            }
        }
        frame(&mut hd, car((210.0, 150.0), 0.0), |_| {});
        let marked = |hd: &mut Hd, fraction| {
            hd.draw_between(fraction);
            places(hd, 5).count()
        };
        let marks = [0.0, 0.3, 0.6, 0.99, 1.0].map(|fraction| marked(&mut hd, fraction));
        // Some from the tick before.
        assert!(marks[0] > 0, "{marks:?}");
        assert!(marks[0] < marks[1] && marks[1] < marks[2], "{marks:?}");
        assert!(marks[2] == marks[3] && marks[3] < marks[4], "{marks:?}");
    }

    /// The pause, the help and the race's ends stand on the frame they came over: a race still
    /// moving behind the box would twitch between two ticks for as long as the game is paused.
    #[test]
    fn nothing_moves_once_the_race_stands() {
        let mut hd = smooth_or_not(320, true);
        all_of(&mut hd, 1);
        // A stone, which tells where the view is.
        hd.ground.pixels[140 * SCALE * 1600 + 220 * SCALE] = 2;
        for x in [190.0, 200.0] {
            hd.show(None);
            frame(&mut hd, car((x, 150.0), 0.0), |_| {});
        }
        hd.stop();
        let stands = hd.shown().2.to_vec();
        assert_eq!((find(&hd, 9), find(&hd, 2)), ((768, 400), (848, 360)));
        for fraction in [0.0, 0.5] {
            hd.draw_between(fraction);
            assert!(hd.shown().2 == stands);
        }
        // The help opens over the last tick, before the next is drawn.
        hd.show(None);
        hd.draw_between(0.4);
        hd.open_help();
        hd.draw_between(0.4);
        assert!(hd.shown().2 == stands);
        hd.show_page(&[5; 320 * 200], &Palette::BLACK);
        hd.draw_between(0.4);
        let page = hd.shown().2;
        assert!(page.iter().all(|&pixel| pixel == 5), "the page stays");
    }
}
