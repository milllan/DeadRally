//! Reading DeadRally's config file (spec section 6).

use std::fs;

use deadrally_gamedata::{
    Camera, ConfigError, HdPicture, RacePanel, Sky, VIEW_ROWS, config_path, load_config,
    save_data_path, save_settings,
};
use tempfile::tempdir;

#[test]
fn a_missing_config_file_is_not_an_error() {
    // Most players never write one.
    let dir = tempdir().unwrap();
    assert_eq!(load_config(&dir.path().join("config.toml")).unwrap(), None);
}

#[test]
fn malformed_toml_reports_where() {
    // Users edit this file by hand in M0; the error must point at the broken line.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "# comment\ndata_path = \"unterminated\n").unwrap();
    let error = load_config(&path).unwrap_err();
    assert!(matches!(error, ConfigError::Parse { .. }));
    assert!(error.to_string().contains("line 2"), "{error}");
}

#[test]
fn data_path_must_be_a_string() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "data_path = 42\n").unwrap();
    assert!(matches!(
        load_config(&path),
        Err(ConfigError::WrongType {
            key: "data_path",
            ..
        })
    ));
}

#[test]
fn unknown_keys_are_warnings_not_errors() {
    // Later versions add keys; an older binary must still start with a newer config.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "data_path = \"/games/dr\"\nwidescreen = true\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!(
        config.data_path.as_deref(),
        Some(std::path::Path::new("/games/dr"))
    );
    assert_eq!(config.warnings.len(), 1);
    assert!(config.warnings[0].contains("widescreen"));
}

#[test]
fn a_leading_tilde_means_the_home_directory() {
    // Nothing expands `~` inside a file, but it is what people write.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "data_path = \"~/games/DeathRally\"\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    let home = directories::BaseDirs::new()
        .unwrap()
        .home_dir()
        .to_path_buf();
    assert_eq!(config.data_path, Some(home.join("games/DeathRally")));
}

#[test]
fn the_config_file_lives_in_a_deadrally_directory() {
    let path = config_path().expect("CI machines and developers have a home directory");
    assert_eq!(path.file_name().unwrap(), "config.toml");
    let parent = path.parent().unwrap().to_string_lossy().to_lowercase();
    assert!(parent.contains("deadrally"), "{parent}");
}

#[test]
fn the_originals_display_options_can_be_kept_in_the_file() {
    // The original takes -window, -smooth and -nogl on its command line only; a player who
    // wants them every time writes them once here (spec M7).
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "window = true\nsmooth = true\nnogl = false\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!(
        (config.window, config.smooth, config.nogl, config.vsync),
        (Some(true), Some(true), Some(false), None)
    );
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
}

#[test]
fn a_display_option_that_is_not_true_or_false_is_a_warning() {
    // "yes" must not be read as off without a word, nor stop the game from finding its data
    // in the same file.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "smooth = \"yes\"\ndata_path = \"/games/dr\"\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!(config.smooth, None);
    assert_eq!(
        config.data_path.as_deref(),
        Some(std::path::Path::new("/games/dr"))
    );
    assert_eq!(config.warnings.len(), 1);
    assert!(
        config.warnings[0].contains("smooth"),
        "{:?}",
        config.warnings
    );
}

#[test]
fn the_chosen_data_folder_is_written_and_the_other_settings_kept() {
    // The first start asks for the game's folder once; the next start must find it there
    // without losing what the player wrote.
    let dir = tempdir().unwrap();
    let path = dir.path().join("DeadRally").join("config.toml");
    save_data_path(&path, std::path::Path::new("/games/first")).unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!(
        config.data_path.as_deref(),
        Some(std::path::Path::new("/games/first"))
    );
    fs::write(&path, "smooth = true\ndata_path = \"/games/old\"\n").unwrap();
    save_data_path(&path, std::path::Path::new("/games/new")).unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!(
        config.data_path.as_deref(),
        Some(std::path::Path::new("/games/new"))
    );
    assert_eq!(config.smooth, Some(true));
}

#[test]
fn widescreen_and_hd_races_can_be_switched_on_in_the_file() {
    // Off unless the player asks: a file without the key leaves it unset.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "wide = true\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!((config.wide, config.hd), (Some(true), None));
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    fs::write(&path, "hd = true\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!((config.wide, config.hd), (None, Some(true)));
    assert_eq!(config.smooth_motion, None);
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    fs::write(&path, "slick = true\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!((config.hd, config.slick), (None, Some(true)));
    fs::write(&path, "smooth_motion = false\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!(config.smooth_motion, Some(false));
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
}

#[test]
fn the_automatic_save_the_quick_start_and_the_quick_screens_can_be_turned_off_in_the_file() {
    // On unless the player asks: a file without the key leaves it unset.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for (text, autosave, quick_start, quick_screens) in [
        ("hd = true\n", None, None, None),
        ("autosave = false\n", Some(false), None, None),
        ("quick_start = false\n", None, Some(false), None),
        ("quick_screens = false\n", None, None, Some(false)),
    ] {
        fs::write(&path, text).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!(
            (config.autosave, config.quick_start, config.quick_screens),
            (autosave, quick_start, quick_screens)
        );
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    }
}

#[test]
fn the_pause_the_stereo_and_the_stakes_can_be_turned_off_in_the_file() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for (text, pauses, stereo, stakes) in [
        ("hd = true\n", None, None, None),
        ("pause_unfocused = false\n", Some(false), None, None),
        ("stereo = false\n", None, Some(false), None),
        ("stakes = false\n", None, None, Some(false)),
    ] {
        fs::write(&path, text).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        let kept = (config.pause_unfocused, config.stereo, config.stakes);
        assert_eq!(kept, (pauses, stereo, stakes));
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    }
}

#[test]
fn the_hits_can_be_silenced_in_the_file() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "hit_sounds = false\n").unwrap();
    let config = load_config(&path).unwrap().unwrap();
    assert_eq!(config.hit_sounds, Some(false));
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
}

#[test]
fn todays_drive_can_be_turned_off_in_the_file() {
    // Whoever wants no word of it says so once.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for (text, todays_drive) in [
        ("hd = true\n", None),
        ("todays_drive = false\n", Some(false)),
    ] {
        fs::write(&path, text).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!(config.todays_drive, todays_drive);
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    }
}

#[test]
fn how_far_races_look_ahead_is_kept_in_the_file() {
    // `true` for whoever only wants it on, a number for whoever has tried them; a wrong one is
    // named and does not stop the game.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for (kept, ahead) in [("true", 2), ("false", 0), ("1", 1), ("3", 3)] {
        fs::write(&path, format!("look_ahead = {kept}\n")).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!(config.look_ahead, Some(ahead), "{kept}");
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    }
    for wrong in ["4", "-1", "\"far\""] {
        fs::write(&path, format!("look_ahead = {wrong}\n")).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!((config.look_ahead, config.warnings.len()), (None, 1));
    }
}

#[test]
fn how_large_the_3d_view_is_is_kept_in_the_file() {
    // The game writes it; one that somebody has written and that there is not counts as none.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for rows in VIEW_ROWS {
        save_settings(&path, &[("view_rows", rows.to_string())]).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!((config.view_rows, config.warnings.len()), (Some(rows), 0));
    }
    for wrong in ["720", "-800", "\"800\"", "true"] {
        fs::write(&path, format!("view_rows = {wrong}\n")).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!((config.view_rows, config.warnings.len()), (None, 1));
    }
}

#[test]
fn the_panel_and_the_list_of_keys_are_kept_in_the_file() {
    // Who likes one panel best, or knows the keys, says so once; a wrong name is named and does not
    // stop the game.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    for panel in RacePanel::ALL {
        fs::write(
            &path,
            format!("panel = \"{}\"\nkeys = false\n", panel.name()),
        )
        .unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!((config.panel, config.keys), (Some(panel), Some(false)));
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    }
    for wrong in ["\"old\"", "true", "1"] {
        fs::write(&path, format!("panel = {wrong}\n")).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!((config.panel, config.warnings.len()), (None, 1), "{wrong}");
    }
}

/// A picture unlike what a game starts with.
const PICTURE: HdPicture = HdPicture {
    slick: false,
    panel: RacePanel::New,
    look_ahead: 3,
    smooth_motion: false,
    keys: false,
    lap_times: false,
    shake: false,
    map: false,
    sky: Sky::Storm,
    camera: Camera::Tilted,
};

#[test]
fn settings_are_written_into_the_player_s_own_file() {
    // The file is the player's: their comments, order and spacing stay, and so do keys this
    // version does not know.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let before = "# my settings\n\ndata_path = \"/games/dr # 1\"  # the Steam one\nlook_ahead=true # nice\n\
                  \npanel = 'sharp'\t# or new\nlater = [1, 2]\nslick = true";
    let after = "# my settings\n\ndata_path = \"/games/dr # 1\"  # the Steam one\nlook_ahead=3 # nice\n\
                 \npanel = \"new\"\t# or new\nlater = [1, 2]\nslick = false\nsmooth_motion = false\n\
                 keys = false\nlap_times = false\nshake = false\nmap = false\nsky = \"storm\"\n\
                 camera = \"tilted\"\n";
    for lines in ["\n", "\r\n"] {
        fs::write(&path, before.replace('\n', lines)).unwrap();
        save_settings(&path, &PICTURE.settings()).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(written, after.replace('\n', lines));
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "nothing left");
}

/// Who had chosen Tilted before there were two such views finds the one that now has the name.
#[test]
fn every_view_s_name_is_read_and_v_goes_through_them_all() {
    let names = ["above", "tilted", "high", "chase", "bonnet"];
    assert_eq!(Camera::ALL.map(Camera::name), names);
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut camera = Camera::Above;
    for name in names {
        fs::write(&path, format!("camera = \"{name}\"\n")).unwrap();
        assert_eq!(load_config(&path).unwrap().unwrap().camera, Some(camera));
        camera = camera.next();
    }
    assert_eq!(camera, Camera::Above);
}

#[test]
fn settings_written_are_read_back() {
    // Without a file yet, and in one whose end belongs to a table.
    let dir = tempdir().unwrap();
    for (name, text) in [
        ("new", None),
        ("tables", Some("wide = true\n[later]\na = 1\n")),
    ] {
        let path = dir.path().join(name).join("config.toml");
        if let Some(text) = text {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
        }
        save_settings(&path, &PICTURE.settings()).unwrap();
        let config = load_config(&path).unwrap().unwrap();
        assert_eq!((config.slick, config.keys), (Some(false), Some(false)));
        assert_eq!(config.lap_times, Some(false));
        assert_eq!(config.shake, Some(false));
        assert_eq!(config.map, Some(false));
        assert_eq!((config.shake, config.sky), (Some(false), Some(Sky::Storm)));
        assert_eq!(config.camera, Some(Camera::Tilted));
        assert_eq!(config.panel, Some(RacePanel::New));
        assert_eq!(config.look_ahead, Some(3));
        assert_eq!(config.smooth_motion, Some(false));
        assert_eq!(config.wide, text.map(|_| true));
    }
}

#[test]
fn a_broken_file_is_not_written_over() {
    // What the player mistyped is still there to be mended.
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "slick = \n").unwrap();
    let error = save_settings(&path, &PICTURE.settings()).unwrap_err();
    assert!(matches!(error, ConfigError::Parse { .. }), "{error}");
    assert_eq!(fs::read_to_string(&path).unwrap(), "slick = \n");
}

#[cfg(unix)]
#[test]
fn a_config_file_kept_elsewhere_stays_there() {
    // Players who keep their settings in one folder link them from here.
    let dir = tempdir().unwrap();
    let (kept, path) = (dir.path().join("kept.toml"), dir.path().join("config.toml"));
    fs::write(&kept, "hd = true\n").unwrap();
    std::os::unix::fs::symlink(&kept, &path).unwrap();
    save_settings(&path, &[("keys", "false".to_owned())]).unwrap();
    assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
    assert_eq!(
        fs::read_to_string(&kept).unwrap(),
        "hd = true\nkeys = false\n"
    );
}
