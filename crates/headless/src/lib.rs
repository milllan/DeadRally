//! What of this program another one runs too: the machine that presses keys ([`monkey`]), which
//! `crates/hunt3d` has play with the 3D view on. That one draws on the graphics chip; nothing here does.

pub mod monkey;

use std::path::Path;

use deadrally_gamedata::{DATA_ENV_VAR, Located, Outcome, config_path, locate};

/// Finds and validates the data like `check-data`, warning instead of failing on an unknown
/// version.
pub fn locate_data(cli: Option<&Path>) -> Result<Located, String> {
    let config = config_path();
    let env = std::env::var_os(DATA_ENV_VAR);
    let located =
        locate(cli, env.as_deref(), config.as_deref()).map_err(|error| error.to_string())?;
    for warning in &located.config_warnings {
        eprintln!("warning: {warning}");
    }
    if let Outcome::Unknown { closest, .. } = &located.validation.outcome {
        eprintln!(
            "warning: unknown data version (closest: {closest}); it may not match the original"
        );
    }
    Ok(located)
}
