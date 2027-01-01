//! What of the effects shows at a moment: every family's pictures and lights, worked out of what has
//! been born and the race as it is. It knows no graphics chip.

use deadrally_core::world::Births;

use super::colours::Colours;
use super::ground::Ground;
use super::lights::Lights;
use super::space::{Vec3, ahead, on, place, right_of};
use super::sprites::Sprite;
use super::ways::{CarNow, Way};
use crate::air::Air;

/// Where on a car its lamps, its exhaust and its guns are, in metres from its middle on the ground:
/// ahead, to each side, and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub head: [f32; 3],
    pub tail: [f32; 3],
    pub exhaust: [f32; 3],
    pub gun_high: f32,
}

pub struct Frame<'a> {
    /// The moment, by the clock of the births.
    pub time: f32,
    pub births: &'a Births,
    pub mines: &'a [[f32; 2]],
    /// By their places on the grid, as `ways` and `bodies` are; and which is the player's.
    pub cars: &'a [CarNow],
    pub ways: &'a [Way],
    pub bodies: &'a [Body],
    pub player: usize,
    pub colours: &'a Colours,
    pub air: &'a Air,
    /// Whether the road is.
    pub wet: bool,
    pub ground: &'a Ground<'a>,
    pub eye: Vec3,
    pub sprites: Vec<Sprite>,
    pub lights: Lights,
}

impl Frame<'_> {
    /// All of them.
    pub fn work_out(&mut self) {
        // The day outshines most of a light.
        self.lights.strong = self.ground.earth.needs * (0.45 + 0.55 * self.air.lamps);
        self.tires();
        if self.wet {
            self.spray();
        } else {
            self.dust();
        }
        self.damage();
        self.lamps();
        self.fires();
        self.jets();
        self.shots();
        self.sparks();
        self.hits();
        self.mines();
        self.blasts();
    }

    /// How long ago something was born that lasts so many ticks; none if it does not show. What is of the
    /// tick to come shows from halfway there on, as all of that tick does (`race/hd/moment.rs`,
    /// `Between`), and is new until then: a mine lies there until its blast does.
    pub(super) fn since(&self, born: u32, lasts: f32) -> Option<f32> {
        let age = self.time - born as f32;
        (-0.5..lasts).contains(&age).then(|| age.max(0.0))
    }

    /// When that was for the car it is of, whose way ends now.
    pub(super) fn when(&self, born: u32) -> f32 {
        (born as f32).min(self.time)
    }

    pub(super) fn body(&self, slot: usize) -> Body {
        self.bodies[slot]
    }
}

/// A place of a car's body: `ahead` of its middle, to its right, and up.
pub fn of_car(car: &CarNow, [forward, aside, up]: [f32; 3]) -> Vec3 {
    let front = ahead(car.angle);
    let at = place([car.x, car.y], up);
    on(on(at, front, forward), right_of(front), aside)
}

#[cfg(test)]
mod tests {
    use deadrally_core::world::{Blast, Hit, Puff, Shot, Sky, Spark, Spray, Track3d, Weather};

    use super::super::ground::Earth;
    use super::*;
    use crate::air::Land;

    const BORN: u32 = 10;

    fn all_born() -> Births {
        let at = [60.0, 60.0];
        let (born, goes) = (BORN, [1.0, -1.0]);
        let spray = |splash| Spray {
            born,
            at,
            goes,
            much: 1.0,
            splash,
        };
        Births {
            puffs: vec![Puff { born, at, goes }],
            shots: vec![Shot {
                born,
                slot: 0,
                muzzle: [0.0, -9.0],
                angle: 0.0,
                far: None,
            }],
            hits: vec![Hit {
                born,
                target: 0,
                off: [2.0, 2.0],
                angle: 30.0,
                players: true,
                sprays: true,
            }],
            sparks: vec![Spark { born, at }],
            blasts: vec![Blast { born, at }],
            spray: vec![spray(false), spray(true)],
        }
    }

    /// The numbers of all that shows of `births` and a car wrecked with them, frame by frame.
    fn shown(births: &Births, wet: bool, times: impl Iterator<Item = f32>) -> Vec<(f32, Vec<f32>)> {
        let track = Track3d {
            number: 1,
            reversed: false,
            palette: [[128; 3]; 256],
            kinds: vec![1; 128 * 128],
            size: [512, 512],
            faces: Vec::new(),
            signs: Vec::new(),
            shadows: Vec::new(),
            road: Vec::new(),
        };
        let weather = Weather {
            sky: Sky::Day,
            ticks: 0.0,
            flash: 0.0,
            water: None,
        };
        let land = Land {
            usual: 0.03,
            beyond: [0.1; 3],
        };
        let air = Air::of(&track, land, &weather);
        let colours = Colours::new(&track.palette);
        let tiles = [[0.1; 3]; 64];
        let ground = Ground {
            track: &track,
            tiles: &tiles,
            earth: Earth::new(&track, &tiles),
        };
        let body = Body {
            head: [2.0, 0.6, 0.6],
            tail: [-2.0, 0.6, 0.6],
            exhaust: [-2.0, 0.0, 0.4],
            gun_high: 0.7,
        };
        let mut way = Way::default();
        let frame = |time: f32| {
            let car = CarNow {
                x: 64.0,
                y: 64.0 - time * 0.1,
                shows: true,
                wrecked_at: (!births.blasts.is_empty() && time >= BORN as f32 - 0.5)
                    .then_some(BORN),
                ..CarNow::default()
            };
            way.goes_on(time, &car);
            let mut frame = Frame {
                time,
                births,
                mines: &[],
                cars: &[car],
                ways: std::slice::from_ref(&way),
                bodies: &[body],
                player: 0,
                colours: &colours,
                air: &air,
                wet,
                ground: &ground,
                eye: [0.0, 15.0, 0.0],
                sprites: Vec::new(),
                lights: Lights::default(),
            };
            frame.work_out();
            let mut numbers = Vec::new();
            for one in &frame.sprites {
                numbers.extend(one.at.iter().chain(&one.along).chain(&one.tint));
                numbers.extend([one.wide, one.long, one.times, one.less, one.soft]);
            }
            for light in &frame.lights.round {
                numbers.extend(light.at.iter().chain(&light.colour));
            }
            (time, numbers)
        };
        times.map(frame).collect()
    }

    /// Nothing shows before the picture has its tick, all of it does then, and at no time up to long
    /// after its end has the chip a number to draw that is none.
    #[test]
    fn what_is_born_shows_from_its_tick_to_its_end() {
        let times = || (0..1000).map(|at| 8.0 + at as f32 * 0.17);
        for wet in [false, true] {
            let (with, without) = (
                shown(&all_born(), wet, times()),
                shown(&Births::default(), wet, times()),
            );
            for ((time, with), (_, without)) in with.iter().zip(&without) {
                assert!(with.iter().all(|number| number.is_finite()), "at {time}");
                if *time < BORN as f32 - 0.5 {
                    assert!(with == without, "at {time}");
                } else if *time < BORN as f32 + 20.0 {
                    assert!(with.len() > without.len() + 100, "at {time}");
                }
            }
        }
        // Each family is there as its own tick begins to show, and not a frame sooner.
        let all = all_born();
        let none = Births::default;
        let alone = [
            Births {
                puffs: all.puffs.clone(),
                ..none()
            },
            Births {
                shots: all.shots.clone(),
                ..none()
            },
            Births {
                hits: all.hits.clone(),
                ..none()
            },
            Births {
                sparks: all.sparks.clone(),
                ..none()
            },
            Births {
                blasts: all.blasts.clone(),
                ..none()
            },
        ];
        for births in alone {
            let frames = shown(&births, false, [9.0, 9.4, 9.6, 10.0, 10.2].into_iter());
            let bare = shown(&none(), false, [9.0, 9.4, 9.6, 10.0, 10.2].into_iter());
            let more: Vec<bool> = frames.iter().zip(&bare).map(|(a, b)| a.1 != b.1).collect();
            assert_eq!(more[..2], [false; 2], "{births:?}");
            assert!(more[4], "{births:?}");
        }
    }
}
