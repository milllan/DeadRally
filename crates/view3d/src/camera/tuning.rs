//! Each view's numbers, found by driving it behind some 200 recorded drives on all 19 circuits.

/// A view's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// How far behind the car the eye is, and how high.
    pub usual: [f32; 2],
    /// The same where buildings would hide the car, and where something goes over the road, if the
    /// view can go under it.
    pub steep: [f32; 2],
    pub low: Option<[f32; 2]>,
    /// And where a building leaves it no room behind the car after all.
    pub over: [f32; 2],
    /// Where in the picture the car is, 0 at its top and 1 at its foot: standing and at [`FAST`],
    /// and how much lower on the steep arm. In the car, how far down it looks, in radians.
    pub row: [f32; 2],
    pub row_steep: f32,
    /// How wide it sees, in degrees, standing and at [`FAST`].
    pub lens: [f32; 2],
    /// It turns to where the road is so many seconds on, at least and at most so many metres.
    pub lead: f32,
    pub leads: [f32; 2],
    /// How long it takes to turn there, and the fastest it turns and starts to, in degrees.
    pub ease: f32,
    pub fastest: f32,
    pub hardest: f32,
    /// How near the lines from the eye to the car and to the road before it a building is see-through.
    pub see_through: f32,
    /// How far before the car the road is kept in sight so, standing and at [`FAST`].
    pub before: [f32; 2],
}

/// The speed from which on a view is as at full speed: what fast cars reach without the turbo.
pub const FAST: f32 = 35.0;

pub const TILTED: Tuning = Tuning {
    usual: [18.0, 15.5],
    steep: [10.0, 20.5],
    low: None,
    over: [6.0, 22.0],
    row: [0.73, 0.76],
    row_steep: 0.08,
    lens: [64.0, 72.0],
    lead: 1.4,
    leads: [20.0, 39.0],
    ease: 0.36,
    fastest: 95.0,
    hardest: 400.0,
    see_through: 4.0,
    before: [8.0, 30.0],
};

pub const CHASE: Tuning = Tuning {
    usual: [9.3, 3.1],
    steep: [7.0, 5.6],
    low: Some([7.5, 1.9]),
    over: [4.2, 7.0],
    row: [0.62, 0.7],
    row_steep: -0.03,
    lens: [68.0, 76.0],
    lead: 0.85,
    leads: [9.0, 21.5],
    ease: 0.2,
    fastest: 110.0,
    hardest: 500.0,
    see_through: 2.8,
    before: [8.0, 24.0],
};

pub const BONNET: Tuning = Tuning {
    usual: [-0.4, 1.35],
    steep: [-0.4, 1.35],
    low: None,
    over: [-0.4, 1.35],
    row: [0.1, 0.1],
    row_steep: 0.0,
    lens: [74.0, 80.0],
    lead: 0.7,
    leads: [9.0, 20.0],
    ease: 0.18,
    fastest: 115.0,
    hardest: 500.0,
    see_through: 0.0,
    before: [8.0, 8.0],
};

impl Tuning {
    pub(super) fn has_arm(&self) -> bool {
        self.usual[0] > 0.0
    }

    /// The arm at `lift`: 0 the usual one, 1 the steep and -1 the low one.
    pub(super) fn arm(&self, lift: f32) -> [f32; 2] {
        let to = if lift < 0.0 {
            self.low.unwrap_or(self.usual)
        } else {
            self.steep
        };
        [0, 1].map(|k| self.usual[k] + (to[k] - self.usual[k]) * lift.abs())
    }

    /// How far ahead on the road a camera behind a car this fast turns to.
    pub(super) fn leads_by(&self, speed: f32) -> f32 {
        (speed * self.lead).clamp(self.leads[0], self.leads[1])
    }
}
