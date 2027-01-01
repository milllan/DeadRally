//! What a car or another thing looks like: the player's own model, a `.glb` file in the folder of their own car
//! pictures, or without one a simple body made here. A model is in metres, looks along x with y up,
//! and stands on the ground under its middle. Its one material's colour picture says in its fourth part how much
//! of each place is the driver's paint. Its wheels are nodes of their own, called `wheel_fl` and so
//! on, each round its own middle; one without any has none that turn.

use std::path::{Path, PathBuf};

use deadrally_core::world::{Picture, Rgba};
use gltf::Gltf;
use png::{Decoder, Transformations};

use crate::chip::LARGEST;
use crate::maths::Vec3;
use crate::together::together;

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
    /// How rough each place is and how much of a metal, in its second and third parts.
    pub finish: Picture,
    /// How much of it is a tail lamp, a head lamp, and something that glows by itself.
    pub glow: Picture,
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
    /// Where they are from: the player's car has its pictures in full once it is known which that is.
    pub dir: Option<PathBuf>,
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
        let names = FILES.map(str::to_owned).into_iter();
        let names = names.chain(FILES.map(|name| format!("{name}-wreck")));
        let names = names.chain(FILES.map(|name| format!("{name}-spikes")));
        let names = names.chain([0, 1, 2].map(|kind| format!("person-{kind}")));
        let names = names.chain(PICKUPS.map(str::to_owned));
        let names: Vec<String> = names.chain(["mine".to_owned()]).collect();
        let load = |name: &String| {
            let path = dir.join(format!("{name}.glb"));
            // None is no fault.
            let file = std::fs::read(&path).ok()?;
            let read = read(&file, false);
            Some(read.map_err(|fault| {
                let instead = "The 3D view shows something simple for it.";
                format!("{} {fault}. {instead}", path.display())
            }))
        };
        let mut warnings = Vec::new();
        let files = together(&names, load).into_iter();
        let models: Vec<Option<Model>> = files
            .map(|file| file?.map_err(|warning| warnings.push(warning)).ok())
            .collect();
        let mut models = models.into_iter();
        let mut next = || models.next().flatten();
        let models = Models {
            dir: Some(dir.to_owned()),
            cars: FILES.map(|_| next()),
            wrecks: FILES.map(|_| next()),
            spikes: FILES.map(|_| next()),
            people: [0, 1, 2].map(|_| next()),
            pickups: PICKUPS.map(|_| next()),
            mine: next(),
        };
        (models, warnings)
    }
}

/// A car's model with its pictures in full, from the folder `dir`, if it is there and can be read.
pub fn in_full(dir: &Path, kind: usize) -> Option<Model> {
    let file = std::fs::read(dir.join(format!("{}.glb", FILES.get(kind)?))).ok()?;
    read(&file, true).ok()
}

/// The model in a `.glb` file, or what is wrong with that. The parser falls over some broken ones, which
/// is no more than that one file's fault.
fn read(file: &[u8], in_full: bool) -> Result<Model, String> {
    let parsed = std::panic::catch_unwind(|| parsed(file, in_full));
    parsed.unwrap_or_else(|_| Err("is broken".to_owned()))
}

/// The same of one that is not too broken for the parser. A car's pictures are half as large as in the
/// file unless they are wanted `in_full`: that is as much as is seen of the others, and takes some 23
/// MB on the chip instead of 90.
fn parsed(file: &[u8], in_full: bool) -> Result<Model, String> {
    let gltf = Gltf::from_slice(file).map_err(|error| format!("is no glTF file: {error}"))?;
    let data = gltf.blob.as_deref().ok_or("has no data of its own")?;
    let is_car = gltf.materials().any(|own| own.name() == Some("car"));
    let picture = |texture: gltf::Texture| {
        let gltf::image::Source::View { view, .. } = texture.source().source() else {
            return Err("has a picture outside the file".to_owned());
        };
        let bytes = data.get(view.offset()..view.offset() + view.length());
        let whole = decoded(bytes.ok_or("ends early")?)?;
        Ok(if is_car && !in_full {
            halved(whole)
        } else {
            whole
        })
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
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                return Err("has lines, strips or fans, and only triangles can be drawn".to_owned());
            }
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
                // The last number there is, which no corner has, for one past all numbers.
                Some(order) => part
                    .order
                    .extend(order.into_u32().map(|at| first.saturating_add(at))),
                None => part.order.extend(first..count),
            }
            if !part.order.len().is_multiple_of(3) {
                return Err("has corners that are no triangle".to_owned());
            }
            if part.order.iter().any(|&at| at >= count) {
                return Err("names a corner that is not there".to_owned());
            }
            if pictures.is_none() {
                let material = primitive.material();
                let (colour, finish) = looks(&material, &picture)?;
                let glow = match material.emissive_texture() {
                    Some(glow) => picture(glow.texture())?,
                    None => red_glass(&colour),
                };
                is_plain = material.name() == Some("small");
                pictures = Some((colour, finish, glow));
            }
        }
        if name.starts_with("wheel_") {
            let high = part.corners.chunks(FLOATS).map(|corner| corner[1].abs());
            part.wheel = Some(Wheel {
                front: name.starts_with("wheel_f"),
                radius: high.fold(0.1, f32::max),
            });
        }
        // The chip cannot draw nothing.
        if !part.order.is_empty() {
            parts.push(part);
        }
    }
    let (colour, finish, glow) = pictures.ok_or("has nothing in it")?;
    let mut others = gltf.materials();
    let worn = others.find(|material| material.name() == Some("damage"));
    let worn = worn.map(|worn| looks(&worn, &picture)).transpose()?;
    Ok(Model {
        parts,
        colour,
        finish,
        glow,
        is_plain,
        worn: worn.map(|(colour, finish)| Worn { colour, finish }),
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

/// The lamps of a car whose file does not say where they are: its red glass, behind.
fn red_glass(colour: &Picture) -> Picture {
    let lamp = |&[r, g, b, paint]: &Rgba| {
        let red = r > 135 && g < r / 2 && b < r / 2 && paint < 128;
        [if red { 255 } else { 0 }, 0, 0, 255]
    };
    Picture {
        pixels: colour.pixels.iter().map(lamp).collect(),
        ..*colour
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
    if reader.info().width.max(reader.info().height) > LARGEST {
        return Err(format!(
            "has a picture of more than {LARGEST} pixels a side"
        ));
    }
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

    /// A file with one triangle of these corners, and a picture so wide.
    fn triangle(order: [u32; 3], wide: u32) -> Vec<u8> {
        mesh(order, wide, "")
    }

    /// The same, with `more` said of its mesh.
    fn mesh(order: [u32; 3], wide: u32, more: &str) -> Vec<u8> {
        let mut data: Vec<u8> = Vec::new();
        for number in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            data.extend(number.to_le_bytes());
        }
        data.extend(order.iter().flat_map(|at| at.to_le_bytes()));
        let picture = data.len();
        let mut encoder = png::Encoder::new(&mut data, wide, 1);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().expect("a picture");
        let pixels = vec![200; wide as usize * 4];
        writer.write_image_data(&pixels).expect("its pixels");
        writer.finish().expect("its end");
        let long = data.len() - picture;
        data.resize(data.len().next_multiple_of(4), 0);
        let mut text = format!(
            r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],
            "bufferViews":[{{"buffer":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":12}},
            {{"buffer":0,"byteOffset":{picture},"byteLength":{long}}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}},
            {{"bufferView":1,"componentType":5125,"count":3,"type":"SCALAR"}},
            {{"bufferView":0,"componentType":5126,"count":3,"type":"VEC2"}}],
            "images":[{{"bufferView":2,"mimeType":"image/png"}}],"textures":[{{"source":0}}],
            "materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":0,"TEXCOORD_0":2}},"indices":1,"material":0{more}}}]}}],
            "nodes":[{{"mesh":0,"name":"body"}}]}}"#,
            data.len()
        );
        while text.len() % 4 != 0 {
            text.push(' ');
        }
        let whole = (28 + text.len() + data.len()) as u32;
        let mut file = b"glTF".to_vec();
        for number in [2, whole, text.len() as u32] {
            file.extend(number.to_le_bytes());
        }
        file.extend(b"JSON");
        file.extend(text.as_bytes());
        file.extend((data.len() as u32).to_le_bytes());
        file.extend(b"BIN\0");
        file.extend(data);
        file
    }

    /// What cannot be drawn is that one file's fault and never ends the view.
    #[test]
    fn a_file_that_is_wrong_inside_is_a_warning_too() {
        let whole = triangle([0, 1, 2], 4);
        assert_eq!(read(&whole, false).expect("a model").parts.len(), 1);
        let fault = |file: &[u8]| read(file, false).expect_err("no model");
        assert!(fault(&triangle([0, 1, u32::MAX], 4)).contains("corner"));
        assert!(fault(&triangle([0, 1, 2], LARGEST + 1)).contains("pixels a side"));
        // A strip's or a fan's corners are not three to a triangle.
        for more in [r#","mode":5"#, r#","mode":6"#] {
            assert!(fault(&mesh([0, 1, 2], 4, more)).contains("triangles"));
        }
        let order = br#""count":3,"type":"SCALAR""#;
        let at = whole.windows(order.len()).position(|part| part == order);
        let mut left_over = whole.clone();
        left_over[at.expect("its order") + 8] = b'2';
        assert!(fault(&left_over).contains("no triangle"));
        // Any digit another one: no matter what the parser makes of it.
        let digits = (0..whole.len()).filter(|&at| whole[at].is_ascii_digit());
        for at in digits {
            for &digit in b"09" {
                let mut broken = whole.clone();
                broken[at] = digit;
                let _ = read(&broken, false);
            }
        }
    }

    /// Whatever lies in the folder is told and never ends the game.
    #[test]
    fn a_broken_file_is_a_warning() {
        let broken = [&b""[..], b"glTF", b"glTF\x02\0\0\0\x0c\0\0\0", &[0xFF; 300]];
        for file in broken {
            assert!(read(file, false).is_err());
        }
        let (models, warnings) = Models::load(Path::new("there/is/none"));
        assert!(models.cars.iter().all(Option::is_none) && warnings.is_empty());
    }
}
