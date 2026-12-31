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

#[cfg(test)]
mod tests {
    use super::*;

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
