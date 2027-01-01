//! What a player would notice, on a circuit of two straights and two half rounds.

use std::f32::consts::{FRAC_PI_2, PI};

use super::road::{far, heading};
use super::*;

pub(super) const FRAME: f32 = 1.0 / 60.0;
/// The straights lie this far to either side of the middle and are twice this long.
const BEND: f32 = 20.0;
const LONG: f32 = 50.0;

/// Up on the right, round to the left, down on the left and round again, a metre a point.
fn road() -> Vec<[f32; 2]> {
    let up = (0..100).map(|i| [BEND, i as f32 - LONG]);
    let down = (0..100).map(|i| [-BEND, LONG - i as f32]);
    let round = |from: f32| {
        (0..63).map(move |i| {
            let a = from + PI * i as f32 / 63.0;
            [
                BEND * a.cos(),
                if from == 0.0 { LONG } else { -LONG } + BEND * a.sin(),
            ]
        })
    };
    up.chain(round(0.0)).chain(down).chain(round(PI)).collect()
}

/// A house without a floor, its walls and roof facing outwards.
pub(super) fn house([x0, y0]: [f32; 2], [x1, y1]: [f32; 2], high: f32) -> Vec<solid::Triangle> {
    let c = |x, y, z| [x, y, z];
    let quads = [
        [
            c(x0, y0, 0.0),
            c(x1, y0, 0.0),
            c(x1, y0, high),
            c(x0, y0, high),
        ],
        [
            c(x1, y0, 0.0),
            c(x1, y1, 0.0),
            c(x1, y1, high),
            c(x1, y0, high),
        ],
        [
            c(x1, y1, 0.0),
            c(x0, y1, 0.0),
            c(x0, y1, high),
            c(x1, y1, high),
        ],
        [
            c(x0, y1, 0.0),
            c(x0, y0, 0.0),
            c(x0, y0, high),
            c(x0, y1, high),
        ],
        [
            c(x0, y0, high),
            c(x1, y0, high),
            c(x1, y1, high),
            c(x0, y1, high),
        ],
    ];
    quads
        .iter()
        .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
        .collect()
}

pub(super) fn cameras(objects: Vec<Vec<solid::Triangle>>) -> Cameras {
    Cameras::new(Circuit::new(objects, road()))
}

pub(super) fn on_road(cameras: &Cameras, metres: f32, speed: f32) -> Car {
    let road = &cameras.circuit.road;
    let along = metres / road.step;
    Car {
        at: road.at(along),
        heading: road.heading(along),
        speed,
        put: false,
        is_out: false,
    }
}

fn looks(shot: &Shot) -> f32 {
    heading([0, 1].map(|k| shot.target[k] - shot.eye[k]))
}

/// Whether `at` is in a picture 1.6 times as wide as high.
fn shows(shot: &Shot, at: [f32; 3]) -> bool {
    let into = solid::less(shot.target, shot.eye);
    let right = solid::cross(into, shot.up);
    let up = solid::cross(right, into);
    let off = solid::less(at, shot.eye);
    let part = |axis: [f32; 3]| solid::dot(off, axis) / solid::dot(axis, axis).sqrt();
    let half = part(into) * (shot.lens / 2.0).tan();
    half > 0.0 && part(right).abs() < half && part(up).abs() < half / ACROSS
}

const ACROSS: f32 = 1.6;

/// The race and the player's time gone by for so long.
pub(super) fn moment(car: &Car, time: f32) -> Moment {
    Moment {
        car: *car,
        race: time,
        time,
        above: car.at,
        seat: [0.45, 1.4],
        across: ACROSS,
        bar: 0.0,
    }
}

const VIEWS: [View; 3] = [View::High, View::Chase, View::Bonnet];

/// The car whirls round at a full turn a second while it slides on up the straight.
#[test]
fn a_spin_turns_the_car_and_not_the_view() {
    let cameras = cameras(Vec::new());
    for view in VIEWS {
        let mut camera = Camera::new(view);
        for i in 0..60 {
            let mut car = on_road(&cameras, 20.0 + 25.0 * FRAME * i as f32, 25.0);
            car.heading = TAU * i as f32 * FRAME;
            let turned = turned(0.0, looks(&camera.follow(&moment(&car, FRAME), &cameras)));
            assert!(turned.abs() < 0.05, "{view:?} frame {i}: {turned}");
        }
    }
}

#[test]
fn a_bend_is_looked_into_before_the_car_is_there() {
    let cameras = cameras(Vec::new());
    for view in VIEWS {
        let mut camera = Camera::new(view);
        let mut turned = 0.0;
        for i in 0..240 {
            let car = on_road(&cameras, 25.0 * FRAME * i as f32, 25.0);
            turned = looks(&camera.follow(&moment(&car, FRAME), &cameras));
        }
        // Where the straight ends: to the left.
        assert!(turned > 0.05 && turned < 0.8, "{view:?}: {turned}");
    }
}

/// On the grid again: at once as if it had always been there, not flying over the track.
#[test]
fn a_car_put_elsewhere_has_its_camera_there_at_once() {
    let cameras = cameras(Vec::new());
    for view in VIEWS {
        let mut camera = Camera::new(view);
        for i in 0..200 {
            camera.follow(
                &moment(&on_road(&cameras, 20.0 * FRAME * i as f32, 20.0), FRAME),
                &cameras,
            );
        }
        let put = Car {
            put: true,
            ..on_road(&cameras, 210.0, 0.0)
        };
        let there = camera.follow(&moment(&put, FRAME), &cameras);
        assert_eq!(
            there,
            Camera::new(view).follow(&moment(&put, FRAME), &cameras)
        );
    }
}

/// A high house at the outside of the bend, where the arm swings to, and one within it.
#[test]
fn the_eye_is_never_in_a_house_and_the_car_never_lost() {
    let outside = house([28.0, 45.0], [45.0, 85.0], 30.0);
    let inside = house([-11.0, 30.0], [11.0, 60.0], 30.0);
    let cameras = cameras(vec![outside, inside]);
    for view in VIEWS {
        let mut camera = Camera::new(view);
        for i in 0..600 {
            let mut car = on_road(&cameras, 25.0 * FRAME * i as f32, 25.0);
            // Over the whole road's width.
            car.at[0] += 5.0 * (i as f32 * 0.05).sin();
            let shot = camera.follow(&moment(&car, FRAME), &cameras);
            let [x, y, _] = shot.eye;
            let within = |a: [f32; 2], b: [f32; 2]| x > a[0] && x < b[0] && y > a[1] && y < b[1];
            assert!(
                !within([28.0, 45.0], [45.0, 85.0]) && !within([-11.0, 30.0], [11.0, 60.0]),
                "{view:?} frame {i}: {:?}",
                shot.eye
            );
            let body = [car.at[0], car.at[1], MIDDLE];
            assert!(
                shows(&shot, body) || shot.hides_car,
                "{view:?} frame {i}: {shot:?}"
            );
        }
    }
}

/// A roof over the whole width of the straight, open at both ends, only seen from above.
#[test]
fn the_chase_goes_under_a_roof_with_the_car() {
    let roof = house([10.0, -20.0], [30.0, 20.0], 3.6);
    let cameras = cameras(vec![roof[8..].to_vec()]);
    let mut camera = Camera::new(View::Chase);
    for i in 0..200 {
        let car = on_road(&cameras, 25.0 * FRAME * i as f32, 25.0);
        let eye = camera.follow(&moment(&car, FRAME), &cameras).eye;
        assert!(
            eye[2] < 3.55 || !(-20.0..20.0).contains(&eye[1]),
            "frame {i}: {eye:?}"
        );
    }
}

/// The frames come as they like: one in thirty takes as long as seven.
#[test]
fn late_frames_have_the_same_camera() {
    let cameras = cameras(Vec::new());
    for view in VIEWS {
        let (mut even, mut late) = (Camera::new(view), Camera::new(view));
        let mut waited = 0.0;
        for i in 0..900 {
            let car = on_road(&cameras, 25.0 * FRAME * i as f32, 25.0);
            let a = even.follow(&moment(&car, FRAME), &cameras);
            waited += FRAME;
            if !(3..9).contains(&(i % 30)) {
                let b = late.follow(&moment(&car, waited), &cameras);
                waited = 0.0;
                let off = turned(looks(&a), looks(&b)).to_degrees();
                assert!(off.abs() < 3.0, "{view:?} frame {i}: {off}");
            }
        }
    }
}

#[test]
fn a_car_that_goes_the_other_way_round_is_believed_soon() {
    let cameras = cameras(Vec::new());
    for view in VIEWS {
        let mut camera = Camera::new(view);
        camera.follow(&moment(&on_road(&cameras, 60.0, 0.0), FRAME), &cameras);
        let mut turned = 0.0;
        for i in 0..170 {
            let mut car = on_road(&cameras, 60.0 - 15.0 * FRAME * i as f32, 15.0);
            car.heading += PI;
            turned = looks(&camera.follow(&moment(&car, FRAME), &cameras));
        }
        assert!(super::turned(PI, turned).abs() < 0.1, "{view:?}: {turned}");
    }
}

/// Against the kerb and across the road: who drives has to see where the nose points, to steer out of it.
/// It comes round to that gently and once, does not stir while the nose goes to and fro there, and the
/// road leads again once the car drives; a spin at speed, and a car that has finished or is a wreck, it
/// lets lie as they lie.
#[test]
fn a_car_stuck_across_the_road_is_not_seen_from_its_side() {
    let cameras = cameras(Vec::new());
    for view in [View::High, View::Chase] {
        for (across, is_out) in [
            (1.0, false),
            (1.7, false),
            (-1.7, false),
            (1.7, true),
            (3.0, true),
        ] {
            let mut camera = Camera::new(view);
            let mut follow = |car: Car| looks(&camera.follow(&moment(&car, FRAME), &cameras));
            for i in 0..60 {
                follow(on_road(&cameras, 10.0 + 20.0 * FRAME * i as f32, 20.0));
            }
            let mut stands = on_road(&cameras, 30.0, 0.0);
            (stands.heading, stands.is_out) = (across, is_out);
            let nose = |looks: f32| turned(looks, across).to_degrees().abs();
            let mut last = follow(stands);
            let side = nose(last);
            for i in 1..240 {
                let now = follow(stands);
                let by = turned(last, now).to_degrees() * across.signum();
                assert!(
                    (-0.1..1.5).contains(&by),
                    "{view:?} {across} frame {i}: {by}"
                );
                assert!(
                    i > 30 || (nose(now) - side).abs() < 3.0,
                    "{view:?}: at once"
                );
                last = now;
            }
            let seen = if is_out { side } else { 45.0 };
            assert!((nose(last) - seen).abs() < 2.0, "{view:?} {across}: {last}");
            if is_out {
                continue;
            }
            for i in 0..90 {
                let to_and_fro = across + 0.05 * (i as f32 * 0.3).sin();
                let car = Car {
                    heading: to_and_fro,
                    ..stands
                };
                let by = turned(last, follow(car)).to_degrees().abs();
                assert!(by < 3.5, "{view:?} frame {i}: {by}");
            }
            for i in 0..90 {
                last = follow(on_road(&cameras, 30.0 + 15.0 * FRAME * i as f32, 15.0));
            }
            assert!(turned(0.0, last).abs() < 0.1, "{view:?}: {last}");
        }
    }
}

/// From each view to each: no jump on the way, and there after the change.
#[test]
fn a_change_of_view_goes_there_without_a_jump() {
    let cameras = cameras(Vec::new());
    for from in VIEWS {
        for to in VIEWS.into_iter().filter(|&to| to != from) {
            let mut camera = Camera::new(from);
            let car = |i: usize| on_road(&cameras, 25.0 * FRAME * i as f32, 25.0);
            let mut last = camera.follow(&moment(&car(0), FRAME), &cameras);
            let mut straight = Camera::new(to);
            for i in 1..200 {
                if i == 60 {
                    camera.show(to);
                }
                let shot = camera.follow(&moment(&car(i), FRAME), &cameras);
                let step = far([shot.eye[1], shot.eye[2]], [last.eye[1], last.eye[2]]);
                assert!(step < 1.5, "{from:?} to {to:?} frame {i}: {step}");
                last = shot;
                let there = straight.follow(&moment(&car(i), FRAME), &cameras);
                assert!(i < 60 || i < 110 || far3(there.eye, shot.eye) < 0.2, "{i}");
            }
        }
    }
}

/// A knock has the car three metres aside at once, and the camera comes after it: whoever looks over the
/// bonnet has it before them all the time, and never sees their own car from outside.
#[test]
fn a_knock_does_not_throw_the_eye_out_of_the_car() {
    let cameras = cameras(Vec::new());
    let mut camera = Camera::new(View::Bonnet);
    for i in 0..90 {
        let mut car = on_road(&cameras, 10.0 + 20.0 * FRAME * i as f32, 20.0);
        car.at[0] -= if i < 40 { 0.0 } else { 3.0 };
        let shot = camera.follow(&moment(&car, FRAME), &cameras);
        assert!(shot.hides_car, "frame {i}");
    }
}

/// A car that turns on the spot at the foot of a wall has the camera of Chase close to it, over its roof or
/// beside it: all of it is to be seen there. It was now whole and now a bonnet alone.
#[test]
fn from_close_by_the_whole_car_is_seen() {
    let cameras = cameras(vec![house([BEND + 1.2, -60.0], [60.0, 60.0], 30.0)]);
    let mut nearest = f32::MAX;
    for (start, way) in [(0.0, 1.0), (4.5, 1.0), (1.5, -1.0), (3.0, -1.0)] {
        let mut camera = Camera::new(View::Chase);
        for i in 0..300 {
            let car = Car {
                heading: start + way * 0.03 * i as f32,
                ..on_road(&cameras, 50.0, 0.0)
            };
            let shot = camera.follow(&moment(&car, FRAME), &cameras);
            nearest = nearest.min(far3(shot.eye, [car.at[0], car.at[1], MIDDLE]));
            assert!(!shot.hides_car, "{start} {way}, frame {i}: {:?}", shot.eye);
        }
    }
    assert!(nearest < 2.0, "{nearest}");
}

/// A track whose guide leads nowhere has no road: the camera goes by the car.
#[test]
fn without_a_road_it_follows_the_car() {
    let cameras = Cameras::new(Circuit::new(Vec::new(), Vec::new()));
    let mut camera = Camera::new(View::Chase);
    let mut shot = None;
    for i in 0..60 {
        let at = [-20.0 * FRAME * i as f32, 0.0];
        let car = Car {
            at,
            heading: FRAC_PI_2,
            speed: 20.0,
            put: false,
            is_out: false,
        };
        shot = Some(camera.follow(&moment(&car, FRAME), &cameras));
    }
    assert!((looks(&shot.unwrap()) - FRAC_PI_2).abs() < 0.02);
}

/// From the picture from above: the first frame is that very picture, so that none jumps, and the one
/// it ends with again.
#[test]
fn from_above_and_back_there_is_no_jump() {
    let cameras = cameras(Vec::new());
    for view in VIEWS {
        let mut camera = Camera::new(View::Above);
        // Down on the left, where the car looks the other way than the picture.
        let car = |i: usize| on_road(&cameras, 170.0 + 20.0 * FRAME * i as f32, 20.0);
        let above = |shot: &Shot, i: usize| {
            let [x, y] = car(i).at;
            far3(shot.eye, [x, y, 200.0 / 6.75]) < 1e-3
                && far3(shot.target, [x, y, 200.0 / 6.75 - 10.0]) < 1e-3
                && far3(shot.up, [0.0, 1.0, 0.0]) < 1e-3
                && shot.shakes == 0.0
        };
        let mut last = camera.follow(&moment(&car(0), FRAME), &cameras);
        assert!(above(&last, 0));
        for i in 1..240 {
            match i {
                2 => camera.show(view),
                120 => camera.show(View::Above),
                _ => {}
            }
            let shot = camera.follow(&moment(&car(i), FRAME), &cameras);
            assert!(far3(shot.eye, last.eye) < 1.6, "{view:?} frame {i}");
            assert!(far3(shot.up, last.up) < 0.15, "{view:?} frame {i}");
            assert!(
                (shot.shakes - last.shakes).abs() < 0.1,
                "{view:?} frame {i}"
            );
            assert!(i != 119 || shot.shakes == 1.0, "{view:?}");
            last = shot;
        }
        assert!(above(&last, 239) && !camera.is_changing(), "{view:?}");
    }
}

/// V twice in a row: from where the camera is, not from where the first change would have ended.
#[test]
fn a_change_in_the_middle_of_another_does_not_jump() {
    let cameras = cameras(Vec::new());
    let mut camera = Camera::new(View::High);
    let car = |i: usize| on_road(&cameras, 25.0 * FRAME * i as f32, 25.0);
    let mut last = camera.follow(&moment(&car(0), FRAME), &cameras);
    for i in 1..120 {
        match i {
            30 => camera.show(View::Chase),
            45 => camera.show(View::Bonnet),
            _ => {}
        }
        let shot = camera.follow(&moment(&car(i), FRAME), &cameras);
        assert!(far3(shot.eye, last.eye) < 1.6, "frame {i}");
        last = shot;
    }
}

/// In a pause nothing moves, but for a change of the view the player asks for in it.
#[test]
fn in_a_pause_only_a_change_goes_on() {
    let cameras = cameras(Vec::new());
    let mut camera = Camera::new(View::High);
    // In a bend, where it would still turn.
    let car = |i: usize| on_road(&cameras, 60.0 + 25.0 * FRAME * i as f32, 25.0);
    for i in 0..100 {
        camera.follow(&moment(&car(i), FRAME), &cameras);
    }
    let paused = Moment {
        race: 0.0,
        ..moment(&car(99), FRAME)
    };
    let before = camera.follow(&paused, &cameras);
    for _ in 0..60 {
        assert_eq!(camera.follow(&paused, &cameras), before);
    }
    camera.show(View::Chase);
    for _ in 0..60 {
        camera.follow(&paused, &cameras);
    }
    let after = camera.follow(&paused, &cameras);
    assert!(after.eye[2] < 8.0 && !camera.is_changing(), "{after:?}");
}

/// A wall that comes up behind the car on its way round a corner: the camera glides in front of it.
#[test]
fn the_chase_glides_before_a_wall_it_sees_coming() {
    let cameras = cameras(vec![house([21.0, 30.0], [45.0, 50.0], 30.0)]);
    let mut camera = Camera::new(View::Chase);
    let mut last: Option<f32> = None;
    for i in 0..400 {
        let mut car = on_road(&cameras, 20.0 * FRAME * i as f32, 20.0);
        // Along the road's outer side.
        car.at[0] -= if car.at[1] > 25.0 { 0.0 } else { 2.0 };
        let shot = camera.follow(&moment(&car, FRAME), &cameras);
        let far = far3(shot.eye, [car.at[0], car.at[1], MIDDLE]);
        if let Some(last) = last.replace(far) {
            assert!((far - last).abs() < 0.8, "frame {i}: {last} to {far}");
        }
    }
}

/// V beside a tower that the way to the picture from above, and back from there, leads through: the player
/// would lose the car behind its walls, and see the camera leap out of them.
#[test]
fn on_the_way_past_a_tower_the_car_is_seen_and_the_eye_gets_back_gently() {
    let cameras = cameras(vec![house([-17.0, -12.0], [-9.0, 12.0], 14.0)]);
    for view in VIEWS {
        let mut camera = Camera::new(view);
        // Down on the left, where the camera turns half round on its way.
        let car = on_road(&cameras, 213.0, 0.0);
        let at = [car.at[0], car.at[1], ROOF];
        assert!(car.at[0] < -19.0 && car.at[1].abs() < 2.0, "{car:?}");
        let (mut last, mut hidden) = (None::<Shot>, 0);
        for i in 0..240 {
            match i {
                40 => camera.show(View::Above),
                140 => camera.show(view),
                _ => {}
            }
            let shot = camera.follow(&moment(&car, FRAME), &cameras);
            assert!(!cameras.circuit.solid.is_within(shot.eye), "{view:?} {i}");
            // Near by it is over the car, or hardly off its roof.
            let hides = !cameras.circuit.solid.is_clear(at, shot.eye);
            hidden += usize::from(hides && shot.see_through < 1.5 && !shot.hides_car);
            if let Some(last) = last {
                let out = (far3(at, shot.eye) - far3(at, last.eye)).abs();
                assert!(out < 2.0, "{view:?} frame {i}: {out} m");
            }
            last = Some(shot);
        }
        assert!(hidden < 4, "{view:?}: {hidden} frames");
    }
}

/// The picture from above looks ahead of the car, over a tower beside it that stays in the way all the time:
/// the camera leaves the car at last all the same, and does not leap there nor lose the car behind the
/// tower. Nor does it with another V at any moment of that.
#[test]
fn a_tower_that_stays_in_the_way_is_passed_without_a_leap() {
    let cameras = cameras(vec![house([-17.0, -12.0], [-9.0, 12.0], 14.0)]);
    let solid = &cameras.circuit.solid;
    let mut within = Vec::new();
    for view in VIEWS {
        let mut ends = None;
        for again in std::iter::once(None).chain((41..150).map(Some)) {
            let mut camera = Camera::new(view);
            let car = on_road(&cameras, 213.0, 0.0);
            let at = [car.at[0], car.at[1], ROOF];
            let moment = Moment {
                above: [car.at[0] + 10.0, car.at[1]],
                ..moment(&car, FRAME)
            };
            let (mut last, mut hidden) = (None::<Shot>, 0);
            for i in 0..300 {
                if i == 40 {
                    camera.show(View::Above);
                } else if Some(i) == again {
                    camera.show(View::High);
                }
                let shot = camera.follow(&moment, &cameras);
                let hides = !solid.is_clear(at, shot.eye) && camera.is_changing();
                hidden += usize::from(hides && shot.see_through < 1.5 && !shot.hides_car);
                if let Some(last) = last {
                    let step = far3(shot.eye, last.eye);
                    assert!(step < 2.5, "{view:?}, {again:?}, frame {i}: {step} m");
                }
                if again.is_none() && i > 40 {
                    within.extend(solid.is_within(shot.eye).then_some(i));
                    ends = ends.or((!camera.is_changing()).then_some(i));
                }
                last = Some(shot);
            }
            // As it hands over to that picture, where the tower hides the car too, and comes back from it.
            let most = if again.is_some() { 18 } else { 10 };
            assert!(hidden < most, "{view:?}, {again:?}: {hidden} frames");
            assert!(!camera.is_changing(), "{view:?}, {again:?}");
        }
        assert!(ends.is_some_and(|i| i < 150), "{view:?}: {ends:?}");
    }
    // Some of them do go through the tower, and another V comes then too.
    assert!(!within.is_empty() && within.iter().all(|&i| i < 150));
}

/// Past a wall that only some of the looks ahead see: the eye comes nearer to the car once and goes back once,
/// and not to and fro with every look.
#[test]
fn a_wall_ahead_does_not_shake_the_eye() {
    for (deep, high) in [(4.0, 9.0), (12.0, 9.0), (12.0, 14.0)] {
        let cameras = cameras(vec![house([-28.0, -deep], [-24.0, deep], high)]);
        for (view, speed) in VIEWS.into_iter().flat_map(|v| [(v, 0.0), (v, 15.0)]) {
            for start in 0..40 {
                let mut camera = Camera::new(View::Above);
                let (mut near, mut way, mut turns) = (1.0, 0.0, 0);
                for i in 0..140 {
                    let along = 190.0 + start as f32 + speed * FRAME * i as f32;
                    if i == 20 {
                        camera.show(view);
                    }
                    camera.follow(&moment(&on_road(&cameras, along, speed), FRAME), &cameras);
                    let step = camera.near - near;
                    if step.abs() > 0.02 && camera.is_changing() {
                        turns += usize::from(step * way < 0.0);
                        way = step;
                    }
                    near = camera.near;
                }
                assert!(
                    turns < 2,
                    "{view:?} from {start} m at {speed}: {turns} turns"
                );
            }
        }
    }
}
