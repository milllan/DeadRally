//! The HD race as data for a view in 3D ([`crate::world`]), in the place of the picture from above:
//! when it shows, and what it is made of. It is made where that picture is painted
//! ([`Hd::paint_moment`]), from the same [`Between`], and the boards with it, onto a picture of
//! their own ([`boards`]); of the track nothing is painted then. What of the ground has changed is
//! told tile by tile ([`tiles`]).
//!
//! It shows only once all of the track is made: a part still to be made would be a black hole in a
//! view that sees far.

mod boards;
mod fight;
mod sheer;
mod tiles;
mod track;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use deadrally_gamedata::image::Palette;

use super::super::RAMPS;
use super::super::driving::Car;
use super::super::power_ups::NOTE_TICKS;
use super::moment::{At, Between, Piece, Place};
use super::screens::Screen;
use super::{Hd, Sheet, TIMES, damage};
use crate::race::{ghost, lit};
use crate::world::{self, Pickup, Picture, Ready, Shown3d, Small, Track3d, Word, World};

pub use self::boards::Boards;
pub use self::tiles::Ground;
use self::tiles::Tiles;
pub(super) use self::tiles::{Clean, area, whole_tiles};

/// Which of its ten entries a car's paint is: the driver's colour as it was chosen.
const OWN: usize = 5;

/// What the view needs of a car besides its [`Place`], at a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct State {
    pub(super) speed: f32,
    braking: bool,
    damage: i32,
    /// The tick it was wrecked in.
    wrecked_at: Option<u32>,
    lit: bool,
    jet: bool,
    shows: bool,
    /// The degrees it can turn in a tick.
    turns: f32,
}

impl State {
    /// That of `car` in tick `now`, `before` the one of the last.
    pub(super) fn of(car: &Car, before: Option<&State>, now: u32) -> State {
        let handling = &car.handling;
        let wrecked = before.and_then(|state| state.wrecked_at).or(Some(now));
        State {
            speed: car.speed,
            braking: car.braking,
            damage: handling.damage,
            wrecked_at: wrecked.filter(|_| handling.damage <= 0),
            lit: lit(car),
            jet: handling.rocket_used && handling.turbo > 0 && handling.rocket != 0,
            shows: car.shows(),
            turns: car.handling.steering,
        }
    }
}

/// The 3D view's part of an HD race; there is none until somebody asks for it.
#[derive(Clone, Debug)]
pub(super) struct ThreeD {
    /// Whether somebody is about to want the world, and wants it now in the place of the picture from
    /// above.
    wanted: bool,
    asked: bool,
    /// Whether what was painted last is the world.
    shows: bool,
    /// Whether the view from above is wanted all the same: the race's start and its end tilt and turn
    /// that.
    flat: bool,
    palette: Palette,
    /// Which car each driver has, and whether with spikes.
    kinds: Vec<(usize, bool)>,
    /// From when all of the track is made.
    ground: Option<(Arc<Track3d>, Tiles)>,
    /// From the first time it shows.
    world: Option<World>,
    boards: boards::Target,
    /// The pictures of what the power-ups have given so far.
    words: BTreeMap<Vec<u8>, Arc<Picture>>,
    /// The moment the world is of, while its boards are still to be painted.
    due: Option<f64>,
}

impl ThreeD {
    pub(super) fn shows(&self) -> bool {
        self.shows
    }

    pub(super) fn tiles(&mut self) -> Option<&mut Tiles> {
        self.ground.as_mut().map(|(_, tiles)| tiles)
    }
}

/// Two races are alike by what they show, and which painting that is does not count.
impl PartialEq for ThreeD {
    fn eq(&self, other: &ThreeD) -> bool {
        (self.asked, self.shows) == (other.asked, other.shows)
    }
}

impl Hd {
    /// Which car each driver has, and whether with spikes.
    pub(in crate::race) fn set_kinds(&mut self, kinds: Vec<(usize, bool)>) {
        self.kinds = kinds;
    }

    /// The number of each driver's car.
    pub(in crate::race) fn world_cars(&self) -> Vec<usize> {
        self.kinds.iter().map(|(kind, _)| *kind).collect()
    }

    /// The race gets ready to give its world when `on`: all of its track is made soon, and then there is
    /// its ground to be had ([`Hd::world_ground`]). In the race's `palette`, on this `track`, its number,
    /// whether it is reversed, and its mask; to be called again and again until then.
    pub(in crate::race) fn prepare_world(
        &mut self,
        on: bool,
        palette: &Palette,
        track: (usize, bool, &[u8]),
    ) {
        if self.three_d.is_none() && !on {
            return;
        }
        let new = || {
            Box::new(ThreeD {
                wanted: false,
                asked: false,
                shows: false,
                flat: false,
                palette: palette.clone(),
                kinds: self.kinds.clone(),
                ground: None,
                world: None,
                boards: boards::Target::new(self.width),
                words: BTreeMap::new(),
                due: None,
            })
        };
        let mut own = self.three_d.take().unwrap_or_else(new);
        own.wanted = on;
        if on && own.ground.is_none() && self.making.is_none() {
            let track = Arc::new(self.track_3d(&own.palette, track));
            own.ground = Some((track, Tiles::new(&self.ground)));
        }
        self.three_d = Some(own);
    }

    /// The race gives its world from now on when `on`, if it is ready for that, or the picture from
    /// above; at once, also where it stands.
    pub(in crate::race) fn show_world(&mut self, on: bool) {
        let Some(own) = &mut self.three_d else {
            return;
        };
        own.asked = on;
        if own.shows != self.world_can_show() {
            self.paint_again();
        }
    }

    /// The track, and its ground as it is now, once all of it is made.
    pub(in crate::race) fn world_ground(&self) -> Option<(&Arc<Track3d>, Ground<'_>)> {
        let own = self.three_d.as_ref()?;
        let (track, tiles) = own.ground.as_ref()?;
        Some((
            track,
            Ground::new((&self.ground, &self.clean), &own.palette, tiles),
        ))
    }

    /// Whether the ground is ready for the world to show.
    pub(in crate::race) fn world_ready(&self) -> Ready {
        if self.making.is_some() {
            Ready::Soon
        } else {
            Ready::Now
        }
    }

    pub(super) fn world_can_show(&self) -> bool {
        let wanted = |own: &ThreeD| own.asked && !own.flat && own.ground.is_some();
        self.three_d.as_deref().is_some_and(wanted)
    }

    /// Whether what was painted last is the world.
    pub(super) fn world_shows(&self) -> bool {
        self.three_d.as_ref().is_some_and(|own| own.shows)
    }

    pub(super) fn tiles(&mut self) -> Option<&mut Tiles> {
        self.three_d.as_mut()?.tiles()
    }

    /// Whether the track is wanted sooner than the race would need it.
    pub(in crate::race) fn world_waits(&self) -> bool {
        let wanted = self.three_d.as_ref().is_some_and(|own| own.wanted);
        wanted && self.making.is_some()
    }

    /// The world of what shows; none while the picture from above does, or a page of the help.
    pub(in crate::race) fn world(&self) -> Option<Shown3d<'_>> {
        let own = self.three_d.as_ref().filter(|own| own.shows)?;
        if matches!(self.screen, Screen::Other) {
            return None;
        }
        Some(Shown3d {
            world: own.world.as_ref()?,
            ground: self.world_ground()?.1,
            light: 1.0,
        })
    }

    /// The boards over it, in the `palette` shown.
    pub(in crate::race) fn world_boards(&mut self, palette: &Palette) -> Option<Boards<'_>> {
        self.world()?;
        self.paint_due_boards();
        let own = self.three_d.as_ref()?;
        Some(own.boards.shown(!self.as_painted, palette))
    }

    /// Paints the boards of the world's own moment if that has not been done: they are asked for when the
    /// world is on its way to the chip, and are painted while that is at work.
    fn paint_due_boards(&mut self) {
        let due = self.three_d.as_mut().and_then(|own| own.due.take());
        let Some(fraction) = due else {
            return;
        };
        let (last, next) = (
            std::mem::take(&mut self.last),
            std::mem::take(&mut self.next),
        );
        let between = Between::new(&last, &next, fraction);
        let still = Rc::clone(&self.still);
        self.paint_boards(&between, |hd, piece| {
            hd.piece(piece, &between, &still, None)
        });
        (self.last, self.next) = (last, next);
    }

    /// One of the race's small pictures ([`Small`]).
    pub(in crate::race) fn small(&self, small: Small, palette: &Palette) -> world::Picture {
        let sheet = SMALL[usize::from(small.sheet).min(SMALL.len() - 1)];
        boards::small(self, sheet, usize::from(small.which), palette)
    }

    /// The picture from above in the place of the world, for what tilts and turns it, until the race
    /// moves again.
    pub(super) fn show_from_above(&mut self) {
        if let Some(own) = &mut self.three_d {
            own.flat = true;
            if own.shows {
                self.paint_between(self.painted_at);
            }
        }
    }

    pub(super) fn moves_again(&mut self) {
        if let Some(own) = &mut self.three_d {
            own.flat = false;
        }
    }

    /// The next picture is the world's when `on`, or the one from above; whether another one than the
    /// last. The status bar, which stays from picture to picture, is not in the other's.
    pub(super) fn change_to_world(&mut self, on: bool) {
        if let Some(own) = &mut self.three_d
            && own.shows != on
        {
            own.shows = on;
            self.bar_stays = false;
            self.changed.clear();
            self.changed.push(0..super::HEIGHT);
        }
    }

    /// The world for this moment, once [`Hd::look`] has placed the view.
    pub(super) fn paint_world(&mut self, between: &Between, fraction: f64) {
        let Some(mut own) = self.three_d.take() else {
            return;
        };
        let Some((track, tiles)) = &own.ground else {
            self.three_d = Some(own);
            return;
        };
        let weather = self.weather_3d(fraction);
        let painted = self.painted.iter().filter(|what| what.when() <= fraction);
        let painted = tiles.painted(
            painted,
            |what, to, corner| Hd::put((&self.effects, &self.still), what, to, corner),
            (&self.ground, &own.palette),
        );
        let pieces = &between.shown.pieces;
        let words = pieces.iter().filter_map(|piece| match piece {
            // Not all of them give something that can be said.
            Piece::Note(text, at, ticks) if !text.is_empty() => Some((text, *at, *ticks)),
            _ => None,
        });
        let known = (&mut own.words, &own.palette);
        let words: Vec<Word> = words
            .map(|(text, at, ticks)| Hd::word((&mut *known.0, known.1), text, at, ticks))
            .collect();
        let has = |what: &dyn Fn(&Piece) -> bool| pieces.iter().any(what);
        own.world = Some(World {
            track: Arc::clone(track),
            painting: Arc::clone(&self.painting),
            ticks: f64::from(self.ticks) + fraction,
            view: world::View {
                player: between.shown.view.player,
                corner: [self.camera.0, self.camera.1],
                left: self.left,
                lead: between.view().0,
                shake: self.shake.off(self.ticks, fraction),
            },
            weather,
            cars: self.cars_3d(&own, between),
            ghost: self.ghost_3d(&own, between),
            people: between.shown.people.clone(),
            pickups: pickups(pieces),
            mines: mines(pieces),
            births: self.births.clone(),
            words,
            sways: self.waves.is_some(),
            signs: has(&|piece| matches!(piece, Piece::Scene(_, true))),
            shadows: has(&|piece| matches!(piece, Piece::Shadows)),
            painted,
        });
        own.due = Some(fraction);
        self.three_d = Some(own);
    }

    fn cars_3d(&self, own: &ThreeD, between: &Between) -> Vec<world::Car> {
        let states = between.states();
        let cars = between.cars.iter().zip(states).enumerate();
        let car =
            |(slot, (place, (state, speed, turned))): (usize, (&Place, (&State, f32, f32)))| {
                let paint = RAMPS[slot % RAMPS.len()] + OWN;
                let (kind, spikes) = own.kinds.get(slot).copied().unwrap_or_default();
                world::Car {
                    kind,
                    spikes,
                    at: [place.x, place.y],
                    angle: place.angle,
                    facing: place.facing(),
                    speed,
                    steering: (-turned / state.turns.max(0.1)).clamp(-1.0, 1.0),
                    braking: state.braking,
                    damage: damage::step(state.damage),
                    wrecked: state.damage <= 0,
                    wrecked_at: state.wrecked_at,
                    lit: state.lit,
                    jet: state.jet,
                    shows: state.shows,
                    paint: colour(&own.palette, paint),
                }
            };
        cars.map(car).collect()
    }

    /// What a power-up gave, `text` at `at` of the view from above for `ticks` more: that has it rising
    /// up the track's picture.
    fn word(
        (known, palette): (&mut BTreeMap<Vec<u8>, Arc<Picture>>, &Palette),
        text: &[u8],
        (x, y): (i32, i32),
        ticks: i32,
    ) -> Word {
        if !known.contains_key(text) {
            known.insert(text.to_vec(), Arc::new(boards::word(text, palette)));
        }
        let of = |at: i32| at as f32 / TIMES as f32;
        Word {
            text: text.to_vec(),
            picture: Arc::clone(&known[text]),
            at: [of(x), of(y - (ticks >> 1)) + 10.0],
            risen: 1.0 - ticks as f32 / NOTE_TICKS as f32,
        }
    }

    fn ghost_3d(&self, own: &ThreeD, between: &Between) -> Option<world::Ghost> {
        let shows = between.shown.pieces.iter().find_map(|piece| match piece {
            Piece::Ghost(shows) => Some(*shows),
            _ => None,
        })?;
        let place = between.ghost?;
        let player = between.shown.view.player;
        Some(world::Ghost {
            kind: own.kinds.get(player).map_or(0, |kind| kind.0),
            at: [place.x, place.y],
            angle: place.angle,
            shows,
            paint: ghost::COLOUR.map(crate::expand_6bit),
        })
    }
}

/// An entry of the palette.
fn colour(palette: &Palette, entry: usize) -> [u8; 3] {
    palette.0[entry & 0xFF].map(crate::expand_6bit)
}

/// The sheets a view in 3D has pictures of ([`Small`]).
const SMALL: [Sheet; 4] = [
    Sheet::Pedestrians,
    Sheet::Splats(0),
    Sheet::Splats(1),
    Sheet::PowerUps,
];

impl Small {
    pub(in crate::race) fn of(sheet: Sheet, which: usize) -> Small {
        let place = SMALL.iter().position(|known| *known == sheet);
        Small {
            sheet: place.unwrap_or(0) as u8,
            which: which as u16,
        }
    }
}

fn pickups(pieces: &[Piece]) -> Vec<Pickup> {
    let pickups = pieces.iter().filter_map(|piece| match piece {
        Piece::Picture {
            sheet: Sheet::PowerUps,
            which,
            at: At::Track((x, y)),
        } => {
            let side = Sheet::PowerUps.size().0 as f32;
            Some(Pickup {
                at: [x, y].map(|at| *at as f32 / TIMES as f32 + side / 2.0),
                kind: which + 1,
                picture: Small::of(Sheet::PowerUps, *which),
            })
        }
        _ => None,
    });
    pickups.collect()
}

fn mines(pieces: &[Piece]) -> Vec<[f32; 2]> {
    let mines = pieces.iter().filter_map(|piece| match piece {
        Piece::Mine(x, y) => Some([*x as f32, *y as f32]),
        _ => None,
    });
    mines.collect()
}

#[cfg(test)]
mod tests;
