//! Looks closely at one frame: draws its moment again in a second view that has nothing of the frames
//! before, and then without one of the things in it. Where the first differs from the screen, the view
//! has kept something too long; and where the second does not differ, the thing was not to be seen.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use deadrally_core::Game;
use deadrally_core::world::{BoardsPicture, SCALE, World};
use deadrally_headless::monkey::Fault;
use deadrally_view3d::{Adapters, Shape, Stand, View, View3d};

use crate::told::Told;
use crate::walls::{Place, Walls, on_track};
use crate::watch::{left_of, project};

/// A pixel is another one if a colour of it is this far off.
const ANOTHER: u8 = 40;
const TOUCHED: u8 = 14;
/// So much of a frame may differ from one drawn afresh, and in the rain, whose drops are as long as the
/// camera is fast, which the second view has standing.
const AFRESH: [f32; 2] = [0.02, 0.12];
/// And of a square of it with so many pixels to a side: what is missing in one place, as a tire's marks.
const IN_A_SQUARE: [f32; 2] = [0.4, 0.7];
const SQUARE: usize = 24;
/// A thing is seen if it changes so many pixels.
const SEEN: u32 = 12;

/// So many things are looked for in a frame besides the player's own car and words.
const AT_ONCE: usize = 5;

/// What a player has to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    Own,
    Opponent(usize),
    Mine(usize),
    Pickup(usize),
    Person(usize),
    Word(usize),
}

impl Thing {
    /// Those the picture from above has, so wide.
    fn all(world: &World, columns: usize) -> Vec<Thing> {
        let cars = (0..world.cars.len())
            .filter(|&slot| slot != world.view.player && world.cars[slot].shows)
            .map(Thing::Opponent);
        cars.chain((0..world.mines.len()).map(Thing::Mine))
            .chain((0..world.pickups.len()).map(Thing::Pickup))
            .chain((0..world.people.len()).map(Thing::Person))
            .chain((0..world.words.len()).map(Thing::Word))
            .filter(|thing| is_above(world, thing.place(world).0, columns))
            .collect()
    }

    fn name(self) -> &'static str {
        match self {
            Thing::Own => "the player's car",
            Thing::Opponent(_) => "an opponent",
            Thing::Mine(_) => "a mine",
            Thing::Pickup(_) => "a power-up",
            Thing::Person(_) => "a person",
            Thing::Word(_) => "a word",
        }
    }

    /// Where its middle is on the track's picture, how high over that, and how far it reaches, in metres.
    fn place(self, world: &World) -> ([f64; 2], f32, f32) {
        let of = |at: [f32; 2]| at.map(f64::from);
        match self {
            Thing::Own => (world.cars[world.view.player].at, 0.6, 2.4),
            Thing::Opponent(slot) => (world.cars[slot].at, 0.6, 2.4),
            Thing::Mine(at) => (of(world.mines[at]), 0.15, 0.8),
            Thing::Pickup(at) => (of(world.pickups[at].at), 0.6, 1.0),
            Thing::Person(at) if world.people[at].lies => (of(world.people[at].at), 0.05, 1.2),
            Thing::Person(at) => (of(world.people[at].at), 0.9, 1.2),
            Thing::Word(at) => {
                let word = &world.words[at];
                (of(word.at), 1.8 + 2.4 * word.risen, 2.5)
            }
        }
    }

    fn without(self, world: &World) -> World {
        let mut world = world.clone();
        match self {
            Thing::Own => world.cars[world.view.player].shows = false,
            Thing::Opponent(slot) => world.cars[slot].shows = false,
            Thing::Mine(at) => drop(world.mines.remove(at)),
            Thing::Pickup(at) => drop(world.pickups.remove(at)),
            Thing::Person(at) => drop(world.people.remove(at)),
            Thing::Word(at) => drop(world.words.remove(at)),
        }
        world
    }
}

/// Whether the picture from above has all but the edge of this place.
fn is_above(world: &World, at: [f64; 2], columns: usize) -> bool {
    let [x, y] = [0, 1].map(|k| at[k] * SCALE as f64 - f64::from(world.view.corner[k]));
    let wide = columns as f64 - f64::from(world.view.left);
    (40.0..wide - 40.0).contains(&x) && (40.0..200.0 * SCALE as f64 - 40.0).contains(&y)
}

pub struct Sight {
    adapters: Adapters,
    /// The folder of the player's own.
    models: Option<PathBuf>,
    view: Option<View3d>,
    turn: u32,
}

/// The frame that is looked at.
pub struct Frame<'a> {
    pub tick: u32,
    pub from: View,
    pub stand: Stand,
    /// Its own columns and rows, and the screen's.
    pub size: [u32; 2],
    pub on: [u32; 2],
    pub screen: &'a [u8],
    pub boards: &'a BoardsPicture,
}

impl Sight {
    pub fn new(adapters: Adapters, models: Option<PathBuf>) -> Sight {
        Sight {
            adapters,
            models,
            view: None,
            turn: 0,
        }
    }

    pub fn look(
        &mut self,
        (game, main, walls): (&Game, &View3d, &Walls),
        frame: &Frame,
        laid: impl FnOnce(&[u8]) -> Result<Vec<u8>, Fault>,
        told: &mut Told,
    ) -> Result<(), Fault> {
        let failed = |error: deadrally_view3d::Error| {
            Fault::new("the second view fails", &error.to_string())
        };
        let (Some(shown), Some((track, ground))) = (game.world(), game.world_ground()) else {
            return Ok(());
        };
        self.turn += 1;
        if self.view.is_none() {
            self.view = Some(View3d::new(self.adapters, self.models.clone()).map_err(failed)?);
        }
        let view = self.view.as_mut().expect("made above");
        view.forget_race(self.turn.is_multiple_of(4));
        let start = Instant::now();
        let cars = game.world_cars();
        loop {
            view.take_cars(&cars, frame.size).map_err(failed)?;
            if view.take_ground(track, &ground).map_err(failed)? {
                break;
            }
            if start.elapsed() > Duration::from_secs(120) {
                return Err(Fault::new("the second view is never ready", ""));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let left = left_of(shown.world, frame.boards, frame.on[0]);
        let mut draw = |world: &World| -> Result<Vec<u8>, Fault> {
            // Each time: a car left out takes its smoke with it.
            view.see_as(main);
            let shape = Shape {
                size: frame.size,
                left: left / frame.on[0] as f32,
                elapsed: 0.0,
                view: frame.from,
                goes_back: true,
            };
            let small = |small| game.small_picture(small);
            view.draw(world, &shown.ground, &small, shape)
                .map_err(failed)?;
            let read = view.read(|pixels| {
                let across = frame.size[0] as usize * 4;
                let first = pixels.left as usize * 4;
                let mut whole = vec![0; across * frame.size[1] as usize];
                let rows = whole
                    .chunks_mut(across)
                    .zip(pixels.bytes.chunks(pixels.row));
                rows.for_each(|(row, from)| row[first..].copy_from_slice(&from[..across - first]));
                whole
            });
            read.map_err(failed)
        };
        let afresh = draw(shown.world)?;
        told.count("frames looked at closely");
        // At the screen's size, as the screen has the other.
        let on_screen = laid(&afresh)?;
        let (share, (square, at)) = another(&on_screen, frame, left);
        told.count(&format!("frames of {} rows compared", frame.size[1]));
        told.most("part of a frame that is another afresh", share);
        told.most("part of a square that is another afresh", square);
        let wet = shown.world.weather.sky.is_wet();
        if share > AFRESH[usize::from(wet)] || square > IN_A_SQUARE[usize::from(wet)] {
            let text = format!(
                "{:.1} % of it, {:.0} % of a square at {at:?}, {:?}",
                share * 100.0,
                square * 100.0,
                frame.from
            );
            let at = (frame.tick, &text[..]);
            if told.odd("a frame is another afresh", at, Some(frame.screen)) {
                let name = format!("a-frame-is-another-afresh-{}-it", frame.tick);
                told.picture(&name, &on_screen);
            }
        }
        let things = Thing::all(shown.world, frame.boards.width);
        // Words are soon gone, so they come first; of the rest some others each time.
        let (words, rest): (Vec<Thing>, Vec<Thing>) = things
            .iter()
            .partition(|thing| matches!(thing, Thing::Word(_)));
        let turn = self.turn as usize * AT_ONCE % rest.len().max(1);
        let others = rest.iter().cycle().skip(turn).take(rest.len().min(AT_ONCE));
        let others = words.iter().chain(others).copied();
        // Who is out of a race has no car on it any more.
        let own = shown.world.cars[shown.world.view.player].shows;
        for thing in own.then_some(Thing::Own).into_iter().chain(others) {
            let without = draw(&thing.without(shown.world))?;
            let pixels = [&afresh[..], &without];
            judge((thing, shown.world, walls), (frame, pixels, left), told);
        }
        Ok(())
    }
}

/// How much of the screen is another than `afresh`, where no board is; and of the square that is most so,
/// and where that is.
fn another(afresh: &[u8], frame: &Frame, left: f32) -> (f32, (f32, [usize; 2])) {
    let [width, height] = frame.on.map(|side| side as usize);
    let boards = frame.boards;
    let (mut count, mut all) = (0u32, 0u32);
    let across = width.div_ceil(SQUARE);
    let mut squares = vec![0u32; across * height.div_ceil(SQUARE)];
    for y in 0..height {
        for x in left as usize + 2..width {
            // The boards are made larger softly: their edges reach a row further.
            let over = y * boards.height / height;
            let clear = [
                over.saturating_sub(1),
                over,
                (over + 1).min(boards.height - 1),
            ]
            .iter()
            .all(|row| boards.pixels[row * boards.width + x * boards.width / width][3] == 0);
            if !clear {
                continue;
            }
            all += 1;
            let at = (y * width + x) * 4;
            let far = |k: usize| frame.screen[at + k].abs_diff(afresh[at + k]);
            count += u32::from((0..3).any(|k| far(k) > ANOTHER));
            squares[y / SQUARE * across + x / SQUARE] +=
                u32::from((0..3).any(|k| far(k) > TOUCHED));
        }
    }
    let most = squares.iter().enumerate().max_by_key(|(_, count)| **count);
    let (at, most) = most.map_or((0, 0), |(at, most)| (at, *most));
    (
        count as f32 / all.max(1) as f32,
        (
            most as f32 / (SQUARE * SQUARE) as f32,
            [at % across * SQUARE, at / across * SQUARE],
        ),
    )
}

/// Whether `thing` is seen in the frame as far as it has to be.
fn judge(
    (thing, world, walls): (Thing, &World, &Walls),
    (frame, [with, without], left): (&Frame, [&[u8]; 2], f32),
    told: &mut Told,
) {
    let (at, high, reach) = thing.place(world);
    let name = thing.name();
    let place: Place = on_track(at, high);
    let in_car = frame.stand.in_car && thing == Thing::Own;
    let [mut x, mut y, far] = project(&frame.stand, (left, frame.on), place);
    let scale = frame.size[1] as f32 / frame.on[1] as f32;
    let [width, height] = frame.on.map(|side| side as f32);
    let margin = 12.0;
    let inside = far > 0.8
        && (left + margin..width - margin).contains(&x)
        && (margin..height - margin).contains(&y);
    if !inside && !in_car {
        told.count(&format!("closely: {name} is off the picture"));
        return;
    }
    if in_car {
        (x, y) = (width / 2.0, height / 2.0);
    }
    // As many pixels as its reach has there, or the whole picture for the bonnet.
    let round = if in_car {
        width
    } else {
        (reach * 1400.0 / far).clamp(20.0, 900.0)
    };
    let across = frame.size[0] as usize;
    let range = |at: f32, first: f32, end: f32| {
        ((at - round).max(first) * scale) as usize..((at + round).min(end) * scale) as usize
    };
    let mut pixels = 0;
    for row in range(y, 0.0, height) {
        for column in range(x, left, width) {
            let at = (row * across + column) * 4;
            pixels += u32::from((0..3).any(|k| with[at + k].abs_diff(without[at + k]) > TOUCHED));
        }
    }
    if pixels >= SEEN {
        told.count(&format!("closely: {name} is seen"));
        return;
    }
    let text = format!(
        "{pixels} pixels at {x:.0}, {y:.0}, {far:.1} m, {:?}, {thing:?}",
        frame.from
    );
    let hidden = walls.between(frame.stand.eye, place) > 0;
    let kind = if hidden {
        "is behind a wall"
    } else {
        "is not to be seen"
    };
    told.count(&format!("closely: {name} {kind}"));
    told.odd(
        &format!("{name} {kind}"),
        (frame.tick, &text),
        Some(frame.screen),
    );
}
