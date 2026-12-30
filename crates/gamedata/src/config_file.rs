//! Writing single settings into the player's `config.toml`, whose other lines are the player's own:
//! their keys, comments and order stay as they are.

use std::io;
use std::path::Path;

use toml::de::{DeTable, DeValue};

use crate::ConfigError;

/// Keeps `settings`, each a key and its value as TOML has it, in the config file at `path`,
/// creating the file and its folder if need be. Everything else in the file stays as it is, and it
/// is not written when it says all that already. It is written beside its place first and then
/// renamed over it, so that there is never half a one.
///
/// # Errors
///
/// [`ConfigError`] when the file exists but cannot be read or is not TOML, or cannot be written.
pub fn save_settings(path: &Path, settings: &[(&str, String)]) -> Result<(), ConfigError> {
    // A link to a file kept elsewhere stays one.
    let place = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let text = match std::fs::read_to_string(&place) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(source) => {
            return Err(ConfigError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let changed = with_settings(&text, settings).map_err(|error| ConfigError::Parse {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;
    if changed == text {
        return Ok(());
    }
    write_whole(&place, &changed).map_err(|source| ConfigError::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// Keeps `dir` as `data_path` in the config file at `path`.
///
/// # Errors
///
/// As [`save_settings`].
pub fn save_data_path(path: &Path, dir: &Path) -> Result<(), ConfigError> {
    let dir = toml::Value::String(dir.to_string_lossy().into_owned());
    save_settings(path, &[("data_path", dir.to_string())])
}

fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let partial = path.with_extension("toml.partial");
    std::fs::write(&partial, text)?;
    std::fs::rename(&partial, path)
}

/// `text` with each of `settings`: its value in the place of the one it has, or a line of its own.
fn with_settings(text: &str, settings: &[(&str, String)]) -> Result<String, toml::de::Error> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut text = text.to_owned();
    for (key, value) in settings {
        let document = DeTable::parse(&text)?;
        let table = document.get_ref();
        let old = table.iter().find(|(name, _)| name.get_ref() == key);
        let line = format!("{key} = {value}{newline}");
        if let Some((_, old)) = old {
            let place = old.span();
            text.replace_range(place, value);
        } else if table.values().any(|value| has_tables(value.get_ref())) {
            // At the end it would belong to the last table.
            text.insert_str(0, &line);
        } else {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push_str(newline);
            }
            text.push_str(&line);
        }
    }
    Ok(text)
}

/// Whether `value` may be a `[table]` or `[[tables]]` of its own.
fn has_tables(value: &DeValue<'_>) -> bool {
    match value {
        DeValue::Table(_) => true,
        DeValue::Array(values) => values.iter().any(|value| value.get_ref().is_table()),
        _ => false,
    }
}
