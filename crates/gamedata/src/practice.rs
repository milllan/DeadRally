//! DeadRally's best practice laps (docs/design/2026-12-28-practice-design.md), by circuit and
//! car, the player's own cars and those borrowed as they are sold ([`AS_SOLD`]) apart, in a small
//! file of their own beside `dr.cfg`: a tag, each lap in hundredths, then for each whether its
//! drive is there ([`Drive`]) and the drive, and a sum over all that. Each kind of file has its
//! tag: the first had only the laps, and the next no borrowed cars.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::dr_cfg::ARENA;
use crate::drive::Drive;
use crate::save_game::{clock, in_hundredths};

const TAG: &[u8; 4] = b"DRPS";
const TAG_OF_OWN: &[u8; 4] = b"DRPD";
const TAG_OF_LAPS: &[u8; 4] = b"DRPL";
/// Car `c` as it is sold, without upgrades, is car `AS_SOLD + c` here; the player's own is `c`.
pub const AS_SOLD: usize = 6;
/// The 18 circuits and the Arena, and the cars: the player's own, then those as sold.
const CIRCUITS: usize = ARENA + 1;
const CARS: usize = 2 * AS_SOLD;

/// The best practice laps, in hundredths, 0 for none, and their drives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PracticeBest {
    laps: [[u32; CARS]; CIRCUITS],
    /// By circuit and car; a lap from a file without drives has none, nor has a very long one.
    drives: BTreeMap<(usize, usize), Drive>,
}

/// The sum at a file's end (FNV-1a): a drive with a wrong byte in it is a ghost through the walls.
pub(crate) fn sum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5, |sum, &byte| {
        (sum ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

impl PracticeBest {
    /// The best practice lap of `car` (or [`AS_SOLD`] and a car) on `circuit` (or [`ARENA`]).
    pub fn lap(&self, circuit: usize, car: usize) -> Option<[u32; 3]> {
        clock(self.laps[circuit][car])
    }

    /// The drive of that lap, if it is known.
    pub fn drive(&self, circuit: usize, car: usize) -> Option<&Drive> {
        self.drives.get(&(circuit, car))
    }

    /// `time` kept, with its `drive`, when it is the first or better; whether it was.
    pub fn keep_lap(
        &mut self,
        circuit: usize,
        car: usize,
        time: [u32; 3],
        drive: Option<Drive>,
    ) -> bool {
        let (best, time) = (&mut self.laps[circuit][car], in_hundredths(time));
        let kept = time > 0 && (*best == 0 || time < *best);
        if kept {
            *best = time;
            self.drives.remove(&(circuit, car));
            self.drives
                .extend(drive.map(|drive| ((circuit, car), drive)));
        }
        kept
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut file = TAG.to_vec();
        let laps = self.laps.as_flattened().iter();
        file.extend(laps.flat_map(|lap| lap.to_le_bytes()));
        for at in places(CARS) {
            let drive = self.drives.get(&at);
            file.push(drive.is_some().into());
            if let Some(drive) = drive {
                drive.write(&mut file);
            }
        }
        file.extend(sum(&file).to_le_bytes());
        file
    }

    /// The laps a file holds; `None` when it is not a whole one.
    pub fn parse(file: &[u8]) -> Option<PracticeBest> {
        let mut best = PracticeBest::default();
        if let Some(laps) = file.strip_prefix(TAG_OF_LAPS) {
            return best.read_laps(laps, AS_SOLD)?.is_empty().then_some(best);
        }
        let (whole, end) = file.split_last_chunk::<4>()?;
        if sum(whole) != u32::from_le_bytes(*end) {
            return None;
        }
        let (tag, rest) = whole.split_first_chunk::<4>()?;
        let cars = match tag {
            TAG => CARS,
            TAG_OF_OWN => AS_SOLD,
            _ => return None,
        };
        let mut drives = best.read_laps(rest, cars)?;
        for at in places(cars) {
            let (&there, rest) = drives.split_first()?;
            drives = rest;
            if there != 0 {
                best.drives.insert(at, Drive::read(&mut drives)?);
            }
        }
        drives.is_empty().then_some(best)
    }

    /// The laps at the start of `file`, which has the first `cars` cars', and what follows them.
    fn read_laps<'a>(&mut self, file: &'a [u8], cars: usize) -> Option<&'a [u8]> {
        let (laps, rest) = file.split_at_checked(4 * CIRCUITS * cars)?;
        for ((circuit, car), &bytes) in places(cars).zip(laps.as_chunks::<4>().0) {
            self.laps[circuit][car] = u32::from_le_bytes(bytes);
        }
        Some(rest)
    }
}

/// Each circuit with each of the first `cars` cars, in the file's order.
fn places(cars: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..CIRCUITS).flat_map(move |circuit| (0..cars).map(move |car| (circuit, car)))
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

    /// A drive of `ticks`, told from others by where it starts.
    fn drive(at: f32, ticks: usize) -> Option<Drive> {
        let place = |tick: usize| [at + tick as f32 * 2.5, 300.0, tick as f32 % 360.0];
        let places: Vec<_> = (0..=ticks).map(place).collect();
        Drive::new(&places, [5, 9, 20])
    }

    #[test]
    fn a_better_lap_is_kept_by_circuit_and_car() {
        let mut best = PracticeBest::default();
        let mut keep = |circuit, car, time| best.keep_lap(circuit, car, time, None);
        assert!(keep(14, 0, [0, 14, 2]));
        assert!(!keep(14, 0, [0, 14, 2]), "as good is no better");
        assert!(!keep(14, 0, [0, 15, 0]), "a worse one");
        assert!(keep(14, 0, [0, 13, 99]));
        assert!(keep(ARENA, 5, [1, 2, 3]));
        assert_eq!(best.lap(14, 0), Some([0, 13, 99]));
        assert_eq!(best.lap(ARENA, 5), Some([1, 2, 3]));
        assert_eq!((best.lap(14, 1), best.lap(13, 0)), (None, None));
    }

    /// The ghost is the lap whose time is the best: a slower lap's drive, or the one before a
    /// better lap that was too long to keep, would be another lap than the time says.
    #[test]
    fn the_drive_kept_is_the_best_lap_s() {
        let mut best = PracticeBest::default();
        assert!(best.keep_lap(3, 1, [0, 20, 0], drive(100.0, 30)));
        assert!(!best.keep_lap(3, 1, [0, 21, 0], drive(200.0, 30)));
        assert_eq!(best.drive(3, 1), drive(100.0, 30).as_ref());
        assert!(best.keep_lap(3, 1, [0, 19, 0], drive(300.0, 28)));
        assert_eq!(best.drive(3, 1), drive(300.0, 28).as_ref());
        assert_eq!((best.drive(3, 0), best.drive(12, 1)), (None, None));
        assert!(best.keep_lap(3, 1, [0, 18, 0], None));
        assert_eq!(best.drive(3, 1), None);
    }

    /// The files from before there were drives: a player's times must not be lost with the first
    /// start of a game that knows the ghost.
    #[test]
    fn a_file_of_laps_alone_is_read_too() {
        let mut old = b"DRPL".to_vec();
        old.resize(460, 0);
        old[4 + 4 * (3 * 6 + 1)..][..4].copy_from_slice(&2_431u32.to_le_bytes());
        let mut best = PracticeBest::parse(&old).unwrap();
        assert_eq!(best.lap(3, 1), Some([0, 24, 31]));
        assert_eq!(best.drive(3, 1), None);
        assert!(best.keep_lap(3, 1, [0, 24, 30], drive(100.0, 30)));
        assert_eq!(PracticeBest::parse(&best.to_bytes()), Some(best));
        assert_eq!(PracticeBest::parse(&old[..old.len() - 1]), None);
    }

    /// The files from before cars could be borrowed: every lap and ghost of the player's own cars
    /// must still be there, in its place, and a car borrowed later must not touch them.
    #[test]
    fn a_file_without_borrowed_cars_is_read_too() {
        let mut old = b"DRPD".to_vec();
        let mut laps = vec![0u32; 19 * 6];
        (laps[3 * 6 + 1], laps[ARENA * 6 + 5]) = (2_431, 1_157);
        old.extend(laps.iter().flat_map(|lap| lap.to_le_bytes()));
        for place in 0..19 * 6 {
            old.push(u8::from(place == 3 * 6 + 1));
            if place == 3 * 6 + 1 {
                drive(100.0, 30).unwrap().write(&mut old);
            }
        }
        old.extend(sum(&old).to_le_bytes());
        let mut best = PracticeBest::parse(&old).unwrap();
        assert_eq!(best.lap(3, 1), Some([0, 24, 31]));
        assert_eq!(best.drive(3, 1), drive(100.0, 30).as_ref());
        assert_eq!(best.lap(ARENA, 5), Some([0, 11, 57]));
        assert!((0..19).all(|circuit| best.lap(circuit, AS_SOLD + 1).is_none()));

        assert!(best.keep_lap(3, AS_SOLD + 1, [0, 26, 0], drive(200.0, 40)));
        let read = PracticeBest::parse(&best.to_bytes()).unwrap();
        assert_eq!(read, best);
        assert_eq!(read.lap(3, 1), Some([0, 24, 31]), "the player's own");
        assert_eq!(read.lap(3, AS_SOLD + 1), Some([0, 26, 0]));
        assert_eq!(read.drive(3, 1), drive(100.0, 30).as_ref());
        assert_eq!(read.drive(3, AS_SOLD + 1), drive(200.0, 40).as_ref());
    }

    /// How large it can get: every circuit with every car, a lap of 25 seconds each.
    #[test]
    fn a_full_file_is_small() {
        let mut best = PracticeBest::default();
        for (circuit, car) in places(CARS) {
            best.keep_lap(circuit, car, [0, 25, 0], drive(100.0, 25 * 70));
        }
        assert_eq!(
            best.to_bytes().len(),
            4 + 228 * (4 + 15 + 3 * 1_750) + 4,
            "1.2 MB"
        );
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
        best.keep_lap(0, 0, [0, 30, 1], drive(100.0, 40));
        best.keep_lap(ARENA, 5, [0, 11, 57], drive(250.0, 70));
        best.keep_lap(ARENA, 4, [2, 11, 57], None);
        save(&path, &best.to_bytes()).unwrap();
        assert_eq!(load(&path), (best.clone(), None));
        best.keep_lap(0, 0, [0, 29, 0], drive(110.0, 30));
        save(&path, &best.to_bytes()).unwrap();
        assert_eq!(load(&path), (best.clone(), None));
        let files = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(files, 1, "nothing half-written is left");
        let whole = best.to_bytes();
        let longer = [&whole[..], &[0]].concat();
        let mut other = whole.clone();
        // A step of the first drive.
        other[TAG.len() + 4 * CIRCUITS * CARS + 1 + 14 + 9] ^= 4;
        let half = &whole[..whole.len() / 2];
        for broken in [half, &whole[1..], &longer, &other, &[], b"x"] {
            std::fs::write(&path, broken).unwrap();
            let (laps, warning) = load(&path);
            assert_eq!(laps, PracticeBest::default());
            assert!(warning.unwrap().contains("practice.dat"));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
