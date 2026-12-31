//! How many of DeadRally's cups the player has won with each car
//! (docs/design/2026-12-31-cup-design.md), in a small file of their own beside `dr.cfg`: a tag, the
//! six counts, and a sum over both.

use std::io;
use std::path::{Path, PathBuf};

use crate::practice::sum;

const TAG: &[u8; 4] = b"DRCU";
const CARS: usize = 6;

/// The kinds of cups, whose wins are counted apart, each in a file of its own: so a DeadRally from
/// before the second still reads the first's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CupKind {
    Ordinary,
    FourSeasons,
}

impl CupKind {
    pub const ALL: [CupKind; 2] = [CupKind::Ordinary, CupKind::FourSeasons];

    /// Their file beside DeadRally's own `dr.cfg`; [`crate::practice::save`] writes it.
    #[must_use]
    pub fn path_beside(self, dr_cfg: &Path) -> PathBuf {
        dr_cfg.with_file_name(match self {
            CupKind::Ordinary => "cups.dat",
            CupKind::FourSeasons => "seasons.dat",
        })
    }
}

/// The cups won, by car.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CupsWon(pub [u32; CARS]);

impl CupsWon {
    pub fn won(&mut self, car: usize) {
        self.0[car] = self.0[car].saturating_add(1);
    }

    /// With how many cars at least one is won.
    pub fn cars(&self) -> usize {
        self.0.iter().filter(|&&won| won > 0).count()
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut file = TAG.to_vec();
        file.extend(self.0.iter().flat_map(|won| won.to_le_bytes()));
        file.extend(sum(&file).to_le_bytes());
        file
    }

    /// The cups a file holds; `None` when it is not a whole one.
    pub fn parse(file: &[u8]) -> Option<CupsWon> {
        let (whole, end) = file.split_last_chunk::<4>()?;
        let counts = whole.strip_prefix(TAG)?;
        if sum(whole) != u32::from_le_bytes(*end) || counts.len() != 4 * CARS {
            return None;
        }
        let mut cups = CupsWon::default();
        for (won, bytes) in cups.0.iter_mut().zip(counts.as_chunks::<4>().0) {
            *won = u32::from_le_bytes(*bytes);
        }
        Some(cups)
    }
}

/// The cups in the file at `path`, none when there is no file yet; and a warning when there is one
/// that cannot be used, which counts as empty.
pub fn load(path: &Path) -> (CupsWon, Option<String>) {
    let why = match std::fs::read(path) {
        Ok(file) => match CupsWon::parse(&file) {
            Some(cups) => return (cups, None),
            None => "it is not a whole file of cups".to_owned(),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => return (CupsWon::default(), None),
        Err(error) => error.to_string(),
    };
    let warning = format!(
        "Cannot use the cups won in {}: {why}. The count starts from none.",
        path.display()
    );
    (CupsWon::default(), Some(warning))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::practice::save;

    /// A cup won must be there at the next start; nobody has a file at first, which needs no
    /// warning, and a damaged one must neither stop the game nor give cups nobody won.
    #[test]
    fn the_cups_read_back_and_a_broken_file_is_empty() {
        let dir = std::env::temp_dir().join(format!("deadrally-cups-{}", std::process::id()));
        let path = CupKind::Ordinary.path_beside(&dir.join("own").join("dr.cfg"));
        assert_eq!(load(&path), (CupsWon::default(), None));
        let mut cups = CupsWon::default();
        for car in [2, 5, 2] {
            cups.won(car);
        }
        assert_eq!((cups.0, cups.cars()), ([0, 0, 2, 0, 0, 1], 2));
        save(&path, &cups.to_bytes()).unwrap();
        assert_eq!(load(&path), (cups, None));
        let whole = cups.to_bytes();
        let mut other = whole.clone();
        other[4] ^= 1;
        for broken in [&whole[..20], &other, &[], &[&whole[..], &[0]].concat()] {
            std::fs::write(&path, broken).unwrap();
            let (read, warning) = load(&path);
            assert_eq!(read, CupsWon::default());
            assert!(warning.unwrap().contains("cups.dat"));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
