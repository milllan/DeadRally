//! What a car or another thing looks like: the player's own model, a `.glb` file in the folder of their own car
//! pictures, or without one a simple body made here. A model is in metres, looks along x with y up,
//! and stands on the ground under its middle. Its one material's colour picture says in its fourth part how much
//! of each place is the driver's paint. Its wheels are nodes of their own, called `wheel_fl` and so
//! on, each round its own middle; one without any has none that turn.

use std::path::Path;

use deadrally_core::world::Picture;
use gltf::Gltf;
use png::{Decoder, Transformations};

use crate::maths::Vec3;

/// The files, by the game's numbers of the cars.
pub const FILES: [&str; 7] = [
    "KUPLA", "PICKUP", "SEDAN", "CAMARO", "PORCHE", "LOTUS", "SPECIAL",
];
/// The numbers of a corner: its place, the way it faces, and where on the pictures it is.
pub const FLOATS: usize = 8;

/// A model, before it is on the chip.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub parts: Vec<Part>,
    pub colour: Picture,
    /// How much of a lamp each place is, how rough, and how much of a metal, in its first three parts.
    pub finish: Picture,
    pub worn: Option<Worn>,
    /// Whether its picture is one of single colours side by side, which must not run into each other.
    pub is_plain: bool,
}

/// The same pictures of a car at its worst. The first part of their finish says from which step of its
/// damage on a place looks so: above two thirds from the first, above one from the second, and else
/// from the third.
#[derive(Clone, Debug, PartialEq)]
pub struct Worn {
    pub colour: Picture,
    pub finish: Picture,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub corners: Vec<f32>,
    /// Three for each triangle.
    pub order: Vec<u32>,
    /// Where it is on the car.
    pub at: Vec3,
    pub wheel: Option<Wheel>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// Whether it steers.
    pub front: bool,
    pub radius: f32,
}

/// The players' own models, those there are.
#[derive(Clone, Debug, Default)]
pub struct Models {
    /// By the cars' numbers: whole, burnt out, and the spikes on their fronts.
    pub cars: [Option<Model>; FILES.len()],
    pub wrecks: [Option<Model>; FILES.len()],
    pub spikes: [Option<Model>; FILES.len()],
    pub people: [Option<Model>; 3],
    /// By [`deadrally_core::world::Pickup::kind`], less 1.
    pub pickups: [Option<Model>; PICKUPS.len()],
    pub mine: Option<Model>,
}

const PICKUPS: [&str; 8] = [
    "pickup-1-ammo",
    "pickup-2-turbo",
    "pickup-3-money",
    "pickup-4-mushroom",
    "pickup-5-repair",
    "pickup-6-pills",
    "pickup-7-money-big",
    "pickup-8-repair-big",
];

impl Models {
    /// Those in `dir`, and a warning for each file that cannot be used.
    pub fn load(dir: &Path) -> (Models, Vec<String>) {
        let mut warnings = Vec::new();
        let mut load = |name: String| {
            let path = dir.join(format!("{name}.glb"));
            // None is no fault.
            let file = std::fs::read(&path).ok()?;
            let read = read(&file);
            let warning = |fault| {
                let instead = "The 3D view shows something simple for it.";
                warnings.push(format!("{} {fault}. {instead}", path.display()));
            };
            read.map_err(warning).ok()
        };
        let models = Models {
            cars: FILES.map(|name| load(name.to_owned())),
            wrecks: FILES.map(|name| load(format!("{name}-wreck"))),
            spikes: FILES.map(|name| load(format!("{name}-spikes"))),
            people: [0, 1, 2].map(|kind| load(format!("person-{kind}"))),
            pickups: PICKUPS.map(|name| load(name.to_owned())),
            mine: load("mine".to_owned()),
        };
        (models, warnings)
    }
}

/// The model in a `.glb` file, or what is wrong with that.
fn read(file: &[u8]) -> Result<Model, String> {
    let gltf = Gltf::from_slice(file).map_err(|error| format!("is no glTF file: {error}"))?;
    let data = gltf.blob.as_deref().ok_or("has no data of its own")?;
    let picture = |texture: gltf::Texture| {
        let gltf::image::Source::View { view, .. } = texture.source().source() else {
            return Err("has a picture outside the file".to_owned());
        };
        let bytes = data.get(view.offset()..view.offset() + view.length());
        decoded(bytes.ok_or("ends early")?)
    };
    let mut parts = Vec::new();
    let mut pictures = None;
    let mut is_plain = false;
    for node in gltf.nodes() {
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let name = node.name().unwrap_or("");
        let mut part = Part {
            name: name.to_owned(),
            corners: Vec::new(),
            order: Vec::new(),
            at: Vec3(node.transform().decomposed().0),
            wheel: None,
        };
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|buffer| (buffer.index() == 0).then_some(data));
            let first = (part.corners.len() / FLOATS) as u32;
            let places = reader.read_positions().ok_or("has a part without places")?;
            let ways = reader.read_normals().ok_or("has a part without normals")?;
            let on = reader
                .read_tex_coords(0)
                .ok_or("has a part without places on its picture")?;
            for ((place, way), on) in places.zip(ways).zip(on.into_f32()) {
                part.corners.extend(place);
                part.corners.extend(way);
                part.corners.extend(on);
            }
            let count = (part.corners.len() / FLOATS) as u32;
            match reader.read_indices() {
                Some(order) => part.order.extend(order.into_u32().map(|at| first + at)),
                None => part.order.extend(first..count),
            }
            if part.order.iter().any(|&at| at >= count) {
                return Err("names a corner that is not there".to_owned());
            }
            if pictures.is_none() {
                let material = primitive.material();
                let (colour, mut finish) = looks(&material, &picture)?;
                let glow = material.emissive_texture();
                let glow = glow.map(|glow| picture(glow.texture())).transpose()?;
                let is_car = material.name() == Some("car");
                light_up(&mut finish, (&colour, glow.as_ref()), is_car);
                is_plain = material.name() == Some("small");
                // Of a car the half is as much as is seen, at some 23 MB on the chip.
                pictures = Some(if is_car {
                    (halved(colour), halved(finish))
                } else {
                    (colour, finish)
                });
            }
        }
        if name.starts_with("wheel_") {
            let high = part.corners.chunks(FLOATS).map(|corner| corner[1].abs());
            part.wheel = Some(Wheel {
                front: name.starts_with("wheel_f"),
                radius: high.fold(0.1, f32::max),
            });
        }
        parts.push(part);
    }
    let (colour, finish) = pictures.ok_or("has nothing in it")?;
    let mut others = gltf.materials();
    let worn = others.find(|material| material.name() == Some("damage"));
    let worn = worn.map(|worn| looks(&worn, &picture)).transpose()?;
    Ok(Model {
        parts,
        colour,
        finish,
        is_plain,
        worn: worn.map(|(colour, finish)| Worn {
            colour: halved(colour),
            finish: halved(finish),
        }),
    })
}

/// A material's colours and its finish.
fn looks(
    material: &gltf::Material,
    picture: &impl Fn(gltf::Texture) -> Result<Picture, String>,
) -> Result<(Picture, Picture), String> {
    let looks = material.pbr_metallic_roughness();
    let colour = looks.base_color_texture();
    let colour = colour.ok_or("has no picture of its colours")?;
    let finish = match looks.metallic_roughness_texture() {
        Some(finish) => picture(finish.texture())?,
        None => plain([0, 90, 0, 255]),
    };
    Ok((picture(colour.texture())?, finish))
}

/// Puts what of it is a lamp into the finish: what its picture of that says, a car's tail lamps in the
/// first part, or without one a car's red glass.
fn light_up(finish: &mut Picture, (colour, glow): (&Picture, Option<&Picture>), is_car: bool) {
    let (width, height) = (finish.width, finish.height);
    let at = |of: &Picture, at: usize| {
        let (x, y) = (at % width, at / width);
        of.pixels[y * of.height / height * of.width + x * of.width / width]
    };
    for (which, pixel) in finish.pixels.iter_mut().enumerate() {
        pixel[0] = match glow {
            Some(glow) if is_car => at(glow, which)[0],
            Some(glow) => at(glow, which)[..3].iter().copied().max().unwrap_or(0),
            None => {
                let [r, g, b, paint] = at(colour, which);
                let red = is_car && r > 135 && g < r / 2 && b < r / 2 && paint < 128;
                if red { 255 } else { 0 }
            }
        };
    }
}

fn halved(picture: Picture) -> Picture {
    let (width, height) = (picture.width / 2, picture.height / 2);
    if width == 0 || height == 0 {
        return picture;
    }
    let pixel = |at: usize| {
        let (x, y) = (at % width * 2, at / width * 2);
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
        let four =
            four.map(|(across, down)| picture.pixels[(y + down) * picture.width + x + across]);
        std::array::from_fn(|k| {
            (four.iter().map(|pixel| u32::from(pixel[k])).sum::<u32>() / 4) as u8
        })
    };
    Picture {
        width,
        height,
        pixels: (0..width * height).map(pixel).collect(),
    }
}

fn plain(pixel: [u8; 4]) -> Picture {
    Picture {
        width: 1,
        height: 1,
        pixels: vec![pixel],
    }
}

fn decoded(file: &[u8]) -> Result<Picture, String> {
    let bad = |error: png::DecodingError| format!("has a picture that cannot be read: {error}");
    let mut decoder = Decoder::new(std::io::Cursor::new(file));
    decoder.set_transformations(Transformations::ALPHA | Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(bad)?;
    let size = reader
        .output_buffer_size()
        .ok_or("has too large a picture")?;
    let mut bytes = vec![0; size];
    let info = reader.next_frame(&mut bytes).map_err(bad)?;
    let bytes = &bytes[..info.buffer_size()];
    let pixels = match info.color_type {
        png::ColorType::Rgba => bytes.as_chunks::<4>().0.to_vec(),
        png::ColorType::GrayscaleAlpha => {
            let two = bytes.as_chunks::<2>().0.iter();
            two.map(|&[grey, there]| [grey, grey, grey, there])
                .collect()
        }
        other => return Err(format!("has a picture of a kind it cannot have: {other:?}")),
    };
    Ok(Picture {
        width: info.width as usize,
        height: info.height as usize,
        pixels,
    })
}

/// The body of a mine, a flat drum with a lamp on it, for who has no model of it.
pub fn simple_mine() -> Model {
    let ring = |radius: f32, y: f32, step: usize| {
        let turn = (step % 8) as f32 / 8.0 * std::f32::consts::TAU;
        Vec3::new(radius * turn.cos(), y, -radius * turn.sin())
    };
    let drum = |name: &str, rings: &[(f32, f32)], colour: f32| {
        let mut part = Part {
            name: name.to_owned(),
            corners: Vec::new(),
            order: Vec::new(),
            at: Vec3::default(),
            wheel: None,
        };
        for two in rings.windows(2) {
            let ([low, high], ring) = ([two[0], two[1]], &ring);
            for step in 0..8 {
                let foot = |step| ring(low.0, low.1, step);
                let top = |step| ring(high.0, high.1, step);
                let corners = [foot(step), foot(step + 1), top(step + 1), top(step)];
                side(&mut part, &corners, colour);
            }
        }
        let (radius, y) = rings[rings.len() - 1];
        let lid: Vec<Vec3> = (0..8).map(|step| ring(radius, y, step)).collect();
        side(&mut part, &lid, colour);
        part
    };
    Model {
        parts: vec![
            drum("body", &[(0.55, 0.0), (0.5, 0.14), (0.26, 0.26)], 0.25),
            drum("lamp", &[(0.15, 0.24), (0.11, 0.38)], 0.75),
        ],
        colour: Picture {
            width: 2,
            height: 1,
            pixels: vec![[74, 68, 60, 0], [190, 40, 14, 0]],
        },
        finish: Picture {
            width: 2,
            height: 1,
            pixels: vec![[0, 110, 90, 255], [255, 60, 0, 255]],
        },
        worn: None,
        is_plain: true,
    }
}

/// A car of a few boxes, for who has no model of it.
pub fn simple() -> Model {
    // Its picture is of four colours: the paint, the glass, the rubber and the tail lamps.
    const PAINT: f32 = 0.125;
    const GLASS: f32 = 0.375;
    const RUBBER: f32 = 0.625;
    const LAMP: f32 = 0.875;
    let mut body = Part {
        name: "body".to_owned(),
        corners: Vec::new(),
        order: Vec::new(),
        at: Vec3::default(),
        wheel: None,
    };
    // From, to, how much shorter and narrower its top is, and its colour.
    let boxes = [
        ([-2.1, 0.3, -0.85], [2.1, 0.8, 0.85], [0.12, 0.08], PAINT),
        ([-1.35, 0.8, -0.72], [0.75, 1.25, 0.72], [0.5, 0.14], GLASS),
        ([-0.86, 1.25, -0.6], [0.26, 1.29, 0.6], [0.0, 0.0], PAINT),
        ([-2.13, 0.55, -0.75], [-2.0, 0.68, -0.35], [0.0, 0.0], LAMP),
        ([-2.13, 0.55, 0.35], [-2.0, 0.68, 0.75], [0.0, 0.0], LAMP),
    ];
    for (from, to, narrow, colour) in boxes {
        block(&mut body, from, to, narrow, colour);
    }
    let mut parts = vec![body];
    for (x, front) in [(1.3, true), (-1.25, false)] {
        for z in [-0.8, 0.8] {
            parts.push(wheel(Vec3::new(x, 0.34, z), front, RUBBER));
        }
    }
    Model {
        parts,
        colour: Picture {
            width: 4,
            height: 1,
            pixels: vec![
                [0, 0, 0, 255],
                [22, 26, 34, 0],
                [18, 18, 18, 0],
                [150, 10, 8, 0],
            ],
        },
        finish: Picture {
            width: 4,
            height: 1,
            pixels: vec![
                [0, 60, 0, 255],
                [0, 40, 0, 255],
                [0, 220, 0, 255],
                [255, 60, 0, 255],
            ],
        },
        worn: None,
        is_plain: true,
    }
}

/// A flat side with these corners, in a row round it, added to `part`.
fn side(part: &mut Part, corners: &[Vec3], colour: f32) {
    let way = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .unit();
    let first = (part.corners.len() / FLOATS) as u32;
    for corner in corners {
        part.corners.extend(corner.0);
        part.corners.extend(way.0);
        part.corners.extend([colour, 0.5]);
    }
    for at in 2..corners.len() as u32 {
        part.order.extend([first, first + at - 1, first + at]);
    }
}

fn block(part: &mut Part, from: [f32; 3], to: [f32; 3], narrow: [f32; 2], colour: f32) {
    let foot = |x: f32, z: f32| Vec3::new(x, from[1], z);
    let top = |x: f32, z: f32| {
        let by = |at: f32, low: f32, by: f32| at + if at == low { by } else { -by };
        Vec3::new(by(x, from[0], narrow[0]), to[1], by(z, from[2], narrow[1]))
    };
    // Round it as seen from above, against the clock.
    let round = [
        [from[0], to[2]],
        [to[0], to[2]],
        [to[0], from[2]],
        [from[0], from[2]],
    ];
    side(part, &round.map(|[x, z]| top(x, z)), colour);
    for at in 0..4 {
        let [a, b] = [round[at], round[(at + 1) % 4]];
        let corners = [
            foot(a[0], a[1]),
            foot(b[0], b[1]),
            top(b[0], b[1]),
            top(a[0], a[1]),
        ];
        side(part, &corners, colour);
    }
}

fn wheel(at: Vec3, front: bool, colour: f32) -> Part {
    const CORNERS: usize = 14;
    const HALF: f32 = 0.12;
    let radius = at.0[1];
    let mut part = Part {
        name: "wheel".to_owned(),
        corners: Vec::new(),
        order: Vec::new(),
        at,
        wheel: Some(Wheel { front, radius }),
    };
    let rim = |step: usize, z: f32| {
        let turn = step as f32 / CORNERS as f32 * std::f32::consts::TAU;
        Vec3::new(radius * turn.cos(), radius * turn.sin(), z)
    };
    let near: Vec<Vec3> = (0..CORNERS).map(|step| rim(step, HALF)).collect();
    let far: Vec<Vec3> = (0..CORNERS).rev().map(|step| rim(step, -HALF)).collect();
    side(&mut part, &near, colour);
    side(&mut part, &far, colour);
    for step in 0..CORNERS {
        let corners = [
            rim(step, HALF),
            rim(step, -HALF),
            rim(step + 1, -HALF),
            rim(step + 1, HALF),
        ];
        side(&mut part, &corners, colour);
    }
    part
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A side whose front looks inwards would be lit as if the sun stood under the road.
    #[test]
    fn the_simple_car_s_sides_look_outwards() {
        for part in simple().parts {
            let place = |at: u32| {
                let corner = &part.corners[at as usize * FLOATS..][..FLOATS];
                let of = |from: usize| Vec3::new(corner[from], corner[from + 1], corner[from + 2]);
                (of(0), of(3))
            };
            let middle = if part.wheel.is_some() {
                Vec3::default()
            } else {
                // Of the body's boxes the lamps are not round it.
                continue;
            };
            for triangle in part.order.chunks(3) {
                let (at, way) = place(triangle[0]);
                assert!(way.dot(at - middle) > 0.0);
            }
        }
        let body = &simple().parts[0];
        let ways: Vec<[f32; 3]> = body
            .corners
            .chunks(FLOATS)
            .take(20)
            .map(|c| [c[3], c[4], c[5]])
            .collect();
        assert!(ways[0][1] > 0.99, "the first box's top looks up");
        assert!(ways[4][2] > 0.9 && ways[8][0] > 0.9 && ways[12][2] < -0.9 && ways[16][0] < -0.9);
    }

    /// Whatever lies in the folder is told and never ends the game.
    #[test]
    fn a_broken_file_is_a_warning() {
        let broken = [&b""[..], b"glTF", b"glTF\x02\0\0\0\x0c\0\0\0", &[0xFF; 300]];
        for file in broken {
            assert!(read(file).is_err());
        }
        let (models, warnings) = Models::load(Path::new("there/is/none"));
        assert!(models.cars.iter().all(Option::is_none) && warnings.is_empty());
    }
}
