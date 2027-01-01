//! The two ways onto the screen ([`deadrally::stage`]) show the same pictures: whoever gets the one
//! is not to see that it is not the other. Each draws what the app's loop draws of the same moments, SDL's
//! renderer into a window nobody sees and the chip into a picture, and all of it is compared.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use deadrally::overlay::Overlay;
use deadrally::race3d::Race3d;
use deadrally::stage::{ALL, Creator, Stage};
use deadrally_core::host::letterbox;
use deadrally_core::{Game, InputEvent, Key};
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::{Camera, DATA_ENV_VAR, HdPicture, RacePanel, Sky, locate};
use deadrally_view3d::Adapters;
use sdl3::keyboard::Scancode;
use sdl3::render::FRect;

/// The owner's screen, on which nothing is a whole number of times as large.
const SCREEN: [u32; 2] = [2560, 1600];
/// The tick of a race in which F1 is pressed.
const FADES: u32 = 560;
const MINUTE: Duration = Duration::from_secs(60);

/// One of the two, with what it has of the race and of the notes.
struct Way {
    stage: Stage<'static>,
    race3d: Race3d<'static>,
    overlay: Overlay<'static>,
}

impl Way {
    fn new(stage: Stage<'static>) -> Way {
        let models = std::env::var_os("DEADRALLY_MODELS").map(PathBuf::from);
        let mut race3d = Race3d::new(models, 800);
        race3d.take_any_adapter();
        Way {
            stage,
            race3d,
            overlay: Overlay::default(),
        }
    }

    /// The game's own frame, as the loop shows it, and what is on the screen then.
    fn show_flat(&mut self, game: &Game, soft: bool) -> Vec<u8> {
        let frame = game.frame();
        let (width, height) = (frame.width, frame.height);
        let mut rgba = vec![0; (width * height * 4) as usize];
        frame.write_rgba(&mut rgba);
        let view = letterbox(SCREEN[0], SCREEN[1], frame.aspect);
        let stage = &mut self.stage;
        let mut sheet = stage.sheet([width, height], false).unwrap();
        let whole = [0, 0, width, height];
        stage
            .put(&mut sheet, whole, (&rgba, width as usize * 4))
            .unwrap();
        stage.clear([0; 3]);
        stage.lay(&mut sheet, (on(view), soft), ALL).unwrap();
        self.overlay.draw(stage, view).unwrap();
        self.seen()
    }

    fn show_3d(&mut self, game: &Game) -> Vec<u8> {
        let view = letterbox(SCREEN[0], SCREEN[1], game.frame().aspect);
        self.stage.clear([0; 3]);
        self.race3d.lay(&mut self.stage, on(view)).unwrap();
        self.overlay.draw(&mut self.stage, view).unwrap();
        self.seen()
    }

    fn seen(&mut self) -> Vec<u8> {
        // SDL's is read before it is shown, the chip's after.
        if self.stage.screen().is_some() {
            self.stage.present().unwrap();
        }
        self.stage.read(SCREEN).unwrap()
    }
}

fn on(view: deadrally_core::host::Viewport) -> FRect {
    let [x, y, width, height] = [view.x, view.y, view.width, view.height].map(|at| at as f32);
    FRect::new(x, y, width, height)
}

fn game(sky: Sky) -> Game {
    let dir = std::env::var_os(DATA_ENV_VAR).map(PathBuf::from);
    let dir = dir.unwrap_or_else(|| panic!("{DATA_ENV_VAR} is not set"));
    let located = locate(Some(&dir), None, None).unwrap_or_else(|error| panic!("{error}"));
    let assets = Assets::load(&located.validation).unwrap_or_else(|error| panic!("{error}"));
    let config = assets.menu.default_config.clone();
    let mut game = Game::with_seed(assets, config, 7);
    game.set_wide_race(Some(384));
    game.set_hd_race(true);
    game.set_free_races(true);
    game.sharpen_menus();
    game.set_hd_picture(HdPicture {
        slick: true,
        panel: RacePanel::Sharp,
        look_ahead: 2,
        smooth_motion: true,
        keys: true,
        lap_times: true,
        shake: true,
        map: true,
        sky,
        camera: Camera::Above,
    });
    game.quick_start();
    game
}

fn press(game: &mut Game, key: Key, ticks: usize) {
    for pressed in [true, false] {
        game.input(InputEvent::Key { key, pressed });
    }
    (0..ticks).for_each(|_| game.tick());
}

/// The practice of the circuit on `page`, the computer at the wheel.
fn practice(page: usize, sky: Sky) -> Game {
    let mut game = game(sky);
    press(&mut game, Key::Escape, 200);
    for key in [Key::Enter, Key::Up, Key::Up, Key::Enter] {
        press(&mut game, key, 10);
    }
    (0..120).for_each(|_| game.tick());
    (0..page).for_each(|_| press(&mut game, Key::Right, 2));
    press(&mut game, Key::Enter, 0);
    while !game.is_racing() {
        game.tick();
    }
    game.drive_player();
    game
}

/// How far two pictures of the screen are apart at most, of 255, and the first and the last of their columns
/// where that is more than one.
fn apart(what: &str, [one, other]: [Vec<u8>; 2]) -> (u8, Option<[usize; 2]>) {
    assert_eq!(one.len(), other.len(), "{what}");
    let (mut most, mut far): (u8, Option<[usize; 2]>) = (0, None);
    for (at, (one, other)) in one.iter().zip(&other).enumerate() {
        // A window is never see-through, whatever this byte says.
        if at % 4 == 3 {
            continue;
        }
        let by = one.abs_diff(*other);
        most = most.max(by);
        if by > 1 {
            let column = at / 4 % SCREEN[0] as usize;
            let [first, last] = far.unwrap_or([column; 2]);
            far = Some([first.min(column), last.max(column)]);
        }
    }
    let light = one.iter().map(|&at| u64::from(at)).sum::<u64>() / one.len() as u64;
    println!("{what}: {most} at most, by more than 1 in the columns {far:?}, light {light}");
    assert!(light > 64, "{what} is black");
    (most, far)
}

#[test]
#[ignore = "needs game data (DEADRALLY_DATA) and a graphics chip or lavapipe"]
fn both_ways_show_the_same() {
    sdl3::hint::set("SDL_VIDEO_DRIVER", "offscreen");
    let sdl = sdl3::init().unwrap();
    let window = sdl.video().unwrap();
    let window = window.window("ways", SCREEN[0], SCREEN[1]).build().unwrap();
    let creators = [(); 2].map(|()| &*Box::leak(Box::new(Creator::new())));
    let canvas = window.clone().into_canvas();
    println!("SDL by {}", canvas.renderer_name);
    let chip = Stage::unseen(&window, creators[1], (Adapters::Any, SCREEN)).unwrap();
    println!("the other by {}", chip.screen().unwrap().name());
    let mut ways = [Stage::sdl(canvas, creators[0]), chip].map(Way::new);
    let (mut found, mut faded) = (Vec::new(), 0);

    let mut film = game(Sky::Day);
    // The films, the logos and the title, whose pixels are seen or mixed.
    for ticks in [40, 400, 900] {
        (0..ticks).for_each(|_| film.tick());
        for soft in [false, true] {
            let shown = ways.each_mut().map(|way| way.show_flat(&film, soft));
            found.push(apart(&format!("{ticks} ticks on, soft {soft}"), shown));
        }
    }
    for way in &mut ways {
        way.overlay.answer(Scancode::M, &["MAP ON"]);
        way.overlay.choose(None, 0);
    }
    for (camera, page, sky) in [
        (Camera::Chase, 1, Sky::Storm),
        (Camera::Tilted, 7, Sky::Day),
    ] {
        let mut game = practice(page, sky);
        for tick in 0..600_u32 {
            game.tick();
            let start = Instant::now();
            loop {
                for way in &mut ways {
                    let screen = way.stage.screen();
                    assert_eq!(way.race3d.prepare(&mut game, screen, true), None);
                }
                let waits = ways.iter().any(|way| way.race3d.is_coming());
                if !waits || game.world_ready() != Some(deadrally_core::world::Ready::Now) {
                    break;
                }
                assert!(start.elapsed() < MINUTE, "never ready");
                std::thread::sleep(Duration::from_millis(5));
            }
            let all = ways.iter().all(|way| !way.race3d.is_coming());
            game.show_world(all && game.world_ready().is_some());
            game.draw_between(0.5);
            // F1 takes the race's light away for the help.
            if [FADES, FADES + 5].contains(&tick) {
                let (key, pressed) = (Key::F1, tick == FADES);
                game.input(InputEvent::Key { key, pressed });
            }
            let [one, other] = &mut ways;
            if let (Some(one), Some(other)) = (one.race3d.view(), other.race3d.view()) {
                other.see_as(one);
            }
            let moment = u64::from(tick) * 14_285_714;
            for way in &mut ways {
                let drawn = way.race3d.draw(&mut game, &way.stage, (moment, camera));
                assert_eq!(drawn, None);
            }
            let light = game.world().map_or(1.0, |shown| shown.light);
            if !(tick % 100 == 99 || light < 1.0 && tick % 8 == 0) {
                continue;
            }
            let in_3d = ways.each_ref().map(|way| way.race3d.shows());
            let has_come = !(450..=FADES).contains(&tick) || in_3d == [true; 2];
            assert!(has_come, "never in 3D: {in_3d:?}");
            let shown = ways.each_mut().map(|way| match way.race3d.shows() {
                true => way.show_3d(&game),
                false => way.show_flat(&game, true),
            });
            faded += usize::from(light < 1.0 && in_3d == [true; 2]);
            let what = format!("{} at {tick}, in 3D {in_3d:?}, {light}", camera.name());
            found.push(apart(&what, shown));
        }
    }
    assert!(faded > 2, "F1 has to darken the race in 3D: {faded}");
    // One column may be another. In 3D that is the status bar's edge, through which half a pixel of what is
    // under it shines: black by SDL, whose frame has nothing there, and the air's colour by the chip. Of a
    // picture whose pixels are not mixed it is one that lies exactly between two of them.
    let same = |(most, far): &(u8, Option<[usize; 2]>)| {
        *most <= 1 || far.is_some_and(|[first, last]| first == last)
    };
    assert!(found.iter().all(same), "{found:?}");
}
