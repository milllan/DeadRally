//! DeadRally: the game's frontend (see docs/adr/0001-platform-layer.md). It plays the
//! original's startup sequence on SDL3, silently until M1b.
//!
//! Options: `-window` starts windowed (default: borderless fullscreen at the desktop
//! resolution); `-smooth` starts with the 320x200 screens smoothed; `-nogl` shows the original's
//! software picture (640x480, at a whole scale) instead of scaling the screens to the desktop;
//! `-wide` shows the races as wide as the screen's or the window's shape allows when they start
//! (not with `-nogl`, whose picture is always 640x480), and with `-hd` the menus too; `-hd` draws the races at 4 times the
//! original's size (not with `-nogl` either) and widescreen unless `-nowide` is given, with the player's own car pictures from the folder
//! `hd` beside the config file if there are any, and shows the movement between the race's
//! ticks, which `-nosmoothmotion` turns off, the menus sharp at twice their size and the films at 4 times;
//! those races are in the slick look unless `-noslick` is given (`-slick` says yes), look further
//! ahead of the car, `-lookahead=1` to `=3` a little to much, `=0` as the original's, and have the
//! original's status bar made sharp, `-panel=original` its own pixels, `-panel=new` another one;
//! the opponents drive as the original's, or with `-smartopponents` DeadRally's own better way, which
//! the Start Racing menu changes too;
//! `-novsync` does not wait for the screen, but presents at its rate by the clock; `-testscene` runs the M0 test scene,
//! which needs no game data; `--data <dir>` names the game data directory (else
//! `DEADRALLY_DATA`, else `data_path` in the config file, else the folder the player chooses
//! in the system's dialog, which the config file then keeps). The config file can also keep
//! `window`, `smooth`, `nogl`, `vsync`, `wide`, `hd`, `smooth_motion`, `look_ahead`, `slick`, `panel`, `keys`, `lap_times`, `shake`, `map`, `sky`, `camera`, `view_rows`, `autosave`,
//! `quick_start`, `quick_screens`, `stakes`, `changing_sky`, `pause_unfocused`, `stereo`, `hit_sounds`, `smart_opponents`, `quick_race` and `todays_drive`. Alt+Enter toggles
//! fullscreen, F12 toggles the smoothing, closing the window quits. With `-hd`, F9 and F11 switch
//! between the original's picture and the HD one, F7 switches the slick look on and off, F8 steps
//! the panel and F10 the look ahead ([`switches`]), and K or F6 shows and hides the list of these
//! keys at a race's foot ([`overlay`]), which fades some seconds after the start ([`key_strip`]). Insert, or the key left of 1, saves a picture ([`snapshots`]).
//! A page in Configure sets the same but the original's picture, a second one the rest of the game,
//! and what is set either way is kept in the config file ([`keeper`]). In a race T turns the stereo and N the sky,
//! and V steps through the views, of which four are in 3D ([`race3d`]); `--bench3d` measures how long its frames take
//! ([`bench3d`]).
//! One stats line per second goes to stdout.

// A player's Windows build opens no console window; a debug build keeps it for the stats.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::error::Error;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use deadrally::bench3d::{self, Bench};
use deadrally::desktop;
use deadrally::keeper::{Keeper, Kept};
use deadrally::key_strip::KeyStrip;
use deadrally::keymap;
use deadrally::overlay::Overlay;
use deadrally::painters::Painters;
use deadrally::race3d::{self, Race3d};
use deadrally::snapshots::{self, Snapshots};
use deadrally::switches::{self, Switches};
use deadrally_core::host::{
    AudioGate, Focus, FrameClock, Pacer, RunStats, ShownFrame, Viewport, letterbox, race_columns,
    whole_scale,
};
use deadrally_core::{
    AUDIO_CHANNELS, AUDIO_SAMPLE_RATE, Game, InputEvent, PadAxis, WINDOW_HEIGHT, WINDOW_WIDTH,
};
use deadrally_gamedata::assets::Assets;
use deadrally_gamedata::car_pictures::CarPictures;
use deadrally_gamedata::cups::CupKind;
use deadrally_gamedata::{
    Camera, Config, DATA_ENV_VAR, DataSource, GameSettings, HdPicture, LOOK_AHEAD_MOST,
    LOOK_AHEAD_USUAL, LocateError, Outcome, RacePanel, Sky, VIEW_ROWS, VIEW_ROWS_USUAL,
    config_path, load_config, locate, save_data_path,
};
use deadrally_gamedata::{cups, dr_cfg, practice, save_game, today};
use sdl3::Sdl;
use sdl3::audio::{AudioFormat, AudioSpec};
use sdl3::dialog::show_open_folder_dialog;
use sdl3::event::{Event, WindowEvent};
use sdl3::gamepad::{Axis, Gamepad};
use sdl3::keyboard::{Mod, Scancode};
use sdl3::messagebox::{MessageBoxFlag, show_simple_message_box};
use sdl3::pixels::{Color, PixelFormat};
use sdl3::render::{FRect, ScaleMode};
use sdl3::video::{FullscreenType, Window};

const BYTES_PER_SAMPLE: usize = 2;
/// How many threads make the menus' sharp pictures while the intro runs.
const PICTURE_THREADS: usize = 4;

#[derive(Debug, PartialEq, Eq)]
struct Options {
    windowed: bool,
    smooth: bool,
    nogl: bool,
    /// None when the player did not say: then HD races are widescreen and others are not.
    wide: Option<bool>,
    hd: bool,
    smooth_motion: bool,
    /// None when the player did not say.
    look_ahead: Option<u8>,
    slick: Option<bool>,
    smart_opponents: Option<bool>,
    /// Whether an HD game has races without a campaign: only the config file says.
    quick_race: bool,
    /// Whether its practice offers a medal for the day: only the config file says too.
    todays_drive: bool,
    /// Whether races list the keys that change their picture, and whether they show the lap times:
    /// only the config file says.
    keys: bool,
    lap_times: bool,
    shake: bool,
    map: bool,
    sky: Sky,
    panel: Option<RacePanel>,
    vsync: bool,
    test_scene: bool,
    /// Where HD races are seen from: only the config file and the key say.
    camera: Camera,
    /// The rows of the first race's frames in 3D, as the last start left them.
    view_rows: u32,
    /// Measures the 3D view's frames and ends ([`bench3d`]), in a race or not.
    bench3d: Option<bool>,
    /// On which page of the practice, from 1 up, and under which sky; with how many rows all along.
    bench3d_on: (usize, Sky),
    bench3d_rows: Option<u32>,
    data: Option<PathBuf>,
}

fn parse_options(args: impl IntoIterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options {
        windowed: false,
        smooth: false,
        nogl: false,
        wide: None,
        hd: false,
        smooth_motion: true,
        look_ahead: None,
        slick: None,
        smart_opponents: None,
        quick_race: true,
        todays_drive: true,
        keys: true,
        lap_times: true,
        shake: true,
        map: true,
        sky: Sky::Day,
        panel: None,
        vsync: true,
        test_scene: false,
        camera: Camera::Above,
        view_rows: VIEW_ROWS_USUAL,
        bench3d: None,
        bench3d_on: (1, Sky::Day),
        bench3d_rows: None,
        data: None,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-window") => options.windowed = true,
            Some("-smooth") => options.smooth = true,
            Some("-nogl") => options.nogl = true,
            Some("-wide") => options.wide = Some(true),
            Some("-nowide") => options.wide = Some(false),
            Some("-hd") => options.hd = true,
            Some("-nosmoothmotion") => options.smooth_motion = false,
            Some("-lookahead") => options.look_ahead = Some(LOOK_AHEAD_USUAL),
            Some(arg) if arg.starts_with("-lookahead=") => {
                let strength = arg["-lookahead=".len()..].parse().ok();
                options.look_ahead = strength.filter(|&strength| strength <= LOOK_AHEAD_MOST);
                if options.look_ahead.is_none() {
                    return Err(format!("{arg}: -lookahead= takes 0 to {LOOK_AHEAD_MOST}"));
                }
            }
            Some("-slick") => options.slick = Some(true),
            Some("-noslick") => options.slick = Some(false),
            Some("-smartopponents") => options.smart_opponents = Some(true),
            Some("-nosmartopponents") => options.smart_opponents = Some(false),
            Some(arg) if arg.starts_with("-panel=") => {
                options.panel = RacePanel::named(&arg["-panel=".len()..]);
                if options.panel.is_none() {
                    return Err(format!("{arg}: -panel= takes original, sharp or new"));
                }
            }
            Some("-novsync") => options.vsync = false,
            Some("-testscene") => options.test_scene = true,
            Some("--bench3d") => options.bench3d = Some(false),
            Some("--bench3d=race") => options.bench3d = Some(true),
            Some("--bench3d-on") => {
                let mut next = || args.next()?.into_string().ok();
                let page = next().and_then(|page| page.parse().ok());
                let sky = next().and_then(|sky| Sky::named(&sky));
                options.bench3d_on = page.zip(sky).ok_or("--bench3d-on: a page and a sky")?;
                options.bench3d = options.bench3d.or(Some(false));
            }
            Some("--bench3d-rows") => {
                let rows = args.next().and_then(|rows| rows.to_str()?.parse().ok());
                let rows = rows.filter(|rows| VIEW_ROWS.contains(rows));
                options.bench3d_rows = Some(rows.ok_or("--bench3d-rows: 1200, 960, 800 or 640")?);
                options.bench3d = options.bench3d.or(Some(false));
            }
            // macOS's Finder may add its process serial number on a first launch.
            Some(arg) if arg.starts_with("-psn_") => {}
            Some("--data") => {
                options.data = Some(PathBuf::from(
                    args.next().ok_or("--data needs a directory")?,
                ));
            }
            _ => {
                return Err(format!(
                    "unknown option {}; known: -window, -smooth, -nogl, -wide, -nowide, \
                     -hd, -nosmoothmotion, -lookahead, -slick, -noslick, -panel=<name>, \
                     -smartopponents, -nosmartopponents, -novsync, -testscene, --data <dir>",
                    arg.to_string_lossy()
                ));
            }
        }
    }
    Ok(options)
}

impl Options {
    /// The options with the config file's where the command line gave none: the command line's
    /// flags only turn an option on (or vsync and the smooth motion off), so either source can.
    /// Widescreen, the look ahead, the slick look and the panel can be given either way, and the
    /// command line's wins.
    fn with_config(self, config: &Config) -> Options {
        Options {
            windowed: self.windowed || config.window.unwrap_or(false),
            smooth: self.smooth || config.smooth.unwrap_or(false),
            nogl: self.nogl || config.nogl.unwrap_or(false),
            wide: self.wide.or(config.wide),
            hd: self.hd || config.hd.unwrap_or(false),
            smooth_motion: self.smooth_motion && config.smooth_motion.unwrap_or(true),
            look_ahead: self.look_ahead.or(config.look_ahead),
            slick: self.slick.or(config.slick),
            smart_opponents: self.smart_opponents.or(config.smart_opponents),
            quick_race: config.quick_race.unwrap_or(true),
            todays_drive: config.todays_drive.unwrap_or(true),
            keys: config.keys.unwrap_or(true),
            lap_times: config.lap_times.unwrap_or(true),
            shake: config.shake.unwrap_or(true),
            map: config.map.unwrap_or(true),
            sky: config.sky.unwrap_or_default(),
            camera: config.camera.unwrap_or_default(),
            view_rows: config.view_rows.unwrap_or(VIEW_ROWS_USUAL),
            panel: self.panel.or(config.panel),
            vsync: self.vsync && config.vsync.unwrap_or(true),
            ..self
        }
    }

    /// Whether races are widescreen: not in `-nogl`'s picture, the original's 640x480 window,
    /// which has no room for them. HD ones are unless the player turned that off.
    fn wide_races(&self) -> bool {
        self.wide.unwrap_or(self.hd) && !self.nogl
    }

    /// Whether races are HD: not in `-nogl`'s picture either.
    fn hd_races(&self) -> bool {
        self.hd && !self.nogl
    }

    /// How HD races look as the game starts: all that DeadRally has for them, but what the player
    /// has said otherwise.
    fn picture(&self) -> HdPicture {
        HdPicture {
            slick: self.slick.unwrap_or(true),
            panel: self.panel.unwrap_or(RacePanel::Sharp),
            look_ahead: self.look_ahead.unwrap_or(LOOK_AHEAD_USUAL),
            smooth_motion: self.smooth_motion,
            keys: self.keys,
            lap_times: self.lap_times,
            shake: self.shake,
            map: self.map,
            sky: self.sky,
            camera: self.camera,
        }
    }

    /// The folder of the player's own car pictures, `hd` beside the config file; none when no
    /// race would show them, so that it is not read for nothing.
    fn car_pictures_dir(&self, config: Option<&Path>) -> Option<PathBuf> {
        let shown = self.hd_races() && !self.test_scene;
        config
            .filter(|_| shown)
            .map(|config| config.with_file_name("hd"))
    }
}

/// The startup sequence on the player's data and `dr.cfg`, a warning to show when the data is
/// not a known release, and where DeadRally keeps its `dr.cfg`.
type Loaded = (Game, Option<String>, Option<PathBuf>);

/// Why the game did not load, and whether choosing its folder in the dialog could help.
struct NotLoaded {
    message: String,
    choosing_helps: bool,
}

impl From<String> for NotLoaded {
    fn from(message: String) -> NotLoaded {
        NotLoaded {
            message,
            choosing_helps: false,
        }
    }
}

/// Whether the system's folder dialog could mend `error`: no folder given anywhere, or the
/// config file's not holding the game. A wrong `--data` or `DEADRALLY_DATA` is the player's
/// to change, and a broken config file is reported as it is.
fn offers_dialog(error: &LocateError) -> bool {
    matches!(
        error,
        LocateError::NotSpecified { .. }
            | LocateError::Invalid {
                source: DataSource::ConfigFile(_),
                ..
            }
    )
}

fn load_game(data: Option<&Path>) -> Result<Loaded, NotLoaded> {
    let config = config_path();
    let env = std::env::var_os(DATA_ENV_VAR);
    let hint = || {
        let file = config.as_deref().map_or_else(
            || "the config file".to_owned(),
            |path| path.display().to_string(),
        );
        format!(
            "Point DeadRally at your copy of Death Rally (the folder that holds MENU.BPA) with \
             --data <dir>, the {DATA_ENV_VAR} environment variable, or data_path in {file}."
        )
    };
    let located = locate(data, env.as_deref(), config.as_deref()).map_err(|error| NotLoaded {
        choosing_helps: offers_dialog(&error),
        message: match error {
            // This one already names all three ways.
            LocateError::NotSpecified { .. } => error.to_string(),
            _ => format!("{error}\n\n{}", hint()),
        },
    })?;
    let dir = &located.validation.dir;
    let warning = match &located.validation.outcome {
        Outcome::Known { .. } => None,
        Outcome::Unknown { closest, differing } => Some(format!(
            "The game data in {} is not a release DeadRally knows (closest: {closest}; \
             different: {}). The game starts anyway, but it may not match the original.",
            dir.display(),
            differing.join(", ")
        )),
    };
    let assets = Assets::load(&located.validation).map_err(|error| {
        format!(
            "cannot read the game data in {}: {error}\n\n{}",
            dir.display(),
            hint()
        )
    })?;
    let own = dr_cfg::own_path();
    let config = dr_cfg::load(own.as_deref(), dir, &assets.menu.default_config)
        .map_err(|error| format!("cannot read dr.cfg: {error}"))?;
    // The original seeds its random numbers with the milliseconds since its start; any
    // number that changes from run to run does as well.
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u32);
    let mut game = Game::with_seed(assets, config, seed);
    // Saved games next to DeadRally's own dr.cfg, else the game folder's (only read).
    let own_dir = own.as_deref().and_then(Path::parent);
    game.set_saved_games(save_game::load_slots(own_dir, dir));
    Ok((game, warning, own))
}

/// Shows `message` in a dialog as well as on stderr; the dialog is best effort (there may be
/// no display at all).
fn tell(flag: MessageBoxFlag, title: &str, message: &str) {
    eprintln!("{}: {message}", title.to_lowercase());
    let _ = show_simple_message_box(flag, &format!("DeadRally: {title}"), message, None);
}

/// How a screen `width` pixels wide is filtered when scaled: the original filters its 640x480
/// screens always (0x43B898) and its 320x200 ones when smoothing is on (0x43B6A2). Widescreen
/// races, narrower than 640 too, are filtered as the 320x200 screens, and HD ones and sharp
/// menus, never narrower than 1280, as the 640x480 ones.
fn scale_mode(width: u32, smooth: bool) -> ScaleMode {
    if smooth || width >= WINDOW_WIDTH {
        ScaleMode::Linear
    } else {
        ScaleMode::Nearest
    }
}

/// Where the frame goes on the screen, as SDL has it.
fn target(view: Viewport) -> FRect {
    let [x, y, width, height] = [view.x, view.y, view.width, view.height].map(|at| at as f32);
    FRect::new(x, y, width, height)
}

/// The player's day, by their own clock and time zone, as a number: the year, the month and the day.
fn day() -> u32 {
    let date = jiff::Zoned::now().date();
    let [year, month, day] = [date.year().into(), date.month().into(), date.day().into()]
        .map(|part: i32| part.unsigned_abs());
    (year * 100 + month) * 100 + day
}

/// What the player has set, which the loop keeps and, if that stands, what ends the game.
fn locked(keeper: &Mutex<Keeper>) -> MutexGuard<'_, Keeper> {
    keeper.lock().unwrap_or_else(PoisonError::into_inner)
}

fn nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

/// Sleeps until the clock that `start`ed is at `until`, in nanoseconds, if it is not yet.
fn sleep_until(start: Instant, until: u64) {
    let left = until.saturating_sub(nanos(start.elapsed()));
    if left > 0 {
        std::thread::sleep(Duration::from_nanos(left));
    }
}

/// How many times a second the screen the window is on is refreshed; 0 when it does not tell.
fn refresh_rate(window: &Window) -> f64 {
    let mode = window.get_display().and_then(|display| display.get_mode());
    mode.map_or(0.0, |mode| {
        // The rate itself is rounded to hundredths: off by that, the beat would run through the
        // screen's every few minutes.
        if mode.refresh_rate_numerator > 0 && mode.refresh_rate_denominator > 0 {
            f64::from(mode.refresh_rate_numerator) / f64::from(mode.refresh_rate_denominator)
        } else {
            f64::from(mode.refresh_rate)
        }
    })
}

/// The game on the data the player named or the config file holds; or, when they named none
/// and none was usable, on the folder they then choose in the system's dialog, which the
/// config file keeps from then on (spec M7b).
fn load_or_choose(sdl: &Sdl, data: Option<&Path>) -> Result<Loaded, String> {
    let failure = match load_game(data) {
        Ok(loaded) => return Ok(loaded),
        Err(failure) => failure,
    };
    if !failure.choosing_helps {
        return Err(failure.message);
    }
    tell(
        MessageBoxFlag::INFORMATION,
        "Choose the game",
        &format!(
            "{}\n\nChoose the folder of your copy of Death Rally next.",
            failure.message
        ),
    );
    let Some(dir) = choose_folder(sdl) else {
        return Err(failure.message);
    };
    // Kept first and then read back, so that a folder that does not hold the game is reported
    // as the config file's and is asked for again at the next start.
    match config_path().map(|path| save_data_path(&path, &dir)) {
        Some(Ok(())) => load_game(None).map_err(|failure| NotLoaded {
            message: format!(
                "{}\n\nThe next start asks for the folder again.",
                failure.message
            ),
            ..failure
        }),
        Some(Err(error)) => {
            tell(
                MessageBoxFlag::WARNING,
                "Warning",
                &format!("{error}\n\nDeadRally will ask for the folder again at the next start."),
            );
            load_game(Some(&dir))
        }
        None => load_game(Some(&dir)),
    }
    .map_err(|failure| failure.message)
}

/// The folder the player chooses in the system's dialog; `None` when they cancel or the
/// system has no dialog.
fn choose_folder(sdl: &Sdl) -> Option<PathBuf> {
    let chosen: Arc<Mutex<Option<Option<PathBuf>>>> = Arc::default();
    let answer = Arc::clone(&chosen);
    show_open_folder_dialog(
        None::<&Path>,
        false,
        None::<&Window>,
        Box::new(move |result, _| {
            let dir = result.ok().and_then(|dirs| dirs.into_iter().next());
            *answer.lock().unwrap_or_else(PoisonError::into_inner) = Some(dir);
        }),
    );
    let mut events = sdl.event_pump().ok()?;
    loop {
        if let Some(dir) = chosen.lock().unwrap_or_else(PoisonError::into_inner).take() {
            return dir;
        }
        // Ctrl+C or a stopped dialog must not leave the game waiting with no window.
        if let Some(Event::Quit { .. }) = events.wait_event_timeout(Duration::from_millis(50)) {
            return None;
        }
    }
}

fn main() {
    // Started from Finder or Explorer, a player sees no stderr.
    if let Err(error) = run() {
        tell(MessageBoxFlag::ERROR, "Error", &error.to_string());
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = parse_options(std::env::args_os().skip(1))?;
    let config = match config_path().as_deref().map(load_config) {
        Some(Ok(Some(config))) => config,
        Some(Err(error)) => {
            tell(MessageBoxFlag::WARNING, "Warning", &error.to_string());
            Config::default()
        }
        _ => Config::default(),
    };
    if !config.warnings.is_empty() {
        tell(
            MessageBoxFlag::WARNING,
            "Warning",
            &config.warnings.join("\n"),
        );
    }
    let options = options.with_config(&config);
    if options.wide == Some(true) && !options.wide_races() {
        eprintln!("warning: -nogl shows the original's 640x480 picture, so -wide does nothing");
    }
    if options.hd && !options.hd_races() {
        eprintln!("warning: -nogl shows the original's 640x480 picture, so -hd does nothing");
    }
    sdl3::hint::set("SDL_RENDER_VSYNC", if options.vsync { "1" } else { "0" });

    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let (mut game, dr_cfg_path) = if options.test_scene {
        (Game::test_scene(), None)
    } else {
        match load_or_choose(&sdl, options.data.as_deref()) {
            Ok((game, warning, own)) => {
                if let Some(warning) = warning {
                    tell(MessageBoxFlag::WARNING, "Warning", &warning);
                }
                (game, own)
            }
            Err(message) => {
                tell(MessageBoxFlag::ERROR, "Error", &message);
                std::process::exit(1);
            }
        }
    };
    game.set_hd_race(options.hd_races());
    let mut switches = Switches {
        picture: options.picture(),
        original: false,
    };
    game.set_hd_picture(switches.picture);
    game.set_smart_opponents(options.smart_opponents.unwrap_or(false));
    game.set_free_races(options.quick_race);
    game.set_hd_help(true);
    if let Some(dir) = dr_cfg_path.as_deref().and_then(Path::parent) {
        // Also when it is off: the player may turn it on. The measurement goes through the menus as they are
        // without a saved game.
        let saved = save_game::load_autosave(dir).filter(|_| options.bench3d.is_none());
        game.save_itself(saved);
    }
    game.set_game_settings(GameSettings::of(&config));
    if options.bench3d.is_some() {
        game.quick_start();
    }
    game.set_hit_sounds(config.hit_sounds.unwrap_or(true));
    let mut kept = Kept {
        picture: switches.picture,
        // The test scene has no stereo, which is nothing the player has set.
        game: game.game_settings(),
        smart_opponents: game.smart_opponents(),
        view_rows: options.view_rows,
    };
    let keeper = Arc::new(Mutex::new(Keeper::new(config_path(), kept)));
    if let Some(dir) = options.car_pictures_dir(config_path().as_deref()) {
        let (pictures, warnings) = CarPictures::load(&dir);
        if !warnings.is_empty() {
            tell(MessageBoxFlag::WARNING, "Warning", &warnings.join("\n\n"));
        }
        game.set_car_pictures(pictures);
    }
    // The practice is part of HD races.
    let practice_path = dr_cfg_path
        .as_deref()
        .filter(|_| options.hd_races())
        .map(practice::path_beside);
    if let Some(path) = &practice_path {
        let (best, warning) = practice::load(path);
        if let Some(warning) = warning {
            tell(MessageBoxFlag::WARNING, "Warning", &warning);
        }
        game.set_practice_best(best);
    }
    let beside_cups = dr_cfg_path
        .as_deref()
        .filter(|_| options.hd_races() && options.quick_race);
    let kinds = CupKind::ALL.into_iter();
    for (kind, dr_cfg) in kinds.filter_map(|kind| Some((kind, beside_cups?))) {
        let (won, warning) = cups::load(&kind.path_beside(dr_cfg));
        if let Some(warning) = warning {
            tell(MessageBoxFlag::WARNING, "Warning", &warning);
        }
        game.set_cups_won(kind, won);
    }
    let today_path = dr_cfg_path
        .as_deref()
        .filter(|_| options.hd_races() && options.todays_drive)
        .map(today::path_beside);
    if let Some(path) = &today_path {
        game.set_todays_drive(today::load(path));
        game.set_today(Some(day()));
    }
    if options.wide_races() {
        // How wide is said before each tick, once there is a window; the sharp menus are to know
        // that they go on past 4:3.
        game.set_wide_race(Some(race_columns(WINDOW_WIDTH, WINDOW_HEIGHT)));
    }
    let painters = Arc::new(Painters::new());
    game.set_helpers(painters.clone());
    if options.hd_races()
        && let Some(pictures) = game.sharpen_menus()
    {
        // Ready long before the first menu; one that is not is made as it shows.
        for _ in 0..PICTURE_THREADS {
            let pictures = Arc::clone(&pictures);
            std::thread::spawn(move || pictures.make_all());
        }
    }
    let gamepads = sdl.gamepad()?;
    let audio = sdl.audio()?;

    let mut window = video.window("DR", 640, 480);
    window.resizable();
    // Where the desktop is enlarged the window has fewer pixels than the screen, unless it asks for all.
    // Only Wayland and macOS want to be asked, and on a Mac nobody could look at it yet. The original's
    // software picture stays as it was: at a whole scale it would be smaller in a window.
    if cfg!(not(target_os = "macos")) && !options.nogl {
        window.high_pixel_density();
    }
    if !options.windowed {
        window.fullscreen();
    }
    let mut canvas = window.build()?.into_canvas();
    if !options.windowed {
        // On macOS the game was seen starting in a window although created fullscreen; asking
        // again once the window exists is meant for that (not yet checked on a Mac), and
        // changes nothing elsewhere.
        let window = canvas.window_mut();
        window.set_fullscreen(true)?;
        window.sync();
    }
    let texture_creator = canvas.texture_creator();

    let spec = AudioSpec {
        freq: Some(i32::try_from(AUDIO_SAMPLE_RATE)?),
        channels: Some(i32::try_from(AUDIO_CHANNELS)?),
        format: Some(AudioFormat::s16_sys()),
    };
    let stream = audio
        .open_playback_device(&spec)?
        .open_device_stream(Some(&spec))?;
    stream.resume()?;

    let mut texture_size = (0, 0);
    let mut texture = None;
    let mut rgba = Vec::new();
    let mut strip = KeyStrip::default();
    let mut aspect = (4, 3);
    let mut snapshots = Snapshots::new();
    let mut samples = Vec::new();
    let mut outgoing = Vec::new();
    let mut smooth = options.smooth;
    let mut overlay = Overlay::default();
    let models = race3d::models_dir(config_path().as_deref(), options.hd_races());
    let mut race3d = Race3d::new(models, options.view_rows);
    race3d.pin(options.bench3d_rows);
    let on = options.bench3d_on;
    let mut bench = options
        .bench3d
        .map(|race| Bench::new(race, on, options.camera));
    let mut open_pads: Vec<Gamepad> = Vec::new();

    let mut pacer = Pacer::new();
    let mut gate = AudioGate::new();
    let mut focus = Focus::default();
    let mut stats = RunStats::new();
    let mut clock = FrameClock::new(refresh_rate(canvas.window()));
    let mut shown = ShownFrame::default();
    let mut shown_as = None;
    let mut redraw = true;
    let start = Instant::now();
    let mut last = 0;
    let mut last_report = start;

    // When the last pass had its frame shown, or had none that is another.
    let mut shown_at = start;

    let on_wayland = options.vsync && video.current_video_driver() == "wayland";
    let compositor = on_wayland.then(desktop::compositor).flatten();
    let watch = compositor.map(|compositor| {
        // The loop alone holds it: however that ends, its end writes what is left.
        let keeper = Arc::downgrade(&keeper);
        desktop::Watch::new(compositor, move || {
            // The terminal may be gone with it, which must not keep the game.
            let _ = writeln!(
                io::stderr(),
                "warning: the desktop is gone, and the game ends"
            );
            if let Some(keeper) = keeper.upgrade() {
                locked(&keeper).write();
            }
            std::process::exit(0);
        })
    });

    let mut events = sdl.event_pump()?;
    'running: loop {
        if let Some(watch) = &watch {
            watch.pass();
        }
        // The moment this pass's frame stands for.
        let mut waited = Duration::ZERO;
        let moment = if options.vsync {
            clock.vsynced(nanos(start.elapsed()))
        } else {
            let due = clock.due(nanos(start.elapsed()));
            let wait_start = Instant::now();
            sleep_until(start, clock.wake(due));
            waited = wait_start.elapsed();
            due
        };
        for event in events.poll_iter() {
            match event {
                Event::Quit { .. } => break 'running,
                Event::KeyDown {
                    scancode: Some(Scancode::Return),
                    keymod,
                    repeat: false,
                    ..
                } if keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) => {
                    // Alt's own press still reaches the game before this, so Alt+Enter skips
                    // the intro or a logo. The original does the same: refreshScreen (0x43B580)
                    // remembers every key press except F12 and Enter with Alt.
                    let window = canvas.window_mut();
                    let fullscreen = window.fullscreen_state() != FullscreenType::Off;
                    window.set_fullscreen(!fullscreen)?;
                }
                Event::KeyDown {
                    scancode: Some(Scancode::F12),
                    repeat: false,
                    ..
                } => {
                    smooth = !smooth;
                    if options.hd_races() && game.frame().width < WINDOW_WIDTH {
                        let text = if smooth { "SMOOTH ON" } else { "SMOOTH OFF" };
                        strip.answer();
                        overlay.answer(Scancode::F12, &[text]);
                    }
                }
                Event::KeyDown {
                    scancode: Some(key),
                    repeat: false,
                    ..
                } if options.hd_races() && snapshots::is_key(key) && race3d.shows() => {
                    race3d.ask_for_photo();
                    redraw = true;
                }
                Event::KeyDown {
                    scancode: Some(key),
                    repeat: false,
                    ..
                } if options.hd_races() && snapshots::is_key(key) && texture.is_some() => {
                    // The last frame's colours: those on the screen.
                    snapshots.take(snapshots::Shown {
                        rgba: rgba.clone(),
                        size: texture_size,
                        aspect,
                        smoothed: scale_mode(texture_size.0, smooth) == ScaleMode::Linear,
                    });
                }
                Event::KeyDown {
                    scancode: Some(key),
                    repeat: false,
                    ..
                } if options.hd_races()
                    && game.is_racing()
                    && KeyStrip::has(key, game.track_view()) =>
                {
                    strip.turn();
                    // In a pause the list itself does not show.
                    let line = if strip.shows() > 0 {
                        "LIST OF KEYS ON".to_owned()
                    } else {
                        let shows = game.track_view().map_or(key, Switches::list_key);
                        format!("{} SHOWS THE KEYS", shows.name())
                    };
                    overlay.answer(key, &[&line]);
                    // Like any letter in a race: some of the original's words are typed there.
                    if let Some(key) = keymap::key(key).filter(|_| key != Scancode::F6) {
                        game.input(InputEvent::Key { key, pressed: true });
                    }
                }
                Event::KeyDown {
                    scancode: Some(key),
                    repeat: false,
                    ..
                } if options.hd_races()
                    && game.is_racing()
                    && Race3d::has(key, game.track_view()) =>
                {
                    strip.answer();
                    let lines = match game.track_view() {
                        Some(track) if !race3d.is_out() => {
                            let from = switches.picture.camera;
                            let there = race3d.is_there(&game);
                            let lines = switches.step_view(&mut game, track, there);
                            race3d.step(from, switches.picture.camera);
                            lines
                        }
                        _ => Race3d::NO_CHIP.map(str::to_owned).to_vec(),
                    };
                    // The list has the view's name, and nothing of why it does not show yet.
                    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
                    if lines.len() > 1 && !race3d.is_out() && !switches.original {
                        overlay.answer_until_there(key, &lines);
                    } else if lines.len() > 1 {
                        overlay.answer_beside(key, &lines);
                    } else {
                        overlay.answer(key, &lines);
                    }
                    // As K does.
                    if let Some(key) = keymap::key(key) {
                        game.input(InputEvent::Key { key, pressed: true });
                    }
                }
                Event::KeyDown {
                    scancode: Some(key),
                    repeat: false,
                    ..
                } if options.hd_races() && Switches::has(key) => {
                    strip.answer();
                    let in_3d = race3d.shows();
                    let lines = switches.press(key, &mut game, in_3d);
                    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
                    if in_3d && switches.is_for_above(key) {
                        // The list has nothing of it there.
                        overlay.answer_beside(key, &lines);
                    } else {
                        overlay.answer(key, &lines);
                    }
                }
                Event::KeyUp {
                    scancode: Some(Scancode::F12),
                    ..
                } => {}
                Event::KeyUp {
                    scancode: Some(key),
                    ..
                } if options.hd_races() && Switches::has(key) => {}
                Event::KeyDown {
                    scancode: Some(scancode),
                    repeat: false,
                    ..
                } => {
                    if let Some(key) = keymap::key(scancode) {
                        game.input(InputEvent::Key { key, pressed: true });
                    }
                }
                Event::KeyUp {
                    scancode: Some(scancode),
                    ..
                } => {
                    if let Some(key) = keymap::key(scancode) {
                        game.input(InputEvent::Key {
                            key,
                            pressed: false,
                        });
                    }
                }
                Event::GamepadAdded { which, .. } => {
                    match gamepads.open(which) {
                        Ok(pad) => open_pads.push(pad),
                        Err(error) => eprintln!("cannot open gamepad: {error}"),
                    }
                    game.input(InputEvent::PadConnected {
                        connected: !open_pads.is_empty(),
                    });
                }
                Event::GamepadRemoved { which, .. } => {
                    open_pads.retain(|pad| pad.id().ok() != Some(which));
                    game.input(InputEvent::PadConnected {
                        connected: !open_pads.is_empty(),
                    });
                }
                Event::GamepadButtonDown { button, .. } => {
                    if let Some(button) = keymap::pad_button(button) {
                        game.input(InputEvent::PadButton {
                            button,
                            pressed: true,
                        });
                    }
                }
                Event::GamepadButtonUp { button, .. } => {
                    if let Some(button) = keymap::pad_button(button) {
                        game.input(InputEvent::PadButton {
                            button,
                            pressed: false,
                        });
                    }
                }
                Event::GamepadAxisMotion {
                    axis: Axis::LeftX,
                    value,
                    ..
                } => {
                    game.input(InputEvent::PadAxis {
                        axis: PadAxis::StickX,
                        value,
                    });
                }
                Event::GamepadAxisMotion {
                    axis: Axis::LeftY,
                    value,
                    ..
                } => {
                    game.input(InputEvent::PadAxis {
                        axis: PadAxis::StickY,
                        value,
                    });
                }
                Event::Window { win_event, .. } => {
                    // The keys held come up by themselves: SDL lets them go with the focus.
                    match win_event {
                        WindowEvent::FocusLost => focus.set(!game.game_settings().pause_unfocused),
                        WindowEvent::FocusGained => focus.set(true),
                        _ => {}
                    }
                    // It may have been uncovered, or be on another screen.
                    redraw = true;
                    clock.set_refresh(refresh_rate(canvas.window()));
                }
                Event::RenderTargetsReset { .. } => redraw = true,
                Event::RenderDeviceReset { .. } => {
                    // The graphics device was lost and is back, without the textures: an update of an old
                    // one would fail. Each is made anew as it is next needed, which is for this frame.
                    texture = None;
                    overlay.forget_textures();
                    race3d.forget_textures();
                    redraw = true;
                }
                _ => {}
            }
        }

        let ticks = pacer.advance(moment - last);
        last = moment;
        game.input(InputEvent::Away {
            away: focus.pass(ticks),
        });
        if options.wide_races() {
            // The next race takes the shape the screen has as it starts.
            let (width, height) = canvas.output_size()?;
            game.set_wide_race(Some(race_columns(width, height)));
        }
        let mut frame_took = bench3d::Frame::default();
        let part_start = Instant::now();
        for _ in 0..ticks {
            game.tick();
            samples.clear();
            game.take_audio(&mut samples);
            focus.quieten(&mut samples);
            let queued_frames =
                usize::try_from(stream.queued_bytes()?)? / (AUDIO_CHANNELS * BYTES_PER_SAMPLE);
            outgoing.clear();
            gate.feed(queued_frames, &samples, &mut outgoing);
            if !outgoing.is_empty() {
                stream.put_data_i16(&outgoing)?;
            }
        }
        frame_took.ticks = part_start.elapsed().as_secs_f64();
        stats.add_ticks(ticks);
        overlay.pass(ticks);
        let moves = game.track_view().is_some();
        strip.pass(ticks, (game.is_racing(), moves), switches.picture.keys);
        while let Some(line) = snapshots.answer() {
            overlay.answer_beside(Scancode::Insert, &[line]);
        }
        // The pages in Configure may have changed them, and in a race M the map and N the sky.
        let map = game.hd_picture().map;
        if map != switches.picture.map && game.is_racing() {
            // M, not the page.
            let lines = switches.shows_in_hd(format!("MAP {}", switches::on(map)));
            let lines = lines.iter().map(String::as_str);
            strip.answer();
            overlay.answer(Scancode::M, &lines.collect::<Vec<_>>());
        }
        if let Some(sky) = game.take_sky_turned() {
            let lines = switches.shows_in_hd(format!("SKY: {}", sky.name().to_uppercase()));
            let lines = lines.iter().map(String::as_str);
            strip.answer();
            overlay.answer(Scancode::N, &lines.collect::<Vec<_>>());
        }
        switches.picture = game.hd_picture();
        if let Some(bench) = &mut bench {
            let Some(camera) = bench.pass(&mut game, ticks) else {
                println!("{}", bench.report());
                break 'running;
            };
            switches.picture.camera = camera;
        }
        let settings = game.game_settings();
        if settings.stereo != kept.game.stereo && game.is_racing() {
            // T, not the page.
            let line = format!("STEREO {}", switches::on(settings.stereo));
            strip.answer();
            overlay.answer(Scancode::T, &[&line]);
        }
        kept.picture = switches.picture;
        kept.game = settings;
        kept.smart_opponents = game.smart_opponents();
        kept.view_rows = race3d.next_rows();
        if bench.is_none() {
            locked(&keeper).pass(ticks, kept);
        }
        if let (Some(bytes), Some(path)) = (game.take_config(), &dr_cfg_path)
            && let Err(error) = dr_cfg::save(path, &bytes)
        {
            eprintln!("warning: cannot write {}: {error}", path.display());
        }
        if let (Some(bytes), Some(path)) = (game.take_practice_best(), &practice_path)
            // The laps of a measurement are not the player's, nor are its cups or its drive of the day.
            && bench.is_none()
            && let Err(error) = practice::save(path, &bytes)
        {
            eprintln!("warning: cannot write {}: {error}", path.display());
        }
        if let (Some((kind, bytes)), Some(dr_cfg)) = (game.take_cups_won(), beside_cups)
            && bench.is_none()
        {
            let path = kind.path_beside(dr_cfg);
            if let Err(error) = practice::save(&path, &bytes) {
                eprintln!("warning: cannot write {}: {error}", path.display());
            }
        }
        if let (Some(bytes), Some(path)) = (game.take_todays_drive(), &today_path)
            && bench.is_none()
            && let Err(error) = practice::save(path, &bytes)
        {
            eprintln!("warning: cannot write {}: {error}", path.display());
        }
        while let Some((slot, bytes)) = game.take_saved_game() {
            match dr_cfg_path.as_deref().and_then(Path::parent) {
                Some(dir) => {
                    if let Err(error) = save_game::write_slot(dir, slot, &bytes) {
                        eprintln!(
                            "warning: cannot write {}: {error}",
                            dir.join(save_game::file_name(slot)).display()
                        );
                    }
                }
                None => eprintln!(
                    "warning: no configuration folder, so the game saved in slot {slot} is lost"
                ),
            }
        }
        if game.quit_requested() {
            break 'running;
        }

        let camera = switches.picture.camera;
        let wants_3d = race3d.wants(camera) && options.hd_races() && !switches.original;
        let part_start = Instant::now();
        let rows = canvas.output_size()?.1;
        let mut problem = race3d.prepare(&mut game, wants_3d, rows);
        game.draw_between(pacer.fraction());
        frame_took.painted = part_start.elapsed().as_secs_f64();
        problem = race3d
            .draw(&mut game, &texture_creator, (moment, camera))
            .or(problem);
        frame_took.drew(race3d.took);
        game.set_view_turned(race3d.turned());
        if race3d.is_out() {
            switches.leave_3d(&mut game);
        }
        if let Some(lines) = problem {
            strip.answer();
            overlay.answer_beside(Scancode::V, &lines);
        }
        overlay.wait(race3d.is_coming());
        if let Some(photo) = race3d.take_photo() {
            snapshots.take(snapshots::Shown {
                rgba: photo.rgba,
                size: photo.size,
                aspect: photo.size,
                smoothed: true,
            });
        }
        let frame = game.frame();
        let output = canvas.output_size()?;
        // F12 smooths only frames of the original's 320 columns or a few more.
        let smoothed = (frame.width < WINDOW_WIDTH).then_some(smooth);
        let track = game.track_view().filter(|_| strip.shows() > 0);
        let list = track.map(|track| {
            let shown = (track, race3d.shows());
            (track, switches.list(shown, overlay.lit(), smoothed))
        });
        // F12, the window's size and what is laid over the frame change the screen too.
        let showing = Some((output, smooth, overlay.choose(list, strip.shows())));
        let changed = shown.change(&frame) | race3d.changes() | (shown_as != showing) | redraw;
        (shown_as, redraw) = (showing, false);
        let upload_start = Instant::now();
        if changed && race3d.shows() {
            let viewport = letterbox(output.0, output.1, frame.aspect);
            canvas.set_draw_color(Color::BLACK);
            canvas.clear();
            race3d.lay(&mut canvas, target(viewport))?;
            overlay.draw(&mut canvas, &texture_creator, viewport)?;
            frame_took.laid = upload_start.elapsed().as_secs_f64();
        } else if changed {
            // -nogl: the original's software picture, always 640x480, its pixels kept whole.
            // Only the test scene has screens of other sizes, which are scaled as without it.
            let software =
                options.nogl && matches!((frame.width, frame.height), (640, 480) | (320, 200));
            let size = if software {
                (WINDOW_WIDTH, WINDOW_HEIGHT)
            } else {
                (frame.width, frame.height)
            };
            if texture.is_none() || texture_size != size {
                texture = Some(texture_creator.create_texture_streaming(
                    PixelFormat::RGBA32,
                    size.0,
                    size.1,
                )?);
                texture_size = size;
                rgba.resize(size.0 as usize * size.1 as usize * 4, 0);
            }
            let texture = texture.as_mut().expect("created above");
            let viewport = if software {
                frame.write_window_rgba(smooth, &mut rgba)?;
                texture.set_scale_mode(ScaleMode::Nearest);
                whole_scale(output.0, output.1, size)
            } else {
                painters.write_rgba(&frame, &mut rgba);
                frame_took.drawn = upload_start.elapsed().as_secs_f64();
                texture.set_scale_mode(scale_mode(frame.width, smooth));
                letterbox(output.0, output.1, frame.aspect)
            };
            aspect = frame.aspect;
            let part_start = Instant::now();
            texture.update(None, &rgba, size.0 as usize * 4)?;
            frame_took.back = part_start.elapsed().as_secs_f64();
            let part_start = Instant::now();
            canvas.set_draw_color(Color::BLACK);
            canvas.clear();
            if viewport.width > 0 && viewport.height > 0 {
                canvas.copy(texture, None, Some(target(viewport)))?;
            }
            overlay.draw(&mut canvas, &texture_creator, viewport)?;
            frame_took.laid = part_start.elapsed().as_secs_f64();
        }
        let mut took = upload_start.elapsed();
        if !options.vsync {
            clock.ready(moment, nanos(start.elapsed()));
        }
        if changed {
            let wait_start = Instant::now();
            if !options.vsync {
                sleep_until(start, moment);
            }
            let present_start = Instant::now();
            canvas.present();
            let presented = Instant::now();
            took += presented - present_start;
            frame_took.presented = (presented - present_start).as_secs_f64();
            waited += presented - wait_start;
            let since = presented - std::mem::replace(&mut shown_at, presented);
            let of_frame = (since.as_secs_f64(), waited.as_secs_f64());
            race3d.weigh(of_frame, clock.refresh());
            if let Some(bench) = &mut bench {
                bench.add(frame_took, race3d.shows().then(|| race3d.rows()));
            }
            stats.add_present(u32::try_from(took.as_micros()).unwrap_or(u32::MAX));
        } else {
            if options.vsync {
                sleep_until(start, clock.next());
            }
            shown_at = Instant::now();
        }

        let now = Instant::now();
        if now - last_report >= Duration::from_secs(1) {
            last_report = now;
            if today_path.is_some() {
                game.set_today(Some(day()));
            }
            let queued_frames =
                usize::try_from(stream.queued_bytes()?)? / (AUDIO_CHANNELS * BYTES_PER_SAMPLE);
            let audio = gate.report(queued_frames);
            println!(
                "{}",
                stats.line(nanos(now - start), pacer.dropped_ticks(), audio)
            );
        }
    }

    // From here on the game ends by itself.
    drop(watch);
    // A key pressed right before the window closed.
    kept.picture = game.hd_picture();
    kept.game = game.game_settings();
    kept.smart_opponents = game.smart_opponents();
    kept.view_rows = race3d.next_rows();
    // What a measurement has set is not the player's.
    if bench.is_none() {
        locked(&keeper).pass(0, kept);
    }
    drop(keeper);
    let audio = gate.report(0);
    println!(
        "final {}",
        stats.line(nanos(start.elapsed()), pacer.dropped_ticks(), audio)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadrally_gamedata::{ConfigError, ValidationError};

    fn parse(list: &[&str]) -> Result<Options, String> {
        parse_options(list.iter().map(OsString::from))
    }

    #[test]
    fn options_select_the_scene_and_the_data() {
        let options = parse(&["-window", "-testscene", "--data", "/games/dr"]).unwrap();
        assert!(options.windowed && options.test_scene && options.vsync);
        assert_eq!(options.data, Some(PathBuf::from("/games/dr")));
        assert_eq!(parse(&[]).unwrap().data, None);
    }

    /// Only a measurement holds a size: a game that is played finds its own, and keeps it in the file.
    #[test]
    fn a_size_that_stays_is_for_the_bench() {
        let rows =
            |list: &[&str]| parse(list).map(|options| (options.bench3d, options.bench3d_rows));
        assert_eq!(rows(&[]), Ok((None, None)));
        let race = ["--bench3d=race", "--bench3d-rows", "1200"];
        assert_eq!(rows(&race[1..]), Ok((Some(false), Some(1200))));
        assert_eq!(rows(&race), Ok((Some(true), Some(1200))));
        for rows_of in ["0", "7", "100000", "many"] {
            assert!(rows(&["--bench3d-rows", rows_of]).is_err(), "{rows_of}");
        }
    }

    #[test]
    fn the_originals_display_options_are_known() {
        // The 2009 readme tells players to add -smooth and -nogl; refusing them would stop
        // the game for a player who follows it.
        let options = parse(&["-smooth", "-nogl"]).unwrap();
        assert!(options.smooth && options.nogl);
        let plain = parse(&[]).unwrap();
        assert!(!plain.smooth && !plain.nogl);
    }

    #[test]
    fn the_config_file_keeps_the_options_and_the_command_line_wins() {
        // A player who wrote smooth = true once gets it every time; -novsync on the command
        // line still turns vsync off for one run.
        let config = Config {
            window: Some(true),
            smooth: Some(true),
            vsync: Some(true),
            ..Config::default()
        };
        let options = parse(&["-novsync"]).unwrap().with_config(&config);
        assert!(options.windowed && options.smooth && !options.nogl && !options.vsync);
        let off = Config {
            nogl: Some(false),
            vsync: Some(false),
            ..Config::default()
        };
        let options = parse(&["-nogl"]).unwrap().with_config(&off);
        assert!(options.nogl && !options.vsync && !options.windowed);
    }

    #[test]
    fn widescreen_races_are_off_unless_asked_for_and_not_in_the_software_picture() {
        // Off, the race must look as the original's; and -nogl promises its exact picture,
        // which a player who keeps wide = true in the file must still get.
        let config = Config {
            wide: Some(true),
            ..Config::default()
        };
        assert!(!parse(&[]).unwrap().wide_races());
        assert!(parse(&["-wide"]).unwrap().wide_races());
        assert!(parse(&[]).unwrap().with_config(&config).wide_races());
        assert!(!parse(&["-nogl"]).unwrap().with_config(&config).wide_races());
    }

    #[test]
    fn hd_races_are_off_unless_asked_for_and_not_in_the_software_picture() {
        // As the widescreen ones, which do not bring HD along.
        let config = Config {
            hd: Some(true),
            ..Config::default()
        };
        assert!(!parse(&["-wide"]).unwrap().hd_races());
        let hd = parse(&["-hd"]).unwrap();
        assert!(hd.hd_races());
        assert!(parse(&[]).unwrap().with_config(&config).hd_races());
        assert!(!parse(&["-nogl"]).unwrap().with_config(&config).hd_races());
    }

    #[test]
    fn hd_races_are_widescreen_unless_the_player_says_no() {
        // One switch gives the whole modern picture; a player who wants HD at the original's 4:3
        // says so for one start or, in the file, for all, and -wide still wins over the file.
        let narrow = Config {
            wide: Some(false),
            ..Config::default()
        };
        assert!(parse(&["-hd"]).unwrap().wide_races());
        assert!(!parse(&["-hd", "-nowide"]).unwrap().wide_races());
        assert!(!parse(&["-hd", "-nogl"]).unwrap().wide_races());
        let kept = |list: &[&str]| parse(list).unwrap().with_config(&narrow).wide_races();
        assert!(!kept(&["-hd"]));
        assert!(kept(&["-hd", "-wide"]));
        let wide = Config {
            wide: Some(true),
            ..Config::default()
        };
        assert!(!parse(&["-nowide"]).unwrap().with_config(&wide).wide_races());
    }

    #[test]
    fn the_smooth_motion_is_on_until_it_is_turned_off() {
        // HD races come with it; a player who does not want it turns it off for one start or, in
        // the file, for all.
        let off = Config {
            smooth_motion: Some(false),
            ..Config::default()
        };
        assert!(parse(&["-hd"]).unwrap().smooth_motion);
        assert!(!parse(&["-hd", "-nosmoothmotion"]).unwrap().smooth_motion);
        assert!(!parse(&["-hd"]).unwrap().with_config(&off).smooth_motion);
    }

    #[test]
    fn hd_races_have_all_there_is_until_the_player_says_otherwise() {
        // Who starts with -hd alone gets the whole modern picture; who has turned a part of it off
        // or chosen another strength or panel, in the file or for one start, keeps that.
        let look = |list: &[&str], config: &Config| {
            let now = parse(list).unwrap().with_config(config).picture();
            assert_eq!(now.keys, config.keys != Some(false));
            assert_eq!(now.lap_times, config.lap_times != Some(false));
            assert_eq!(now.shake, config.shake != Some(false));
            assert_eq!(now.map, config.map != Some(false));
            assert_eq!(
                now.sky,
                config.sky.unwrap_or(Sky::Day),
                "a race starts by day"
            );
            (now.slick, now.look_ahead, now.panel.name())
        };
        let (none, mut kept) = (Config::default(), Config::default());
        assert_eq!(look(&["-hd"], &none), (true, 2, "sharp"));
        let list = ["-hd", "-noslick", "-lookahead=0", "-panel=original"];
        assert_eq!(look(&list, &none), (false, 0, "original"));
        (kept.slick, kept.look_ahead) = (Some(false), Some(1));
        (kept.panel, kept.keys) = (Some(RacePanel::New), Some(false));
        (kept.lap_times, kept.shake) = (Some(false), Some(false));
        kept.map = Some(false);
        kept.sky = Some(Sky::Storm);
        assert_eq!(look(&["-hd"], &kept), (false, 1, "new"));
        let list = ["-hd", "-slick", "-lookahead", "-panel=sharp"];
        assert_eq!(look(&list, &kept), (true, 2, "sharp"));
        assert_eq!(look(&["-hd", "-lookahead=3"], &kept).1, 3);
        for wrong in [
            "-lookahead=4",
            "-lookahead=",
            "-lookahead=far",
            "-lookaheads",
            "-panel",
            "-panel=old",
        ] {
            assert!(parse(&[wrong]).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_folder_of_car_pictures_is_read_only_for_hd_races() {
        // A player who plays without HD must not wait for 13 files, or be warned about one,
        // that no race will show.
        let config = Path::new("deadrally").join("config.toml");
        let dir = |list: &[&str]| parse(list).unwrap().car_pictures_dir(Some(&config));
        let beside = Some(Path::new("deadrally").join("hd"));
        assert_eq!(dir(&["-hd"]), beside);
        assert_eq!(dir(&["-hd", "-wide"]), beside);
        for list in [&["-wide"][..], &["-hd", "-nogl"], &["-hd", "-testscene"]] {
            assert_eq!(dir(list), None, "{list:?}");
        }
        assert_eq!(parse(&["-hd"]).unwrap().car_pictures_dir(None), None);
    }

    #[test]
    fn hd_races_are_filtered_whatever_f12_says() {
        // Their pixels are smaller than most screens' own scale: unfiltered, some rows would
        // be twice as high as others and shimmer as the track moves.
        for smooth in [false, true] {
            assert_eq!(scale_mode(1280, smooth), ScaleMode::Linear);
        }
    }

    #[test]
    fn widescreen_races_are_smoothed_only_when_asked() {
        // Their pixels are the 320x200 screens'; blurred always, F12 would do nothing.
        for columns in [320, 424, 560] {
            assert_eq!(scale_mode(columns, false), ScaleMode::Nearest);
            assert_eq!(scale_mode(columns, true), ScaleMode::Linear);
        }
    }

    #[test]
    fn smoothing_is_for_the_low_resolution_screens_and_the_menus_are_always_filtered() {
        // The original filters its 640x480 screens whatever F12 says (0x43B898) and its
        // 320x200 ones only when smoothing is on (0x43B6A2).
        for smooth in [false, true] {
            assert_eq!(scale_mode(640, smooth), ScaleMode::Linear);
        }
        assert_eq!(scale_mode(320, false), ScaleMode::Nearest);
        assert_eq!(scale_mode(320, true), ScaleMode::Linear);
    }

    #[test]
    fn unusable_data_says_how_to_point_at_other_data() {
        // A player whose copy is incomplete or damaged must learn how to choose another one.
        let empty = tempfile::tempdir().unwrap();
        let Err(NotLoaded { message, .. }) = load_game(Some(empty.path())) else {
            panic!("an empty folder is no game data");
        };
        for needle in ["--data", "DEADRALLY_DATA", "data_path"] {
            assert!(message.contains(needle), "{needle} missing in: {message}");
        }
    }

    #[test]
    fn the_folder_dialog_is_offered_only_when_choosing_can_help() {
        // A broken config file or a wrong --data must be reported as such: a dialog there
        // would ask for a folder the player already has, and rewrite their config file.
        let unreadable = || ValidationError::DirUnreadable {
            dir: PathBuf::from("/nowhere"),
            source: std::io::Error::other("gone"),
        };
        assert!(offers_dialog(&LocateError::NotSpecified {
            config_path: None
        }));
        assert!(offers_dialog(&LocateError::Invalid {
            source: DataSource::ConfigFile(PathBuf::from("config.toml")),
            error: unreadable(),
        }));
        assert!(!offers_dialog(&LocateError::Invalid {
            source: DataSource::CommandLine,
            error: unreadable(),
        }));
        assert!(!offers_dialog(&LocateError::Invalid {
            source: DataSource::Environment,
            error: unreadable(),
        }));
        assert!(!offers_dialog(&LocateError::Config(ConfigError::Parse {
            path: PathBuf::from("config.toml"),
            message: "line 1".to_owned(),
        })));
    }

    #[test]
    fn macos_launch_arguments_are_ignored() {
        // Finder may pass -psn_0_NNN on a first launch; refusing it would stop the game
        // before it shows anything.
        let options = parse(&["-psn_0_1234567", "-window"]).unwrap();
        assert!(options.windowed);
    }

    #[test]
    fn unknown_or_incomplete_options_are_errors() {
        // A typo such as -testcsene must not silently start the real game instead.
        assert!(parse(&["-testcsene"]).unwrap_err().contains("-testscene"));
        assert!(parse(&["--data"]).is_err());
    }
}
