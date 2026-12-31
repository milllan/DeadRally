//! The drive DeadRally offers for today (docs/design/2026-12-31-today-design.md), in a small file of
//! its own beside `dr.cfg`, so that it stays the same until the day is over, whatever is won
//! meanwhile: a tag, the day, the circuit, the car as it is sold and the medal, and a sum over all
//! that.

use std::path::{Path, PathBuf};

use crate::dr_cfg::ARENA;
use crate::practice::{AS_SOLD, sum};

const TAG: &[u8; 4] = b"DRTD";
const MEDALS: usize = 3;

/// A day's drive. The day is the host's number for it, which is another each day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TodaysDrive {
    pub day: u32,
    /// The circuit, or [`ARENA`], and the car, 0 to 5.
    pub circuit: usize,
    pub car: usize,
    /// 0 for gold, 1 for silver, 2 for bronze.
    pub medal: usize,
}

impl TodaysDrive {
    pub fn to_bytes(self) -> Vec<u8> {
        let mut file = TAG.to_vec();
        file.extend(self.day.to_le_bytes());
        file.extend([self.circuit, self.car, self.medal].map(|number| number as u8));
        file.extend(sum(&file).to_le_bytes());
        file
    }

    /// The drive a file holds; `None` when it is not a whole one.
    pub fn parse(file: &[u8]) -> Option<TodaysDrive> {
        let (whole, end) = file.split_last_chunk::<4>()?;
        let (day, rest) = whole.strip_prefix(TAG)?.split_first_chunk::<4>()?;
        let &[circuit, car, medal] = rest else {
            return None;
        };
        let [circuit, car, medal] = [circuit, car, medal].map(usize::from);
        let there = circuit <= ARENA && car < AS_SOLD && medal < MEDALS;
        (there && sum(whole) == u32::from_le_bytes(*end)).then_some(TodaysDrive {
            day: u32::from_le_bytes(*day),
            circuit,
            car,
            medal,
        })
    }
}

/// The file beside DeadRally's own `dr.cfg`; [`crate::practice::save`] writes it.
pub fn path_beside(dr_cfg: &Path) -> PathBuf {
    dr_cfg.with_file_name("today.dat")
}

/// The drive in the file at `path`. Without one, or with one that cannot be used, there is a new one,
/// and nothing of the player's is lost: no reason for a warning.
pub fn load(path: &Path) -> Option<TodaysDrive> {
    TodaysDrive::parse(&std::fs::read(path).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The day's drive must be the same one after a restart; and a damaged file must not send the
    /// player to a circuit or a car there is not.
    #[test]
    fn a_drive_reads_back_and_a_broken_file_is_none() {
        let drive = TodaysDrive {
            day: 20_261_231,
            circuit: ARENA,
            car: 5,
            medal: 2,
        };
        let file = drive.to_bytes();
        assert_eq!(TodaysDrive::parse(&file), Some(drive));
        let mut other = file.clone();
        other[5] ^= 1;
        for broken in [&file[..10], &other, &[], &[&file[..], &[0]].concat()] {
            assert_eq!(TodaysDrive::parse(broken), None);
        }
        let nowhere = [
            TodaysDrive {
                circuit: ARENA + 1,
                ..drive
            },
            TodaysDrive { car: 6, ..drive },
            TodaysDrive { medal: 3, ..drive },
        ];
        for drive in nowhere {
            assert_eq!(TodaysDrive::parse(&drive.to_bytes()), None, "{drive:?}");
        }
    }
}
