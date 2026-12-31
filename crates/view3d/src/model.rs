//! What a car looks like: the player's own model, a `.glb` file in the folder of their own car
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

/// A car's model, before it is on the chip.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub parts: Vec<Part>,
    pub colour: Picture,
    /// How rough each place is and how much of a metal, in the second and the third part.
    pub finish: Picture,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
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
pub struct Models(pub [Option<Model>; FILES.len()]);

impl Models {
    /// Those in `dir`, and a warning for each file that cannot be used.
    pub fn load(dir: &Path) -> (Models, Vec<String>) {
        let mut models = Models::default();
        let mut warnings = Vec::new();
        for (name, model) in FILES.into_iter().zip(&mut models.0) {
            let path = dir.join(format!("{name}.glb"));
            let Ok(file) = std::fs::read(&path) else {
                // None, which is no fault.
                continue;
            };
            match read(&file) {
                Ok(read) => *model = Some(read),
                Err(fault) => warnings.push(format!(
                    "{} {fault}. The 3D view shows a simple car for it.",
                    path.display()
                )),
            }
        }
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
    for node in gltf.nodes() {
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let name = node.name().unwrap_or("");
        let mut part = Part {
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
                let looks = primitive.material().pbr_metallic_roughness();
                let colour = looks
                    .base_color_texture()
                    .ok_or("has no picture of its colours")?;
                let finish = looks.metallic_roughness_texture();
                pictures = Some((
                    picture(colour.texture())?,
                    match finish {
                        Some(finish) => picture(finish.texture())?,
                        None => plain([0, 90, 0, 255]),
                    },
                ));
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
    Ok(Model {
        parts,
        colour,
        finish,
    })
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

/// A car of a few boxes, for who has no model of it.
pub fn simple() -> Model {
    // Its picture is of four colours: the paint, the glass, the rubber and the tail lamps.
    const PAINT: f32 = 0.125;
    const GLASS: f32 = 0.375;
    const RUBBER: f32 = 0.625;
    const LAMP: f32 = 0.875;
    let mut body = Part {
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
                [0, 60, 0, 255],
            ],
        },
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
        assert!(models.0.iter().all(Option::is_none) && warnings.is_empty());
    }
}
