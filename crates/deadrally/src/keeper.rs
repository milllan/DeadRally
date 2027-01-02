//! Keeps in `config.toml` what the player sets in the game, with the keys or on the pages in
//! Configure, for the next start: only a setting that has changed since this one.

use std::io::{self, Write};
use std::path::PathBuf;

use deadrally_gamedata::{GameSettings, HdPicture, save_settings};

/// How long nothing more has changed when it is written, in ticks: half a second, so that a key
/// held down writes once.
const SETTLED: u32 = 36;

/// What is kept: how HD races look, the page "Game", who the opponents are, and what the computer keeps
/// up with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    pub picture: HdPicture,
    pub game: GameSettings,
    pub smart_opponents: bool,
    /// The rows of the 3D view's frames in the next race, which the game finds out by itself.
    pub view_rows: u32,
}

impl Kept {
    /// Each setting's key in the file, and its value there.
    fn settings(self) -> impl Iterator<Item = (&'static str, String)> {
        let smart = ("smart_opponents", self.smart_opponents.to_string());
        let picture = self.picture.settings().into_iter();
        let rows = ("view_rows", self.view_rows.to_string());
        picture.chain(self.game.settings()).chain([smart, rows])
    }
}

pub struct Keeper {
    path: Option<PathBuf>,
    /// The settings as they were last.
    kept: Kept,
    /// Those to write, by their keys in the file, and the ticks since the last change.
    changed: Vec<(&'static str, String)>,
    since: u32,
    warned: bool,
}

impl Keeper {
    /// Keeps them in the config file at `path`; `kept` is how the game starts, whoever said so.
    pub fn new(path: Option<PathBuf>, kept: Kept) -> Keeper {
        Keeper {
            path,
            kept,
            changed: Vec::new(),
            since: 0,
            warned: false,
        }
    }

    /// `ticks` have gone by, and the settings are `kept` now.
    pub fn pass(&mut self, ticks: u32, kept: Kept) {
        self.since = self.since.saturating_add(ticks);
        if kept != self.kept {
            for (now, before) in kept.settings().zip(self.kept.settings()) {
                if now != before {
                    self.changed.retain(|(key, _)| *key != now.0);
                    self.changed.push(now);
                }
            }
            (self.kept, self.since) = (kept, 0);
        }
        if self.since >= SETTLED {
            self.write();
        }
    }

    /// Writes what has changed. What cannot be written holds for this start, with one warning.
    pub fn write(&mut self) {
        let changed = std::mem::take(&mut self.changed);
        if changed.is_empty() {
            return;
        }
        let failure = match &self.path {
            Some(path) => save_settings(path, &changed)
                .err()
                .map(|error| error.to_string()),
            None => Some("no configuration folder".to_owned()),
        };
        if let Some(failure) = failure
            && !std::mem::replace(&mut self.warned, true)
        {
            // The terminal may be gone with the desktop, which must not keep the game (`desktop.rs`).
            let _ = writeln!(
                io::stderr(),
                "warning: what you set in the game holds for this start only: {failure}"
            );
        }
    }
}

/// However the game ends, what was changed just before is kept.
impl Drop for Keeper {
    fn drop(&mut self) {
        self.write();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadrally_gamedata::{RacePanel, Sky, load_config};
    use std::fs;

    const START: Kept = Kept {
        picture: HdPicture {
            slick: false,
            panel: RacePanel::Sharp,
            look_ahead: 2,
            smooth_motion: true,
            keys: true,
            lap_times: true,
            shake: true,
            map: true,
            sky: Sky::Day,
            camera: deadrally_gamedata::Camera::Above,
        },
        game: GameSettings {
            quick_screens: true,
            stakes: true,
            changing_sky: false,
            autosave: true,
            stereo: true,
            pause_unfocused: true,
            quick_start: true,
        },
        smart_opponents: false,
        view_rows: 800,
    };

    #[test]
    fn a_change_is_written_once_it_has_settled_and_nothing_else_is() {
        // The start had -noslick for once: changing the panel must not make that the file's. And a
        // held key must not write the file at each of its steps.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "slick = true\n").unwrap();
        let mut keeper = Keeper::new(Some(path.clone()), START);
        keeper.pass(1_000, START);
        let mut kept = START;
        for _ in 0..4 {
            kept.picture.panel = kept.picture.panel.next();
            keeper.pass(SETTLED - 1, kept);
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), "slick = true\n");
        keeper.pass(SETTLED, kept);
        let text = "slick = true\npanel = \"new\"\n";
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        // There and back is a change too: the player has had it so last.
        for slick in [true, false] {
            kept.picture.slick = slick;
            keeper.pass(1, kept);
        }
        (kept.game.stereo, kept.smart_opponents) = (false, true);
        kept.game.autosave = false;
        kept.view_rows = 640;
        keeper.pass(1, kept);
        drop(keeper);
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!(config.slick, Some(false), "kept as the game ends");
        assert_eq!((config.stereo, config.autosave), (Some(false), Some(false)));
        assert_eq!((config.quick_start, config.quick_screens), (None, None));
        assert_eq!(config.smart_opponents, Some(true));
        assert_eq!(config.view_rows, Some(640));
        assert_eq!((config.panel, config.keys), (Some(RacePanel::New), None));
    }

    #[test]
    fn a_broken_file_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "slick = \n").unwrap();
        let mut keeper = Keeper::new(Some(path.clone()), START);
        let mut slick = START;
        slick.picture.slick = true;
        keeper.pass(0, slick);
        keeper.pass(SETTLED, slick);
        assert!(keeper.warned);
        assert_eq!(fs::read_to_string(&path).unwrap(), "slick = \n");
    }
}
