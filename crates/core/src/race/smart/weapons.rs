//! When a smart opponent shoots and when it drops a mine: at whoever is there, the player or not.

use super::line::{STEP, dot, facing, left_of};
use super::{clear, motion};
use crate::race::driving::{Car, Ground};

/// The guns: how far they reach, how near the shot's line a car must be, and the walls looked for.
const SHOT: f64 = 125.0;
const SHOT_WIDE: f64 = 8.0;
/// A mine for a car this near behind and in line; and the ticks before the next.
const MINE_FROM: f64 = 30.0;
const MINE_TO: f64 = 90.0;
pub(super) const MINE_WAIT: i32 = 250;

/// Whether a shot of the car in place `slot` would hit a car that still races, with no wall
/// before it.
pub(super) fn fires(cars: &[Car], slot: usize, ground: &Ground) -> bool {
    let car = &cars[slot];
    let (at, _) = motion(car);
    let ahead = facing(car.angle);
    cars.iter().enumerate().any(|(other, target)| {
        if other == slot || target.finished || target.handling.damage <= 0 {
            return false;
        }
        let to = motion(target).0;
        let d = [to[0] - at[0], to[1] - at[1]];
        let far = dot(d, ahead);
        if !(15.0..SHOT).contains(&far) || dot(d, left_of(ahead)).abs() > SHOT_WIDE {
            return false;
        }
        clear(ground, at, ahead, far - STEP, &[0.0])
    })
}

/// Whether a car that still races is close behind the one in place `slot`, comes nearer and would
/// drive over what it drops.
pub(super) fn followed(cars: &[Car], slot: usize) -> bool {
    let car = &cars[slot];
    let (at, _) = motion(car);
    let back = facing(car.angle).map(|d| -d);
    cars.iter().enumerate().any(|(other, behind)| {
        let (to, going) = motion(behind);
        let d = [to[0] - at[0], to[1] - at[1]];
        other != slot
            && !behind.finished
            && behind.handling.damage > 0
            && (MINE_FROM..MINE_TO).contains(&dot(d, back))
            && dot(d, left_of(back)).abs() < 12.0
            && dot(going, back) < -0.8
            && behind.speed >= car.speed
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::driving::{FULL_BAR, Handling};
    use deadrally_gamedata::handling::Guns;

    const WIDTH: i32 = 400;

    /// A car at (`x`, `y`) facing up the picture.
    fn car(slot: usize, (x, y): (f32, f32)) -> Car {
        let handling = Handling {
            car: 0,
            engine: 2.5,
            engine_backup: 2.5,
            tires: 0.5,
            size: 9.0,
            steering: 2.5,
            damage: FULL_BAR,
            armour: 300,
            rocket: 0,
            weapons_bar: FULL_BAR,
            turbo: FULL_BAR,
            rocket_used: false,
            mines: 8,
            money: 0,
            weapons: true,
            guns: Guns::default(),
        };
        let mut car = Car::new((x, y, 0), slot, handling, 0);
        car.speed = 2.0;
        car
    }

    fn ground(mask: &[u8]) -> Ground<'_> {
        Ground {
            mask,
            width: WIDTH,
            height: WIDTH,
            water: None,
        }
    }

    /// Ammunition is for what a shot reaches: the original's opponents also fire past a car, into
    /// a wall and at wrecks.
    #[test]
    fn it_fires_only_at_what_it_would_hit() {
        let open = vec![15; (WIDTH * WIDTH) as usize];
        let fires_at = |place, mask: &[u8]| {
            let cars = [car(0, (200.0, 300.0)), car(1, place)];
            fires(&cars, 0, &ground(mask))
        };
        assert!(fires_at((202.0, 230.0), &open));
        assert!(!fires_at((220.0, 230.0), &open), "beside the shot");
        assert!(!fires_at((200.0, 180.0), &open), "out of reach");
        assert!(!fires_at((200.0, 360.0), &open), "behind");
        let mut wall = open.clone();
        wall[(260 * WIDTH) as usize..(270 * WIDTH) as usize].fill(0);
        assert!(!fires_at((202.0, 230.0), &wall), "a wall between");
        let mut cars = [car(0, (200.0, 300.0)), car(1, (202.0, 230.0))];
        cars[1].handling.damage = 0;
        assert!(!fires(&cars, 0, &ground(&open)), "a wreck");
    }

    /// A mine is for who is about to drive over it.
    #[test]
    fn a_mine_is_for_a_car_that_follows_close() {
        let followed_by = |place, speed| {
            let mut cars = [car(0, (200.0, 200.0)), car(1, place)];
            cars[1].speed = speed;
            followed(&cars, 0)
        };
        assert!(followed_by((203.0, 250.0), 2.2));
        assert!(!followed_by((203.0, 250.0), 1.0), "falling back");
        assert!(!followed_by((230.0, 250.0), 2.2), "on another line");
        assert!(!followed_by((203.0, 330.0), 2.2), "far behind");
    }
}
