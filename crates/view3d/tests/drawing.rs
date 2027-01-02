//! What the view draws of a world made here. Needs a graphics chip or lavapipe, as `race.rs`, but no
//! game data.

use std::sync::Arc;
use std::time::{Duration, Instant};

use deadrally_core::world::{
    Births, Car, Face, Ghost, Picture, Rgba, SCALE, Sign, Sky, TILE, Tile, Track3d, View, Weather,
    World,
};
use deadrally_view3d::{Adapters, Error, Shape, Tiles, View3d};

const SIZE: [u32; 2] = [640, 400];
/// What a view takes at most until it has all of a race.
const MINUTE: Duration = Duration::from_secs(60);
/// The track's tiles across and down.
const ACROSS: usize = 40;
const DOWN: usize = 30;

/// A ground of one colour, whose tiles have these numbers.
struct Plain(Rgba, Vec<u32>);

/// The colour of that which changes, before it does.
const ROAD: Rgba = [90, 60, 40, 255];

impl Tiles for Plain {
    fn revisions(&self) -> (usize, &[u32]) {
        (ACROSS, &self.1)
    }

    fn tile(&self, _: usize) -> Vec<Rgba> {
        vec![self.0; TILE * TILE]
    }

    fn clean(&self, which: usize) -> Option<Vec<Rgba>> {
        // As the core has it: each tile that has changed is there as it was before that.
        (self.1[which] > 1).then(|| vec![ROAD; TILE * TILE])
    }

    fn pictured(&self, _: usize) -> Option<Vec<Rgba>> {
        None
    }
}

/// The same with a bright cross on each tile from its second number on.
struct Marked(Plain);

impl Tiles for Marked {
    fn revisions(&self) -> (usize, &[u32]) {
        self.0.revisions()
    }

    fn tile(&self, which: usize) -> Vec<Rgba> {
        let mut tile = self.0.tile(which);
        if self.0.1[which] > 1 {
            for at in 0..TILE {
                tile[TILE * TILE / 2 + at] = [255; 4];
                tile[TILE * at + TILE / 2] = [255; 4];
            }
        }
        tile
    }

    fn clean(&self, which: usize) -> Option<Vec<Rgba>> {
        (self.0.1[which] > 1).then(|| self.0.tile(which))
    }

    fn pictured(&self, _: usize) -> Option<Vec<Rgba>> {
        None
    }
}

/// The player's car in the middle of a track with these faces, looking up its picture.
fn world(faces: Vec<Face>) -> World {
    let middle = [ACROSS, DOWN].map(|tiles| (tiles * TILE / SCALE / 2) as f64);
    World {
        track: Arc::new(Track3d {
            number: 1,
            reversed: false,
            palette: [[128; 3]; 256],
            kinds: Vec::new(),
            size: [ACROSS * TILE, DOWN * TILE],
            faces,
            signs: Vec::new(),
            shadows: Vec::new(),
            road: Vec::new(),
        }),
        painting: Arc::new(()),
        ticks: 0.0,
        view: View {
            player: 0,
            corner: [0, 0],
            left: 0,
            shake: [0.0; 2],
        },
        weather: Weather {
            sky: Sky::Day,
            ticks: 0.0,
            flash: 0.0,
            water: None,
        },
        cars: vec![Car {
            kind: 0,
            at: middle,
            angle: 0.0,
            speed: 0.0,
            steering: 0.0,
            braking: false,
            damage: 0,
            wrecked: false,
            wrecked_at: None,
            lit: true,
            jet: false,
            spikes: false,
            shows: true,
            paint: [20, 60, 220],
        }],
        ghost: None,
        people: Vec::new(),
        pickups: Vec::new(),
        mines: Vec::new(),
        births: Births::default(),
        words: Vec::new(),
        sways: false,
        signs: true,
        shadows: true,
        painted: Vec::new(),
    }
}

fn view() -> View3d {
    View3d::new(Adapters::Any, None).unwrap_or_else(|error| panic!("{error}"))
}

/// Some more of the race for the `view`; whether that has all of it.
fn take(view: &mut View3d, world: &World, ground: &dyn Tiles) -> bool {
    let cars = view.take_cars(&[world.cars[0].kind], SIZE);
    let whole = cars.and_then(|()| view.take_ground(&world.track, ground));
    whole.expect("taken")
}

/// Gives the `view` all of the race. Its looks are made on a thread meanwhile, which takes a busy server long.
fn get_ready(view: &mut View3d, world: &World, ground: &dyn Tiles) {
    let start = Instant::now();
    while !take(view, world, ground) {
        assert!(start.elapsed() < MINUTE, "never ready");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The frame's pixels, red, green and blue.
fn drawn(view: &mut View3d, world: &World, ground: &dyn Tiles) -> Vec<[u8; 3]> {
    drawn_as(view, world, ground, deadrally_view3d::View::High)
}

fn drawn_as(
    view: &mut View3d,
    world: &World,
    ground: &dyn Tiles,
    from: deadrally_view3d::View,
) -> Vec<[u8; 3]> {
    let shape = Shape {
        size: SIZE,
        left: 0.0,
        elapsed: 0.016,
        view: from,
    };
    view.draw(world, ground, &|_| None, shape).expect("drawn");
    let pixels = view.read(|pixels| {
        let rows = pixels.bytes.chunks(pixels.row);
        let rows = rows.flat_map(|row| row[..SIZE[0] as usize * 4].as_chunks::<4>().0);
        rows.map(|&[r, g, b, _]| [r, g, b]).collect()
    });
    pixels.expect("read back")
}

/// Whether it is of the ground painted green, in whatever light.
fn is_green([r, g, b]: [u8; 3]) -> bool {
    g > 50 && g / 3 > r / 2 && g / 3 > b / 2
}

/// The ground has the colour it is given; what is painted for one frame shows in that one alone, and
/// what changes in the ground stays: a mark that came a frame late or stayed for good would be seen
/// wherever a car brakes.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn what_is_painted_for_a_frame_shows_in_that_alone() {
    let mut view = view();
    let mut ground = Plain(ROAD, vec![1; ACROSS * DOWN]);
    let mut world = world(Vec::new());
    get_ready(&mut view, &world, &ground);
    let greens = |frame: &[[u8; 3]]| frame.iter().filter(|&&pixel| is_green(pixel)).count();
    let before = drawn(&mut view, &world, &ground);
    // At the picture's foot, left of the car.
    let place = before[(SIZE[1] as usize - 20) * SIZE[0] as usize + 20];
    assert!(
        place[0] > 50 && place[0] > place[1] && place[1] > place[2],
        "as brown as it is given: {place:?}"
    );
    assert_eq!(greens(&before), 0);
    // Two tiles up the track from the car.
    let which = (DOWN / 2 - 2) * ACROSS + ACROSS / 2;
    world.painted.push(Tile {
        which,
        pixels: vec![[0, 255, 0, 255]; TILE * TILE],
    });
    assert!(greens(&drawn(&mut view, &world, &ground)) > 500);
    world.painted.clear();
    assert!(drawn(&mut view, &world, &ground) == before);
    ground.0 = [0, 255, 0, 255];
    ground.1[which] = 2;
    for _ in 0..2 {
        assert!(greens(&drawn(&mut view, &world, &ground)) > 500);
    }
}

/// A view that comes late in a race shows what one shows that was there from the start, and so does the
/// next race on the track with the looks of that one: the marks are no part of the track. And it is
/// ready however much of the ground changes meanwhile, as it does in the rain.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_view_that_comes_late_shows_the_same() {
    let mut world = world(Vec::new());
    // All of it changes meanwhile.
    let ready = |view: &mut View3d, world: &World, ground: &mut Marked| {
        let start = Instant::now();
        while !take(view, world, ground) {
            assert!(start.elapsed() < MINUTE, "never ready");
            ground.0.1.iter_mut().for_each(|number| *number += 1);
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let plain = || Marked(Plain([90, 60, 40, 255], vec![1; ACROSS * DOWN]));
    // All that has changed comes with the frames, a few tiles with each.
    let last = |view: &mut View3d, world: &World, ground: &Marked| {
        (0..ACROSS * DOWN).for_each(|_| drop(drawn(view, world, ground)));
        drawn(view, world, ground)
    };
    let (mut early, mut ground) = (view(), plain());
    get_ready(&mut early, &world, &ground);
    let clean = drawn(&mut early, &world, &ground);
    ground.0.1.fill(2);
    let marked = last(&mut early, &world, &ground);
    assert!(marked != clean);

    let (mut late, mut ground) = (view(), plain());
    ground.0.1.fill(2);
    ready(&mut late, &world, &mut ground);
    assert!(last(&mut late, &world, &ground) == marked, "late");
    // Another race on the same track.
    let track = Track3d::clone(&world.track);
    world.track = Arc::new(track);
    let ground = plain();
    get_ready(&mut late, &world, &ground);
    assert!(drawn(&mut late, &world, &ground) == clean, "the next race");
}

/// Who drives on from above for a while and comes back to 3D sees at once what has changed there, and so does
/// who pauses the race: some frames more are drawn until nothing is left out. In a race that goes on it
/// comes in turns.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn who_comes_back_sees_the_ground_as_it_is() {
    let mut world = world(Vec::new());
    let mut view = view();
    let mut ground = Marked(Plain(ROAD, vec![1; ACROSS * DOWN]));
    get_ready(&mut view, &world, &ground);
    let clean = drawn(&mut view, &world, &ground);
    let pauses = |view: &mut View3d, world: &World, ground: &Marked| {
        let mut frames = 0;
        while view.is_behind() {
            assert!(frames < 30, "never whole");
            (frames, _) = (frames + 1, drawn(view, world, ground));
        }
        drawn(view, world, ground)
    };
    ground.0.1.fill(2);
    world.ticks += 1.0;
    let first = drawn(&mut view, &world, &ground);
    let whole = pauses(&mut view, &world, &ground);
    assert!(first != clean && first != whole);
    // The same once more, after a minute from above.
    ground.0.1.fill(1);
    world.ticks += 4000.0;
    assert!(drawn(&mut view, &world, &ground) == clean, "clean");
    assert!(pauses(&mut view, &world, &ground) == clean);
    ground.0.1.fill(2);
    world.ticks += 4000.0;
    assert!(drawn(&mut view, &world, &ground) == whole, "marked");
}

/// All of the ground has changed, as in the rain, and one tile of it has a green picture from its second
/// number on.
struct Cratered(Plain, usize);

impl Tiles for Cratered {
    fn revisions(&self) -> (usize, &[u32]) {
        self.0.revisions()
    }

    fn tile(&self, which: usize) -> Vec<Rgba> {
        self.pictured(which).unwrap_or_else(|| self.0.tile(which))
    }

    fn clean(&self, which: usize) -> Option<Vec<Rgba>> {
        self.0.clean(which)
    }

    fn pictured(&self, which: usize) -> Option<Vec<Rgba>> {
        let there = which == self.1 && self.0.1[which] > 1;
        there.then(|| vec![[0, 255, 0, 255]; TILE * TILE])
    }
}

/// A crater is there with the blast that makes it, and does not wait for the marks that the rain washes out.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_crater_comes_before_the_rain_s_washing() {
    let mut world = world(Vec::new());
    let mut view = view();
    // Six tiles up the track from the car, 17 metres.
    let which = (DOWN / 2 - 6) * ACROSS + ACROSS / 2;
    let mut ground = Cratered(Plain(ROAD, vec![1; ACROSS * DOWN]), which);
    get_ready(&mut view, &world, &ground);
    let greens = |frame: &[[u8; 3]]| frame.iter().filter(|&&pixel| is_green(pixel)).count();
    assert_eq!(greens(&drawn(&mut view, &world, &ground)), 0);
    ground.0.1.fill(2);
    world.ticks += 1.0;
    let there = greens(&drawn(&mut view, &world, &ground));
    assert!(there > 100, "{there}");
}

/// A road mixed from dots of two browns, with a band down each tile that the race has turned into other two,
/// and over that a picture that it has painted into each, of one colour.
struct Dots {
    marks: Option<[Rgba; 2]>,
    crater: Option<Rgba>,
    revisions: Vec<u32>,
}

impl Dots {
    fn new(marks: Option<[Rgba; 2]>, crater: Option<Rgba>) -> Dots {
        Dots {
            marks,
            crater,
            revisions: vec![1; ACROSS * DOWN],
        }
    }

    fn tile_of(band: Option<[Rgba; 2]>, crater: Option<Rgba>) -> Vec<Rgba> {
        let pixel = |at: usize| {
            let (x, y) = (at % TILE, at / TILE);
            let dot = (x / SCALE * 5 + y / SCALE * 7) % 3 % 2;
            let road = [[84, 40, 16, 255], [44, 20, 8, 255]][dot];
            let marked = band.filter(|_| (24..40).contains(&x));
            crater
                .filter(|_| x.abs_diff(32) + y.abs_diff(32) < 24)
                .unwrap_or(marked.map_or(road, |band| band[dot]))
        };
        (0..TILE * TILE).map(pixel).collect()
    }
}

impl Tiles for Dots {
    fn revisions(&self) -> (usize, &[u32]) {
        (ACROSS, &self.revisions)
    }

    fn tile(&self, _: usize) -> Vec<Rgba> {
        Dots::tile_of(self.marks, self.crater)
    }

    fn clean(&self, _: usize) -> Option<Vec<Rgba>> {
        let is_clean = self.marks.is_none() && self.crater.is_none();
        (!is_clean).then(|| Dots::tile_of(None, None))
    }

    fn pictured(&self, _: usize) -> Option<Vec<Rgba>> {
        self.crater.map(|_| Dots::tile_of(None, self.crater))
    }
}

/// The marks of tires on that road, by the palette.
const TIRES: [Rgba; 2] = [[36, 36, 44, 255], [28, 12, 4, 255]];

/// How that looks from behind the car.
fn road_with(marks: Option<[Rgba; 2]>, crater: Option<Rgba>) -> Vec<[u8; 3]> {
    let (world, mut view) = (world(Vec::new()), view());
    let ground = Dots::new(marks, crater);
    get_ready(&mut view, &world, &ground);
    drawn(&mut view, &world, &ground)
}

/// A tire turns the road's dots into darker entries of the palette, blue beside brown: from behind a car
/// that was a cloth of coloured squares. It is darker road, and blood as bright as
/// it was.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_tire_s_mark_is_dark_road_and_blood_is_not() {
    // The sky is as blue in all of them.
    let blue = |frame: &[[u8; 3]]| frame.iter().filter(|[r, _, b]| b > r).count();
    let light = |frame: &[[u8; 3]]| {
        frame
            .iter()
            .flatten()
            .map(|&part| u32::from(part))
            .sum::<u32>()
    };
    let clean = road_with(None, None);
    let tires = road_with(Some(TIRES), None);
    let blood = road_with(Some([[132, 20, 0, 255]; 2]), None);
    assert!(light(&tires) < light(&clean) / 100 * 98);
    assert!(light(&blood) > light(&clean) / 100 * 104);
    let most = blue(&clean) + 500;
    assert!(blue(&tires) < most, "{} of {most}", blue(&tires));
}

/// A mine's crater is as dark as a tire's mark and no redder than the road, and was taken for one: it lost
/// its colour and its points. It keeps both, also on a road full of marks. None is green but this one,
/// which so is told from all else that is dark.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_crater_keeps_its_colour_and_its_edges() {
    let crater = Some([8, 24, 4, 255]);
    let clean = road_with(None, None);
    let light = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
    let count = |frame: &[[u8; 3]]| {
        let (mut green, mut shade) = (0, 0);
        for (&[r, g, b], &before) in frame.iter().zip(&clean) {
            if g > r && g > b {
                green += 1;
            } else if light([r, g, b]) * 10 < light(before) * 7 {
                shade += 1;
            }
        }
        (green, shade)
    };
    // As good as all of it is green: nothing dark lies round it but what a mark leaves.
    for marks in [None, Some(TIRES)] {
        let (green, shade) = count(&road_with(marks, crater));
        assert!(green > 30_000, "{green} on {marks:?}");
        assert!(shade < 1000, "{shade} on {marks:?}");
    }
}

/// A road in bands four tiles wide: one as dark as a painted shadow, one as the road mostly is, and one as bright
/// as a line in the light of a lamp.
struct Bands(Vec<u32>);

const BANDS: [Rgba; 3] = [[18, 9, 3, 255], [84, 50, 28, 255], [232, 204, 160, 255]];

impl Tiles for Bands {
    fn revisions(&self) -> (usize, &[u32]) {
        (ACROSS, &self.0)
    }

    fn tile(&self, which: usize) -> Vec<Rgba> {
        vec![BANDS[which % ACROSS / 4 % 3]; TILE * TILE]
    }

    fn clean(&self, _: usize) -> Option<Vec<Rgba>> {
        None
    }

    fn pictured(&self, _: usize) -> Option<Vec<Rgba>> {
        None
    }
}

/// V from above to Tilted leans the picture and does not wash it out: what is dark, what is in between and what
/// is light on the road is by day as bright as the picture from above has it, which is as it is painted. The
/// blacks were brown there and the white lines grey. High, which looks into the distance and into the shadows
/// from near by, has the dark road lifted.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn tilted_has_the_dark_and_the_light_of_the_road_as_painted() {
    let (mut view, world) = (view(), world(Vec::new()));
    let ground = Bands(vec![1; ACROSS * DOWN]);
    get_ready(&mut view, &world, &ground);
    let mut shown = |from| {
        let frame = drawn_as(&mut view, &world, &ground, from);
        let projection = view.stand().expect("drawn").projection;
        let (mut sums, mut counts) = ([0.0; 3], [0.0; 3]);
        // The middles of the bands on either side of the car, over and under it.
        for (column, row) in (0..ACROSS / 4).flat_map(|band| [-4.5, 4.5].map(|row| (band, row))) {
            let metres = TILE as f32 / SCALE as f32 / 6.75;
            let at = [
                (column * 4 + 2) as f32 * metres,
                (DOWN as f32 / 2.0 + row) * metres * 1.2,
            ];
            let [x, y, _, far]: [f32; 4] = std::array::from_fn(|k| {
                projection[0][k] * at[0] + projection[2][k] * at[1] + projection[3][k]
            });
            let [x, y] = [
                (x / far + 1.0) / 2.0 * SIZE[0] as f32,
                (1.0 - y / far) / 2.0 * SIZE[1] as f32,
            ];
            let inside = |at: f32, side: u32| at > 8.0 && at < side as f32 - 8.0;
            if far <= 0.0 || !inside(x, SIZE[0]) || !inside(y, SIZE[1]) {
                continue;
            }
            // The road has a grain of its own.
            for (dx, dy) in (0..121).map(|at| (at % 11, at / 11)) {
                let pixel = frame[(y as usize + dy - 5) * SIZE[0] as usize + x as usize + dx - 5];
                sums[column % 3] += pixel.map(f32::from).iter().sum::<f32>() / 3.0;
                counts[column % 3] += 1.0;
            }
        }
        [0, 1, 2].map(|band| sums[band] / counts[band])
    };
    let painted = BANDS.map(|[r, g, b, _]| (f32::from(r) + f32::from(g) + f32::from(b)) / 3.0);
    let [tilted, high] =
        [deadrally_view3d::View::Tilted, deadrally_view3d::View::High].map(|from| {
            // V takes its time.
            for _ in 0..200 {
                shown(from);
            }
            shown(from)
        });
    println!("painted {painted:?}, tilted {tilted:?}, high {high:?}");
    for band in 0..3 {
        let off = (tilted[band] - painted[band]).abs();
        assert!(off < 9.0, "band {band}: {tilted:?} of {painted:?}");
    }
    assert!(high[0] > painted[0] + 12.0, "{high:?} of {painted:?}");
}

/// Cobbles, three of the original's pixels wide and two high, a little lighter or darker as it comes.
struct Cobbles(Vec<u32>);

const STONES: [Rgba; 2] = [[99, 66, 41, 255], [81, 54, 33, 255]];

impl Tiles for Cobbles {
    fn revisions(&self) -> (usize, &[u32]) {
        (ACROSS, &self.0)
    }

    fn tile(&self, _: usize) -> Vec<Rgba> {
        let stone = |at: usize| {
            let mut mixed = at / TILE / SCALE / 2 * TILE + at % TILE / SCALE / 3 + 1;
            for _ in 0..3 {
                mixed = (mixed ^ (mixed >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            }
            (mixed >> 40) % 2
        };
        (0..TILE * TILE).map(|at| STONES[stone(at)]).collect()
    }

    fn clean(&self, _: usize) -> Option<Vec<Rgba>> {
        None
    }

    fn pictured(&self, _: usize) -> Option<Vec<Rgba>> {
        None
    }
}

/// Both views once V has got there: Tilted, and High.
fn from_both(world: &World, ground: &dyn Tiles) -> [Vec<[u8; 3]>; 2] {
    let mut view = view();
    get_ready(&mut view, world, ground);
    [deadrally_view3d::View::Tilted, deadrally_view3d::View::High].map(|from| {
        (0..200).for_each(|_| drop(drawn_as(&mut view, world, ground, from)));
        drawn_as(&mut view, world, ground, from)
    })
}

/// In Tilted cobbles are cobbles, as from above, where the ground was smooth earth. From near by, where each of
/// them is a blot, it is that still.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn tilted_shows_the_ground_s_pattern() {
    let ground = Cobbles(vec![1; ACROSS * DOWN]);
    let frames = from_both(&world(Vec::new()), &ground);
    // How far apart places a stone's width from each other are, in steps from a dark one to a light one.
    let [tilted, high] = frames.map(|frame| {
        let rows = (150..250).map(|y| &frame[y * SIZE[0] as usize..][80..180]);
        let apart = rows.flat_map(|row| row.iter().zip(&row[3..]));
        let apart: Vec<f32> = apart.map(|(a, b)| f32::from(a[0].abs_diff(b[0]))).collect();
        apart.iter().sum::<f32>() / apart.len() as f32 / 18.0
    });
    assert!(tilted > 0.28, "{tilted}, and {high} from near by");
    assert!(high < 0.18, "{high}, and {tilted} as from above");
}

/// The original's rocks are a few flat facets, each in a shade of its own, and so they are in Tilted. They were
/// round there and of grainy stone, which they stay for the views from near by.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn tilted_has_the_facets_of_a_rock() {
    const SHADES: [[u8; 3]; 2] = [[120, 90, 80], [60, 45, 40]];
    // A hill of eight sides, from 8 to 20 m before the car.
    let foot = |k: usize| {
        let (sin, cos) = (k as f32 / 8.0 * std::f32::consts::TAU).sin_cos();
        at(14.0 + 6.0 * cos, 6.0 * sin, 0.0)
    };
    let side = |k: usize| Face {
        corners: [at(14.0, 0.0, 5.0), foot(k + 1), foot(k)],
        colours: [SHADES[k % 2]; 3],
        object: 0,
    };
    let mut world = world((0..8).map(side).collect());
    // The valley has rocks.
    Arc::get_mut(&mut world.track)
        .expect("nobody else has it")
        .number = 4;
    let ground = Plain([30, 120, 30, 255], vec![1; ACROSS * DOWN]);
    let [tilted, high] = from_both(&world, &ground).map(|frame| {
        let is_rock = |[r, g, _]: &&[u8; 3]| r > g;
        let is_shade = |pixel: &&[u8; 3]| {
            let near = |shade: &[u8; 3]| (0..3).all(|k| pixel[k].abs_diff(shade[k]) < 9);
            SHADES.iter().any(near)
        };
        let rock = frame.iter().filter(is_rock);
        rock.clone().filter(is_shade).count() as f32 / rock.count().max(1) as f32
    });
    assert!(
        tilted > 0.8,
        "{tilted} of it as painted, {high} from near by"
    );
    assert!(high < 0.5, "{high} of it is as flat from near by");
}

/// The ground lies where the cars, the walls and the mines have it, whatever the track's size: on one
/// that is not made of whole tiles it was up to two metres off.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn the_ground_lies_as_it_does_on_a_track_of_whole_tiles() {
    let mut view = view();
    let ground = Plain([90, 60, 40, 255], vec![1; ACROSS * DOWN]);
    let mut middle = |less: usize| {
        let mut world = world(Vec::new());
        let track = Arc::get_mut(&mut world.track).expect("nobody else has it");
        track.size = [ACROSS, DOWN].map(|tiles| tiles * TILE - less);
        get_ready(&mut view, &world, &ground);
        world.painted.push(Tile {
            which: (DOWN / 2 - 2) * ACROSS + ACROSS / 2,
            pixels: vec![[0, 255, 0, 255]; TILE * TILE],
        });
        let frame = drawn(&mut view, &world, &ground);
        let green = (0..frame.len()).filter(|&at| is_green(frame[at]));
        let across = SIZE[0] as usize;
        let places: Vec<[usize; 2]> = green.map(|at| [at % across, at / across]).collect();
        [0, 1].map(|axis| {
            let sum: usize = places.iter().map(|place| place[axis]).sum();
            sum as f32 / places.len() as f32
        })
    };
    let (whole, cut) = (middle(0), middle(TILE - 4));
    for axis in 0..2 {
        assert!((whole[axis] - cut[axis]).abs() < 1.0, "{whole:?} {cut:?}");
    }
}

/// The original shakes a car loose from a wall by up to 20 of its pixels each way, 4.6 metres: whoever looks
/// over its bonnet has that before them in every frame, and not only once the camera is there too.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn the_bonnet_stays_after_a_hard_knock() {
    let mut view = view();
    let ground = Plain([20, 160, 30, 255], vec![1; ACROSS * DOWN]);
    let mut world = world(Vec::new());
    get_ready(&mut view, &world, &ground);
    // Up the picture and to the left, 10 metres a second; the knock is straight back.
    world.cars[0].angle = 39.8;
    let least = (0..100).map(|frame| {
        world.ticks += 16.0 / 14.0;
        let by = if frame == 60 {
            [20.0, 20.0]
        } else {
            [-0.69, -0.69]
        };
        (0..2).for_each(|k| world.cars[0].at[k] += by[k]);
        world.cars[0].speed = 0.94;
        let from = deadrally_view3d::View::Bonnet;
        let pixels = drawn_as(&mut view, &world, &ground, from);
        // Its paint is blue, and nothing else low in the picture is.
        let blue = |[r, g, b]: &&[u8; 3]| *b > 60 && *b / 2 > *r && *b / 2 > *g / 2 + 10;
        let bonnet = pixels[pixels.len() / 2..].iter().filter(blue).count();
        (frame, bonnet)
    });
    // It looks out of the car from a few frames on.
    let least = least.skip(50).min_by_key(|(_, bonnet)| *bonnet);
    assert!(least.is_some_and(|(_, bonnet)| bonnet > 3000), "{least:?}");
}

/// A wall between the camera and the car leaves a quarter of what is behind it, and one beside them
/// nothing.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_wall_in_the_way_is_see_through() {
    let middle = [ACROSS, DOWN].map(|tiles| (tiles * TILE / SCALE / 2) as f32);
    // Across the track 6 m behind the car, 9 m high, its front to the camera.
    let (y, height) = (middle[1] + 34.0, 0.3);
    let corner = |x: f32, height: f32| [middle[0] + x, y, height];
    let four = [
        corner(-200.0, 0.0),
        corner(200.0, 0.0),
        corner(200.0, height),
        corner(-200.0, height),
    ];
    let face = |corners: [usize; 3]| Face {
        corners: corners.map(|at| four[at]),
        colours: [[0, 200, 0]; 3],
        object: 0,
    };
    let mut view = view();
    let ground = Plain([120, 30, 30, 255], vec![1; ACROSS * DOWN]);
    let world = world(vec![face([0, 1, 2]), face([0, 2, 3])]);
    get_ready(&mut view, &world, &ground);
    let frame = drawn(&mut view, &world, &ground);
    let blue = |[r, g, b]: [u8; 3]| b > 110 && b > r && b > g;
    assert!(
        frame.iter().filter(|&&pixel| blue(pixel)).count() > 300,
        "the car shows"
    );
    let green = |[r, g, _]: [u8; 3]| g > 60 && r < g / 4;
    let row = &frame[SIZE[0] as usize * 300..][..SIZE[0] as usize];
    assert!(
        green(row[10]) && green(row[630]),
        "{:?} {:?}",
        row[10],
        row[630]
    );
}

/// So many metres ahead of the car and aside, and so high.
fn at(ahead: f32, aside: f32, up: f32) -> [f32; 3] {
    let middle = [ACROSS, DOWN].map(|tiles| (tiles * TILE / SCALE / 2) as f32);
    let down = middle[1] - ahead * 6.75 / 1.2;
    [middle[0] + aside * 6.75, down, up * 6.75 / 200.0]
}

/// Leaves that hang over a road went through a driver's eye as the car went under them, and hid more than
/// half of the picture: so near they give way, and are there again further off. A hedge, as green and as
/// near, is a wall and stays.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn leaves_over_the_road_give_way_to_the_eye() {
    use deadrally_view3d::View;
    let face = |corners| Face {
        corners,
        colours: [[0, 200, 0]; 3],
        object: 0,
    };
    // Six facets in a row, as the original's ferns have them, two metres wide.
    let leaf = |ahead: f32| -> Vec<Face> {
        let edge = |n: usize| at(ahead, n as f32 / 3.5 - 1.0, [0.6, 2.4][n % 2]);
        let facets = (0..6).map(|n| face([edge(n), edge(n + 1), edge(n + 2)]));
        facets.collect()
    };
    let hedge = |ahead: f32| -> Vec<Face> {
        let side = |k: usize, up: f32| {
            let (on, aside) = [(0.0, -1.0), (0.0, 1.0), (1.0, 1.0), (1.0, -1.0)][k % 4];
            at(ahead + on, aside, up)
        };
        let sides = (0..4).flat_map(|k| {
            let [low, next] = [k, k + 1].map(|k| [side(k, 0.0), side(k, 2.4)]);
            [[low[0], next[0], next[1]], [low[0], next[1], low[1]]]
        });
        let top = [0, 1, 2, 3].map(|k| side(k, 2.4));
        let top = [[top[0], top[1], top[2]], [top[0], top[2], top[3]]];
        sides.chain(top).map(face).collect()
    };
    let ground = Plain([120, 30, 30, 255], vec![1; ACROSS * DOWN]);
    let green = |faces: Vec<Face>| {
        let (world, mut view) = (world(faces), view());
        get_ready(&mut view, &world, &ground);
        let frame = drawn_as(&mut view, &world, &ground, View::Bonnet);
        let green = frame.iter().filter(|[r, g, b]| g > r && g > b);
        green.count() as f32 / frame.len() as f32
    };
    let (near, far) = (green(leaf(1.2)), green(leaf(9.0)));
    let stands = green(hedge(1.2));
    assert!(near < 0.02, "{near}");
    assert!(far > 0.01, "{far}");
    assert!(stands > 0.3, "{stands}");
}

/// The colour of what lies below the ground.
const BELOW: Rgba = [220, 0, 220, 255];

/// How much of a frame has it, in whatever light.
fn below(frame: &[[u8; 3]]) -> f32 {
    let of_it = frame.iter().filter(|[r, g, b]| r / 2 > *g && b / 2 > *g);
    of_it.count() as f32 / frame.len() as f32
}

/// A pit from 6 to 18 m ahead of the car with a river at its bottom and so many of its four walls.
fn pit(sides: usize) -> Vec<Face> {
    let corner = |k: usize, by: f32, up: f32| {
        let (ahead, aside) = [(-by, -by), (-by, by), (by, by), (by, -by)][k % 4];
        at(12.0 + ahead, aside, up)
    };
    let face = |corners, [r, g, b, _]: Rgba| Face {
        corners,
        colours: [[r, g, b]; 3],
        object: 0,
    };
    let (rim, foot) = (|k| corner(k, 6.0, 0.0), |k| corner(k, 3.0, -4.0));
    let river = [[foot(0), foot(1), foot(2)], [foot(0), foot(2), foot(3)]];
    // The one on its far side is the last.
    let walls = [0, 1, 3, 2].into_iter().take(sides).flat_map(|k| {
        let [a, b] = [k, k + 1];
        [[rim(a), foot(a), foot(b)], [rim(a), foot(b), rim(b)]]
    });
    let walls = walls.map(|corners| face(corners, [60, 40, 30, 255]));
    let river = river.map(|corners| face(corners, BELOW));
    river.into_iter().chain(walls).collect()
}

/// A canyon beside the road, a river at its bottom, was a dark spot on the ground, which lay over it: the
/// ground is open there, and only there. One that is open at its far end, as where it goes on past the
/// track's side, does not show the sky in the ground.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn the_ground_is_open_over_a_pit() {
    use deadrally_view3d::View;
    let ground = Plain([30, 120, 30, 255], vec![1; ACROSS * DOWN]);
    let seen = |faces: Vec<Face>| {
        let (world, mut view) = (world(faces), view());
        get_ready(&mut view, &world, &ground);
        drawn_as(&mut view, &world, &ground, View::High)
    };
    let (flat, closed, open) = (seen(Vec::new()), seen(pit(4)), seen(pit(3)));
    let count = |frame: &[[u8; 3]], of: fn([u8; 3]) -> bool| {
        frame.iter().filter(|&&pixel| of(pixel)).count() as f32 / frame.len() as f32
    };
    let grass = |[r, g, b]: [u8; 3]| g > r && g > b;
    // How much of a picture is lighter than the ground is there, but for the river.
    let light = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
    let lighter = |frame: &[[u8; 3]]| {
        let both = frame.iter().zip(&flat);
        let both = both
            .filter(|&(&pixel, &flat)| below(&[pixel]) == 0.0 && light(pixel) > light(flat) + 40);
        both.count() as f32 / frame.len() as f32
    };
    assert!(below(&flat) < 0.001);
    for frame in [&closed, &open] {
        let (river, grass) = (below(frame), count(frame, grass));
        assert!(river > 0.004, "{river} of it is the river");
        assert!(grass > 0.8, "{grass} of it is still ground");
        assert!(lighter(frame) < 0.002, "{} is the sky", lighter(frame));
    }
}

/// The works' pits have a grating over them, a hand's breadth over the ground. From Tilted's far eye the
/// ground's opening was drawn nearer than that, and they had none.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_grating_lies_over_a_pit_from_near_and_far() {
    use deadrally_view3d::View;
    let mut world = world(pit(4));
    let [rim, foot] = [(6.0, -6.0), (18.0, 6.0)].map(|(ahead, aside)| at(ahead, aside, 0.0));
    let (low, high) = (
        [0, 1].map(|k| rim[k].min(foot[k])),
        [0, 1].map(|k| rim[k].max(foot[k])),
    );
    let track = Arc::get_mut(&mut world.track).expect("nobody else has it");
    track.signs = vec![Sign {
        corner: [low[0], low[1], 0.004],
        size: [high[0] - low[0], high[1] - low[1]],
        object: 0,
        picture: Arc::new(Picture {
            width: 2,
            height: 2,
            pixels: vec![[200, 20, 20, 255]; 4],
        }),
    }];
    let mut view = view();
    let ground = Plain([30, 120, 30, 255], vec![1; ACROSS * DOWN]);
    get_ready(&mut view, &world, &ground);
    for from in [View::High, View::Tilted] {
        // The flight there.
        (0..90).for_each(|_| drop(drawn_as(&mut view, &world, &ground, from)));
        let frame = drawn_as(&mut view, &world, &ground, from);
        let red = frame.iter().filter(|[r, g, b]| *r > 60 && g < r && b < r);
        assert!(red.count() > frame.len() / 50, "{from:?}: no grating");
    }
}

/// A mine laid at a pit's very edge stood over the hole with nothing under it: where the race has painted
/// one into the ground, or its crater, there is ground. Here each tile has one, on a quarter of it.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn there_is_ground_under_a_mine_at_a_pit_s_edge() {
    let river = |crater: Option<Rgba>| {
        let (world, mut view) = (world(pit(4)), view());
        let ground = Dots::new(None, crater);
        get_ready(&mut view, &world, &ground);
        below(&drawn(&mut view, &world, &ground))
    };
    let (open, mined) = (river(None), river(Some([8, 24, 4, 255])));
    let part = mined / open;
    assert!((0.5..0.85).contains(&part), "{mined} of {open}");
}

/// A road four tiles wide down the track's middle, and nothing but black beside it. Or whole ground.
struct Bridge(bool, Vec<u32>);

impl Tiles for Bridge {
    fn revisions(&self) -> (usize, &[u32]) {
        (ACROSS, &self.1)
    }

    fn tile(&self, which: usize) -> Vec<Rgba> {
        let is_road = self.0 || (ACROSS / 2 - 2..ACROSS / 2 + 2).contains(&(which % ACROSS));
        let colour = if is_road { ROAD } else { [16, 0, 0, 255] };
        vec![colour; TILE * TILE]
    }

    fn clean(&self, _: usize) -> Option<Vec<Rgba>> {
        None
    }

    fn pictured(&self, _: usize) -> Option<Vec<Rgba>> {
        None
    }
}

/// The Arena's road lies over a field of embers, and beside it there was black ground. They show there, as
/// from above; and not through the road, nor where there is ground.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn embers_glow_beside_a_road_that_lies_over_them() {
    let seen = |whole: bool, embers: bool| {
        // What they lie on does not reach the ground anywhere, so that is not open.
        let corners = [
            at(50.0, 0.0, -4.7),
            at(51.0, 0.0, -4.7),
            at(50.0, 1.0, -4.7),
        ];
        let floor = Face {
            corners,
            colours: [[30, 10, 0]; 3],
            object: 0,
        };
        let mut world = world(vec![floor]);
        let track = Arc::get_mut(&mut world.track).expect("nobody else has it");
        track.signs = vec![Sign {
            corner: [0.0, 0.0, -4.6 * 6.75 / 200.0],
            size: [ACROSS, DOWN].map(|tiles| (tiles * TILE / SCALE) as f32),
            object: 0,
            picture: Arc::new(Picture {
                width: 1,
                height: 1,
                pixels: vec![BELOW],
            }),
        }];
        world.signs = embers;
        let (ground, mut view) = (Bridge(whole, vec![1; ACROSS * DOWN]), view());
        get_ready(&mut view, &world, &ground);
        drawn(&mut view, &world, &ground)
    };
    // In the lower half: far off, black ground is as brown in the haze.
    let road = |frame: &[[u8; 3]]| {
        let near = frame[frame.len() / 2..].iter();
        near.filter(|[r, g, b]| *r > 60 && r > g && g > b).count() as f32
    };
    let (without, with) = (seen(false, false), seen(false, true));
    assert!(below(&without) < 0.001, "{}", below(&without));
    assert!(below(&with) > 0.2, "{}", below(&with));
    let kept = road(&with) / road(&without);
    assert!((0.97..1.03).contains(&kept), "{kept} of the road");
    let whole = below(&seen(true, true));
    assert!(whole < 0.001, "{whole} of it on whole ground");
}

/// Who looks over the bonnet of their own wreck sees the race go on: its flames stood all round the eye, and
/// the picture was white and flickered. From behind it they are to be seen.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_wreck_s_flames_do_not_fill_the_view_from_it() {
    use deadrally_view3d::View;
    let mut view = view();
    let ground = Plain([60, 50, 40, 255], vec![1; ACROSS * DOWN]);
    let mut world = world(Vec::new());
    // The flames have their shades from the race's palette.
    Arc::get_mut(&mut world.track).expect("its own").palette = [[250, 190, 60]; 256];
    get_ready(&mut view, &world, &ground);
    let mut burns = |from: View| -> Vec<f32> {
        let frames = (0..160).map(|_| {
            world.ticks += 16.0 / 14.0;
            (world.cars[0].wrecked, world.cars[0].wrecked_at) = (true, Some(0));
            world.cars[0].lit = false;
            let frame = drawn_as(&mut view, &world, &ground, from);
            let fiery = |[r, g, b]: &&[u8; 3]| *r > 200 && *g > 90 && *b < *r;
            frame.iter().filter(fiery).count() as f32 / frame.len() as f32
        });
        frames.skip(60).collect()
    };
    let most = |parts: &[f32]| parts.iter().copied().fold(0.0, f32::max);
    let (within, behind) = (burns(View::Bonnet), burns(View::Chase));
    println!(
        "fire on {} of the picture, from behind {}",
        most(&within),
        most(&behind)
    );
    assert!(most(&within) < 0.15, "{within:?}");
    assert!(behind.iter().all(|&part| part > 0.005), "{behind:?}");
}

/// As a lap begins the ghost is where the player's car is, which lies over it as from above: whose car it is
/// was told by a mixture of both colours, from behind it and from its seat.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_ghost_in_the_car_s_place_takes_nothing_of_its_paint() {
    let mut world = world(Vec::new());
    let mut view = view();
    let ground = Plain(ROAD, vec![1; ACROSS * DOWN]);
    get_ready(&mut view, &world, &ground);
    let car = world.cars[0];
    let ghost = |aside: f64, turned: f64| Ghost {
        kind: car.kind,
        at: [car.at[0] + aside, car.at[1] - aside],
        angle: (car.angle + turned).rem_euclid(360.0),
        shows: 1.0,
        paint: [230, 30, 20],
    };
    for from in [
        deadrally_view3d::View::Chase,
        deadrally_view3d::View::Bonnet,
    ] {
        let mut seen = |ghost: Option<Ghost>| {
            world.ghost = ghost;
            drawn_as(&mut view, &world, &ground, from)
        };
        // Until the camera has got there.
        let alone = (0..90).map(|_| seen(None)).last().expect("frames");
        // A drive is kept to a sixteenth of a pixel and a 1024th of a turn, the nearest.
        let [off, turned] = [1.0 / 32.0, 180.0 / 1024.0];
        for (off, turned) in [(0.0, 0.0), (off, turned), (-off, -turned)] {
            assert!(seen(Some(ghost(off, turned))) == alone, "{from:?}, {off}");
        }
        assert!(
            seen(Some(ghost(25.0, 0.0))) != alone,
            "{from:?}: none at all"
        );
    }
}

/// Who has the signs off (F4) has none, and who has the shadows off (F5) a car as light in one as beside
/// it.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn signs_and_shadows_go_when_they_are_off() {
    let mut world = world(Vec::new());
    let [x, y] = world.cars[0].at.map(|at| at as f32);
    let track = Arc::get_mut(&mut world.track).expect("nobody else has it");
    track.shadows = vec![[
        [x - 200.0, y - 200.0],
        [x + 200.0, y - 200.0],
        [x, y + 200.0],
    ]];
    track.signs = vec![Sign {
        corner: [x - 80.0, y - 60.0, 0.0],
        size: [40.0, 40.0],
        object: 0,
        picture: Arc::new(Picture {
            width: 2,
            height: 2,
            pixels: vec![[0, 255, 0, 255]; 4],
        }),
    }];
    let mut view = view();
    let ground = Plain([120, 30, 30, 255], vec![1; ACROSS * DOWN]);
    get_ready(&mut view, &world, &ground);
    let mut seen = |shadows: bool, signs: bool| {
        (world.shadows, world.signs) = (shadows, signs);
        let frame = drawn(&mut view, &world, &ground);
        let green = frame.iter().filter(|&&pixel| is_green(pixel));
        let car = frame.iter().filter(|[r, _, b]| b > r);
        let light = car.map(|&[_, _, b]| usize::from(b)).sum::<usize>();
        (green.count(), light)
    };
    let (sign, dark) = seen(true, true);
    let (none, light) = seen(false, false);
    assert!(sign > 300 && none == 0, "{sign} {none}");
    assert!(light > dark * 21 / 20, "{light} {dark}");
}

/// A house ahead of the car, some 12 m wide and 9 m high, from and to so many of the original's pixels up
/// the track.
fn house([far, near]: [f32; 2]) -> Vec<Face> {
    let middle = [ACROSS, DOWN].map(|tiles| (tiles * TILE / SCALE / 2) as f32);
    let corner = |k: usize, height: f32| {
        let (x, y) = [(-40.0, far), (40.0, far), (40.0, near), (-40.0, near)][k % 4];
        [middle[0] + x, middle[1] - y, height]
    };
    let face = |corners| Face {
        corners,
        colours: [[90, 80, 70]; 3],
        object: 0,
    };
    let wall = |k: usize| {
        let (foot, top) = (
            [k + 1, k].map(|k| corner(k, 0.0)),
            [k, k + 1].map(|k| corner(k, 0.3)),
        );
        [
            face([foot[0], foot[1], top[0]]),
            face([foot[0], top[0], top[1]]),
        ]
    };
    (0..4).flat_map(wall).collect()
}

/// Another car near by is seen through the house that hides it, as it is from above; and the house stands
/// there whole without one.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn another_car_is_seen_through_a_house() {
    let mut world = world(house([115.0, 90.0]));
    let mut other = world.cars[0];
    other.at[1] -= 130.0;
    other.paint = [230, 30, 20];
    world.cars.push(other);
    let mut view = view();
    let ground = Plain([60, 50, 40, 255], vec![1; ACROSS * DOWN]);
    get_ready(&mut view, &world, &ground);
    let mut reds = |shows: bool| {
        world.cars[1].shows = shows;
        let frame = drawn(&mut view, &world, &ground);
        let red = |pixel: &&[u8; 3]| pixel[0] > 90 && pixel[0] / 2 > pixel[1].max(pixel[2]);
        frame.iter().filter(red).count()
    };
    let (there, away) = (reds(true), reds(false));
    assert!(there > away + 80, "{there} {away}");
}

/// A house has windows, by night lit ones, and without the pictures (F4) bare walls.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn windows_go_with_the_pictures() {
    let mut world = world(house([160.0, 100.0]));
    world.weather.sky = Sky::Night;
    let mut view = view();
    let ground = Plain([60, 50, 40, 255], vec![1; ACROSS * DOWN]);
    get_ready(&mut view, &world, &ground);
    let mut with = |signs: bool| {
        world.signs = signs;
        drawn(&mut view, &world, &ground)
    };
    let (windows, bare) = (with(true), with(false));
    assert!(bare == with(false), "nothing else changes");
    let brighter = |(a, b): &(&[u8; 3], &[u8; 3])| a[0] > b[0].saturating_add(20);
    let count = windows.iter().zip(&bare).filter(brighter).count();
    assert!(count > 100, "{count}");
}

/// A street lamp: a thin post, and a flat white head that an arm holds out to the left, over the way of the
/// camera `along` metres up the track's picture from the middle and `aside` to the right of it.
fn street_lamp([aside, along]: [f32; 2]) -> Vec<Face> {
    let middle = [ACROSS, DOWN].map(|tiles| (tiles * TILE / SCALE / 2) as f32);
    let place = |[x, y, up]: [f32; 3]| {
        [
            middle[0] + (aside + x) * 6.75,
            middle[1] - (along + y) * 6.75 / 1.2,
            up * 6.75 / 200.0,
        ]
    };
    let quad = |[a, b, c, d]: [[f32; 3]; 4], colour: u8| {
        [[a, b, c], [a, c, d]].map(|corners| Face {
            corners: corners.map(place),
            colours: [[colour; 3]; 3],
            object: 0,
        })
    };
    let post = [
        [3.0, 0.0, 0.0],
        [3.2, 0.0, 0.0],
        [3.2, 0.0, 3.6],
        [3.0, 0.0, 3.6],
    ];
    let head = [
        [-0.2, -0.3, 3.4],
        [1.0, -0.3, 3.4],
        [1.0, 0.3, 3.4],
        [-0.2, 0.3, 3.4],
    ];
    [quad(post, 40), quad(head, 250)].concat()
}

/// By night the camera goes by under a lamp, or beside it: its glow lay over all of the picture as the eye
/// came into it, and was gone at once when the lamp was behind.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_lamp_goes_by_without_a_flash() {
    let mut view = view();
    let ground = Plain([60, 50, 40, 255], vec![1; ACROSS * DOWN]);
    for aside in [0.0, 1.2, 2.5, -2.5, 4.0] {
        let mut world = world(street_lamp([aside, 12.0]));
        get_ready(&mut view, &world, &ground);
        let start = world.cars[0].at[1];
        for sky in [Sky::Night, Sky::Storm] {
            world.weather.sky = sky;
            let lights = (0..130).map(|frame| {
                // 15 metres a second.
                world.ticks += 16.0 / 14.0;
                world.cars[0].at[1] = start - f64::from(frame) * 0.016 * 15.0 * 6.75 / 1.2;
                world.cars[0].speed = 1.3;
                let from = deadrally_view3d::View::Chase;
                let frame = drawn_as(&mut view, &world, &ground, from);
                let light = frame.iter().flatten().map(|&part| u32::from(part));
                light.sum::<u32>() as f32 / (frame.len() * 3) as f32
            });
            // While the camera flies to its place more changes.
            let lights: Vec<f32> = lights.skip(45).collect();
            let steps = lights.windows(2).map(|two| (two[1] - two[0]).abs());
            let most = steps.fold(0.0, f32::max);
            println!("{aside} metres aside, {sky:?}: {most} of 255 from one frame to the next");
            assert!(most < 12.0, "{lights:?}");
        }
    }
}

/// A program that pretends to be a chip is far too slow for a race, so the game must not take it for
/// one.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_software_adapter_is_no_chip() {
    let any = view();
    let is_software = any.name().contains("llvmpipe");
    match View3d::new(Adapters::Chips, None) {
        Ok(chip) => assert!(!is_software, "{}", chip.name()),
        Err(error) => assert!(is_software && matches!(error, Error::NoChip(_)), "{error}"),
    }
}
