//! A lap's drive in a practice (DeadRally's, docs/design/2026-12-28-practice-design.md): where the
//! car was at each of its ticks and the way it faced, for the ghost of the best lap, and when it
//! came to the places round the circuit where the gap to it is told. It is kept as it is written,
//! a start and then three bytes a tick, beside the lap's time in [`crate::practice`]'s file.

/// Where a car is on the track, in the original's pixels, and the way it faces, in degrees.
pub type Place = [f32; 3];

/// The places round a circuit where the gap is told.
pub const MARKS: usize = 3;
/// The longest lap whose drive is kept, two minutes of 70 ticks a second: some five times a slow
/// car's lap on the longest circuit.
pub const MOST_TICKS: usize = 2 * 60 * 70;

/// The steps in a pixel and in a whole turn that places are kept in: a quarter of the HD picture's
/// pixels, and a tenth of the turn from one picture of a car to the next. A step of a tick is a
/// byte each way: 7.9 pixels and 45 degrees, more than any car drives or spins.
const IN_PIXEL: f32 = 16.0;
const IN_TURN: i32 = 1024;
const IN_DEGREE: f32 = IN_TURN as f32 / 360.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// The lap's ticks from its start to each of the places.
    marks: [u16; MARKS],
    start: [u16; 3],
    steps: Vec<[i8; 3]>,
}

impl Drive {
    /// The drive of a lap that was at `places`, tick after tick, the first where it started and the
    /// last where it ended; none for one that is too long.
    #[must_use]
    pub fn new(places: &[Place], marks: [u16; MARKS]) -> Option<Drive> {
        let kept = places.iter().map(|&[x, y, angle]| {
            let pixels = |at: f32| (at * IN_PIXEL).round().clamp(0.0, 65_535.0) as i32;
            let turned = (angle * IN_DEGREE).round() as i32;
            [pixels(x), pixels(y), turned.rem_euclid(IN_TURN)]
        });
        let mut kept = kept.take(MOST_TICKS + 2);
        let start = kept.next()?;
        let mut at = start;
        let steps = kept.map(|to| {
            let off = [
                to[0] - at[0],
                to[1] - at[1],
                (to[2] - at[2] + IN_TURN / 2).rem_euclid(IN_TURN) - IN_TURN / 2,
            ];
            // What is too far for a tick is caught up with in the next ones.
            let step = off.map(|off| off.clamp(-127, 127) as i8);
            at = moved(at, step);
            step
        });
        let steps: Vec<_> = steps.collect();
        (steps.len() <= MOST_TICKS).then_some(Drive {
            marks,
            start: start.map(|part| part as u16),
            steps,
        })
    }

    #[must_use]
    pub fn marks(&self) -> [u16; MARKS] {
        self.marks
    }

    /// Where the car was, tick after tick.
    #[must_use]
    pub fn places(&self) -> Vec<Place> {
        let place = |[x, y, angle]: [i32; 3]| {
            [
                x as f32 / IN_PIXEL,
                y as f32 / IN_PIXEL,
                angle as f32 / IN_DEGREE,
            ]
        };
        let mut at = self.start.map(i32::from);
        let rest = self.steps.iter().map(|&step| {
            at = moved(at, step);
            place(at)
        });
        std::iter::once(place(self.start.map(i32::from)))
            .chain(rest)
            .collect()
    }

    /// The drive after `file`'s others: its number of steps, its marks, its start and its steps.
    pub(crate) fn write(&self, file: &mut Vec<u8>) {
        let numbers = [self.steps.len() as u16].into_iter();
        for number in numbers.chain(self.marks).chain(self.start) {
            file.extend(number.to_le_bytes());
        }
        let steps = self.steps.as_flattened().iter();
        file.extend(steps.map(|step| step.cast_unsigned()));
    }

    /// The next drive of `file`, which is then past it; none when it ends before that.
    pub(crate) fn read(file: &mut &[u8]) -> Option<Drive> {
        let mut number = || {
            let (bytes, rest) = file.split_first_chunk::<2>()?;
            *file = rest;
            Some(u16::from_le_bytes(*bytes))
        };
        let count = usize::from(number()?);
        let marks = [number()?, number()?, number()?];
        let start = [number()?, number()?, number()?];
        let (steps, rest) = file.split_at_checked(3 * count)?;
        *file = rest;
        let steps = steps.as_chunks::<3>().0.iter();
        Some(Drive {
            marks,
            start,
            steps: steps.map(|step| step.map(u8::cast_signed)).collect(),
        })
    }
}

/// A place moved by a step.
fn moved(at: [i32; 3], step: [i8; 3]) -> [i32; 3] {
    let [x, y, angle] = [0, 1, 2].map(|part| at[part] + i32::from(step[part]));
    [x, y, angle.rem_euclid(IN_TURN)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lap of `ticks` round a middle, faster and faster, the car turning with it.
    pub(crate) fn round(ticks: usize) -> Vec<Place> {
        let place = |tick: usize| {
            let turn = tick as f32 * 0.013;
            let (x, y) = (400.0 + 210.7 * turn.sin(), 300.0 + 170.3 * turn.cos());
            [x, y, (turn.to_degrees() + 350.0) % 360.0]
        };
        (0..=ticks).map(place).collect()
    }

    /// The ghost must be where the car was, for the whole lap: off by a part of what the HD
    /// picture can show, and never drifting away.
    #[test]
    fn a_drive_is_where_the_car_was() {
        let places = round(1_900);
        let drive = Drive::new(&places, [400, 900, 1_400]).unwrap();
        let kept = drive.places();
        assert_eq!(kept.len(), places.len());
        for (kept, place) in kept.iter().zip(&places) {
            for axis in [0, 1] {
                assert!((kept[axis] - place[axis]).abs() <= 0.04);
            }
            let off = (kept[2] - place[2] + 540.0).rem_euclid(360.0) - 180.0;
            assert!(off.abs() < 0.2, "{kept:?} for {place:?}");
        }
    }

    /// A car a wall has thrown further than a step can say is reached again in the next ticks.
    #[test]
    fn a_car_thrown_far_is_caught_up_with() {
        let mut places = vec![[100.0, 100.0, 0.0]; 3];
        places.extend([[120.0, 92.0, 100.0]; 4]);
        let kept = Drive::new(&places, [0; 3]).unwrap().places();
        assert!(kept[3][0] < 110.0 && kept[6] == [120.0, 92.0, kept[6][2]]);
        assert!((kept[6][2] - 100.0).abs() < 0.2);
    }

    /// Someone who stops for a coffee has a time, and no file that grows without end.
    #[test]
    fn a_lap_too_long_has_no_drive() {
        assert!(Drive::new(&round(MOST_TICKS), [1, 2, 3]).is_some());
        assert_eq!(Drive::new(&round(MOST_TICKS + 1), [1, 2, 3]), None);
        assert_eq!(Drive::new(&[], [1, 2, 3]), None);
    }
}
