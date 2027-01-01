//! What the tests that draw whole races share.

#![allow(dead_code, reason = "each test has its own use for them")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use deadrally_core::world::BoardsPicture;
use deadrally_core::{Game, InputEvent, Key};
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::{DATA_ENV_VAR, HdPicture, RacePanel, Sky, locate};
use deadrally_view3d::{Adapters, Models, Shape, View3d};

pub const SIZE: [u32; 2] = [1536, 960];
pub const FRAME: Duration = Duration::from_nanos(16_666_667);

pub fn press(game: &mut Game, key: Key) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
}

pub fn run(game: &mut Game, ticks: usize) {
    for _ in 0..ticks {
        game.tick();
    }
}

/// A game with the look of the real one, waiting in the main menu.
pub fn game() -> Game {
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
    game
}

/// The player's own models, from `DEADRALLY_MODELS`.
pub fn models() -> Models {
    match std::env::var_os("DEADRALLY_MODELS") {
        Some(dir) => Models::load(Path::new(&dir)).0,
        None => Models::default(),
    }
}

pub fn view() -> View3d {
    let view = View3d::new(Adapters::Any, &models()).unwrap_or_else(|error| panic!("{error}"));
    println!("on {}", view.name());
    view
}

/// What a frame came to: its picture, how light it is all in all, and the player's paint.
pub struct Drawn {
    pub picture: Vec<u8>,
    pub light: u32,
    pub paint: [u8; 3],
}

/// Whether a pixel is of this paint, in whatever light.
pub fn is_painted(pixel: [u8; 3], paint: [u8; 3]) -> bool {
    let [pixel, paint] = [pixel, paint].map(|colour| colour.map(f32::from));
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let long = dot(pixel, pixel).sqrt();
    long > 60.0 && dot(pixel, paint) > 0.985 * long * dot(paint, paint).sqrt()
}

/// The frame that shows now, if the race gives its world: as the game's own loop has it.
pub fn frame(
    game: &mut Game,
    view: &mut View3d,
    boards: &mut BoardsPicture,
    at: f64,
) -> Option<Drawn> {
    game.prepare_world(true);
    if let Some((track, ground)) = game.world_ground() {
        let take = |view: &mut View3d| {
            let whole = view.take_ground(track, &ground);
            whole.unwrap_or_else(|error| panic!("{error}"))
        };
        // The track's looks are made at a thread's own pace, and a test's race is faster than a player's.
        while !take(view) {
            std::thread::sleep(FRAME / 8);
        }
        game.show_world(true);
    }
    game.draw_between(at);
    game.world_boards()?.write(boards);
    let now = game.world()?;
    let shape = Shape {
        size: SIZE,
        left: now.world.view.left as f32 / boards.width as f32,
        elapsed: FRAME.as_secs_f32(),
    };
    let paint = now.world.cars[now.world.view.player].paint;
    let small = |small| game.small_picture(small);
    let drawn = view.draw(now.world, &now.ground, &small, shape);
    drawn.unwrap_or_else(|error| panic!("{error}"));
    let picture = view.read(|pixels| {
        let mut whole = vec![0; (SIZE[0] * SIZE[1] * 4) as usize];
        let (left, across) = (pixels.left as usize * 4, SIZE[0] as usize * 4);
        let rows = whole.chunks_mut(across);
        for (row, from) in rows.zip(pixels.bytes.chunks(pixels.row)) {
            row[left..].copy_from_slice(&from[..across - left]);
        }
        whole
    });
    let picture = picture.unwrap_or_else(|error| panic!("{error}"));
    let free = SIZE[0] as usize * 4 * 256 / 1536;
    let pixels = picture.chunks(SIZE[0] as usize * 4).flat_map(|row| {
        let pixels = row[free..].as_chunks::<4>().0.iter().step_by(7);
        pixels.map(|pixel| pixel[..3].iter().map(|&c| u32::from(c)).sum::<u32>())
    });
    let light: Vec<u32> = pixels.collect();
    let light = light.iter().sum::<u32>() / light.len() as u32;
    Some(Drawn {
        picture,
        light,
        paint,
    })
}

/// That frame with the boards, and the same moment from above beside it, as `NAME.png` and
/// `NAME-above.png`.
pub fn keep(game: &mut Game, look: &Path, name: &str, (frame, boards): (&[u8], &BoardsPicture)) {
    save(&look.join(format!("{name}.png")), frame, boards);
    game.show_world(false);
    let above = game.frame();
    let mut bytes = vec![0; above.width as usize * above.height as usize * 4];
    above.write_rgba(&mut bytes);
    let size = [above.width, above.height];
    save_as_it_is(&look.join(format!("{name}-above.png")), &bytes, size);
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
