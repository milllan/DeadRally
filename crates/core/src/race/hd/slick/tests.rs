//! What must hold for all of the look.

use deadrally_gamedata::image::Palette;

use super::super::super::pause;
use super::super::moment::{At, Piece};
use super::super::tests::{all_of, car, frame, smooth_or_not};
use super::super::{Arm, Hd, SCALE, Sheet, TIMES};
use super::{Extra, Hit};

/// A burning, shooting car with its turbo on beside a blast and a puff of smoke, at `at`.
fn everything(at: (f32, f32)) -> Hd {
    let mut hd = smooth_or_not(320, true);
    all_of(&mut hd, 9);
    hd.set_slick(true);
    for sheet in [Sheet::Fire, Sheet::Flames(0), Sheet::Sparks] {
        hd.enlarge_soft(sheet, &[60; 256], 0);
    }
    for _ in 0..2 {
        hd.show(None);
        frame(&mut hd, car(at, 30.0), |hd| {
            let place = (at.0 as i32, at.1 as i32);
            let arm = Arm {
                degrees: 180.0,
                across: -20.0,
                down: -17.0,
            };
            let beside = |far: i32| (place.0 + far, place.1);
            let picture = |sheet, at| Piece::Picture {
                sheet,
                which: 0,
                at,
            };
            let sparks = At::Track((beside(-60).0 * TIMES, place.1 * TIMES));
            let fire = At::Car(0, Arm::MIDDLE);
            let hit = Hit {
                shooter: 1,
                target: 0,
                spark: place,
                off: (-12.0, 0.0),
                angle: 270.0,
                players: true,
            };
            hd.headlight(0, [190.0, 170.0].map(|degrees| Arm { degrees, ..arm }));
            hd.next.pieces.extend([
                picture(Sheet::Fire, fire),
                picture(Sheet::Flames(0), At::Car(0, arm)),
                picture(Sheet::Sparks, sparks),
                Piece::Extra(Extra::Puff(beside(-100), 5)),
                Piece::Extra(Extra::Blast(beside(-125), 6)),
                Piece::Extra(Extra::Shot(0, place, Some(beside(-140)))),
                Piece::Extra(Extra::Shot(0, place, None)),
                Piece::Extra(Extra::Glow(hit, 1)),
                Piece::Extra(Extra::Spray(hit, 4)),
            ]);
        });
    }
    hd
}

/// Left of the view the status bar stays from frame to frame: light or fire that got into it
/// would stay there for good. Wherever the car is, at the track's corners too, nothing of its
/// effects comes out at another side of the picture.
#[test]
fn nothing_gets_into_the_status_bar() {
    let palette = std::array::from_fn(|entry| [entry as u8 / 4, 63 - entry as u8 / 4, 20]);
    let bar = |hd: &Hd| {
        let (width, height, pixels) = hd.shown();
        let frame = crate::Frame {
            width: width as u32,
            height: height as u32,
            pixels,
            palette: &palette,
            aspect: (4, 3),
            layer: hd.layer(),
            painting: None,
            film: None,
            sides: None,
        };
        let mut rgba = vec![0; pixels.len() * 4];
        frame.write_rgba(&mut rgba);
        let rows = rgba.chunks(width * 4);
        let bar: Vec<u8> = rows
            .flat_map(|row| &row[..64 * SCALE * 4])
            .copied()
            .collect();
        bar
    };
    let mut without = everything((200.0, 150.0));
    without.set_slick(false);
    without.draw_between(0.0);
    let clean = bar(&without);
    for at in [(200.0, 150.0), (3.0, 2.0), (399.0, 298.0), (130.0, 298.0)] {
        let mut hd = everything(at);
        for fraction in [0.0, 0.3, 0.9] {
            hd.draw_between(fraction);
            assert!(hd.layer().is_some(), "{at:?}");
            assert!(bar(&hd) == clean, "{at:?} {fraction}");
        }
    }
}

/// The key counts whatever shows the race: in the intro and the race's ends, in a pause and behind
/// the help a player sees the other look at once, and the one they chose last when the race goes
/// on. The help's own pages stay as they are.
#[test]
fn a_race_that_stands_changes_its_look_too() {
    let seen = |hd: &Hd| (hd.shown().2.to_vec(), hd.layer().cloned());
    let tile = pause::Shown {
        column: 0,
        row: 0,
        x: 90 << 16,
        y: 70 << 16,
    };
    let screens: [fn(&mut Hd, pause::Shown); 5] = [
        |_, _| {},
        |hd, _| hd.show_tilted(60.0, false),
        |hd, _| hd.show_turned((900, 200)),
        |hd, tile| hd.show_box(&[tile]),
        |hd, _| {
            hd.open_help();
            hd.show_page(&[5; 320 * 200], &Palette::BLACK);
            let page = hd.shown().2.to_vec();
            for on in [false, true] {
                hd.set_slick(on);
                assert!(hd.shown().2 == page && hd.layer().is_none());
            }
            hd.show_behind();
        },
    ];
    for (which, show) in screens.into_iter().enumerate() {
        let looks = [false, true].map(|on| {
            let mut hd = everything((200.0, 150.0));
            hd.open_box(&[b"PAUSED".to_vec()]);
            hd.set_slick(on);
            hd.stop();
            show(&mut hd, tile);
            // The help was switched on the way.
            hd.set_slick(on);
            seen(&hd)
        });
        assert!(looks[0] != looks[1], "screen {which}");
        let mut hd = everything((200.0, 150.0));
        hd.open_box(&[b"PAUSED".to_vec()]);
        hd.stop();
        show(&mut hd, tile);
        for on in [false, true, false] {
            hd.set_slick(on);
            assert!(seen(&hd) == looks[usize::from(on)], "screen {which}, {on}");
        }
    }
}
