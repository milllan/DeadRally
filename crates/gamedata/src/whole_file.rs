//! Writing the player's files so that there is never half a one: the computer may go off at any
//! moment.

use std::io;
use std::path::Path;

/// Writes the file at `path`, and its folder if need be: beside it first, as `NAME.partial`, and
/// then renamed over it.
///
/// # Errors
///
/// When the folder cannot be made or the file written; what was there before is still there then.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}
