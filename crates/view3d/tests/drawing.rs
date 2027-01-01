//! What the view draws of a world made here. Needs a graphics chip or lavapipe, as `race.rs`, but no
//! game data.

use std::sync::Arc;

use deadrally_core::world::{
    Births, Car, Face, Picture, Rgba, SCALE, Sign, Sky, TILE, Tile, Track3d, View, Weather, World,
};
use deadrally_view3d::{Adapters, Error, Models, Shape, Tiles, View3d};

const SIZE: [u32; 2] = [640, 400];
/// The track's tiles across and down.
const ACROSS: usize = 40;
const DOWN: usize = 30;

/// A ground of one colour, whose tiles have these numbers.
struct Plain(Rgba, Vec<u32>);

impl Tiles for Plain {
    fn revisions(&self) -> (usize, &[u32]) {
        (ACROSS, &self.1)
    }

    fn tile(&self, _: usize) -> Vec<Rgba> {
        vec![self.0; TILE * TILE]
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
            lead: [0.0; 2],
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
            facing: 0.0,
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
    View3d::new(Adapters::Any, &Models::default()).unwrap_or_else(|error| panic!("{error}"))
}

/// The frame's pixels, red, green and blue.
fn drawn(view: &mut View3d, world: &World, ground: &Plain) -> Vec<[u8; 3]> {
    let shape = Shape {
        size: SIZE,
        left: 0.0,
        elapsed: 0.016,
        view: deadrally_view3d::View::Tilted,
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
    let mut ground = Plain([90, 60, 40, 255], vec![1; ACROSS * DOWN]);
    let mut world = world(Vec::new());
    while !view.take_ground(&world.track, &ground).expect("taken") {}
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
        while !view.take_ground(&world.track, &ground).expect("taken") {}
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
    while !view.take_ground(&world.track, &ground).expect("taken") {}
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

/// Who has the signs off (F5) has none, and who has the shadows off (F4) a car as light in one as beside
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
    while !view.take_ground(&world.track, &ground).expect("taken") {}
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

/// A program that pretends to be a chip is far too slow for a race, so the game must not take it for
/// one.
#[test]
#[ignore = "needs a graphics chip or lavapipe"]
fn a_software_adapter_is_no_chip() {
    let any = view();
    let is_software = any.name().contains("llvmpipe");
    match View3d::new(Adapters::Chips, &Models::default()) {
        Ok(chip) => assert!(!is_software, "{}", chip.name()),
        Err(error) => assert!(is_software && matches!(error, Error::NoChip(_)), "{error}"),
    }
}
