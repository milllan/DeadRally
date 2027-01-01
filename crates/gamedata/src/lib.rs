//! Finds, validates and decodes the player's copy of the original game data (M0 spec section 6,
//! M1a spec section 4, M1b spec section 4.1, M2a spec section 4.1).
//!
//! Data files are only ever opened for reading; nothing is written into the data directory.

pub mod assets;
pub mod bmp;
pub mod bpa;
pub mod bpk;
pub mod car_pictures;
pub mod catalog;
pub mod cmf;
mod config;
mod config_file;
pub mod cups;
pub mod dr_cfg;
pub mod drive;
pub mod exe;
mod game_settings;
pub mod haf;
pub mod handling;
pub mod image;
mod known_versions;
mod locate;
mod lzw;
pub mod machine;
pub mod practice;
mod practice_hint;
pub mod race;
pub mod s3m;
pub mod save_game;
pub mod sound;
pub mod text;
pub mod today;
pub mod track;
mod validate;
mod whole_file;
pub mod xm;

pub use config::{
    Camera, Config, ConfigError, HdPicture, LOOK_AHEAD_MOST, LOOK_AHEAD_USUAL, RacePanel, Sky,
    VIEW_ROWS, VIEW_ROWS_USUAL, config_path, load_config,
};
pub use config_file::{save_data_path, save_settings};
pub use game_settings::GameSettings;
pub use known_versions::{KNOWN_VERSIONS, KnownFile, KnownVersion, REQUIRED_FILES};
pub use locate::{DATA_ENV_VAR, DataSource, LocateError, Located, STEAM_SUBDIR, locate};
pub use lzw::LzwError;
pub use validate::{FileReport, Outcome, Validation, ValidationError, validate};
