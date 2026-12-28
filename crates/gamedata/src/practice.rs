//! DeadRally's best practice laps (docs/design/2026-12-28-practice-design.md), by circuit and
//! car, in a small file of their own beside `dr.cfg`: a tag, then each lap in hundredths.

use std::io;
use std::path::{Path, PathBuf};

use crate::dr_cfg::ARENA;
use crate::save_game::{clock, in_hundredths};

const TAG: &[u8; 4] = b"DRPL";
/// The 18 circuits and the Arena, and the cars.
const CIRCUITS: usize = ARENA + 1;
const CARS: usize = 6;
const FILE_BYTES: usize = TAG.len() + 4 * CIRCUITS * CARS;

/// The best practice laps, in hundredths, 0 for none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PracticeBest {
    laps: [[u32; CARS]; CIRCUITS],
}

impl PracticeBest {
    /// The best practice lap of `car` on `circuit` (or [`ARENA`]).
    pub fn lap(&self, circuit: usize, car: usize) -> Option<[u32; 3]> {
        clock(self.laps[circuit][car])
    }

    /// `time` kept when it is the first or better; whether it was.
    pub fn keep_lap(&mut self, circuit: usize, car: usize, time: [u32; 3]) -> bool {
        let (best, time) = (&mut self.laps[circuit][car], in_hundredths(time));
        let kept = time > 0 && (*best == 0 || time < *best);
        if kept {
            *best = time;
        }
        kept
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let laps = self.laps.as_flattened().iter();
        let laps = laps.flat_map(|lap| lap.to_le_bytes());
        TAG.iter().copied().chain(laps).collect()
    }

    /// The laps a file holds; `None` when it is not a whole one.
    pub fn parse(file: &[u8]) -> Option<PracticeBest> {
        let laps = file.strip_prefix(TAG).filter(|_| file.len() == FILE_BYTES);
        let laps = laps?.as_chunks::<4>().0;
        let mut best = PracticeBest::default();
        for (lap, &bytes) in best.laps.as_flattened_mut().iter_mut().zip(laps) {
            *lap = u32::from_le_bytes(bytes);
        }
        Some(best)
    }
}

/// The file beside DeadRally's own `dr.cfg`.
pub fn path_beside(dr_cfg: &Path) -> PathBuf {
    dr_cfg.with_file_name("practice.dat")
}

/// The laps in the file at `path`, none when there is no file yet; and a warning when there is
/// one that cannot be used, which counts as empty.
pub fn load(path: &Path) -> (PracticeBest, Option<String>) {
    let why = match std::fs::read(path) {
        Ok(file) => match PracticeBest::parse(&file) {
            Some(best) => return (best, None),
            None => "it is not a whole file of practice laps".to_owned(),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (PracticeBest::default(), None);
        }
        Err(error) => error.to_string(),
    };
    let warning = format!(
        "Cannot use the best practice laps in {}: {why}. Practice starts without them.",
        path.display()
    );
    (PracticeBest::default(), Some(warning))
}

/// Writes the file at `path`: beside it first and then renamed over it, so that there is never
/// half a one.
///
/// # Errors
///
/// When the folder cannot be made or the file written.
pub fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("dat.partial");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_better_lap_is_kept_by_circuit_and_car() {
        let mut best = PracticeBest::default();
        assert_eq!(best.lap(14, 0), None);
        assert!(best.keep_lap(14, 0, [0, 14, 2]));
        assert!(!best.keep_lap(14, 0, [0, 14, 2]), "as good is no better");
        assert!(!best.keep_lap(14, 0, [0, 15, 0]), "a worse one");
        assert!(best.keep_lap(14, 0, [0, 13, 99]));
        assert!(best.keep_lap(ARENA, 5, [1, 2, 3]));
        assert_eq!(best.lap(14, 0), Some([0, 13, 99]));
        assert_eq!(best.lap(ARENA, 5), Some([1, 2, 3]));
        assert_eq!((best.lap(14, 1), best.lap(13, 0)), (None, None));
    }

    /// What a player drove must be there at the next start, and a file that is damaged must not
    /// stop the game nor give a lap nobody drove: it counts as empty, and the player is told.
    /// Every player begins without a file, which needs no warning.
    #[test]
    fn the_file_reads_back_as_written_and_a_broken_one_is_empty() {
        let dir = std::env::temp_dir().join(format!("deadrally-practice-{}", std::process::id()));
        let path = path_beside(&dir.join("own").join("dr.cfg"));
        assert_eq!(load(&path), (PracticeBest::default(), None));
        let mut best = PracticeBest::default();
        best.keep_lap(0, 0, [0, 30, 1]);
        best.keep_lap(ARENA, 5, [0, 11, 57]);
        save(&path, &best.to_bytes()).unwrap();
        assert_eq!(load(&path), (best.clone(), None));
        best.keep_lap(0, 0, [0, 29, 0]);
        save(&path, &best.to_bytes()).unwrap();
        assert_eq!(load(&path), (best.clone(), None));
        let files = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(files, 1, "nothing half-written is left");
        let whole = best.to_bytes();
        let longer = [&whole[..], &[0]].concat();
        for broken in [&whole[..whole.len() - 1], &longer, &whole[1..], &[], b"x"] {
            std::fs::write(&path, broken).unwrap();
            let (laps, warning) = load(&path);
            assert_eq!(laps, PracticeBest::default());
            assert!(warning.unwrap().contains("practice.dat"));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
