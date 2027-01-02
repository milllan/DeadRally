//! Where a camera is and what it shows.

/// A camera's picture of a moment. Metres, z up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    /// How wide it sees, in radians, from the picture's left to its right.
    pub lens: f32,
    /// How far right of the picture's middle its target shows, in halves of the picture's width:
    /// the middle of what the status bar leaves free. (Projection: `clip.x += shift * clip.w`.)
    pub shift: f32,
    /// What stands within so many metres of the lines from the eye to these two places, the car and
    /// the road before it, is to be drawn see-through; 0 for nothing.
    pub see_through: f32,
    pub past: [[f32; 3]; 2],
    /// How much of the view's shake the picture is still to be moved by: the picture from above is where
    /// that has it already, and on the way from and to it a part of it is.
    pub shakes: f32,
    /// So many metres of the way from the eye count for nothing in what is less to be seen the further off it
    /// is: from far off with a narrow lens one sees as from near by.
    pub nearer: f32,
    /// How much its colours are to be those of the picture from above: all in that leaned back, and none in a view
    /// from near the road, which looks into the distance and into painted shadows.
    pub as_above: f32,
    /// How large a pixel of what is written over the race is, in rows of the picture from above, of which there
    /// are 800.
    pub letters: f32,
    /// How the car goes, in metres a second: what the rain's streaks lean by. The eye goes as it does but for its
    /// turning, and from one view to another far and fast, which would lay the rain down.
    pub goes: [f32; 2],
    /// Whether the eye is in the player's car, which is not to be drawn then.
    pub hides_car: bool,
}
