//! The hour and the weather of an HD race ([`crate::Game::set_hd_picture`]): night, rain and storm.
//! The race's layers put down what a tick shows as ever ([`super::moment`]), and the picture is
//! painted from it as by day; here it gets the air it is seen in, the lights that are on in it
//! ([`lamps`]) and the rain ([`rain`]), which are laid on as it is turned into colours
//! ([`crate::layer::Air`]). So it can come and go between any two frames, and the race, its sound
//! and its `rand()` know nothing of it.

mod ground;
mod lamps;
mod lightning;
mod rain;
mod spray;
mod wash;

use std::rc::Rc;
use std::sync::Arc;

use deadrally_gamedata::Sky;

use self::ground::Ground;
pub(super) use self::ground::Squares;
use self::lamps::Lamps;
use self::rain::View;
use self::spray::Spray;
use self::wash::Wash;
use super::moment::{At, Between, Piece};
use super::picture::Picture;
use super::slick::{Extra, Now, on, way};
use super::{HEIGHT, Hd, SCALE, Sheet, TIMES};
use crate::layer::{Air, CELL, DAY, GROUND, OBJECT, smooth};
use crate::race::smart::Beside;
use crate::race::water::Water;
use crate::world::{self, Water3d};

/// How much of their day's colours show by night of what a driver has to see: the cars, the
/// pick-ups and the people ([`crate::layer::GROUND`] and more).
const CARS: u8 = 176;
const PICK_UPS: u8 = 200;
const PEOPLE: u8 = 178;

/// So much of every light and of the spray is not seen, in 64ths of a day's: the last of it would
/// take as long as the rest, so it ends a little sooner.
const UNSEEN: u8 = 6;

/// The weather of a race, and what it is painted with.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Weather {
    pub(super) sky: Sky,
    /// Its clock, in ticks: it stands in a pause.
    tick: u32,
    squares: Rc<Squares>,
    ground: Option<Rc<Ground>>,
    /// The track's road, and the water on it when the race drives by that: the road is wet then
    /// under every sky.
    road: Vec<Beside>,
    water: Option<Rc<Water>>,
    /// The water that shows, as a view in 3D is given it.
    water_3d: Option<Arc<Water3d>>,
    spray: Spray,
    wash: Wash,
}

impl Weather {
    pub(super) fn new(squares: Squares, road: Vec<Beside>, water: Option<Rc<Water>>) -> Weather {
        Weather {
            sky: Sky::Day,
            tick: 0,
            squares: Rc::new(squares),
            ground: None,
            road,
            water,
            water_3d: None,
            spray: Spray::default(),
            wash: Wash::default(),
        }
    }

    fn ground(&mut self) -> Rc<Ground> {
        let (squares, road, water) = (&self.squares, &self.road, &self.water);
        let new = || Rc::new(Ground::new(squares, road, water.clone()));
        Rc::clone(self.ground.get_or_insert_with(new))
    }
}

/// What the race hears of its weather.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::race) struct Heard {
    /// How hard it rains, 0 for not at all, 1, or more in a storm.
    pub(in crate::race) rain: f32,
    /// How near the lightning was whose thunder begins now, 0 to 1.
    pub(in crate::race) thunder: Option<f32>,
}

/// The air of `sky` over a road that is `wet` or not and so bright by day, and how much brighter its lamps are for it.
/// `flash` is how bright the sky is by lightning.
fn air((sky, wet): (Sky, bool), usual: f32, flash: f32) -> Air {
    // The darkest tracks are as good as night by day: they lose less.
    let night = (13.0 / usual).clamp(0.33, 0.78);
    let (light, haze, grey, keeps, sheen, drops) = match sky {
        // Dry, there is none by day; on a wet road the puddles have the sky's light still.
        Sky::Day => (
            [1.0; 3],
            [0.0; 3],
            0.0,
            0.0,
            [112.0, 124.0, 138.0],
            [150.0, 160.0, 172.0],
        ),
        Sky::Night => (
            [0.74, 0.98, 1.5].map(|part| part * night),
            [3.0, 6.0, 13.0],
            0.42,
            0.62,
            [30.0, 40.0, 60.0],
            [74.0, 88.0, 112.0],
        ),
        Sky::Rain => (
            [0.82, 0.88, 0.95],
            [24.0, 28.0, 33.0],
            0.4,
            0.55,
            [120.0, 134.0, 150.0],
            [170.0, 182.0, 196.0],
        ),
        Sky::Storm => (
            [0.7, 0.9, 1.32].map(|part| part * night),
            [5.0, 8.0, 14.0],
            0.5,
            0.55,
            [34.0, 45.0, 66.0],
            [84.0, 98.0, 122.0],
        ),
    };
    let to = |from: f32, to: f32| from + (to - from) * flash;
    // A flash shows the darkest track too.
    let shows = (40.0 / usual).clamp(1.0, 2.2);
    let light: [f32; 3] = std::array::from_fn(|k| to(light[k], [1.05, 1.15, 1.36][k] * shows));
    let haze: [f32; 3] = std::array::from_fn(|k| to(haze[k], [26.0, 31.0, 44.0][k]));
    let byte = |part: f32| part.clamp(0.0, 255.0) as u8;
    Air {
        light: light.map(|part| (part * 256.0) as u16),
        grey: (grey * 256.0) as u16,
        keeps: (keeps * 256.0) as u16,
        haze: haze.map(|part| part as u8),
        wet,
        sheen: std::array::from_fn(|k| byte(to(sheen[k], [205.0, 214.0, 235.0][k]))),
        drops: std::array::from_fn(|k| byte(to(drops[k], [225.0, 232.0, 245.0][k]))),
    }
}

impl Hd {
    /// The race has this sky from now on, at once, whatever shows of it.
    pub(in crate::race) fn set_sky(&mut self, sky: Sky) {
        if self.weather.sky == sky {
            return;
        }
        let was_wet = self.road_is_wet();
        self.weather.sky = sky;
        if !(was_wet && self.road_is_wet()) {
            // The marks that are left dry on the road.
            self.weather.wash = Wash::default();
            self.weather.spray = Spray::default();
        }
        if !self.has_air() {
            self.picture.layer.forget_sky();
            self.shown.layer.forget_sky();
        }
        // The status bar is told apart from what is dark as it is painted.
        self.bar_stays = false;
        self.paint_again();
    }

    /// The weather `fraction` of the way to the next tick, for a view in 3D.
    pub(super) fn weather_3d(&mut self, fraction: f64) -> world::Weather {
        let wet = self.road_is_wet();
        let weather = &mut self.weather;
        let water = wet.then(|| {
            let ground = weather.ground();
            let new = || {
                Arc::new(Water3d {
                    size: [ground.across, ground.down],
                    deep: ground.water.deep.clone(),
                })
            };
            Arc::clone(weather.water_3d.get_or_insert_with(new))
        });
        let flash = if weather.sky == Sky::Storm {
            lightning::bright(weather.tick, fraction as f32)
        } else {
            0.0
        };
        world::Weather {
            sky: weather.sky,
            ticks: f64::from(weather.tick) + fraction,
            flash,
            water,
        }
    }

    /// Whether the road is wet to look at: in the rain, and in a race that drives so under any sky.
    pub(super) fn road_is_wet(&self) -> bool {
        self.weather.sky.is_wet() || self.weather.water.is_some()
    }

    pub(in crate::race) fn sky(&self) -> Sky {
        self.weather.sky
    }

    /// A tick of the weather's clock.
    pub(in crate::race) fn weather_goes_on(&mut self) {
        self.weather.tick = self.weather.tick.wrapping_add(1);
    }

    /// The race stands, and its weather goes on over it: painted anew if that shows.
    pub(in crate::race) fn weather_over_it(&mut self) {
        if self.weather.sky.is_wet() {
            self.paint_between(self.painted_at);
        }
    }

    pub(in crate::race) fn weather_heard(&self) -> Heard {
        let Weather { sky, tick, .. } = self.weather;
        Heard {
            rain: match sky {
                Sky::Rain => 1.0,
                Sky::Storm => 1.5,
                _ => 0.0,
            },
            thunder: (sky == Sky::Storm)
                .then(|| lightning::thunder(tick))
                .flatten(),
        }
    }

    /// `stain` leaves a tire's mark in this area of the track, which the rain washes out.
    pub(super) fn stain_ground(
        &mut self,
        area: ((i32, i32), (usize, usize)),
        stain: impl FnOnce(&mut Picture),
    ) {
        if self.road_is_wet() {
            let Weather { wash, tick, .. } = &mut self.weather;
            wash.stain(&mut self.ground, area, *tick, stain);
        } else {
            stain(&mut self.ground);
        }
    }

    /// The rain of this tick on the marks.
    pub(super) fn wash_ground(&mut self) {
        let Weather { wash, tick, .. } = &mut self.weather;
        let mut tiles = self.three_d.as_mut().and_then(|own| own.tiles());
        let width = self.ground.width;
        wash.wash(&mut self.ground, *tick, |at| {
            if let Some(tiles) = &mut tiles {
                tiles.touch((((at % width) as i32, (at / width) as i32), (1, 1)));
            }
        });
    }

    pub(super) fn is_day(&self) -> bool {
        self.weather.sky == Sky::Day
    }

    /// Whether the picture has an air of its own, as under every sky but a dry day's.
    pub(super) fn has_air(&self) -> bool {
        !self.is_day() || self.road_is_wet()
    }

    /// How `piece` of the picture shows in the dark.
    pub(super) fn paint_as_piece(&mut self, piece: &Piece) {
        let takes = match piece {
            Piece::Car(..) | Piece::Ghost(_) => CARS,
            Piece::Picture {
                at: At::Corner(_), ..
            }
            | Piece::Note(..)
            | Piece::Told(_)
            | Piece::Map(_)
            | Piece::StatusBar(..)
            | Piece::SmallBoard(..) => DAY,
            Piece::Picture { sheet, .. } => match sheet {
                Sheet::PowerUps => PICK_UPS,
                Sheet::Pedestrians => PEOPLE,
                Sheet::Splats(_) => GROUND,
                _ => OBJECT,
            },
            _ => OBJECT,
        };
        self.picture.layer.paint_as(takes);
    }

    /// The air and all the lights on the picture that is painted next, for this moment.
    pub(super) fn light_up(&mut self, between: &Between, now: Now) {
        let sky = self.weather.sky;
        if !self.has_air() {
            return;
        }
        let wet = self.road_is_wet();
        let ground = self.weather.ground();
        let flash = if sky == Sky::Storm {
            lightning::bright(self.weather.tick, now.part)
        } else {
            0.0
        };
        self.picture
            .layer
            .set_air(air((sky, wet), ground.usual, flash), self.left as usize);
        // The track's place at the picture's first pixel, and the first corner there.
        let corner = (self.camera.0 - self.left, self.camera.1);
        let cell = CELL as i32;
        let first = (corner.0.div_euclid(cell), corner.1.div_euclid(cell));
        let off = (corner.0.rem_euclid(cell), corner.1.rem_euclid(cell));
        let lights = self.picture.layer.lights_mut();
        lights.off = (off.0 as usize, off.1 as usize);
        lights.across = (self.width + lights.off.0).div_ceil(CELL) + 2;
        let down = (HEIGHT + lights.off.1).div_ceil(CELL) + 1;
        lights.cells.clear();
        lights.water.clear();
        // By day in the rain a lamp shows little.
        let (night, painted) = if sky.is_night() {
            (1.0, 46)
        } else if sky.is_wet() {
            (0.34, 14)
        } else {
            (0.0, 0)
        };
        lights.lamps.clear();
        lights.unseen = UNSEEN;
        lights.cells.resize(down * lights.across, [0; 4]);
        if wet {
            lights.water.resize(lights.cells.len(), [0; 2]);
        }
        for row in 0..down {
            // What of it is on the track, and the squares there.
            let Some((columns, squares)) = ground.squares(first, row, lights.across) else {
                continue;
            };
            let row = row * lights.across;
            let places = row + columns.start..row + columns.end;
            let cells = lights.cells[places.clone()].iter_mut();
            for (cell, &lamp) in cells.zip(&ground.lamps[squares.clone()]) {
                let lamp = (u16::from(lamp).wrapping_mul(painted) >> 8) as u8;
                *cell = [lamp, lamp, lamp, 0];
            }
            if wet {
                let water = lights.water[places].iter_mut();
                for (water, &deep) in water.zip(&ground.water.deep[squares]) {
                    *water = [deep, 0];
                }
            }
        }
        // On a dark road a lamp of the same strength shows less.
        let more = night * (42.0 / ground.usual).clamp(1.0, 2.0);
        let mut lights = std::mem::take(self.picture.layer.lights_mut());
        let mut lamps = Lamps {
            lights: &mut lights,
            first,
            ground: &ground,
        };
        if sky != Sky::Day {
            self.lamps_on(&mut lamps, between, more, now);
        }
        if wet {
            self.show_spray(&mut lamps, between, now);
        }
        for [_, spray] in &mut lights.water {
            *spray = spray.saturating_sub(UNSEEN);
        }
        *self.picture.layer.lights_mut() = lights;
    }

    /// Every light of the moment.
    fn lamps_on(&self, lamps: &mut Lamps, between: &Between, more: f32, now: Now) {
        let times = |light: [f32; 3], by: f32| light.map(|part| part * by * more);
        let pulse = {
            let at = (self.weather.tick % 72) as f32 / 72.0;
            smooth(0.0, 0.5, at) * smooth(1.0, 0.5, at)
        };
        // A wreck's lamps are out.
        let is_lit = |car: usize| {
            let mut pieces = between.shown.pieces.iter();
            pieces.any(|piece| matches!(piece, Piece::Light(slot, _) if *slot == car))
        };
        for piece in &between.shown.pieces {
            match piece {
                Piece::Light(slot, far) if far[0].degrees > 180.0 && far[1].degrees < 180.0 => {
                    let ahead = way(between.cars[*slot].angle + 180.0);
                    let at = on(self.middle_of_car(*slot, between), ahead, 46.0);
                    let own = *slot == between.shown.view.player;
                    let far = if own { 560.0 } else { 460.0 };
                    lamps.beam(at, ahead, far, times([1.75, 1.6, 1.34], 1.0));
                    // What of it comes back from the road shows the car.
                    lamps.round(at, 120.0, times([0.3, 0.29, 0.27], 1.0));
                }
                Piece::Car(slot, braking, _) if is_lit(*slot) => {
                    let back = way(between.cars[*slot].angle);
                    let middle = self.middle_of_car(*slot, between);
                    let at = on(middle, back, 58.0);
                    if !braking {
                        lamps.round(at, 46.0, times([0.7, 0.07, 0.05], 1.0));
                        continue;
                    }
                    lamps.round(at, 96.0, times([1.9, 0.2, 0.12], 1.0));
                    if self.road_is_wet() {
                        // A wet road has a streak of it.
                        for (far, much) in [(100.0, 0.55), (142.0, 0.4), (184.0, 0.25)] {
                            let at = on(middle, back, far);
                            lamps.round(at, 54.0, times([1.9, 0.16, 0.1], much));
                        }
                    }
                }
                Piece::Picture { sheet, at, .. } => {
                    let (x, y) = self.top_left(*sheet, *at, between);
                    let half = (sheet.size().0 * SCALE / 2) as f32;
                    let at = (x as f32 + half, y as f32 + half);
                    let flicker = 0.85 + 0.15 * pulse;
                    match sheet {
                        Sheet::Fire => {
                            lamps.round(at, 330.0, times([1.5, 0.78, 0.26], flicker));
                        }
                        Sheet::Flames(_) => lamps.round(at, 190.0, times([1.2, 0.66, 0.25], 1.0)),
                        Sheet::Flashes(_) => lamps.round(at, 190.0, times([0.62, 0.45, 0.2], 1.0)),
                        Sheet::Sparks => lamps.round(at, 76.0, times([0.5, 0.34, 0.16], 1.0)),
                        Sheet::PowerUps => {
                            lamps.round(at, 92.0, times([0.62, 0.72, 0.85], 0.7 + 0.5 * pulse));
                        }
                        Sheet::Pedestrians => lamps.round(at, 50.0, times([0.3; 3], 1.0)),
                        _ => {}
                    }
                }
                Piece::Extra(Extra::Blast(at, age)) => {
                    let left = 1.0 - (*age as f32 + now.since) / 21.0;
                    let light = times([2.6, 1.7, 0.75], left.max(0.0) * left.max(0.0));
                    lamps.round(self.middle_of(*at), 640.0, light);
                }
                Piece::Mine(x, y) => {
                    // Its lamp blinks.
                    let at = self.in_picture((x * TIMES, y * TIMES));
                    let on = smooth(0.35, 0.6, pulse);
                    let light = times([1.7, 0.16, 0.1], 0.35 + on);
                    lamps.round((at.0 as f32, at.1 as f32), 58.0, light);
                }
                _ => {}
            }
        }
    }

    /// The rain over all that is painted so far.
    pub(super) fn let_it_rain(&mut self, between: &Between, now: Now) {
        let Weather { sky, tick, .. } = self.weather;
        if !sky.is_wet() {
            return;
        }
        let view = View {
            corner: (self.camera.0 - self.left, self.camera.1),
            left: self.left,
            goes: self.view_goes(between),
            time: tick as f32 + now.part,
        };
        let ground = self.weather.ground();
        let heavy = if sky == Sky::Storm { 1.6 } else { 1.15 };
        self.picture.rain(&view, heavy, &ground);
    }

    /// How far the view goes in this tick, in the picture's pixels. Not at all where the movement between
    /// the ticks does not show: a tick is painted before the next one is known, and painted again, as for
    /// another panel, after that.
    fn view_goes(&self, between: &Between) -> (f32, f32) {
        if !self.smooth {
            return (0.0, 0.0);
        }
        let [last, next] = between
            .views()
            .map(|(car, lead)| self.corner(car, lead, self.left));
        ((next.0 - last.0) as f32, (next.1 - last.1) as f32)
    }

    /// The light on the picture painted for one that shows it in another way, whose first column
    /// in the dark is `first`: `from` tells which place of it is at a place of that.
    pub(super) fn light_shown(
        &mut self,
        first: usize,
        from: impl Fn(i32, i32) -> Option<(i32, i32)>,
    ) {
        let (Some(lights), Some(air)) = (self.picture.layer.lights(), self.picture.layer.air())
        else {
            return;
        };
        self.shown.layer.set_air(air, first);
        let shown = self.shown.layer.lights_mut();
        shown.off = (0, 0);
        shown.across = self.width.div_ceil(CELL) + 2;
        // As they are settled.
        shown.lamps.clear();
        shown.unseen = 0;
        shown.cells.clear();
        shown.water.clear();
        for row in 0..HEIGHT.div_ceil(CELL) + 1 {
            for column in 0..shown.across {
                let place = from((column * CELL) as i32, (row * CELL) as i32);
                let (cell, water) = place.map_or(([0; 4], [0; 2]), |at| lights.at(at));
                shown.cells.push(cell);
                shown.water.push(water);
            }
        }
    }
}

/// The light the corners of a building's triangle so deep take, in 128ths more or less than
/// [`GROUND`]: the lamps stand on the ground, and light the foot of a wall. A roof and a bridge get
/// none.
pub(super) fn takes_at(depths: [i32; 3]) -> [f32; 3] {
    /// How far up they light it, in 256ths of the eye's height, and how deep its foot is at least.
    const HIGH: f32 = 50.0;
    const FOOT: i32 = 248;
    let stands = depths.iter().any(|&depth| depth >= FOOT);
    depths.map(|depth| {
        let left = 1.0 - (256 - depth).max(0) as f32 / HIGH;
        let left = if stands { left.max(0.0) } else { 0.0 };
        left * f32::from(OBJECT) - f32::from(GROUND)
    })
}

#[cfg(test)]
mod tests {
    use deadrally_gamedata::image::{Image, Palette};

    use super::super::tests::{all_of, car, frame, smooth_or_not};
    use super::*;

    /// A tick painted again, as for another panel or after the view in 3D, is as it was, its rain too.
    #[test]
    fn the_rain_falls_the_same_in_a_tick_painted_again() {
        let track = Image {
            width: 400,
            height: 300,
            pixels: vec![15; 400 * 300],
        };
        let squares = Squares::new(&track, &track, &Palette::BLACK);
        let mut hd = smooth_or_not(384, false);
        all_of(&mut hd, 1);
        hd.weather = Weather::new(squares, Vec::new(), None);
        hd.set_sky(Sky::Rain);
        for x in [190.0, 200.0, 210.0] {
            hd.show(None);
            frame(&mut hd, car((x, 150.0), 0.0), |_| {});
        }
        let drops = hd.picture.layer.take_drops();
        assert!(!drops.is_empty());
        hd.paint_again();
        assert!(hd.picture.layer.take_drops() == drops);
    }
}
