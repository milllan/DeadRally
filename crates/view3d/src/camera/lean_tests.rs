//! Tilted beside the picture from above: who drives by that has to find here what they had there.

use std::f32::consts::TAU;

use super::tests::{FRAME, cameras, moment, on_road};
use super::*;

/// Half the rows of the picture from above, in metres on the ground.
const HALF: f32 = 100.0 * 1.2 / 6.75;

/// Where a place shows in a picture, in halves of it to the right and up; and how large a metre across is.
fn shows(shot: &Shot, at: [f32; 3], across: f32) -> [f32; 3] {
    let unit = |v: [f32; 3]| {
        let long = solid::dot(v, v).sqrt();
        v.map(|part| part / long)
    };
    let into = unit(solid::less(shot.target, shot.eye));
    let right = unit(solid::cross(into, shot.up));
    let up = solid::cross(right, into);
    let off = solid::less(at, shot.eye);
    let far = solid::dot(off, into) * (shot.lens / 2.0).tan();
    [
        solid::dot(off, right) / far,
        solid::dot(off, up) / far * across,
        1.0 / far,
    ]
}

/// A car so far off the middle of the picture from above, on a picture `across` times as wide as high.
fn off_middle(off: [f32; 2], across: f32) -> Moment {
    let car = on_road(&cameras(Vec::new()), 30.0, 20.0);
    Moment {
        above: [car.at[0] - off[0], car.at[1] - off[1]],
        across,
        ..moment(&car, FRAME)
    }
}

/// Wherever the car is in the picture from above, at speed with the look ahead at its most, in the middle
/// without, or at the track's side: it is there in Tilted too and about as large, and the road is in sight as
/// far to every side, down the picture too, where a camera that leans shows less.
#[test]
fn tilted_shows_all_that_the_picture_from_above_shows() {
    let cameras = cameras(Vec::new());
    for across in [4.0 / 3.0, 1.6, 21.0 / 9.0] {
        for place in (0..81).map(|at| [at % 9, at / 9].map(|k| k as f32 / 4.0 - 1.0)) {
            let sides = [HALF * across, HALF];
            let off = [0, 1].map(|k| place[k] * 0.9 * sides[k]);
            let moment = off_middle(off, across);
            let shot = Camera::new(View::Tilted).follow(&moment, &cameras);
            let [x, y] = moment.car.at;
            let [right, up, size] = shows(&shot, [x, y, 0.0], across);
            let from_above = [0, 1].map(|k| off[k] / sides[k]);
            assert!((up - from_above[1]).abs() < 1e-3, "{place:?}: {up}");
            assert!((right - from_above[0]).abs() < 0.07, "{place:?}: {right}");
            let size = size * sides[0];
            assert!((0.9..1.001).contains(&size), "{place:?}: {size}");

            for to in (0..32).map(|k| k as f32 * TAU / 32.0) {
                let way = [to.sin(), to.cos()];
                let until =
                    |k: usize| (sides[k] - off[k] * way[k].signum()) / way[k].abs().max(1e-6);
                let far = until(0).min(until(1));
                let end = [x + way[0] * far, y + way[1] * far, 0.0];
                let [right, up, size] = shows(&shot, end, across);
                let most = 1.0 + 1e-3;
                assert!(
                    right.abs() < most && up.abs() < most,
                    "{across} {place:?}: {far} m to {to} are at {right}, {up}"
                );
                // At the top of the picture as at its foot.
                let size = size * sides[0];
                assert!((0.89..1.001).contains(&size), "{place:?} {to}: {size}");
            }
        }
    }
}

/// North is up, whatever the car does; and the picture is the one of this frame, with nothing of those before
/// in it that would lag behind the car or float after it.
#[test]
fn tilted_never_turns_and_never_lags() {
    let cameras = cameras(Vec::new());
    for view in [View::Tilted, View::Above] {
        let mut camera = Camera::new(view);
        for i in 0..600 {
            let mut car = on_road(&cameras, 25.0 * FRAME * i as f32, 25.0);
            // Into a spin, to a stand across the road, and knocked aside.
            car.heading += if i > 200 { i as f32 * 0.1 } else { 0.0 };
            car.speed = if i > 400 { 0.0 } else { 25.0 };
            car.at[0] += if i % 90 > 45 { 3.0 } else { 0.0 };
            let moment = moment(&car, FRAME);
            let shot = camera.follow(&moment, &cameras);
            assert!(shot.up[0] == 0.0 && shot.up[1] > 0.9, "{i}: {:?}", shot.up);
            assert_eq!(shot.target[0], shot.eye[0], "{i}");
            let first = Camera::new(view).follow(&moment, &cameras);
            assert_eq!(
                (shot.eye, shot.lens),
                (first.eye, first.lens),
                "{view:?} {i}"
            );
            // That of above has the shake in its place.
            assert_eq!(shot.shakes, 0.0);
        }
    }
}

/// V from above: the picture leans back under the car, which stays where it is, and turns no way.
#[test]
fn from_above_to_tilted_the_car_stays_where_it_is() {
    let cameras = cameras(Vec::new());
    let moment = off_middle([-9.0, 8.0], 1.6);
    let [x, y] = moment.car.at;
    let mut camera = Camera::new(View::Above);
    let first = camera.follow(&moment, &cameras);
    for (to, seconds) in [(View::Tilted, 0.7), (View::Above, 0.7)] {
        let mut last = camera.follow(&moment, &cameras);
        camera.show(to);
        assert!(camera.is_changing());
        for i in 0..(seconds / FRAME) as usize {
            let shot = camera.follow(&moment, &cameras);
            let [then, now] = [last, shot].map(|shot| shows(&shot, [x, y, 0.0], 1.6));
            let [was, is] = [first, shot].map(|shot| shows(&shot, [x, y, 0.0], 1.6));
            assert!((was[1] - is[1]).abs() < 1e-3, "{to:?} {i}: {is:?}");
            // Across the picture's middle counts, not the car: that is a hundredth of its width.
            assert!((was[0] - is[0]).abs() < 0.03, "{to:?} {i}: {is:?}");
            assert!((then[2] / now[2] - 1.0).abs() < 0.02, "{to:?} {i}");
            assert!(shot.up[0] == 0.0 && shot.target[0] == shot.eye[0]);
            last = shot;
        }
        assert!(!camera.is_changing(), "{to:?}");
    }
    let last = camera.follow(&moment, &cameras);
    // It stands by now.
    let goes = last.goes;
    assert_eq!(last, Shot { goes, ..first });
}

/// From far off with a narrow lens to near by with a wide one: the car goes on being in the picture, and gets
/// larger all the way, where it would be a dot in the middle of it if both changed evenly. Also with a V
/// before it has leaned all the way.
#[test]
fn from_tilted_to_the_others_the_car_does_not_shrink() {
    let cameras = cameras(Vec::new());
    for to in [View::High, View::Chase] {
        for leans_for in [5, 15, 60] {
            let mut camera = Camera::new(View::Above);
            let size = |shot: &Shot, at: [f32; 2]| {
                let [right, up, size] = shows(shot, [at[0], at[1], MIDDLE], 1.6);
                assert!(right.abs() < 1.0 && up.abs() < 1.0, "{to:?}: {right}, {up}");
                size
            };
            let mut last = None;
            for i in 0..150 {
                match i {
                    1 => camera.show(View::Tilted),
                    _ if i == leans_for => camera.show(to),
                    _ => {}
                }
                // Down on the left, where the camera turns half round.
                let car = on_road(&cameras, 190.0 + 20.0 * FRAME * i as f32, 20.0);
                let now = size(&camera.follow(&moment(&car, FRAME), &cameras), car.at);
                if let Some(last) = last.replace(now) {
                    let times = now / last;
                    assert!(
                        (0.97..1.25).contains(&times),
                        "{to:?} {leans_for} {i}: {times}"
                    );
                }
            }
            assert!(!camera.is_changing());
        }
    }
}

/// What counts for nothing of the way from the eye is never more than that way: fog, puddles and smoke would be
/// behind the eye. On every flight, and with another V at any moment of it, from there to all views; also past
/// a tower that has the eye nearer to the car.
#[test]
fn on_every_flight_things_are_before_the_eye() {
    let tower = tests::house([-17.0, -12.0], [-9.0, 12.0], 14.0);
    let cameras = cameras(vec![tower]);
    let views = [
        View::Above,
        View::Tilted,
        View::High,
        View::Chase,
        View::Bonnet,
    ];
    for (from, to) in views.into_iter().flat_map(|a| views.map(|b| (a, b))) {
        for across in [4.0 / 3.0, 1.6, 21.0 / 9.0] {
            for (next, again) in views
                .into_iter()
                .flat_map(|c| [3, 11, 20, 31].map(|i| (c, i)))
            {
                let mut camera = Camera::new(from);
                for i in 0..90 {
                    match i {
                        2 => camera.show(to),
                        _ if i == 2 + again => camera.show(next),
                        _ => {}
                    }
                    let car = on_road(&cameras, 195.0 + 20.0 * FRAME * i as f32, 20.0);
                    let moment = Moment {
                        across,
                        ..moment(&car, FRAME)
                    };
                    let shot = camera.follow(&moment, &cameras);
                    let far = far3(shot.eye, [car.at[0], car.at[1], MIDDLE]);
                    let told = format!("{from:?} {to:?} {next:?} {again} {across} {i}");
                    assert!(shot.nearer >= 0.0, "{told}: {}", shot.nearer);
                    // No larger a part of the way than Tilted itself has taken off.
                    let seems = far - shot.nearer;
                    assert!(shot.nearer < far * 0.85, "{told}: {} of {far}", shot.nearer);
                    assert!(seems < 42.0, "{told}: {} of {far}", shot.nearer);
                }
            }
        }
    }
}

/// The road from above is as dark as the original painted it, and from High as bright as it has to be to see into
/// the distance. V goes from one to the other with the flight, also with another V on the way: a picture that
/// gets brighter at once is a flash.
#[test]
fn the_colours_change_with_the_flight() {
    let cameras = cameras(Vec::new());
    let wants = |view: View| f32::from(u8::from(view.is_fixed()));
    let views = [
        View::Above,
        View::Tilted,
        View::High,
        View::Chase,
        View::Bonnet,
    ];
    for (from, to) in views.into_iter().flat_map(|a| views.map(|b| (a, b))) {
        for next in views {
            let mut camera = Camera::new(from);
            let mut last = wants(from);
            for i in 0..200 {
                match i {
                    2 => camera.show(to),
                    15 => camera.show(next),
                    _ => {}
                }
                let car = on_road(&cameras, 30.0 + 20.0 * FRAME * i as f32, 20.0);
                let now = camera.follow(&moment(&car, FRAME), &cameras).as_above;
                let step = (now - last).abs();
                assert!(step < 0.06, "{from:?} {to:?} {next:?} {i}: {last} to {now}");
                last = now;
            }
            assert_eq!(last, wants(next), "{from:?} {to:?} {next:?}");
        }
    }
}

/// A car that is believed to go round the other way has the road before it behind it at once: what is seen
/// through goes over there, and does not leap. The camera knows nothing of it.
#[test]
fn what_is_seen_through_goes_over_to_the_other_way() {
    let cameras = cameras(Vec::new());
    let mut camera = Camera::new(View::Tilted);
    let (mut last, mut most, mut ways) = (None::<[f32; 2]>, 0.0f32, [0.0f32; 2]);
    for i in 0..200 {
        // Forwards, and from then on back to where it came from.
        let gone = if i < 100 { i } else { 200 - i } as f32;
        let mut car = on_road(&cameras, 20.0 + 15.0 * FRAME * gone, 15.0);
        car.heading += if i < 100 { 0.0 } else { PI };
        let shot = camera.follow(&moment(&car, FRAME), &cameras);
        let strip = [0, 1].map(|k| shot.past[1][k] - shot.past[0][k]);
        if let Some(last) = last.replace(strip) {
            most = most.max(road::far(last, strip));
        }
        ways = [ways[0].max(strip[1]), ways[1].min(strip[1])];
    }
    assert!(most < 3.2, "{most} m in a frame");
    assert!(ways[0] > 8.5 && ways[1] < -8.5, "{ways:?}");
}
