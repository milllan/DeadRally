//! What the HD picture shows of the race at a tick, remembered so that the picture can be
//! painted later, and for a moment between two ticks ([`super::between`]): where the view, the
//! cars and what goes with them are, and which small pictures show, in the order they are
//! painted. The race's layers put it down as they draw the original's picture; nothing of the
//! race itself is kept.

use std::rc::Rc;

use super::super::driving::{Car, RADIANS, direction_of};
use super::super::hud::{Instruments, Shown};
use super::super::marks::Stain;
use super::super::told::Told;
use super::map::OnMap;
use super::slick::Extra;
use super::stains::Step;
use super::status_bar::Moving;
use super::world::State;
use super::{Sheet, TIMES, quarters};
use crate::trig::{cos, sin};
use crate::world::Person;

/// The furthest a car moves in a tick, in the original's pixels, that is still driving: its
/// own length, five times what the fastest does. One further off has been put there.
const PUT: f64 = 40.0;

/// A place off a car's middle that turns with it: `degrees` on from its angle, `across` and
/// `down` in the original's pixels, whose rows are further apart than its columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::race) struct Arm {
    pub(in crate::race) degrees: f64,
    pub(in crate::race) across: f64,
    pub(in crate::race) down: f64,
}

impl Arm {
    /// The car's middle.
    pub(in crate::race) const MIDDLE: Arm = Arm {
        degrees: 0.0,
        across: 0.0,
        down: 0.0,
    };

    /// Where it ends, from the middle of a car turned `angle` degrees.
    pub(super) fn end(self, angle: f64) -> (f64, f64) {
        let turn = (angle + self.degrees) * RADIANS;
        (sin(turn) * self.across, cos(turn) * self.down)
    }
}

/// Where a small picture is. Places on the track are its top left, in quarters of the
/// original's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::race) enum At {
    Track((i32, i32)),
    /// Centred on the end of an arm of the car in this place on the grid.
    Car(usize, Arm),
    /// On the track, but going along with a car.
    Beside(usize, (i32, i32)),
    /// At the picture's top right, this many of the original's pixels right of its place there.
    Corner(i32),
}

/// A piece of the picture, painted over those before it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    Picture {
        sheet: Sheet,
        which: usize,
        at: At,
    },
    /// The car in this place on the grid, whether it brakes, and how damaged it shows
    /// ([`super::damage::step`]).
    Car(usize, bool, usize),
    /// A triangle of a car's headlights: its two far corners.
    Light(usize, [Arm; 2]),
    /// The track's shadows.
    Shadows,
    /// The scene, its objects in this order, with the pictures stuck on them or without.
    Scene(Vec<usize>, bool),
    /// What a power-up gave, its first letter's top left at this place on the track, and the ticks it
    /// still shows.
    Note(Vec<u8>, (i32, i32), i32),
    /// A practice race's ghost, and how much of it shows.
    Ghost(f32),
    /// What the player is told at the top of the view.
    Told(Told),
    /// The cars on the map of the circuit, and how each looks there.
    Map(Vec<OnMap>),
    /// What the boards show, and the original's own pixels of them.
    StatusBar(Shown, Rc<[u8]>),
    SmallBoard(Instruments, Rc<[u8]>),
    /// What only the slick look shows.
    Extra(Extra),
    /// An armed mine at this pixel of the original's track, whose lamp shows in the dark.
    Mine(i32, i32),
}

impl Piece {
    /// Whether it is laid over the view and not in it: what is written, and the boards.
    pub(super) fn is_over_the_view(&self) -> bool {
        match self {
            Piece::Picture { at, .. } => matches!(at, At::Corner(_)),
            Piece::Note(..)
            | Piece::Told(_)
            | Piece::Map(_)
            | Piece::StatusBar(..)
            | Piece::SmallBoard(..) => true,
            _ => false,
        }
    }
}

/// What a tick has painted into the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Paint {
    /// A tire's mark, and how much of the tick had passed as the wheel was there.
    Mark { step: Step, stain: Stain, when: f64 },
    Picture {
        sheet: Sheet,
        which: usize,
        at: (i32, i32),
    },
}

impl Paint {
    /// How much of the tick has passed when it shows: what is put down at once, from the half,
    /// as every piece of the picture that comes or goes.
    pub(super) fn when(&self) -> f64 {
        match self {
            Paint::Mark { when, .. } => *when,
            Paint::Picture { .. } => 0.5,
        }
    }
}

/// Where a car is and the way it faces, in degrees; and the way its picture shows it facing,
/// which is a tick older where a wall has turned it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Place {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) angle: f64,
    facing: f64,
}

impl Place {
    /// At `x` and `y` of the track, facing `angle`.
    pub(super) fn at([x, y, angle]: [f32; 3]) -> Place {
        let [x, y, angle] = [x, y, angle].map(f64::from);
        Place {
            x,
            y,
            angle,
            facing: angle,
        }
    }

    pub(super) fn of(car: &Car) -> Place {
        let angle = f64::from(car.angle);
        let facing = if direction_of(angle) == car.direction {
            angle
        } else {
            // The middle of what shows as that direction.
            (f64::from(car.direction) + 0.5) * 3.75
        };
        Place {
            x: f64::from(car.x),
            y: f64::from(car.y),
            angle,
            facing,
        }
    }

    /// The number of the picture that shows it, one for each 3.75 degrees: the one the original
    /// takes for a car facing this way.
    pub(super) fn picture(&self) -> usize {
        usize::try_from(direction_of(self.facing)).unwrap_or(0)
    }

    /// The way its picture shows it facing.
    pub(super) fn facing(&self) -> f64 {
        self.facing
    }

    /// In quarters of the original's pixels.
    pub(super) fn quarters(&self) -> (i32, i32) {
        (quarters(self.x), quarters(self.y))
    }

    /// How far it is from here to `next`; `None` when the car has not driven there but been put
    /// there.
    pub(super) fn step(&self, next: &Place) -> Option<[f64; 2]> {
        let step = [next.x - self.x, next.y - self.y];
        (step[0].abs().max(step[1].abs()) <= PUT).then_some(step)
    }

    /// `part` of the way from here to `next`, turning the short way round; `None` as for
    /// [`Place::step`].
    fn towards(&self, next: &Place, part: f64) -> Option<Place> {
        self.step(next).map(|_| Place {
            x: mix(self.x, next.x, part),
            y: mix(self.y, next.y, part),
            angle: turned(self.angle, next.angle, part),
            facing: turned(self.facing, next.facing, part),
        })
    }
}

/// The view: over which car, its lead ahead of that in the original's pixels, and the picture's
/// column it starts at, in the original's pixels too.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct View {
    pub(super) player: usize,
    pub(super) lead: [f64; 2],
    pub(super) left: i32,
}

/// The race at a tick, as the HD picture shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Moment {
    pub(super) view: View,
    /// The cars by their place on the grid.
    pub(super) cars: Vec<Place>,
    /// What else a view in 3D shows of them.
    pub(super) states: Vec<State>,
    /// Where a practice's ghost is, while it shows.
    pub(super) ghost: Option<Place>,
    pub(super) pieces: Vec<Piece>,
    /// Those on the track, for a view in 3D.
    pub(super) people: Vec<Person>,
}

/// Where everything that moves is at a moment between two ticks.
#[derive(Debug)]
pub(super) struct Between<'a> {
    /// The nearer tick, whose pieces show, and the other.
    pub(super) shown: &'a Moment,
    other: &'a Moment,
    shown_is_next: bool,
    /// How much of the way to the other it is.
    part: f64,
    pub(super) cars: Vec<Place>,
    pub(super) ghost: Option<Place>,
}

impl<'a> Between<'a> {
    /// `fraction` of the way from `last` to `next`: at 0 and 1 the ticks themselves, exactly.
    pub(super) fn new(last: &'a Moment, next: &'a Moment, fraction: f64) -> Between<'a> {
        let (shown, other, part) = if fraction < 0.5 {
            (last, next, fraction)
        } else {
            (next, last, 1.0 - fraction)
        };
        let cars = shown.cars.iter().enumerate().map(|(slot, car)| {
            let other = other.cars.get(slot);
            let between = other.and_then(|other| car.towards(other, part));
            between.unwrap_or(*car)
        });
        let ghost = shown.ghost.map(|ghost| {
            let between = other.ghost.and_then(|other| ghost.towards(&other, part));
            between.unwrap_or(ghost)
        });
        Between {
            shown,
            other,
            shown_is_next: fraction >= 0.5,
            part,
            cars: cars.collect(),
            ghost,
        }
    }

    /// The view's lead, and the column it starts at in quarters of the original's pixels: the
    /// status bar slides with it, but for the tick it comes or goes in, when only one of the
    /// two has it.
    pub(super) fn view(&self) -> ([f64; 2], i32) {
        let (view, other) = (&self.shown.view, &self.other.view);
        let lead = [0, 1].map(|axis| mix(view.lead[axis], other.lead[axis], self.part));
        let left = if view.left == 0 || other.left == 0 {
            view.left * TIMES
        } else {
            self.whole(view.left, other.left)
        };
        (lead, left)
    }

    /// Where the player's car is, in quarters of the original's pixels, and the view's lead: at the
    /// last tick and at the next.
    pub(super) fn views(&self) -> [((i32, i32), [f64; 2]); 2] {
        let of = |moment: &Moment| {
            let car = moment.cars.get(moment.view.player);
            (car.map_or((0, 0), Place::quarters), moment.view.lead)
        };
        let (shown, other) = (of(self.shown), of(self.other));
        if self.shown_is_next {
            [other, shown]
        } else {
            [shown, other]
        }
    }

    /// Each car's state at the nearer tick, its speed at this moment, and the degrees it turns from the
    /// last tick to the next.
    pub(super) fn states(&self) -> impl Iterator<Item = (&'a State, f32, f32)> {
        let (shown, other) = (self.shown, self.other);
        let (forwards, part) = (if self.shown_is_next { -1.0 } else { 1.0 }, self.part);
        shown.states.iter().enumerate().map(move |(slot, state)| {
            let speed = other.states.get(slot).map_or(state.speed, |other| {
                state.speed + (other.speed - state.speed) * part as f32
            });
            let places = shown.cars.get(slot).zip(other.cars.get(slot));
            let turned = places.map_or(0.0, |(place, other)| {
                (other.angle - place.angle + 540.0).rem_euclid(360.0) - 180.0
            });
            (state, speed, (turned * forwards) as f32)
        })
    }

    /// `slide` of a picture of `sheet` in the picture's corner, in quarters of the original's
    /// pixels.
    pub(super) fn slide(&self, sheet: Sheet, slide: i32) -> i32 {
        let other = self.other.pieces.iter().find_map(|piece| match piece {
            Piece::Picture {
                sheet: other,
                at: At::Corner(slide),
                ..
            } if *other == sheet => Some(*slide),
            _ => None,
        });
        self.whole(slide, other.unwrap_or(slide))
    }

    /// What moves on the bars of the board that shows `instruments`: between the two ticks',
    /// where both have a board.
    pub(super) fn moving(&self, instruments: &Instruments) -> Moving {
        let other = self.other.pieces.iter().find_map(|piece| match piece {
            Piece::StatusBar(Shown { instruments, .. }, _) | Piece::SmallBoard(instruments, _) => {
                Some(instruments)
            }
            _ => None,
        });
        let (from, to) = (
            Moving::of(instruments),
            Moving::of(other.unwrap_or(instruments)),
        );
        let between = |from: f32, to: f32| from + (to - from) * self.part as f32;
        Moving {
            speed: between(from.speed, to.speed),
            turbo: between(from.turbo, to.turbo),
            weapons: between(from.weapons, to.weapons),
        }
    }

    /// Between two whole pixels of the original's, in quarters.
    fn whole(&self, from: i32, to: i32) -> i32 {
        quarters(mix(f64::from(from), f64::from(to), self.part))
    }

    /// How far the car in place `slot` is from where it is at the tick whose pieces show, in
    /// quarters of the original's pixels.
    pub(super) fn moved(&self, slot: usize) -> (i32, i32) {
        let (now, then) = (self.cars[slot].quarters(), self.shown.cars[slot].quarters());
        (now.0 - then.0, now.1 - then.1)
    }
}

/// `part` of the way from `from` to `to`; exactly `from` at 0.
fn mix(from: f64, to: f64, part: f64) -> f64 {
    from + (to - from) * part
}

/// The same for degrees (0 up to 360), the short way round.
fn turned(from: f64, to: f64, part: f64) -> f64 {
    let by = (to - from + 540.0).rem_euclid(360.0) - 180.0;
    let at = from + by * part;
    if at < 0.0 {
        at + 360.0
    } else if at >= 360.0 {
        at - 360.0
    } else {
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(x: f64, angle: f64) -> Place {
        Place {
            x,
            y: 100.0,
            angle,
            facing: angle,
        }
    }

    fn moment(cars: &[Place]) -> Moment {
        Moment {
            cars: cars.to_vec(),
            ..Moment::default()
        }
    }

    /// A car facing up turns past 0 degrees all the time: blended as plain numbers it would
    /// spin once round in that tick.
    #[test]
    fn a_car_turns_the_short_way_round() {
        for (from, to, half) in [(358.0, 4.0, 1.0), (4.0, 358.0, 1.0), (90.0, 100.0, 95.0)] {
            let (last, next) = (moment(&[place(5.0, from)]), moment(&[place(6.0, to)]));
            for part in [0.499_999_999, 0.5] {
                let car = Between::new(&last, &next, part).cars[0];
                assert!((car.angle - half).abs() < 1e-6, "{from} to {to}: {car:?}");
                assert!((car.x - 5.5).abs() < 1e-6);
            }
        }
        // A hair under a whole turn must not ask for a 97th picture.
        assert!(turned(359.0, 0.5, 0.666) < 360.0);
        assert_eq!(place(0.0, turned(1.0, 359.0, 0.5)).picture(), 0);
    }

    /// A car put somewhere else is there or not yet there: blended, it would fly across the
    /// track. One thrown by a mine still moves.
    #[test]
    fn a_car_put_elsewhere_does_not_slide_there() {
        let (last, next) = (moment(&[place(50.0, 0.0)]), moment(&[place(400.0, 90.0)]));
        for (fraction, shown) in [(0.0, 50.0), (0.4, 50.0), (0.6, 400.0), (1.0, 400.0)] {
            assert_eq!(Between::new(&last, &next, fraction).cars[0].x, shown);
        }
        let next = moment(&[place(62.0, 0.0)]);
        assert_eq!(Between::new(&last, &next, 0.25).cars[0].x, 53.0);
    }

    /// At a tick the picture is that tick's, to the bit: the race's picture must not depend on
    /// whether the movement between the ticks shows.
    #[test]
    fn at_the_ticks_everything_is_where_the_race_has_it() {
        let last = moment(&[place(0.1, 359.9), place(7.7, 3.3)]);
        let next = moment(&[place(3.3, 0.7), place(8.123, 1.1)]);
        assert_eq!(Between::new(&last, &next, 0.0).cars, last.cars);
        assert_eq!(Between::new(&last, &next, 1.0).cars, next.cars);
    }

    /// The status bar slides with the view by quarters; in the tick it goes it is there or not,
    /// since only one of the two ticks has it to paint over what is left of the view.
    #[test]
    fn the_status_bar_slides_between_the_ticks_but_not_out_of_its_last() {
        let slid = |from: i32, to: i32, fraction: f64| {
            let at = |left| Moment {
                view: View {
                    left,
                    ..View::default()
                },
                ..Moment::default()
            };
            Between::new(&at(from), &at(to), fraction).view().1
        };
        assert_eq!(slid(64, 62, 0.25), 63 * 4 + 2);
        assert_eq!((slid(2, 0, 0.4), slid(2, 0, 0.6)), (8, 0));
        assert_eq!((slid(0, 4, 0.4), slid(0, 4, 0.6)), (0, 16));
    }

    /// The needle and the bars move between the ticks and are the tick's own at each. In the
    /// tick a board comes it has only its own.
    #[test]
    fn the_needle_and_the_bars_move_between_the_ticks() {
        let board = |speed, turbo| {
            let mut shown = super::super::tests::shown();
            (shown.instruments.speed, shown.instruments.turbo) = (speed, turbo);
            Moment {
                pieces: vec![Piece::StatusBar(shown, Rc::from([]))],
                ..Moment::default()
            }
        };
        let (last, next) = (board(10, 57), board(30, 56));
        let at = |last, next, fraction| {
            let between = Between::new(last, next, fraction);
            let Some(Piece::StatusBar(shown, _)) = between.shown.pieces.first() else {
                panic!("a status bar");
            };
            let moving = between.moving(&shown.instruments);
            (moving.speed, moving.turbo)
        };
        assert_eq!(at(&last, &next, 0.0), (10.0, 57.0));
        assert_eq!(at(&last, &next, 0.25), (15.0, 56.75));
        assert_eq!(at(&last, &next, 0.75), (25.0, 56.25));
        assert_eq!(at(&last, &next, 1.0), (30.0, 56.0));
        assert_eq!(at(&Moment::default(), &next, 0.75), (30.0, 56.0));
    }

    /// The start's lights slide by quarters too; a picture that has only just come stays in its
    /// place.
    #[test]
    fn what_slides_in_the_corner_slides_between_the_ticks() {
        let lights = |slide| Moment {
            pieces: vec![Piece::Picture {
                sheet: Sheet::Lights,
                which: 0,
                at: At::Corner(slide),
            }],
            ..Moment::default()
        };
        let (last, next) = (lights(10), lights(9));
        assert_eq!(
            Between::new(&last, &next, 0.25).slide(Sheet::Lights, 10),
            39
        );
        assert_eq!(Between::new(&last, &next, 0.75).slide(Sheet::Flag, 80), 320);
    }
}
