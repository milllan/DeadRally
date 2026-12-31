//! How a camera's arm goes round a circuit: up in time where buildings would hide the car, down
//! under what goes over the road. Worked out once for each place on the road, both ways round.

use super::rig::Turning;
use super::road::heading;
use super::solid::between;
use super::tuning::Tuning;
use super::{Circuit, OFF_WALLS, ROOF, eye, facing, far3};

/// The places tried on the way to the steep arm and to the low one, and how far before and after a
/// building the arm is there, in metres.
const TRIED: usize = 8;
const EARLY: f32 = 10.0;
/// The speeds of the cars it is worked out for, in metres a second.
const SPEEDS: [f32; 3] = [14.0, 24.0, 34.0];
/// How far to the sides of the road's middle a car is looked for.
const BESIDE: f32 = 5.0;

/// For each place on the road 0 for the usual arm, up to 1 for the steep one and down to -1 for the
/// low one; one way round and the other.
#[derive(Clone, Debug, Default)]
pub(super) struct Rail([Vec<f32>; 2]);

impl Rail {
    pub(super) fn new(circuit: &Circuit, tuning: &Tuning) -> Rail {
        let road = &circuit.road;
        if road.is_empty() || !tuning.has_arm() {
            return Rail::default();
        }
        let around = (EARLY / road.step) as usize;
        Rail([1.0, -1.0].map(|way| {
            let looks = SPEEDS.map(|speed| looks(circuit, tuning, speed, way));
            let need: Vec<f32> = (0..road.len())
                .map(|i| need(circuit, tuning, i, &looks.each_ref().map(|looks| looks[i])))
                .collect();
            let only = |sign: f32| -> Vec<f32> {
                let of = need.iter().map(|need| (need * sign).max(0.0));
                smooth(&widest(&of.collect::<Vec<_>>(), around), around)
            };
            let (up, down) = (only(1.0), only(-1.0));
            up.iter().zip(&down).map(|(up, down)| up - down).collect()
        }))
    }

    pub(super) fn at(&self, along: f32, way: f32) -> f32 {
        let lifts = &self.0[usize::from(way < 0.0)];
        if lifts.is_empty() {
            return 0.0;
        }
        let along = along.rem_euclid(lifts.len() as f32);
        let (first, part) = (along as usize % lifts.len(), along.fract());
        lifts[first] + (lifts[(first + 1) % lifts.len()] - lifts[first]) * part
    }
}

/// The way the camera looks at each place on the road, behind a car that goes round at `speed`: it
/// is late in a bend, and the later the faster the car is.
fn looks(circuit: &Circuit, tuning: &Tuning, speed: f32, way: f32) -> Vec<f32> {
    let road = &circuit.road;
    let count = road.len();
    let place = |i: usize| {
        if way < 0.0 {
            (count - i % count) % count
        } else {
            i % count
        }
    };
    let mut turning = Turning::default();
    let mut looks = vec![0.0; count];
    // Some way before the first place, for the camera to have settled.
    for i in 0..count + count.min(60) {
        let along = place(i) as f32;
        let (here, to) = (
            road.at(along),
            road.at(along + way * tuning.leads_by(speed) / road.step),
        );
        let aim = heading([to[0] - here[0], to[1] - here[1]]);
        if i == 0 {
            turning.yaw = aim;
        }
        turning.follow(aim, tuning, road.step / speed);
        looks[place(i)] = turning.yaw;
    }
    looks
}

/// What a car at point `i` of the road needs, in its middle and beside it, when the camera looks
/// one of these ways: the least change that shows it, else the least that has the eye in the open.
fn need(circuit: &Circuit, tuning: &Tuning, i: usize, looks: &[f32]) -> f32 {
    let road = &circuit.road;
    let here = road.at(i as f32);
    let [ahead, side] = facing(road.heading(i as f32));
    let one = |yaw: f32, off: f32| {
        let at = [here[0] - side * off, here[1] + ahead * off];
        let car = [at[0], at[1], ROOF];
        let eye = |lift: f32| eye(at, yaw, tuning.arm(lift));
        let lifts = || {
            let up = (0..=TRIED).map(|n| n as f32 / TRIED as f32);
            up.flat_map(|lift| [lift, -lift])
                .filter(|&lift| lift >= 0.0 || tuning.low.is_some())
        };
        let open = |lift: &f32| circuit.free(car, eye(*lift)) >= 1.0;
        // With some room behind the eye, so that it does not scrape along under a roof.
        let clear = |lift: &f32| {
            let eye = eye(*lift);
            let past = between(car, eye, 1.0 + OFF_WALLS / far3(car, eye));
            circuit.solid.is_clear(car, past)
        };
        let seen = lifts().find(|lift| open(lift) && clear(lift));
        seen.or_else(|| lifts().find(open)).unwrap_or(1.0)
    };
    let all = looks.iter().flat_map(|&yaw| {
        [-BESIDE, -BESIDE / 2.0, 0.0, BESIDE / 2.0, BESIDE].map(|off| one(yaw, off))
    });
    all.max_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.0)
}

fn widest(values: &[f32], around: usize) -> Vec<f32> {
    let n = values.len();
    let near = |i: usize| (0..=2 * around).map(move |k| values[(i + n * around + k - around) % n]);
    (0..n).map(|i| near(i).fold(0.0, f32::max)).collect()
}

fn smooth(values: &[f32], around: usize) -> Vec<f32> {
    let n = values.len();
    let mut values = values.to_vec();
    for _ in 0..2 {
        let near = |i: usize| (0..=around).map(move |k| (i + n * around + k - around / 2) % n);
        let mean = |i: usize| near(i).map(|k| values[k]).sum::<f32>() / (around + 1) as f32;
        values = (0..n).map(mean).collect();
    }
    values
}
