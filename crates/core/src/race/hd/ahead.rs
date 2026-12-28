//! The view's lead when it looks further ahead than the original's (DeadRally's, off unless asked
//! for, [`Hd::look_ahead`]). The original leads the view the way the car points, by its speed,
//! and is there in five ticks: so a spin swings the view round, and a knock tugs at it. This one
//! goes by where the car gets to, is further, most of all up and down, where the picture shows
//! least, and is as far from the slowest car's full speed on, so that it stays put while a fast
//! one brakes a little. It follows as a damped spring does, never faster nor starting harder than
//! so much: in a corner it keeps up with the car, and after a crash it glides back. Turned on,
//! changed or turned off while the race runs, it goes on from the lead there is.

use super::Hd;

/// The most it leads to the sides, in the original's pixels: what the original's does at a fast
/// car's full speed.
const ACROSS: f64 = 60.0;
/// The most it leads up and down, for each strength from 1.
const DOWN: [f64; 3] = [45.0, 55.0, 65.0];
/// How far a car drives in a tick from which on the lead is whole: the slowest car's full speed.
const WHOLE: f64 = 2.1;
/// The original's pixels are higher than wide: a car drives so many fewer up and down.
const PIXEL: f64 = 5.0 / 6.0;
/// The spring's time, in ticks, and the most the lead changes in a tick, and its change does.
const EASE: f64 = 6.0;
const FASTEST: f64 = 2.5;
const HARDEST: f64 = 0.2;
/// Turned off, it is the original's again from this near on: half a pixel of the HD picture.
const THERE: f64 = 0.125;

/// The lead, in the original's pixels, and how much of it came in the last tick; turned off, how
/// far it still is from the original's lead.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ahead {
    /// The most it leads up and down; `None` turned off.
    down: Option<f64>,
    lead: [f64; 2],
    change: [f64; 2],
}

impl Ahead {
    /// With `strength` 1 to 3; `None` for 0, the original's lead.
    pub(super) fn new(strength: u8) -> Option<Ahead> {
        let strength = usize::from(strength).min(DOWN.len());
        Some(Ahead {
            down: Some(DOWN[strength.checked_sub(1)?]),
            lead: [0.0; 2],
            change: [0.0; 2],
        })
    }

    /// The lead a tick later, in which the car has moved by `step`.
    pub(super) fn follow(&mut self, step: [f64; 2]) -> [f64; 2] {
        let target = self.target(step);
        let pull = [0, 1].map(|axis| {
            let off = target[axis] - self.lead[axis];
            (off / EASE - 2.0 * self.change[axis]) / EASE
        });
        let pull = at_most(pull, HARDEST);
        self.change = at_most([0, 1].map(|axis| self.change[axis] + pull[axis]), FASTEST);
        self.lead = [0, 1].map(|axis| self.lead[axis] + self.change[axis]);
        self.lead
    }

    /// The lead of a car that stands.
    pub(super) fn stand(&mut self) {
        (self.lead, self.change) = ([0.0; 2], [0.0; 2]);
    }

    /// Where the lead goes while the car moves by `step` a tick.
    fn target(&self, step: [f64; 2]) -> [f64; 2] {
        let step = [step[0], step[1] / PIXEL];
        let speed = length(step);
        let Some(down) = self.down.filter(|_| speed != 0.0) else {
            return [0.0; 2];
        };
        // Level at both ends: neither a nudge nor a little less than full speed moves it much.
        let part = (speed / WHOLE).min(1.0);
        let part = part * part * (3.0 - 2.0 * part);
        [step[0] * ACROSS, step[1] * down].map(|way| way / speed * part)
    }
}

fn length([x, y]: [f64; 2]) -> f64 {
    (x * x + y * y).sqrt()
}

/// `way`, no longer than `most`.
fn at_most(way: [f64; 2], most: f64) -> [f64; 2] {
    let length = length(way);
    if length > most {
        way.map(|part| part * most / length)
    } else {
        way
    }
}

impl Hd {
    /// Lets the view look further ahead of the player's car than the original's, with `strength`
    /// 1 to 3, from the race's next frame on; with 0 it goes back to the original's.
    pub(in crate::race) fn look_ahead(&mut self, strength: u8) {
        let on = self
            .ahead
            .as_ref()
            .is_some_and(|ahead| ahead.down.is_some());
        match (&mut self.ahead, Ahead::new(strength)) {
            (Some(ahead), Some(new)) if on => ahead.down = new.down,
            (ahead, Some(new)) => {
                let lead = self.lead;
                *ahead = Some(Ahead { lead, ..new });
            }
            (Some(ahead), None) if on => {
                *ahead = Ahead {
                    down: None,
                    lead: [0, 1].map(|axis| self.lead[axis] - self.original_lead[axis]),
                    change: [0.0; 2],
                };
            }
            (_, None) => {}
        }
    }

    /// The view's lead for the race's next frame, the car having moved by `step` and the
    /// original's lead being worked out.
    pub(super) fn lead_view(&mut self, step: [f64; 2]) {
        self.lead = self.original_lead;
        let Some(ahead) = &mut self.ahead else {
            return;
        };
        let lead = ahead.follow(step);
        if ahead.down.is_some() {
            self.lead = lead;
        } else if length(lead) < THERE {
            self.ahead = None;
        } else {
            self.lead = [0, 1].map(|axis| self.lead[axis] + lead[axis]);
        }
    }

    /// Where on the track the corner of the view of the race's next frame is, in the original's
    /// pixels, when it looks ahead: `None` while it is the original's, but for its rounding.
    pub(in crate::race) fn corner_ahead(&self) -> Option<(i32, i32)> {
        self.ahead.as_ref()?;
        let view = &self.next.view;
        let car = self.next.cars.get(view.player)?.quarters();
        let (x, y) = self.corner(car, view.lead, view.left * super::TIMES);
        Some((x / super::TIMES, y / super::TIMES))
    }
}

#[cfg(test)]
mod tests {
    use super::super::SCALE;
    use super::super::tests::{car, frame, hd};
    use super::*;

    /// A car's step at `speed`, `degrees` round from straight up.
    fn step(speed: f64, degrees: f64) -> [f64; 2] {
        let turn = degrees.to_radians();
        let (across, up) = (crate::trig::sin(turn), crate::trig::cos(turn));
        [speed * across, -speed * PIXEL * up]
    }

    /// The lead after each of these steps, each checked to come on as gently as any.
    fn leads(ahead: &mut Ahead, steps: impl IntoIterator<Item = [f64; 2]>) -> Vec<[f64; 2]> {
        let mut leads = Vec::new();
        for step in steps {
            let (lead, change) = (ahead.lead, ahead.change);
            let next = ahead.follow(step);
            let by = [next[0] - lead[0], next[1] - lead[1]];
            assert!(length(by) <= FASTEST + 1e-9, "{by:?}");
            let harder = [by[0] - change[0], by[1] - change[1]];
            assert!(length(harder) <= HARDEST + 1e-9, "{harder:?}");
            leads.push(next);
        }
        leads
    }

    /// Further than the original's (16 and 10.7 of its pixels for each it drives in a tick) at
    /// the slowest car's full speed and the fast ones', and the same at both: a fast car that
    /// brakes a little must not see its view pump.
    #[test]
    fn at_full_speed_it_looks_further_and_stands() {
        for speed in [2.1, 3.0, 3.8] {
            let mut ahead = Ahead::new(2).unwrap();
            let up = leads(&mut ahead, vec![step(speed, 0.0); 200])[199];
            assert!((up[1] + 55.0).abs() < 0.01 && up[0] == 0.0, "{up:?}");
            assert!(55.0 > speed * 10.7);
            let slower = leads(&mut ahead, vec![step(speed * 0.9, 0.0); 200]);
            assert!(slower.iter().all(|lead| (lead[1] + 55.0).abs() < 2.0));
            let right = leads(&mut ahead, vec![step(speed, 90.0); 200])[199];
            assert!((right[0] - 60.0).abs() < 0.01 && 60.0 > speed * 15.7);
        }
        assert!(Ahead::new(0).is_none());
    }

    /// However it is driven, the car stays out of the view's outer fifth, up and down where that
    /// is nearest: the lead must not swing past its most, round and round or thrown about.
    #[test]
    fn the_car_stays_away_from_the_view_s_edge() {
        let mut ahead = Ahead::new(2).unwrap();
        let round = (0..600).map(|tick| step(4.6, f64::from(tick) * 2.5));
        let thrown = (0..600).map(|tick| step(4.6, f64::from(tick / 23 * 137)));
        for lead in leads(&mut ahead, round.chain(thrown)) {
            assert!(lead[0].abs() < 62.0 && lead[1].abs() < 57.0, "{lead:?}");
        }
    }

    /// A crash that stops the car at once: the view glides back to it and not past it.
    #[test]
    fn after_a_crash_the_view_glides_back() {
        let mut ahead = Ahead::new(2).unwrap();
        leads(&mut ahead, vec![step(3.7, 0.0); 200]);
        let back = leads(&mut ahead, vec![[0.0; 2]; 100]);
        assert!(back.windows(2).all(|pair| pair[1][1] >= pair[0][1] - 1e-9));
        assert!(back.iter().all(|lead| lead[1] < 0.5), "not past the car");
        assert!(back[99][1].abs() < 0.01);
        // Half of the way in a third of a second: no jump, and no drifting either.
        assert!((15..35).contains(&back.iter().position(|lead| lead[1] > -27.5).unwrap()));
    }

    /// Quick turns left and right about a straight way: the view must not swing with each.
    #[test]
    fn quick_turns_hardly_swing_the_view() {
        let mut ahead = Ahead::new(2).unwrap();
        // 20 degrees to either side, as fast as a car turns, twice a second.
        let wiggle = |tick: i32| f64::from((tick % 32 - 16).abs() - 8) * 2.5;
        let leads = leads(&mut ahead, (0..400).map(|tick| step(3.7, wiggle(tick))));
        let swung = leads[200..].iter().map(|lead| lead[0].abs());
        // The car's own way calls for 20, and the original's lead goes as far.
        let most = swung.fold(0.0, f64::max);
        assert!(most < 10.0, "{most}");
    }

    /// The car spins while it slides on, and turns round on the spot: the view goes by where it
    /// gets to and not where it points, so neither moves it. Put elsewhere, it is not thrown.
    #[test]
    fn a_spin_does_not_swing_the_view() {
        let mut hd = hd(320);
        hd.look_ahead(2);
        let mut x = 0.0;
        for tick in 0..240 {
            let spin = if tick < 100 { 270.0 } else { tick as f32 * 9.0 };
            x = 20.0 + tick as f32 * 1.5;
            frame(&mut hd, car((x, 150.0), spin % 360.0), |_| {});
            if tick >= 100 {
                assert!(hd.lead[1].abs() < 1e-3, "{:?}", hd.lead);
                assert!((hd.lead[0] - 48.1).abs() < 0.5, "{:?}", hd.lead);
            }
        }
        for tick in 0..100 {
            frame(&mut hd, car((x, 150.0), tick as f32 * 3.0), |_| {});
        }
        assert!(hd.lead[0].abs() < 0.01);
        frame(&mut hd, car((40.0, 100.0), 0.0), |_| {});
        assert!(hd.lead[0].abs() < 0.01 && hd.lead[1].abs() < 0.01);
    }

    /// Turned on, up and off while the car drives, at full speed and round a corner, the view
    /// must not jump: it goes on from where it was, no faster against the original's than the
    /// lead ever goes. Turned off, it ends on the original's exactly, moving or not.
    #[test]
    fn switched_while_driving_the_view_goes_on_from_where_it_is() {
        // The same drive, never switched.
        let mut plain = hd(320);
        let mut hd = hd(320);
        let mut angle = 0.0;
        let mut at = [200.0, 150.0];
        let mut before = [[0.0; 2]; 2];
        for tick in 0..1200u32 {
            if tick % 200 == 100 {
                hd.look_ahead([1, 2, 3, 0, 1, 0][tick as usize / 200]);
            }
            angle += if tick % 50 < 20 { 4.0 } else { 0.0 };
            let step = step(3.2, angle);
            at = [0, 1].map(|axis| at[axis] + step[axis]);
            // Where the original's lead goes, in its five steps.
            let target = [step[0] * 16.0, step[1] * 12.8];
            let car = car((at[0] as f32, at[1] as f32), angle as f32 % 360.0);
            for hd in [&mut plain, &mut hd] {
                let steps = if tick % 50 < 20 { 5 } else { 4 };
                hd.move_view((std::slice::from_ref(&car), 0), target, steps, 64);
            }
            let leads = [plain.lead, hd.lead];
            let [original, lead] = [0, 1]
                .map(|which: usize| [0, 1].map(|axis| leads[which][axis] - before[which][axis]));
            let most = length(original) + FASTEST + THERE;
            assert!(length(lead) <= most, "tick {tick}: {lead:?}");
            before = leads;
            if matches!(tick, 0..100 | 800..900 | 1190..) {
                assert_eq!(hd.lead, plain.lead, "tick {tick}");
                assert_eq!(hd.corner_ahead(), None, "tick {tick}");
            } else if tick % 200 == 99 {
                assert!(length(hd.lead) > length(plain.lead) + 5.0, "tick {tick}");
            }
        }
    }

    /// Put back on the grid from near by, as a practice's retry does, the car has not driven
    /// there: the view must stand over it, not start off after it.
    #[test]
    fn put_back_from_near_by_the_view_stands() {
        let mut hd = hd(320);
        hd.look_ahead(2);
        for tick in 0..60u8 {
            frame(
                &mut hd,
                car((150.0 + f32::from(tick), 150.0), 270.0),
                |_| {},
            );
        }
        assert!(hd.lead[0] > 5.0);
        hd.put_back();
        for _ in 0..30 {
            frame(&mut hd, car((185.0, 150.0), 270.0), |_| {});
            assert_eq!(hd.lead, [0.0; 2]);
        }
    }

    /// The buildings are put in their order for the view that shows: for the original's, a far
    /// one could stand before a near one.
    #[test]
    fn the_corner_ahead_is_the_corner_shown() {
        let mut hd = hd(320);
        assert_eq!(hd.corner_ahead(), None);
        hd.look_ahead(3);
        for tick in 0..60u8 {
            let at = (150.0 + f32::from(tick), 250.0 - 2.0 * f32::from(tick));
            frame(&mut hd, car(at, 0.0), |_| {});
            let corner = hd.corner_ahead().unwrap();
            hd.show(None);
            let scale = SCALE as i32;
            assert_eq!(corner, (hd.camera.0 / scale, hd.camera.1 / scale));
        }
        assert!(hd.lead[1] < -50.0, "{:?}", hd.lead);
    }
}
