//! The parts of the app around its window and its loop (`main.rs`): a library, so that what looks for
//! faults in the 3D view (`crates/hunt3d`) runs the app's own [`race3d`] and not a copy of it.

#![allow(
    clippy::new_without_default,
    reason = "its parts are for the app, which makes each of them in one place"
)]

pub mod bench3d;
pub mod desktop;
pub mod keeper;
pub mod key_strip;
pub mod keymap;
pub mod overlay;
pub mod pace;
pub mod painters;
pub mod race3d;
pub mod snapshots;
pub mod switches;
