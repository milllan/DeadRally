use std::sync::Arc;

use deadrally_gamedata::image::Image;

use super::super::super::intro::HUD;
use super::super::super::marks::{Stain, Wheel};
use super::super::tests::{alone, bar, car, on_track, shown, smooth_or_not};
use super::super::{HEIGHT, SCALE, Sheet};
use super::*;
use crate::Frame;
use crate::race::pause;
use crate::race::told::{LapEnd, Told};
use crate::trig::{cos, sin};
use crate::world::{BoardsPicture, Rgba, TILE};

/// The app's frame at 60 Hz, and a tick, in nanoseconds.
const FRAME: u64 = 16_666_667;

fn grey() -> Palette {
    let mut palette = Palette::BLACK;
    for (entry, rgb) in palette.0.iter_mut().enumerate() {
        *rgb = [(entry % 64) as u8, (entry / 4) as u8, 10];
    }
    palette
}

/// The ground as a view in 3D keeps it.
struct Kept {
    revisions: Vec<u32>,
    tiles: Vec<Vec<Rgba>>,
}

impl Kept {
    fn new() -> Kept {
        Kept {
            revisions: Vec::new(),
            tiles: Vec::new(),
        }
    }

    /// The tiles of `shown` for this moment, asked for as a view does.
    fn now(&mut self, shown: &Shown3d) -> Vec<Vec<Rgba>> {
        let (_, revisions) = shown.ground.revisions();
        self.revisions.resize(revisions.len(), 0);
        self.tiles.resize(revisions.len(), Vec::new());
        for (which, &revision) in revisions.iter().enumerate() {
            if self.revisions[which] != revision {
                self.revisions[which] = revision;
                self.tiles[which] = shown.ground.tile(which);
            }
        }
        let mut now = self.tiles.clone();
        for tile in &shown.world.painted {
            now[tile.which].clone_from(&tile.pixels);
        }
        now
    }
}

/// The colours the race's picture from above shows.
fn from_above(hd: &Hd) -> Vec<Rgba> {
    let (width, height, pixels) = hd.shown();
    let frame = Frame {
        width: width as u32,
        height: height as u32,
        pixels,
        palette: &grey().0,
        aspect: (4, 3),
        layer: hd.layer(),
        painting: None,
        film: None,
        sides: None,
    };
    let mut bytes = vec![0; width * height * 4];
    frame.write_rgba(&mut bytes);
    bytes.as_chunks::<4>().0.to_vec()
}

/// The race's next frame: the player's car at `at`, whose wheels all leave marks.
fn skid(hd: &mut Hd, at: (f32, f32)) {
    for number in 0..4u8 {
        for part in 0..3u8 {
            let off = (f32::from(number % 2) * 9.0, f32::from(number / 2) * 7.0);
            let wheel = Wheel {
                number: usize::from(number),
                at: [at.0 + off.0 + f32::from(part), at.1 + off.1],
                step: [1.0, 0.3],
            };
            hd.mark(wheel, Stain::Skid, f64::from(part + 1) / 3.0);
        }
    }
    hd.move_view((&[car(at, 90.0)], 0), [0.0; 2], 0, 0);
}

/// The likeliest fault of all: a view in 3D whose ground is not the painter's. Frame by frame as the
/// app asks for them, skidding in every tick, on a dry road and through the rain and out of it, asked
/// for in the middle of the race with the track half made, and at a hair before and after each mark's
/// moment.
#[test]
fn the_ground_is_the_painter_s_at_every_frame() {
    let mut painter = on_track((640, 480), 320, true);
    let all = |entry: u8| Image {
        width: 640,
        height: 480,
        pixels: vec![entry; 640 * 480],
    };
    painter.set_ground((&all(60), &all(5), &grey()), Vec::new(), None);
    let mut ours = painter.clone();
    let (mut kept, mut seen, mut pending) = (Kept::new(), 0, 0);
    let mut left = 0;
    for tick in 0..300u16 {
        for hd in [&mut painter, &mut ours] {
            // The rain's marks go after some 4 seconds: from here on they do so in the dry too.
            match tick {
                60 => hd.set_sky(deadrally_gamedata::Sky::Rain),
                90 => hd.set_sky(deadrally_gamedata::Sky::Day),
                _ => {}
            }
            let steps = if tick == 200 { 400 } else { 1 };
            for _ in 0..steps {
                hd.weather_goes_on();
            }
            let round = f64::from(tick) * 0.05;
            let at = (
                200.0 + 60.0 * cos(round) as f32,
                150.0 + 40.0 * sin(round) as f32,
            );
            // The race draws a tick ahead of what it shows.
            hd.show(None);
            skid(hd, at);
        }
        if tick == 20 {
            ours.prepare_world(true, &grey(), (1, false, &[]));
            assert!(ours.world_waits(), "half made");
        }
        if tick > 20 {
            ours.prepare_world(true, &grey(), (1, false, &[]));
            ours.show_world(true);
        }
        if ours.world_waits() {
            ours.make_wanted();
        } else {
            ours.make_far();
        }
        left += crate::TICK_NANOS;
        let mut fractions = Vec::new();
        while left >= FRAME {
            left -= FRAME;
            fractions.push(left as f64 / crate::TICK_NANOS as f64 % 1.0);
        }
        if tick % 16 == 0 {
            fractions.extend([1.0, 2.0].map(|part| part / 3.0 - 1e-9));
            fractions.extend([1.0, 2.0].map(|part| part / 3.0));
            fractions.extend([0.333_334, 0.0, 1.0]);
        }
        for fraction in fractions {
            painter.draw_between(fraction);
            ours.draw_between(fraction);
            let Some(shown) = ours.world() else {
                assert!(!ours.world_can_show());
                continue;
            };
            (seen, pending) = (seen + 1, pending + shown.world.painted.len());
            let tiles = kept.now(&shown);
            if painter.has_air() {
                // The painter's has the rain's light on it.
                continue;
            }
            let across = shown.ground.revisions().0;
            let picture = from_above(&painter);
            let (left, top) = (painter.camera.0 as usize, painter.camera.1 as usize);
            for (at, pixel) in picture.iter().enumerate() {
                let (x, y) = (left + at % painter.width, top + at / painter.width);
                let tile = &tiles[y / TILE * across + x / TILE];
                let own = tile[y % TILE * TILE + x % TILE];
                assert_eq!(own, *pixel, "({x}, {y}) in tick {tick} at {fraction}");
            }
        }
    }
    assert!(seen > 150 && pending > 300, "{seen} {pending}");
}

/// What a race that is never asked for it does is what it always did; and one asked for it and then
/// not has the same pictures again, the status bar with it, at the same moment and where it stands.
#[test]
fn the_picture_from_above_comes_back_whole() {
    let mut plain = smooth_or_not(384, true);
    let mut other = plain.clone();
    for tick in 0..60u16 {
        for hd in [&mut plain, &mut other] {
            hd.make_all();
            let at = (150.0 + f32::from(tick), 150.0);
            hd.move_view((&[car(at, 90.0)], 0), [0.0; 2], 0, 64);
            let mut board = alone();
            board.instruments.speed = usize::from(tick % 7);
            hd.status_bar(board.clone(), bar(&board));
            hd.show(None);
        }
        other.prepare_world(true, &grey(), (1, false, &[]));
        other.show_world(tick % 7 < 4);
        if tick % 20 == 19 {
            plain.stop();
            other.stop();
            other.show_world(tick % 7 >= 4);
            other.show_world(false);
        }
        plain.draw_between(0.4);
        other.draw_between(0.4);
        assert_eq!(other.world().is_some(), other.world_shows());
        if !other.world_shows() {
            assert!(from_above(&plain) == from_above(&other), "tick {tick}");
        }
    }
}

/// Who asks for the world late in a race is told the track as it was before all the marks, on the dry
/// road and where the rain has washed some out, though it was not all made as the first of them came:
/// else the view would take skid marks for the road itself.
#[test]
fn the_track_under_the_marks_is_as_it_was() {
    let mut new = on_track((640, 480), 320, true);
    let all = |entry: u8| Image {
        width: 640,
        height: 480,
        pixels: vec![entry; 640 * 480],
    };
    new.set_ground((&all(60), &all(5), &grey()), Vec::new(), None);
    let mut raced = new.clone();
    for tick in 0..120u8 {
        if tick == 60 {
            raced.set_sky(deadrally_gamedata::Sky::Rain);
        }
        for _ in 0..5 {
            raced.weather_goes_on();
        }
        raced.show(None);
        skid(&mut raced, (20.0 + 3.0 * f32::from(tick), 150.0));
    }
    for hd in [&mut new, &mut raced] {
        hd.make_all();
        hd.prepare_world(true, &grey(), (1, false, &[]));
    }
    let [new, raced] = [&new, &raced].map(|hd| hd.world_ground().expect("all is made").1);
    let mut marked = 0;
    for which in 0..new.revisions().1.len() {
        assert!(new.clean(which).is_none());
        let (now, clean) = (raced.tile(which), raced.clean(which));
        marked += usize::from(clean.as_ref().is_some_and(|clean| *clean != now));
        assert!(clean.unwrap_or(now) == new.tile(which), "tile {which}");
    }
    assert!(marked > 20, "{marked}");
}

/// Who asks for the world is told a mine's picture from the marks over it and beside it, in all the tiles
/// it lies in: as it was put down on the track with nothing else there.
#[test]
fn the_pictures_in_the_ground_are_told_from_the_marks() {
    let mut new = on_track((640, 480), 320, true);
    let mut raced = new.clone();
    // It lies over the corner of four tiles.
    let side = (TILE / SCALE) as i32;
    let corner = (side * 4 - 4, side * 6 - 4);
    let marks = |hd: &mut Hd| {
        for tick in 0..40u8 {
            hd.show(None);
            skid(hd, (20.0 + 3.0 * f32::from(tick), side as f32 * 6.0 - 3.0));
        }
        hd.show(None);
    };
    marks(&mut raced);
    for hd in [&mut new, &mut raced] {
        hd.paint_track(Sheet::Mine, &[8; 8 * 8], 0, corner);
        // The race draws its next frame, and it is in the ground for good.
        hd.move_view((&[car((200.0, 150.0), 90.0)], 0), [0.0; 2], 0, 0);
        hd.show(None);
    }
    marks(&mut raced);
    for hd in [&mut new, &mut raced] {
        hd.make_all();
        hd.prepare_world(true, &grey(), (1, false, &[]));
    }
    let [new, raced] = [&new, &raced].map(|hd| hd.world_ground().expect("all is made").1);
    let (mut pictured, mut marked) = (0, 0);
    for which in 0..new.revisions().1.len() {
        let picture = raced.pictured(which);
        assert!(picture == new.pictured(which), "tile {which}");
        let clean = raced.clean(which);
        if let Some(picture) = picture {
            assert!(picture == new.tile(which), "tile {which}");
            pictured += usize::from(Some(picture) != clean);
        } else {
            marked += usize::from(clean.is_some());
        }
    }
    assert_eq!(pictured, 4);
    assert!(marked > 4, "{marked}");
}

/// The boards over the world are those of the picture from above: opaque where there is a board, and
/// clear where the track shows. Only what changes is told, and what goes is clear again.
#[test]
fn the_boards_are_those_of_the_picture_from_above() {
    let mut hd = smooth_or_not(384, true);
    hd.make_all();
    let mut kept = BoardsPicture::default();
    let next = |hd: &mut Hd, told: bool| {
        hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, 64);
        if told {
            let time = [0, 24, 31];
            let end = LapEnd {
                time,
                gap: Some(-42),
                medal: None,
            };
            hd.tell(Told::Lap(end));
        }
        hd.status_bar(shown(), bar(&shown()));
        hd.show(None);
        hd.draw_between(0.0);
    };
    next(&mut hd, true);
    let above = from_above(&hd);
    hd.prepare_world(true, &grey(), (1, false, &[]));
    hd.show_world(true);
    next(&mut hd, true);
    let changed = hd.world_boards(&grey()).unwrap().write(&mut kept);
    assert!(!changed.is_empty());
    let bar = HUD * SCALE;
    let (mut opaque, mut clear, mut alike) = (0, 0, 0);
    for (at, (own, above)) in kept.pixels.iter().zip(&above).enumerate() {
        let x = at % hd.width;
        match own[3] {
            255 => {
                opaque += usize::from(x >= bar);
                // Of what a letter's edge is mixed of the least there is goes to the next, which on the
                // track is another one.
                let off = own.iter().zip(above).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(off < Some(16), "{own:?} for {above:?} at {x}");
                alike += usize::from(off <= Some(1));
            }
            0 => {
                clear += 1;
                assert!(x >= bar && *own == [0; 4]);
            }
            _ => assert!(x >= bar),
        }
    }
    assert!(opaque > 3_000 && clear > 900_000, "{opaque} {clear}");
    assert!(alike > bar * HEIGHT + opaque * 9 / 10, "{alike}");

    next(&mut hd, true);
    let changed = hd.world_boards(&grey()).unwrap().write(&mut kept);
    assert_eq!(changed, [], "nothing moves");
    next(&mut hd, false);
    let changed = hd.world_boards(&grey()).unwrap().write(&mut kept);
    assert!(changed.iter().all(|area| area.x >= bar && area.y < 160));
    let left = kept.pixels.iter().enumerate();
    let left = left.filter(|(at, pixel)| at % hd.width >= bar && pixel[3] > 0);
    assert_eq!(left.count(), 0);
}

/// What a power-up gave is written on the track, which a view in 3D has elsewhere than the picture from
/// above: a lap's time went missing there for a note that was nowhere near it.
#[test]
fn no_note_on_the_track_is_in_the_way_of_what_the_player_is_told() {
    let mut hd = smooth_or_not(384, true);
    hd.make_all();
    hd.prepare_world(true, &grey(), (1, false, &[]));
    hd.show_world(true);
    let mut told = |noted: bool| {
        for _ in 0..2 {
            hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, 64);
            if noted {
                // In the middle of the view from above, where the time is.
                let (x, y) = hd.camera;
                hd.note(b"$500".to_vec(), (x + 150 * TIMES, y + 10 * TIMES), 100);
            }
            hd.tell(Told::Lap(LapEnd {
                time: [0, 24, 31],
                gap: Some(37),
                medal: None,
            }));
            hd.show(None);
            hd.draw_between(0.0);
        }
        let mut kept = BoardsPicture::default();
        let boards = hd.world_boards(&grey()).expect("its boards");
        boards.write(&mut kept);
        kept.pixels
    };
    let alone = told(false);
    assert!(alone.iter().filter(|pixel| pixel[3] == 255).count() > 3_000);
    assert!(told(true) == alone);
}

/// F4 takes the pictures off the buildings and F5 the shadows off what drives through them, in 3D as
/// from above.
#[test]
fn the_world_has_the_shadows_and_the_signs_the_player_has() {
    let mut hd = smooth_or_not(384, true);
    hd.make_all();
    hd.prepare_world(true, &grey(), (1, false, &[]));
    hd.show_world(true);
    for (shadows, signs) in [(true, true), (false, true), (true, false), (false, false)] {
        hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, 64);
        if shadows {
            hd.shadows();
        }
        hd.buildings(Vec::new(), signs);
        hd.show(None);
        hd.draw_between(0.0);
        let world = hd.world().expect("it shows").world;
        assert_eq!((world.shadows, world.signs), (shadows, signs));
    }
}

/// A pause stands on the world and lays its box over the boards; the intro and the race's end tilt
/// the picture from above; the help's pages have neither.
#[test]
fn what_shows_the_race_otherwise_has_the_world_only_where_it_can() {
    let mut hd = smooth_or_not(384, true);
    hd.make_all();
    hd.prepare_world(true, &grey(), (1, false, &[]));
    hd.show_world(true);
    let mut plain = smooth_or_not(384, true);
    plain.make_all();
    for hd in [&mut hd, &mut plain] {
        for x in [200.0, 203.0] {
            hd.show(None);
            hd.move_view((&[car((x, 150.0), 0.0)], 0), [0.0; 2], 0, 64);
        }
        hd.draw_between(0.3);
    }
    let first = Arc::clone(&hd.world().expect("it moves").world.painting);
    hd.stop();
    hd.open_box(&[b"PAUSED".to_vec()]);
    let tiles = pause_tiles();
    hd.show_box(&tiles);
    let shown = hd.world().expect("a pause");
    assert_eq!(shown.world.cars[0].at, [203.0, 150.0], "the whole tick");
    assert!(!Arc::ptr_eq(&first, &shown.world.painting));
    let mut kept = BoardsPicture::default();
    hd.world_boards(&grey())
        .expect("its boards")
        .write(&mut kept);
    let opaque = kept.pixels.iter().filter(|pixel| pixel[3] == 255).count();
    assert_eq!(opaque, pause::BOX_WIDTH * pause::BOX_HEIGHT * SCALE * SCALE);

    plain.stop();
    for hd in [&mut hd, &mut plain] {
        hd.show_tilted(45.0, false);
    }
    assert!(hd.world().is_none());
    assert!(from_above(&hd) == from_above(&plain));
    hd.show_page(&[5; 384 * 200], &grey());
    assert!(hd.world().is_none());
    hd.move_view((&[car((206.0, 150.0), 0.0)], 0), [0.0; 2], 0, 64);
    hd.show(None);
    hd.draw_between(0.5);
    assert!(hd.world().is_some(), "it moves again");
}

/// A race that begins in 3D has the world from its first frame after the intro on. That was the picture
/// from above once more, after the world and the tilted picture had been painted for nothing.
#[test]
fn the_world_shows_as_soon_as_the_intro_is_over() {
    let mut hd = smooth_or_not(384, true);
    hd.make_all();
    // What the app does between its ticks and its frame.
    let wanted = |hd: &mut Hd| {
        hd.prepare_world(true, &grey(), (1, false, &[]));
        hd.show_world(true);
    };
    for tick in 0..3u8 {
        hd.move_view(
            (&[car((200.0 + f32::from(tick), 150.0), 0.0)], 0),
            [0.0; 2],
            0,
            64,
        );
        hd.show(None);
        if tick == 0 {
            hd.stop();
            hd.show_tilted(45.0, false);
        }
        wanted(&mut hd);
        hd.draw_between(0.3);
        assert_eq!(hd.world().is_some(), tick > 0, "tick {tick}");
    }
}

/// V in a pause shows the tick it stands at, which was drawn while nobody wanted the world.
#[test]
fn the_people_are_there_for_who_looks_in_a_pause() {
    let mut hd = smooth_or_not(384, true);
    hd.make_all();
    for _ in 0..2 {
        hd.move_view((&[car((200.0, 150.0), 0.0)], 0), [0.0; 2], 0, 64);
        hd.person(crate::world::Person {
            at: [190.0, 150.0],
            picture: Small::of(Sheet::Pedestrians, 0),
            kind: 0,
            angle: 0.0,
            step: 0,
            lies: false,
        });
        hd.show(None);
        hd.draw_between(0.3);
    }
    hd.stop();
    hd.prepare_world(true, &grey(), (1, false, &[]));
    hd.show_world(true);
    assert_eq!(hd.world().expect("it shows").world.people.len(), 1);
}

/// All of the box's tiles in their places.
fn pause_tiles() -> Vec<pause::Shown> {
    let columns = (0..pause::BOX_WIDTH).step_by(pause::TILE);
    let tiles = columns.flat_map(|column| {
        let rows = (0..pause::BOX_HEIGHT).step_by(pause::TILE);
        rows.map(move |row| pause::Shown {
            column,
            row,
            x: (89 + column as i32) << 16,
            y: (64 + row as i32) << 16,
        })
    });
    tiles.collect()
}

/// The world's places are those the picture from above has: the view's corner takes a car's place to
/// the pixel it is painted at, between the ticks and while the view is jolted and the status bar
/// slides. The way it steers is the way it turns.
#[test]
fn the_world_is_where_the_picture_has_it() {
    let mut hd = smooth_or_not(384, true);
    hd.make_all();
    hd.set_shake(true);
    hd.prepare_world(true, &grey(), (1, false, &[]));
    hd.show_world(true);
    for tick in 0..30u8 {
        let step = f32::from(tick);
        let at = (150.0 + 2.3 * step, 100.0 + 1.1 * step);
        let turned = car(at, 200.0 - 1.5 * step);
        hd.move_view(
            (&[turned], 0),
            [9.0, -5.0],
            5,
            64 - 2 * i32::from(tick.min(30)),
        );
        if tick == 10 {
            hd.mine_gone_off((160, 100), at);
        }
        for fraction in [0.0, 0.3, 0.7, 1.0] {
            if tick < 2 {
                break;
            }
            hd.draw_between(fraction);
            let world = hd.world().expect("the world").world;
            let car = &world.cars[0];
            let place = |axis: usize| (car.at[axis] * SCALE as f64).floor() as i32;
            let (x, y) = (
                place(0) - world.view.corner[0] + world.view.left,
                place(1) - world.view.corner[1],
            );
            let between = Between::new(&hd.last, &hd.next, fraction);
            assert_eq!((x, y), hd.in_picture(between.cars[0].quarters()));
            assert!((0..HEIGHT as i32).contains(&y));
            assert!(car.steering > 0.0, "to the right: {}", car.steering);
        }
        hd.show(None);
    }
}
