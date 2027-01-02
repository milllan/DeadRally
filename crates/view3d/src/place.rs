//! What kind of place a track is: what stands around it, what its walls are made of, and its air.

/// By the numbers the shaders have them under (`Frame::track`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Place {
    /// Streets: houses with windows, a skyline.
    City = 0,
    /// The same without anybody at home: plates, pipes and few windows.
    Works = 1,
    /// Rock walls and a ridge.
    Rock = 2,
    /// Sand, mesas far off.
    Desert = 3,
    /// Trees all round.
    Jungle = 4,
}

impl Place {
    /// The place of track `number`, 0 the Arena, 1 to 9 the circuits', the same both ways round.
    pub fn of(number: usize) -> Place {
        match number {
            0 | 7 | 8 => Place::Works,
            4 | 6 => Place::Rock,
            5 => Place::Desert,
            9 => Place::Jungle,
            _ => Place::City,
        }
    }

    /// Whether what has sides that go every which way there is a rock.
    pub fn has_rocks(self) -> bool {
        matches!(self, Place::Rock | Place::Desert | Place::Jungle)
    }
}
