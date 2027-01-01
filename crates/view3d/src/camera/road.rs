//! The road round the track as the camera knows it: the way ahead of a car, whichever way round
//! it drives.

/// The road's middle, places a little more than a metre apart, the last before the first: what the
/// core's `smart::course` gives, in metres, y up the picture.
#[derive(Clone, Debug, Default)]
pub struct Road {
    points: Vec<[f32; 2]>,
    /// From one to the next.
    pub step: f32,
}

/// Further than this from its middle a car is not on the road any more, and at so much less it
/// still is.
const OFF: f32 = 13.0;
const ON: f32 = 8.0;

impl Road {
    pub fn new(points: Vec<[f32; 2]>) -> Road {
        let next = points.iter().cycle().skip(1);
        let long: f32 = points.iter().zip(next).map(|(a, b)| far(*a, *b)).sum();
        let step = long / points.len().max(1) as f32;
        Road { points, step }
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// The place `along` points round, between two of them if need be.
    pub fn at(&self, along: f32) -> [f32; 2] {
        let count = self.points.len();
        let along = along.rem_euclid(count as f32);
        let (first, part) = (along as usize % count, along.fract());
        let (a, b) = (self.points[first], self.points[(first + 1) % count]);
        [0, 1].map(|k| a[k] + (b[k] - a[k]) * part)
    }

    /// Which way the road goes there (radians, as a car's heading).
    pub fn heading(&self, along: f32) -> f32 {
        let (a, b) = (self.at(along - 1.0), self.at(along + 1.0));
        heading([b[0] - a[0], b[1] - a[1]])
    }

    /// Where along the road `at` is, near where it was `last` if that is known, else anywhere; and
    /// how much it is on the road at all, 1 to 0.
    pub fn nearest(&self, at: [f32; 2], last: Option<f32>) -> (f32, f32) {
        const NEAR: i32 = 12;
        let count = self.points.len() as i32;
        let off = |i: i32| far(self.points[i.rem_euclid(count) as usize], at);
        let best = |range: std::ops::Range<i32>| {
            range
                .min_by(|&a, &b| off(a).total_cmp(&off(b)))
                .unwrap_or(0)
        };
        let near = last.map(|last| {
            let from = last.round() as i32;
            best(from - NEAR..from + NEAR + 1)
        });
        let point = near
            .filter(|&i| off(i) < OFF)
            .unwrap_or_else(|| best(0..count));
        // Between the points: by how far the way to the place goes along the road.
        let (a, b) = (self.at(point as f32 - 1.0), self.at(point as f32 + 1.0));
        let (way, here) = ([b[0] - a[0], b[1] - a[1]], self.at(point as f32));
        let long = (way[0] * way[0] + way[1] * way[1]).max(1e-6);
        let along = ((at[0] - here[0]) * way[0] + (at[1] - here[1]) * way[1]) / long * 2.0;
        let on = ((OFF - off(point)) / (OFF - ON)).clamp(0.0, 1.0);
        (point as f32 + along.clamp(-0.5, 0.5), on)
    }
}

pub fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The heading of a car that goes `way`.
pub fn heading(way: [f32; 2]) -> f32 {
    (-way[0]).atan2(way[1])
}
