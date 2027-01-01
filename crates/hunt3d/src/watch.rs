//! Looks at every frame as the screen has it, and at where the camera was. What must never be is a
//! [`Fault`] and ends the run; what may have a reason is odd: it is told with its numbers and a picture,
//! for somebody to look at, and counted.

use std::sync::{Arc, Weak};

use deadrally_core::world::{BoardsPicture, SCALE, Sky, Track3d, World};
use deadrally_headless::monkey::Fault;
use deadrally_view3d::{Stand, View};

use crate::thumb::{Thumb, alike, apart, thumb};
use crate::told::Told;
use crate::walls::{Place, Walls, cross, dot, length, less, on_track};

/// The screen's rows, as many as the boards' pixels are wide for; and the most columns that a race has
/// there, which has as many as its shape says.
pub const ROWS: u32 = 960;
pub const MOST_COLUMNS: u32 = 2304;
/// What a race has on a usual screen.
pub const USUAL: [u32; 2] = [1536, ROWS];
/// What the screen has where nothing was laid on it.
pub const BARE: [u8; 3] = [255, 0, 255];
/// The camera is no nearer to the ground than this, in metres. And what is nearer to it than so much is
/// not drawn, from within the car and else: one looks through a wall there.
const LOW: f32 = 0.3;
const NEAR: [f32; 2] = [0.25, 0.5];
/// So much further than it went in the frame before may the eye go in one, in metres, and so many degrees
/// may it turn, before that is odd; the eye besides what the car itself jumped.
const LEAPS: f32 = 0.45;
const WHIRLS: f32 = 3.0;
/// An eye further off than this, as Tilted's is, has a lens so narrow that what it goes along its way is hardly
/// to be seen: on the way there that is metres in a frame.
const FAR_OFF: f32 = 60.0;
/// On a flight, which is there in 0.6 seconds from wherever it began, it may be so many times that.
const FLIES: f32 = 4.0;
/// No car drives so many metres in a frame.
const PUT: f32 = 5.0;
/// A player's car off the picture, or frames in which the view stands still, for so many on end.
const AWAY: u32 = 6;
/// So many degrees aside of the view from the car its bonnet is out of the picture, and so many frames are
/// long for that.
const ASIDE: f32 = 50.0;
const GONE: u32 = 60;
/// With less than this seen through round the line to it, in metres, a wall hides it, for so many frames on
/// end at most.
const SEES_THROUGH: f32 = 1.0;
const HIDES: u32 = 4;
/// Frames further apart than this, in nanoseconds, say nothing of each other.
const APART: u64 = 20_000_000;
/// Nothing is seen in a frame that is so light all in all, of 255.
const BLINDS: f64 = 165.0;
/// How much of 255 a frame may differ from both of its neighbours, which are alike.
const FLICKERS: f32 = 9.0;
/// And how much from the last one, under the same sky, in the same view and with the same pictures on.
const CHANGES: f32 = 34.0;

/// A flight's end above and the picture from above are so much alike at least, whose light is another.
const ALIKE: f32 = 0.35;

/// A frame as the watch gets it.
pub struct Now<'a> {
    pub tick: u32,
    pub moment: u64,
    pub world: &'a World,
    pub stand: Stand,
    pub from: View,
    pub changing: bool,
    /// How much of its light the race has left, 0 to 1, as it fades to the help and back.
    pub light: f32,
    /// The screen, in RGBA, its columns and rows, and the boards that are on it.
    pub screen: &'a [u8],
    pub size: [u32; 2],
    pub boards: &'a BoardsPicture,
}

/// What is kept of one.
#[derive(Clone)]
struct Kept {
    track: Weak<Track3d>,
    moment: u64,
    ticks: f64,
    eye: Place,
    way: Place,
    car: Place,
    /// The corner of the picture from above, in the views that go as that does: it stops at once at a track's
    /// side, and is jolted.
    above_at: Option<Place>,
    /// Whether it is on its way, and whether to or from the picture from above.
    changing: bool,
    above: bool,
    flash: f32,
    /// What changes the whole picture as it should.
    sky: (Sky, bool),
    thumb: Thumb,
}

#[derive(Default)]
pub struct Watch {
    pub walls: Option<(Weak<Track3d>, Walls)>,
    last: Option<Kept>,
    before: Option<Kept>,
    /// The little copy of the picture from above on the screen last, and its moment.
    above: Option<(u64, Thumb)>,
    away: u32,
    hidden: u32,
    /// For how many frames the view from the car has looked another way than the car.
    turned: u32,
}

/// Where a place shows: the screen's column and row, and how far before the eye. `left` is the first
/// column that is free of a screen of this `size`.
pub fn project(stand: &Stand, (left, size): (f32, [u32; 2]), [x, y, z]: Place) -> [f32; 3] {
    let m = &stand.projection;
    let [a, b, _, far] = [0, 1, 2, 3].map(|k| m[0][k] * x + m[1][k] * y + m[2][k] * z + m[3][k]);
    let size = size.map(|side| side as f32);
    [
        left + (a / far + 1.0) / 2.0 * (size[0] - left),
        (1.0 - b / far) / 2.0 * size[1],
        far,
    ]
}

/// The first column of the screen that the status bar leaves free.
pub fn left_of(world: &World, boards: &BoardsPicture, columns: u32) -> f32 {
    world.view.left.max(0) as f32 / boards.width.max(1) as f32 * columns as f32
}

/// How much is seen of what an eye so `far` from the car went, which looks that `way`: all of it from near by,
/// and from far off what it went across the picture, where a metre is as large as from near by.
fn leap(went: Place, way: Place, far: f32) -> f32 {
    if far < FAR_OFF {
        return length(went);
    }
    let along = dot(went, way);
    length(less(went, way.map(|part| part * along)))
}

impl Watch {
    pub fn walls(&mut self, track: &Arc<Track3d>) -> &Walls {
        let known = self.walls.take();
        let known = known.filter(|(of, _)| std::ptr::eq(of.as_ptr(), Arc::as_ptr(track)));
        let known = known.unwrap_or_else(|| (Arc::downgrade(track), Walls::new(track)));
        &self.walls.insert(known).1
    }

    /// The picture from above is on the screen; `leaves` whether it is the view that was on its way there.
    pub fn look_from_above(&mut self, moment: u64, tick: u32, screen: &[u8], told: &mut Told) {
        let now = thumb(screen, told.size);
        if let Some(last) = self.last.take().filter(|last| last.changing || last.above)
            && (last.moment..last.moment + APART).contains(&moment)
        {
            let like = alike(&last.thumb, &now);
            told.count("flights ended above");
            if like < ALIKE {
                let text = format!("{like:.2} alike");
                told.odd("a flight ends elsewhere", (tick, &text), Some(screen));
            }
        }
        (self.before, self.away, self.hidden, self.turned) = (None, 0, 0, 0);
        self.above = Some((moment, now));
    }

    /// A frame in 3D is on it.
    pub fn frame(&mut self, now: &Now, told: &mut Told) -> Result<(), Fault> {
        told.count("frames in 3D");
        self.numbers(now)?;
        pixels(now, told)?;
        let world = now.world;
        let car = world.cars.get(world.view.player);
        let car = car.ok_or_else(|| Fault::new("nobody drives", ""))?;
        let kept = Kept {
            track: Arc::downgrade(&world.track),
            moment: now.moment,
            ticks: world.ticks,
            eye: now.stand.eye,
            way: unit(less(now.stand.to, now.stand.eye)),
            car: on_track(car.at, 0.7),
            above_at: matches!(now.from, View::Above | View::Tilted).then(|| {
                let corner = world.view.corner;
                on_track(corner.map(|at| f64::from(at) / SCALE as f64), 0.0)
            }),
            changing: now.changing,
            above: now.from == View::Above,
            flash: world.weather.flash,
            sky: (world.weather.sky, world.signs),
            thumb: thumb(now.screen, now.size),
        };
        if let Some((moment, above)) = self.above.take()
            && now.from == View::Above
            && now.moment.saturating_sub(moment) < APART
        {
            let like = alike(&above, &kept.thumb);
            told.count("flights begun above");
            if like < ALIKE {
                let text = format!("{like:.2} alike");
                told.odd(
                    "a flight begins elsewhere",
                    (now.tick, &text),
                    Some(now.screen),
                );
            }
        }
        // Frames of one race, one after another.
        let follows = |last: &Kept| {
            Weak::ptr_eq(&last.track, &kept.track)
                && now.moment.saturating_sub(last.moment) < APART
                && now.moment > last.moment
        };
        if !self.last.as_ref().is_some_and(follows) {
            (self.before, self.last) = (None, None);
        }
        self.camera(now, &kept, told);
        self.own_car(now, &kept, told);
        if let Some(last) = &self.last {
            let far = apart(&last.thumb, &kept.thumb);
            let calm = last.flash.max(kept.flash) <= 0.0 && last.sky == kept.sky;
            if calm && !kept.changing {
                told.most("a frame's change from the last", far);
                if far > CHANGES {
                    let text = format!("{far:.1} of 255, {:?}", now.from);
                    told.odd(
                        "all of the picture changes",
                        (now.tick, &text),
                        Some(now.screen),
                    );
                }
            }
        }
        if let (Some(before), Some(last)) = (&self.before, &self.last) {
            let [one, two, over] = [
                apart(&before.thumb, &last.thumb),
                apart(&last.thumb, &kept.thumb),
                apart(&before.thumb, &kept.thumb),
            ];
            let flash = [before, last, &kept].iter().any(|one| one.flash > 0.0);
            if !flash && one.min(two) - over > FLICKERS {
                let text = format!("{one:.1} and {two:.1} off its neighbours, which are {over:.1}");
                told.odd(
                    "a frame unlike its neighbours",
                    (now.tick, &text),
                    Some(now.screen),
                );
            }
        }
        self.before = self.last.replace(kept);
        Ok(())
    }

    fn numbers(&self, now: &Now) -> Result<(), Fault> {
        let Stand {
            eye,
            to,
            projection,
            ..
        } = now.stand;
        let mut all = eye.iter().chain(&to).chain(projection.as_flattened());
        if !all.all(|number| number.is_finite()) {
            let told = format!("{:?}", now.stand);
            return Err(Fault::new("a camera's number is none", &told));
        }
        let world = now.world;
        let text = format!(
            "{:?} {:?} {:?} {:?} {:?} {:?}",
            world.cars, world.ghost, world.people, world.pickups, world.mines, world.births
        );
        if text.contains("NaN") || text.contains("inf") {
            return Err(Fault::new("a world's number is none", &text));
        }
        Ok(())
    }

    /// Where the camera is, and how it got there.
    fn camera(&mut self, now: &Now, kept: &Kept, told: &mut Told) {
        let at = |what: &str| {
            format!(
                "{what}, {:?}, eye {:.1?}, changing {}",
                now.from, kept.eye, kept.changing
            )
        };
        if kept.eye[1] < LOW {
            told.odd(
                "the eye is in the ground",
                (now.tick, &at("")),
                Some(now.screen),
            );
        }
        let (last, before) = (self.last.clone(), self.before.clone());
        let walls = self.walls(&now.world.track);
        let flies = if kept.changing { " in a flight" } else { "" };
        let near = NEAR[usize::from(!now.stand.in_car)];
        let cut = walls.before(kept.eye, &window(&now.stand, near));
        // Else what is so near is seen through anyway.
        if cut > 0 && now.stand.see_through < SEES_THROUGH {
            let text = at(&format!("{cut} of 81 places"));
            told.odd(
                &format!("a wall is cut open{flies}"),
                (now.tick, &text),
                Some(now.screen),
            );
        }
        let Some(last) = last else {
            return;
        };
        if walls.between(last.eye, kept.eye) > 0 {
            let text = at(&format!("from {:.1?}", last.eye));
            told.odd(
                &format!("the eye goes through a wall{flies}"),
                (now.tick, &text),
                Some(now.screen),
            );
        }
        let Some(before) = before else {
            return;
        };
        // What it did besides going on as it did, and what the car did.
        let odd = |of: fn(&Kept) -> Place| {
            let steps = [less(of(&last), of(&before)), less(of(kept), of(&last))];
            less(steps[1], steps[0])
        };
        // A frame that is late, or the first after a pause, has another step.
        let steps = [last.ticks - before.ticks, kept.ticks - last.ticks];
        if (steps[0] - steps[1]).abs() > 0.1 {
            return;
        }
        let (eye, car) = (odd(|kept| kept.eye), length(odd(|kept| kept.car)));
        // What it does with the picture from above is no leap of its own.
        let all_go = [&before, &last, kept]
            .iter()
            .all(|kept| kept.above_at.is_some());
        let eye = if all_go {
            less(eye, odd(|kept| kept.above_at.unwrap_or_default()))
        } else {
            eye
        };
        let eye = leap(eye, kept.way, length(less(kept.eye, kept.car)));
        let turn = [(&before, &last), (&last, kept)]
            .map(|(a, b)| dot(a.way, b.way).clamp(-1.0, 1.0).acos().to_degrees());
        let whirls = (turn[1] - turn[0]).abs();
        // Put on the grid, and the camera with it.
        if car > PUT {
            return;
        }
        told.most(&format!("the eye's leap{flies}"), eye);
        told.most(&format!("the view's turn{flies}"), whirls);
        let flew = kept.changing || last.changing;
        let times = if flew { FLIES } else { 1.0 };
        if eye > LEAPS * times + 1.2 * car {
            let text = at(&format!("{eye:.2} m and the car {car:.2} m"));
            told.odd(
                &format!("the eye leaps{flies}"),
                (now.tick, &text),
                Some(now.screen),
            );
        }
        if whirls > WHIRLS * times {
            let text = at(&format!("{whirls:.1} degrees, the car {car:.2} m"));
            told.odd(
                &format!("the view whirls{flies}"),
                (now.tick, &text),
                Some(now.screen),
            );
        }
    }

    /// In a spin the bonnet turns out of the view from the car, and is soon back.
    fn bonnet(&mut self, now: &Now, kept: &Kept, told: &mut Told) {
        let car = &now.world.cars[now.world.view.player];
        let (sin, cos) = (car.angle.to_radians() as f32).sin_cos();
        let level = (kept.way[0].hypot(kept.way[2])).max(1e-3);
        let along = (kept.way[0] * -sin + kept.way[2] * -cos) / level;
        let off = along.clamp(-1.0, 1.0).acos().to_degrees();
        if off < ASIDE {
            self.turned = 0;
            return;
        }
        told.count("frames from the car without its bonnet");
        self.turned += 1;
        if self.turned == GONE {
            let text = format!("{off:.0} degrees off, at {:.1} pixels a tick", car.speed);
            told.odd(
                "the bonnet is gone for a second",
                (now.tick, &text),
                Some(now.screen),
            );
        }
    }

    /// The player's car is in the picture.
    fn own_car(&mut self, now: &Now, kept: &Kept, told: &mut Told) {
        let left = left_of(now.world, now.boards, now.size[0]);
        let [x, y, far] = project(&now.stand, (left, now.size), kept.car);
        let size = now.size.map(|side| side as f32);
        let inside = far > 0.0 && (left..size[0]).contains(&x) && (0.0..size[1]).contains(&y);
        let hides = self.walls(&now.world.track).between(kept.eye, kept.car) > 0;
        let flies = if kept.changing { " in a flight" } else { "" };
        if hides && !now.stand.in_car && now.stand.see_through < SEES_THROUGH {
            told.count(&format!(
                "frames with the player's car behind a wall{flies}"
            ));
            self.hidden += 1;
            if self.hidden == HIDES {
                let text = format!(
                    "{:?}, seen through {:.1} m",
                    now.from, now.stand.see_through
                );
                told.odd(
                    &format!("the player's car is behind a wall{flies}"),
                    (now.tick, &text),
                    Some(now.screen),
                );
            }
        } else {
            self.hidden = 0;
        }
        if now.stand.in_car && !now.changing {
            self.bonnet(now, kept, told);
        } else {
            self.turned = 0;
        }
        // From within it only its bonnet shows, if that.
        if inside || now.stand.in_car {
            if self.away >= AWAY {
                let text = format!("for {} frames until here, {:?}", self.away, now.from);
                told.odd(
                    "the player's car is off the picture",
                    (now.tick, &text),
                    None,
                );
            }
            self.away = 0;
            return;
        }
        told.count(&format!("frames without the player's car, {:?}", now.from));
        self.away += 1;
        if self.away == AWAY {
            let text = format!("at {x:.0}, {y:.0}, {far:.1} m, {:?}", now.from);
            told.odd(
                "the player's car leaves the picture",
                (now.tick, &text),
                Some(now.screen),
            );
        }
    }
}

/// Places all over the picture, so far before the eye.
fn window(stand: &Stand, near: f32) -> Vec<Place> {
    let m = &stand.projection;
    let [across, up, away] = [0, 1, 3].map(|k| [m[0][k], m[1][k], m[2][k]]);
    let whole = dot(across, cross(up, away));
    let ways = [cross(up, away), cross(away, across), cross(across, up)];
    let [right, high, ahead] = ways.map(|way| way.map(|part| part / whole));
    let place = |at: usize| {
        let [a, b] = [at % 9, at / 9].map(|at| at as f32 / 4.0 - 1.0);
        [0, 1, 2].map(|k| stand.eye[k] + near * (ahead[k] + right[k] * a + high[k] * b))
    };
    (0..81).map(place).collect()
}

fn unit(way: Place) -> Place {
    let long = length(way).max(1e-9);
    way.map(|part| part / long)
}

/// That the frame covers the screen, and has something on it.
fn pixels(now: &Now, told: &mut Told) -> Result<(), Fault> {
    let [width, height] = now.size.map(|side| side as usize);
    let (mut bare, mut black, mut count) = (0u32, 0u32, 0u32);
    let (mut sum, mut squares) = (0.0f64, 0.0f64);
    let boards = now.boards;
    for y in (0..height).step_by(5) {
        // Under the status bar's place too: where it is in it covers that, and where it is not the view does.
        for x in (0..width).step_by(5) {
            let at = (y * width + x) * 4;
            let pixel = [now.screen[at], now.screen[at + 1], now.screen[at + 2]];
            bare += u32::from(pixel == BARE);
            let over = y * boards.height / height * boards.width + x * boards.width / width;
            if boards.pixels.get(over).is_some_and(|pixel| pixel[3] > 0) {
                continue;
            }
            black += u32::from(pixel.iter().all(|&part| part == 0));
            let light = pixel.iter().map(|&part| f64::from(part)).sum::<f64>() / 3.0;
            (sum, squares, count) = (sum + light, squares + light * light, count + 1);
        }
    }
    if bare > 20 {
        return Err(Fault::new(
            "a part of the screen has nothing",
            &bare.to_string(),
        ));
    }
    let count = f64::from(count.max(1));
    let mean = sum / count;
    let spread = (squares / count - mean * mean).max(0.0).sqrt();
    let share = f64::from(black) / count;
    told.most("black part of a frame", share as f32);
    told.most("light of a frame, of 255", mean as f32);
    if mean > BLINDS {
        told.count(&format!(
            "frames so light that little is seen, {:?}",
            now.from
        ));
    }
    // At its end a fade is as dark as that.
    if now.light >= 1.0 && (mean < 4.0 || spread < 3.0 || share > 0.35) {
        let text = format!(
            "light {mean:.1}, spread {spread:.1}, {:.0} % black",
            share * 100.0
        );
        told.odd("a dark or empty frame", (now.tick, &text), Some(now.screen));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tilted that leaps to the side by a metre shows that as the other views do, and its way back from the
    /// track as it comes from above does not.
    #[test]
    fn a_leap_aside_counts_from_far_off_too() {
        let way = unit([0.0, -0.94, -0.34]);
        let back = way.map(|part| part * -3.0);
        for far in [24.0, 160.0] {
            assert!(
                (leap([1.0, 0.0, 0.0], way, far) - 1.0).abs() < 1e-4,
                "{far}"
            );
        }
        assert!(leap(back, way, 24.0) > 2.9);
        assert!(leap(back, way, 160.0) < 1e-3);
    }
}
