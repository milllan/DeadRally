//! What an HD race shows as data, for a frontend that draws it in 3D
//! (docs/design/2026-12-31-3d-view-design.md). It is of the very moment the picture from above
//! would have been painted for, and made in that painting's own pass ([`crate::Game::draw_between`]),
//! so the world and the boards over it always belong together. Nothing the race computes comes from
//! here, and a race that is not asked for it ([`crate::Game::prepare_world`]) does none of its work.
//!
//! Places on the track are in the original's pixels, x to the right and y down as on its picture; a
//! pixel is a fifth higher than wide. Heights are in parts of the original's eye's height over the
//! ground. Colours are sRGB bytes, red, green, blue and alpha, the alpha never multiplied in.

use std::sync::Arc;

pub use crate::race::{Boards, Ground};

/// So many of the original's pixels are one of the HD ground's, each way.
pub const SCALE: usize = 4;
/// The side of a tile of the ground, in its pixels.
pub const TILE: usize = 64;

pub type Rgba = [u8; 4];

/// What of a track stays as it is for the whole race.
#[derive(Clone, Debug, PartialEq)]
pub struct Track3d {
    /// The ground's columns and rows, in its own pixels.
    pub size: [usize; 2],
    /// The buildings, rocks and lamps.
    pub faces: Vec<Face>,
    pub signs: Vec<Sign>,
    /// Where the ground's painted shadows are, triangles on the track: they darken what drives
    /// through them.
    pub shadows: Vec<[[f32; 2]; 3]>,
    /// The way round the track in the middle of its road: places some pixels apart from the grid on,
    /// the last before the first. None where the opponents' guide leads nowhere.
    pub road: Vec<[f32; 2]>,
}

/// A triangle of the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Each corner's place on the track, and its height.
    pub corners: [[f32; 3]; 3],
    /// Each corner's colour, the original's.
    pub colours: [[u8; 3]; 3],
    /// Which object it is a part of.
    pub object: usize,
}

/// A picture that lies flat at some height, stuck on an object: a roof's sign, a gate's banner.
#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    /// Its top left's place on the track, and its height; and how far it goes from there.
    pub corner: [f32; 3],
    pub size: [f32; 2],
    pub object: usize,
    /// The same for each sign that shows the same.
    pub picture: Arc<Picture>,
}

/// A picture with clear parts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Rgba>,
}

/// An HD race at a moment, which may be between two ticks.
#[derive(Clone, Debug)]
pub struct World {
    /// The same one for the whole race, so it tells two races apart.
    pub track: Arc<Track3d>,
    /// Which painting this is: it changes only with it.
    pub painting: Arc<()>,
    /// The race's ticks so far, with the part of the one under way.
    pub ticks: f64,
    pub view: View,
    /// By their places on the grid.
    pub cars: Vec<Car>,
    /// A practice's ghost, while it shows.
    pub ghost: Option<Ghost>,
    pub people: Vec<Person>,
    /// What a power-up gave: the words, and where on the track they begin.
    pub words: Vec<(Vec<u8>, [f32; 2])>,
    /// The tiles of the ground that have something at this moment that is not in the ground yet: the
    /// tick's tire marks as far as the wheels have got. They hold for this moment alone, in the
    /// place of the ground's own.
    pub painted: Vec<Tile>,
}

/// The view from above that this moment has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The player's place on the grid.
    pub player: usize,
    /// Its corner on the track and the picture's column it starts at, in the ground's pixels.
    pub corner: [i32; 2],
    pub left: i32,
    /// How far it looks ahead of the player's car, and how far a jolt has it off its place.
    pub lead: [f64; 2],
    pub shake: [f64; 2],
}

/// A car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    /// Which of the game's cars, 0 to 5, or 6, the Adversary's.
    pub kind: usize,
    /// Its middle.
    pub at: [f64; 2],
    /// The way it goes, in degrees: 0 is up the track's picture, and it grows to the left.
    pub angle: f64,
    /// The way the original's picture shows it, a tick older where a wall has turned it.
    pub facing: f64,
    /// In the original's pixels a tick, less than 0 backwards.
    pub speed: f32,
    /// -1, all to the left, to 1, all to the right.
    pub steering: f32,
    pub braking: bool,
    /// 0, as good as new, and up; a wreck is `wrecked` too.
    pub damage: usize,
    pub wrecked: bool,
    /// Not once the race's rules have put it out.
    pub shows: bool,
    /// Its driver's colour.
    pub paint: [u8; 3],
}

/// A practice's ghost: the player's car as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    pub kind: usize,
    pub at: [f64; 2],
    pub angle: f64,
    /// How much of it shows, 0 to 1.
    pub shows: f32,
    pub paint: [u8; 3],
}

/// Somebody on the track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    /// The middle of their picture.
    pub at: [f32; 2],
    /// What they look like ([`Shown3d::small`]).
    pub picture: Small,
    /// Run over: what is left lies on the ground.
    pub lies: bool,
}

/// One of the race's small pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Small {
    pub(crate) sheet: u8,
    pub(crate) which: u16,
}

/// A tile of the ground.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    /// Its number, row by row.
    pub which: usize,
    /// [`TILE`] rows of as many pixels.
    pub pixels: Vec<Rgba>,
}

/// What a race shows now, for a view in 3D.
#[derive(Debug)]
pub struct Shown3d<'a> {
    pub world: &'a World,
    pub ground: Ground<'a>,
    pub boards: Boards<'a>,
}

/// Whether a race can be shown in 3D ([`crate::TrackView::world`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    Now,
    /// Its ground is still being made.
    Soon,
    /// Not under this sky.
    ByDay,
}

/// The boards over the view in colours, kept by the frontend from frame to frame
/// ([`Boards::write`]).
#[derive(Clone, Debug, Default)]
pub struct BoardsPicture {
    pub width: usize,
    pub height: usize,
    /// Clear but where there is a board.
    pub pixels: Vec<Rgba>,
    /// The cells that have something; and of the status bar, which race's it is, in which colours, and
    /// the number of each row of cells as it was taken over.
    pub(crate) used: Vec<bool>,
    pub(crate) race: Option<Arc<()>>,
    pub(crate) palette: Vec<Rgba>,
    pub(crate) bar: Vec<u32>,
    /// What each pixel was made of, and where all was opaque.
    pub(crate) made_of: Vec<[u8; 4]>,
    pub(crate) whole: Vec<Area>,
}

/// A part of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}
