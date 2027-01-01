//! Who looks at a drive's frames: painted and turned into colours as the app does it, timed, and
//! looked over for the player's car.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use deadrally_core::Game;
use deadrally_core::drives::{Moment, Shown, Viewer};
use deadrally_gamedata::car_pictures::CarPictures;

use crate::rgb::Rgb;

/// The HD picture's size, and that of the original's beside it, for a 16:10 screen.
const HD: (u32, u32) = (1536, 800);
const ORIGINAL: (u32, u32) = (384, 200);
/// A car's picture is 40 of the original's pixels across, 160 of the HD picture's: with its middle
/// no nearer to an edge than this most of it shows.
const EDGE: f64 = 20.0;
/// And within so much of its middle its own colours are to be seen, but for so many frames on end at
/// most: the longest that a bridge or a roof hides it is 88 of them.
const NEAR: f64 = 80.0;
const HIDDEN: u32 = 150;

/// How long the parts of a frame took.
#[derive(Clone, Copy, Debug, Default)]
pub struct Took {
    pub ticks: Duration,
    pub picture: Duration,
    pub colours: Duration,
    pub at: u32,
}

impl Took {
    pub fn all(&self) -> Duration {
        self.ticks + self.picture + self.colours
    }

    /// `other`, if it was shorter.
    pub fn or(&mut self, other: &Took) {
        if other.all() < self.all() {
            *self = *other;
        }
    }
}

/// How many frames the player's car was looked for in, and those it was not: of the original's picture,
/// and while the race stood, in its start, a box, the help or its end.
#[derive(Clone, Copy, Debug, Default)]
pub struct Looks {
    pub car: u32,
    pub original: u32,
    pub still: u32,
}

/// Shows a drive as the app does and looks at each frame.
#[derive(Default)]
pub struct Look {
    pictures: CarPictures,
    rgba: Vec<u8>,
    size: (u32, u32),
    ticks: Duration,
    /// The frames while the race moves, and the longest of the others.
    pub moving: Vec<Took>,
    pub standing: Took,
    /// The first of the player's car's own ten colours, which go by its place on the grid: 15 for the
    /// first, in a practice, and 45 for the last, in a Quick Race. And for how many frames on end now and at
    /// most none of them was to be seen where it is: in a tunnel, or under a bridge.
    ramp: u8,
    pub hidden: (u32, u32),
    pub looks: Looks,
    /// The tick whose frame is kept, and where.
    shot: Option<(u32, PathBuf)>,
}

impl Look {
    pub fn new(pictures: CarPictures, ramp: u8, shot: Option<(u32, PathBuf)>) -> Look {
        Look {
            pictures,
            ramp,
            shot,
            ..Look::default()
        }
    }

    /// The frame shown last into the file `path`.
    pub fn save(&self, path: &Path) {
        let pixels = self.rgba.as_chunks::<4>().0.iter();
        let picture = Rgb {
            width: self.size.0,
            height: self.size.1,
            pixels: pixels.flat_map(|&[r, g, b, _]| [r, g, b]).collect(),
        };
        if let Err(error) = picture.write_png(path) {
            eprintln!("warning: {error}");
        }
    }

    /// Whether the player's car, its middle at `x`, `y`, is in the picture `game` has painted.
    fn see_car(&mut self, game: &Game, [x, y]: [f64; 2], wrecked: bool) -> Result<(), String> {
        let left = game.track_view().map_or(0.0, |view| f64::from(view.left));
        let (right, bottom) = (f64::from(HD.0), f64::from(HD.1));
        let across = (left + EDGE..=right - EDGE).contains(&x);
        if !across || !(EDGE..=bottom - EDGE).contains(&y) {
            return Err(format!("the player's car is at {x:.0}, {y:.0}"));
        }
        let pixels = game.frame().pixels;
        let ramp = self.ramp..self.ramp + 10;
        let near = |at: f64, end: f64| (at - NEAR).max(0.0) as usize..(at + NEAR).min(end) as usize;
        let shows = near(y, bottom).any(|y| {
            let row = &pixels[y * HD.0 as usize..][near(x, right)];
            row.iter().any(|pixel| ramp.contains(pixel))
        });
        // A wreck is black.
        self.hidden.0 = if shows || wrecked {
            0
        } else {
            self.hidden.0 + 1
        };
        self.hidden.1 = self.hidden.1.max(self.hidden.0);
        if self.hidden.0 > HIDDEN {
            return Err(format!("nothing of the player's car for {HIDDEN} frames"));
        }
        Ok(())
    }
}

impl Viewer for Look {
    fn prepare(&mut self, game: &mut Game) {
        game.set_car_pictures(self.pictures.clone());
    }

    fn tick(&mut self, game: &mut Game) {
        let start = Instant::now();
        game.tick();
        self.ticks += start.elapsed();
    }

    fn show(&mut self, game: &mut Game, moment: &Moment) -> Result<Shown<'_>, String> {
        let start = Instant::now();
        game.draw_between(moment.fraction);
        let picture = start.elapsed();
        let frame = game.frame();
        self.size = (frame.width, frame.height);
        self.rgba
            .resize(self.size.0 as usize * self.size.1 as usize * 4, 0);
        let start = Instant::now();
        frame.write_rgba(&mut self.rgba);
        let took = Took {
            ticks: std::mem::take(&mut self.ticks),
            picture,
            colours: start.elapsed(),
            at: moment.tick,
        };
        if moment.moves {
            self.moving.push(took);
        } else if took.all() > self.standing.all() {
            self.standing = took;
        }
        if let Some((_, path)) = self.shot.take_if(|(tick, _)| *tick <= moment.tick) {
            self.save(&path);
        }
        let wanted = if moment.original { ORIGINAL } else { HD };
        if self.size != wanted {
            return Err(format!("a frame of {:?}, not {wanted:?}", self.size));
        }
        if let Some(car) = moment.car_in_hd(game) {
            self.looks.car += 1;
            self.see_car(game, car, moment.wrecked)?;
        } else if moment.original {
            self.looks.original += 1;
        } else {
            self.looks.still += 1;
        }
        Ok(Shown {
            size: self.size,
            rgba: &self.rgba,
        })
    }
}
