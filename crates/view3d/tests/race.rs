//! A practice drawn in 3D from the original game's data. Needs a graphics chip, or a program that
//! pretends to be one (Mesa's lavapipe, which CONTRIBUTING.md says how to choose), and fails without
//! either. With `DEADRALLY_LOOK=DIR` it leaves pictures in that folder, for a look at them: they have
//! the original's art, so they are nobody else's to see.

use std::path::{Path, PathBuf};
use std::time::Duration;

use deadrally_core::host::Pacer;
use deadrally_core::world::BoardsPicture;
use deadrally_core::{Game, InputEvent, Key};
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::{DATA_ENV_VAR, HdPicture, RacePanel, Sky, locate};
use deadrally_view3d::{Adapters, Models, Shape, View, View3d};

const SIZE: [u32; 2] = [1536, 960];
/// The views, and how many frames each shows for before the next.
const VIEWS: [(&str, View); 4] = [
    ("tilted", View::Tilted),
    ("chase", View::Chase),
    ("bonnet", View::Bonnet),
    ("above", View::Above),
];
const FOR: u32 = 200;
const FRAME: Duration = Duration::from_nanos(16_666_667);

fn press(game: &mut Game, key: Key) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
}

fn run(game: &mut Game, ticks: usize) {
    for _ in 0..ticks {
        game.tick();
    }
}

/// The practice of the circuit on page `page`, the first being Suburbia, from its first tick, with the
/// game's own look, the computer at the wheel.
fn practice(page: usize) -> Game {
    let dir = std::env::var_os(DATA_ENV_VAR).map(PathBuf::from);
    let dir = dir.unwrap_or_else(|| panic!("{DATA_ENV_VAR} is not set"));
    let located = locate(Some(&dir), None, None).unwrap_or_else(|error| panic!("{error}"));
    let assets = Assets::load(&located.validation).unwrap_or_else(|error| panic!("{error}"));
    let config = assets.menu.default_config.clone();
    let mut game = Game::with_seed(assets, config, 7);
    game.set_wide_race(Some(384));
    game.set_hd_race(true);
    game.set_free_races(true);
    game.set_hd_picture(HdPicture {
        slick: true,
        panel: RacePanel::Sharp,
        look_ahead: 2,
        smooth_motion: true,
        keys: true,
        lap_times: true,
        shake: true,
        map: true,
        sky: Sky::Day,
        camera: deadrally_gamedata::Camera::Above,
    });
    game.quick_start();
    press(&mut game, Key::Escape);
    run(&mut game, 200);
    for key in [Key::Enter, Key::Up, Key::Up, Key::Enter] {
        press(&mut game, key);
        run(&mut game, 10);
    }
    run(&mut game, 120);
    for _ in 0..page {
        press(&mut game, Key::Right);
        run(&mut game, 2);
    }
    game.prepare_world(true);
    press(&mut game, Key::Enter);
    for _ in 0..600 {
        game.tick();
        if game.is_racing() {
            game.drive_player();
            return game;
        }
    }
    panic!("no race");
}

/// The frame with the boards laid over it, as the game shows both.
fn save(path: &Path, frame: &[u8], boards: &BoardsPicture) {
    let [width, height] = SIZE.map(|side| side as usize);
    let mut out = Vec::with_capacity(width * height * 3);
    for (at, pixel) in frame.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (at % width, at / width);
        let over =
            boards.pixels[y * boards.height / height * boards.width + x * boards.width / width];
        let part = u32::from(over[3]);
        for k in 0..3 {
            let sum = u32::from(pixel[k]) * (255 - part) + u32::from(over[k]) * part;
            out.push((sum / 255) as u8);
        }
    }
    write(path, &out, (SIZE, png::ColorType::Rgb));
}

fn save_as_it_is(path: &Path, frame: &[u8], size: [u32; 2]) {
    write(path, frame, (size, png::ColorType::Rgba));
}

fn write(path: &Path, bytes: &[u8], (size, colour): ([u32; 2], png::ColorType)) {
    let file = std::fs::File::create(path).expect("a picture");
    let mut encoder = png::Encoder::new(file, size[0], size[1]);
    encoder.set_color(colour);
    let mut writer = encoder.write_header().expect("a picture");
    writer.write_image_data(bytes).expect("a picture");
}

/// Whether a pixel is of this paint, in whatever light.
fn is_painted(pixel: [u8; 3], paint: [u8; 3]) -> bool {
    let [pixel, paint] = [pixel, paint].map(|colour| colour.map(f32::from));
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let long = dot(pixel, pixel).sqrt();
    long > 60.0 && dot(pixel, paint) > 0.985 * long * dot(paint, paint).sqrt()
}

/// Two laps of a circuit at the game's own pace: nothing fails, no frame is black or empty, and the
/// player's car is in the picture, in its paint, in every one of them.
#[test]
#[ignore = "needs game data (DEADRALLY_DATA) and a graphics chip or lavapipe"]
fn suburbia_is_drawn_from_start_to_finish() {
    let models = match std::env::var_os("DEADRALLY_MODELS") {
        Some(dir) => Models::load(Path::new(&dir)).0,
        None => Models::default(),
    };
    let look = std::env::var_os("DEADRALLY_LOOK").map(PathBuf::from);
    let every = std::env::var("DEADRALLY_EVERY").map_or(75, |every| every.parse().expect("frames"));
    let page = std::env::var("DEADRALLY_PAGE").map_or(0, |page| page.parse().expect("a page"));
    let mut view = View3d::new(Adapters::Any, &models).unwrap_or_else(|error| panic!("{error}"));
    println!("on {}", view.name());
    let mut game = practice(page);
    let (mut pacer, mut boards) = (Pacer::new(), BoardsPicture::default());
    // Each view for a while, and in between from one to the next, as V has it; or one of them.
    let one = std::env::var("DEADRALLY_VIEW").ok();
    let one = one.and_then(|name| VIEWS.into_iter().find(|(known, _)| *known == name));
    let views = one.map_or(VIEWS.to_vec(), |one| vec![one]);
    let views: Vec<View> = views.into_iter().map(|(_, view)| view).collect();
    let (mut frames, mut shown) = (0u32, 0u32);
    let seconds = if look.is_some() { 26 } else { 45 };
    while frames < 60 * seconds {
        frames += 1;
        for _ in 0..pacer.advance(FRAME.as_nanos() as u64) {
            game.tick();
        }
        game.prepare_world(true);
        if let Some((track, ground)) = game.world_ground() {
            let whole = view.take_ground(track, &ground);
            let whole = whole.unwrap_or_else(|error| panic!("{error}"));
            game.show_world(whole);
        }
        game.draw_between(pacer.fraction());
        let Some(own) = game.world_boards() else {
            continue;
        };
        own.write(&mut boards);
        let now = game.world().expect("it has boards");
        let shape = Shape {
            size: SIZE,
            left: now.world.view.left as f32 / boards.width as f32,
            elapsed: FRAME.as_secs_f32(),
            view: views[(frames / FOR) as usize % views.len()],
        };
        let small = |small| game.small_picture(small);
        let paint = now.world.cars[0].paint;
        let drawn = view.draw(now.world, &now.ground, &small, shape);
        drawn.unwrap_or_else(|error| panic!("{error}"));
        let picture = view.read(|pixels| {
            let mut whole = vec![0; (SIZE[0] * SIZE[1] * 4) as usize];
            let (left, across) = (pixels.left as usize * 4, SIZE[0] as usize * 4);
            for (row, from) in whole
                .chunks_mut(across)
                .zip(pixels.bytes.chunks(pixels.row))
            {
                row[left..].copy_from_slice(&from[..across - left]);
            }
            whole
        });
        let picture = picture.unwrap_or_else(|error| panic!("{error}"));
        shown += 1;
        if let Some(look) = &look
            && shown % every == 1
        {
            save(
                &look.join(format!("{page}-{shown:05}.png")),
                &picture,
                &boards,
            );
            // The same moment from above.
            game.show_world(false);
            let frame = game.frame();
            let mut above = vec![0; frame.width as usize * frame.height as usize * 4];
            frame.write_rgba(&mut above);
            let name = format!("{page}-{shown:05}-above.png");
            save_as_it_is(&look.join(name), &above, [frame.width, frame.height]);
        }
        let free = SIZE[0] as usize * 4 * 256 / 1536;
        let dark = picture.chunks(SIZE[0] as usize * 4).flat_map(|row| {
            let pixels = row[free..].as_chunks::<4>().0.iter().step_by(7);
            pixels.map(|pixel| pixel[..3].iter().map(|&c| u32::from(c)).sum::<u32>())
        });
        let light: Vec<u32> = dark.collect();
        let mean = light.iter().sum::<u32>() / light.len() as u32;
        assert!(mean > 15, "frame {frames} is dark: {mean}");
        let pixels = picture.as_chunks::<4>().0.iter().step_by(3);
        let painted = pixels
            .filter(|&&[r, g, b, _]| is_painted([r, g, b], paint))
            .count();
        // From above it is small, and the lamps take some of its paint.
        assert!(painted > 120, "no car in frame {frames}: {painted}");
    }
    assert!(shown > 60 * (seconds - 15), "{shown} of {frames}");
}
