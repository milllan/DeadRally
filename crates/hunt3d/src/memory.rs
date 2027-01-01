//! How much memory this process has, its own and the graphics chip's, as Linux tells it.

use std::collections::BTreeMap;

/// In megabytes: what it has of the computer's, and what its chip's driver has for it. None of the
/// latter where the driver does not say, as with a program that pretends to be a chip, whose memory is
/// the computer's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    pub own: f64,
    pub chip: f64,
}

pub fn now() -> Memory {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let own = status
        .lines()
        .find_map(|line| line.strip_prefix("RssAnon:"));
    let mut clients: BTreeMap<String, f64> = BTreeMap::new();
    let files = std::fs::read_dir("/proc/self/fdinfo").into_iter().flatten();
    for file in files.flatten() {
        let Ok(text) = std::fs::read_to_string(file.path()) else {
            continue;
        };
        let find = |name: &str| text.lines().find_map(|line| line.strip_prefix(name));
        let Some(client) = find("drm-client-id:") else {
            continue;
        };
        let parts =
            ["drm-memory-vram:", "drm-memory-gtt:"].map(|name| find(name).map_or(0.0, megabytes));
        clients.insert(client.trim().to_owned(), parts.iter().sum());
    }
    Memory {
        own: own.map_or(0.0, megabytes),
        chip: clients.values().sum(),
    }
}

/// Of a number of `kB`.
fn megabytes(text: &str) -> f64 {
    let number = text.split_whitespace().next();
    number
        .and_then(|number| number.parse::<f64>().ok())
        .unwrap_or(0.0)
        / 1024.0
}
