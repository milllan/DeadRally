use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use directories::{BaseDirs, ProjectDirs};

/// DeadRally's own settings. DeadRally writes the file only to keep the data folder chosen at
/// the first start and what the player sets in the game ([`crate::save_settings`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// `data_path`: the directory with the original game data.
    pub data_path: Option<PathBuf>,
    /// The original's command-line options, kept here (spec M7): `window` (`-window`), `smooth`
    /// (`-smooth`), `nogl` (`-nogl`), and `vsync` (off as `-novsync`).
    pub window: Option<bool>,
    pub smooth: Option<bool>,
    pub nogl: Option<bool>,
    pub vsync: Option<bool>,
    /// `wide`: DeadRally's widescreen races (`-wide`; `-nowide` says no). HD races are
    /// widescreen when it is not given.
    pub wide: Option<bool>,
    /// `hd`: DeadRally's HD races (`-hd`).
    pub hd: Option<bool>,
    /// `smooth_motion`: whether HD races show the movement between ticks (`-nosmoothmotion`
    /// says no).
    pub smooth_motion: Option<bool>,
    /// `look_ahead`: how far ahead of the car HD races look (`-lookahead`), 1 to
    /// [`LOOK_AHEAD_MOST`], or 0 for the original's view. `true` in the file is
    /// [`LOOK_AHEAD_USUAL`].
    pub look_ahead: Option<u8>,
    /// `slick`: whether HD races start in the slick look (`-slick`).
    pub slick: Option<bool>,
    /// `panel`: which status bar HD races show (`-panel=`).
    pub panel: Option<RacePanel>,
    /// `sky`: what hour and weather HD races have.
    pub sky: Option<Sky>,
    /// `camera`: where they are seen from, those that can be seen otherwise than from above.
    pub camera: Option<Camera>,
    /// `view_rows`: how large the frames of the view in 3D are, one of [`VIEW_ROWS`]: the game finds out
    /// what the computer keeps up with and writes it.
    pub view_rows: Option<u32>,
    /// `keys`: whether HD races begin with a list of the keys that change their picture.
    pub keys: Option<bool>,
    /// `shake`: whether blasts and crashes jolt the view of HD races.
    pub shake: Option<bool>,
    /// `lap_times`: whether HD races show each lap's time and its gap to the best.
    pub lap_times: Option<bool>,
    /// `map`: whether HD races show a small map of the circuit.
    pub map: Option<bool>,
    /// `autosave`: whether the game saves itself after each race; it does when it is not given.
    pub autosave: Option<bool>,
    /// `quick_start`: whether one Escape leads past the intro and the logos to the main menu, and
    /// the intro sounds at the player's volumes; so it is when it is not given.
    pub quick_start: Option<bool>,
    /// `quick_screens`: whether a key goes on at once where the original waits between the shop and
    /// a race; it does when it is not given.
    pub quick_screens: Option<bool>,
    /// `stakes`: whether an HD game shows the races' points, how far the campaign is, the driver
    /// under contract and what a car costs after the trade-in; it does when it is not given.
    pub stakes: Option<bool>,
    /// `changing_sky`: whether each race of the campaign has a sky of its own; it has the one of
    /// `sky` when it is not given.
    pub changing_sky: Option<bool>,
    /// `pause_unfocused`: whether a race pauses and the game is silent while its window is without
    /// the focus; so it is when it is not given.
    pub pause_unfocused: Option<bool>,
    /// `stereo`: whether a race's sounds come from where they are; they do when it is not given.
    pub stereo: Option<bool>,
    /// `hit_sounds`: whether hits are heard in HD races and the music gives way to a crash; so it is
    /// when it is not given.
    pub hit_sounds: Option<bool>,
    /// `smart_opponents`: whether the opponents drive DeadRally's own way (`-smartopponents`;
    /// `-nosmartopponents` says no); they drive as the original's when it is not given.
    pub smart_opponents: Option<bool>,
    /// `quick_race`: whether an HD game has races without a campaign; it does when it is not given.
    pub quick_race: Option<bool>,
    /// `todays_drive`: whether the practice offers a medal for the day; it does when it is not given.
    pub todays_drive: Option<bool>,
    /// Human-readable notes about keys that were ignored.
    pub warnings: Vec<String>,
}

/// How far ahead HD races look when the player does not say, and at most.
pub const LOOK_AHEAD_USUAL: u8 = 2;
pub const LOOK_AHEAD_MOST: u8 = 3;
/// The rows that the 3D view's frames may have, the largest first; they have as many columns as the
/// screen's shape asks for. And how many they have on a computer that is not known yet: a first race that
/// is smooth is worth more than one that is sharp, and a fast computer goes up after it.
pub const VIEW_ROWS: [u32; 4] = [1200, 960, 800, 640];
pub const VIEW_ROWS_USUAL: u32 = 800;

/// The status bar at the left of HD races, and the small board that stands in for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RacePanel {
    /// The original's own pixels.
    Original,
    /// The original's made sharp.
    Sharp,
    /// DeadRally's, drawn anew in the original's places.
    New,
}

impl RacePanel {
    pub const ALL: [RacePanel; 3] = [RacePanel::Original, RacePanel::Sharp, RacePanel::New];

    /// What the player calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            RacePanel::Original => "original",
            RacePanel::Sharp => "sharp",
            RacePanel::New => "new",
        }
    }

    /// The one the player calls `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<RacePanel> {
        RacePanel::ALL
            .into_iter()
            .find(|panel| panel.name() == name)
    }

    /// The one after it, round and round.
    #[must_use]
    pub fn next(self) -> RacePanel {
        match self {
            RacePanel::Original => RacePanel::Sharp,
            RacePanel::Sharp => RacePanel::New,
            RacePanel::New => RacePanel::Original,
        }
    }

    /// The one before it.
    #[must_use]
    pub fn previous(self) -> RacePanel {
        self.next().next()
    }
}

/// Where an HD race is seen from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Camera {
    /// From above, as the original has it.
    #[default]
    Above,
    /// In 3D: the same, leaned back a little.
    Tilted,
    /// From behind the car and high over it, turning with the road.
    High,
    /// From close behind it, and off its bonnet.
    Chase,
    Bonnet,
}

impl Camera {
    pub const ALL: [Camera; 5] = [
        Camera::Above,
        Camera::Tilted,
        Camera::High,
        Camera::Chase,
        Camera::Bonnet,
    ];

    /// What the player calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Camera::Above => "above",
            Camera::Tilted => "tilted",
            Camera::High => "high",
            Camera::Chase => "chase",
            Camera::Bonnet => "bonnet",
        }
    }

    /// The one the player calls `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Camera> {
        Camera::ALL.into_iter().find(|camera| camera.name() == name)
    }

    /// The one after it, round and round.
    #[must_use]
    pub fn next(self) -> Camera {
        match self {
            Camera::Above => Camera::Tilted,
            Camera::Tilted => Camera::High,
            Camera::High => Camera::Chase,
            Camera::Chase => Camera::Bonnet,
            Camera::Bonnet => Camera::Above,
        }
    }

    /// Whether the race is drawn in 3D for it.
    #[must_use]
    pub fn is_3d(self) -> bool {
        self != Camera::Above
    }
}

/// The hour and the weather an HD race is seen and heard in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sky {
    /// The original's.
    #[default]
    Day,
    Night,
    Rain,
    /// Night and rain, with lightning.
    Storm,
}

impl Sky {
    pub const ALL: [Sky; 4] = [Sky::Day, Sky::Night, Sky::Rain, Sky::Storm];

    /// What the player calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Sky::Day => "day",
            Sky::Night => "night",
            Sky::Rain => "rain",
            Sky::Storm => "storm",
        }
    }

    /// The one the player calls `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Sky> {
        Sky::ALL.into_iter().find(|sky| sky.name() == name)
    }

    /// The one after it, round and round.
    #[must_use]
    pub fn next(self) -> Sky {
        match self {
            Sky::Day => Sky::Night,
            Sky::Night => Sky::Rain,
            Sky::Rain => Sky::Storm,
            Sky::Storm => Sky::Day,
        }
    }

    /// Whether it is dark.
    #[must_use]
    pub fn is_night(self) -> bool {
        matches!(self, Sky::Night | Sky::Storm)
    }

    /// Whether it rains.
    #[must_use]
    pub fn is_wet(self) -> bool {
        matches!(self, Sky::Rain | Sky::Storm)
    }
}

/// How an HD game shows its races, as the player sets it: with the keys, on the page in Configure,
/// in the file or for one start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HdPicture {
    pub slick: bool,
    pub panel: RacePanel,
    /// 0 to [`LOOK_AHEAD_MOST`].
    pub look_ahead: u8,
    pub smooth_motion: bool,
    /// Whether races begin with a list of the keys that change their picture.
    pub keys: bool,
    /// Whether they show each lap's time as it ends.
    pub lap_times: bool,
    /// Whether blasts and crashes jolt their view.
    pub shake: bool,
    /// Whether they show a small map of the circuit.
    pub map: bool,
    /// The sky they have.
    pub sky: Sky,
    /// Where they are seen from.
    pub camera: Camera,
}

impl HdPicture {
    /// Each setting's key in the file, and its value there.
    #[must_use]
    pub fn settings(&self) -> [(&'static str, String); 10] {
        [
            ("slick", self.slick.to_string()),
            ("panel", format!("\"{}\"", self.panel.name())),
            ("look_ahead", self.look_ahead.to_string()),
            ("smooth_motion", self.smooth_motion.to_string()),
            ("keys", self.keys.to_string()),
            ("lap_times", self.lap_times.to_string()),
            ("shake", self.shake.to_string()),
            ("map", self.map.to_string()),
            ("sky", format!("\"{}\"", self.sky.name())),
            ("camera", format!("\"{}\"", self.camera.name())),
        ]
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Read {
        path: PathBuf,
        source: io::Error,
    },
    Write {
        path: PathBuf,
        source: io::Error,
    },
    /// Not valid TOML; `message` includes the line and column.
    Parse {
        path: PathBuf,
        message: String,
    },
    WrongType {
        path: PathBuf,
        key: &'static str,
        expected: &'static str,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Read { path, source } => {
                write!(f, "cannot read config file {}: {source}", path.display())
            }
            ConfigError::Write { path, source } => {
                write!(f, "cannot write config file {}: {source}", path.display())
            }
            ConfigError::Parse { path, message } => {
                write!(
                    f,
                    "config file {} is not valid TOML: {message}",
                    path.display()
                )
            }
            ConfigError::WrongType {
                path,
                key,
                expected,
            } => {
                write!(
                    f,
                    "config file {}: `{key}` must be a {expected}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConfigError::Read { source, .. } | ConfigError::Write { source, .. } => Some(source),
            ConfigError::Parse { .. } | ConfigError::WrongType { .. } => None,
        }
    }
}

/// Where this platform keeps DeadRally's `config.toml`, or `None` when it has no config
/// directory (no home directory, for example).
#[must_use]
pub fn config_path() -> Option<PathBuf> {
    ProjectDirs::from("", "", "DeadRally").map(|dirs| dirs.config_dir().join("config.toml"))
}

/// Reads the config file. A file that does not exist is not an error: `Ok(None)`.
///
/// # Errors
///
/// [`ConfigError`] when the file exists but cannot be read, is not TOML, or `data_path` is not
/// a string.
pub fn load_config(path: &Path) -> Result<Option<Config>, ConfigError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ConfigError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let table: toml::Table = text
        .parse()
        .map_err(|error: toml::de::Error| ConfigError::Parse {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;

    let mut config = Config::default();
    for (key, value) in &table {
        match key.as_str() {
            "data_path" => match value.as_str() {
                Some(data_path) => config.data_path = Some(expand_home(data_path)),
                None => {
                    return Err(ConfigError::WrongType {
                        path: path.to_path_buf(),
                        key: "data_path",
                        expected: "string",
                    });
                }
            },
            key @ ("window" | "smooth" | "nogl" | "vsync" | "wide" | "hd" | "smooth_motion"
            | "slick" | "keys" | "lap_times" | "shake" | "map" | "autosave"
            | "quick_start" | "quick_screens" | "stakes" | "changing_sky"
            | "pause_unfocused" | "stereo" | "hit_sounds" | "smart_opponents"
            | "quick_race" | "todays_drive") => {
                // Such an option is no reason to refuse the file's `data_path`.
                let Some(on) = value.as_bool() else {
                    config.warnings.push(format!(
                        "`{key}` in {} must be true or false (ignored)",
                        path.display()
                    ));
                    continue;
                };
                let slot = match key {
                    "window" => &mut config.window,
                    "smooth" => &mut config.smooth,
                    "nogl" => &mut config.nogl,
                    "wide" => &mut config.wide,
                    "hd" => &mut config.hd,
                    "smooth_motion" => &mut config.smooth_motion,
                    "slick" => &mut config.slick,
                    "keys" => &mut config.keys,
                    "lap_times" => &mut config.lap_times,
                    "shake" => &mut config.shake,
                    "map" => &mut config.map,
                    "autosave" => &mut config.autosave,
                    "quick_start" => &mut config.quick_start,
                    "quick_screens" => &mut config.quick_screens,
                    "stakes" => &mut config.stakes,
                    "changing_sky" => &mut config.changing_sky,
                    "pause_unfocused" => &mut config.pause_unfocused,
                    "stereo" => &mut config.stereo,
                    "hit_sounds" => &mut config.hit_sounds,
                    "smart_opponents" => &mut config.smart_opponents,
                    "quick_race" => &mut config.quick_race,
                    "todays_drive" => &mut config.todays_drive,
                    _ => &mut config.vsync,
                };
                *slot = Some(on);
            }
            "look_ahead" => {
                config.look_ahead = match value {
                    toml::Value::Boolean(on) => Some(if *on { LOOK_AHEAD_USUAL } else { 0 }),
                    toml::Value::Integer(strength) => u8::try_from(*strength)
                        .ok()
                        .filter(|&strength| strength <= LOOK_AHEAD_MOST),
                    _ => None,
                };
                if config.look_ahead.is_none() {
                    config.warnings.push(format!(
                        "`look_ahead` in {} must be true, false or 0 to {LOOK_AHEAD_MOST} (ignored)",
                        path.display()
                    ));
                }
            }
            "panel" => {
                config.panel = value.as_str().and_then(RacePanel::named);
                if config.panel.is_none() {
                    config.warnings.push(format!(
                        "`panel` in {} must be \"original\", \"sharp\" or \"new\" (ignored)",
                        path.display()
                    ));
                }
            }
            "sky" => {
                config.sky = value.as_str().and_then(Sky::named);
                if config.sky.is_none() {
                    config.warnings.push(format!(
                        "`sky` in {} must be \"day\", \"night\", \"rain\" or \"storm\" (ignored)",
                        path.display()
                    ));
                }
            }
            "camera" => {
                config.camera = value.as_str().and_then(Camera::named);
                if config.camera.is_none() {
                    config.warnings.push(format!(
                        "`camera` in {} must be \"above\", \"tilted\", \"high\", \"chase\" or \"bonnet\" (ignored)",
                        path.display()
                    ));
                }
            }
            "view_rows" => {
                let rows = value.as_integer().and_then(|rows| u32::try_from(rows).ok());
                config.view_rows = rows.filter(|rows| VIEW_ROWS.contains(rows));
                if config.view_rows.is_none() {
                    config.warnings.push(format!(
                        "`view_rows` in {} must be 1200, 960, 800 or 640 (ignored)",
                        path.display()
                    ));
                }
            }
            unknown => config.warnings.push(format!(
                "unknown key `{unknown}` in {} (ignored)",
                path.display()
            )),
        }
    }
    Ok(Some(config))
}

/// Expands a leading `~`. The shell does this for `--data` and `DEADRALLY_DATA`, but nothing
/// does it inside a file, and `~` is the natural thing to write there.
fn expand_home(value: &str) -> PathBuf {
    let rest = if value == "~" {
        Some("")
    } else {
        value
            .strip_prefix("~/")
            .or_else(|| value.strip_prefix("~\\"))
    };
    match (rest, BaseDirs::new()) {
        (Some(rest), Some(base)) => base.home_dir().join(rest),
        _ => PathBuf::from(value),
    }
}
