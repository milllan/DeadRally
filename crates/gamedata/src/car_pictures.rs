//! The player's own pictures of the cars for HD races: PNG files in a folder, each in the place
//! of one of the original's sheets. DeadRally ships none.
//!
//! A file holds palette indices, not colours: the race moves the car's colour entries to each
//! driver's own and fades and lights the picture through tables of indices. So only 8-bit
//! indexed files are taken, and their raw pixels, never what their own palette makes of them.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, ErrorKind};
use std::ops::RangeInclusive;
use std::path::Path;

use png::{BitDepth, ColorType, Decoder, DecodingError};

/// The sheets a file can stand for, by the original's names; `-S` with spikes.
pub const SHEETS: [&str; 13] = [
    "KUPLA", "KUPLA-S", "PICKUP", "PICKUP-S", "SEDAN", "SEDAN-S", "CAMARO", "CAMARO-S", "PORCHE",
    "PORCHE-S", "LOTUS", "LOTUS-S", "SPECIAL",
];
/// A picture's side, and a sheet's pictures: one every 3.75 degrees, in rows of 16.
pub const SIDE: usize = 160;
pub const FRAMES: usize = 96;
const ACROSS: usize = 16;
/// A sheet's columns and rows.
pub const WIDTH: usize = SIDE * ACROSS;
pub const HEIGHT: usize = SIDE * FRAMES / ACROSS;
/// The palette index that is not a colour of the car but its shadow, through which the ground
/// shows. A car cannot want it as a colour, which differs from track to track. A sheet without
/// it shows as it is, a shadow drawn in black staying black.
pub const SHADOW: u8 = 255;
/// The index of the tail lamps, dark until the car brakes. A sheet without it has no brake
/// lights.
pub const LAMP: u8 = 254;
/// The car's colour, dark to light as at 15 to 24, where the mark goes that tells the player's
/// car from the others: white on it, and the car's own colour on every other. A sheet without
/// them has no mark.
pub const MARK: RangeInclusive<u8> = 244..=253;

/// The sheets the player has pictures for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CarPictures {
    /// Each sheet's pictures one after another, as the original's are.
    sheets: BTreeMap<&'static str, Vec<u8>>,
}

impl CarPictures {
    /// The sheets in `dir`, `KUPLA.png` for `KUPLA`, and a warning for each file that cannot be
    /// used. A missing file, or a missing folder, is no fault: that sheet stays the original's.
    #[must_use]
    pub fn load(dir: &Path) -> (CarPictures, Vec<String>) {
        let mut pictures = CarPictures::default();
        let mut warnings = Vec::new();
        for name in SHEETS {
            let path = dir.join(format!("{name}.png"));
            match read(&path) {
                Ok(Some(sheet)) => pictures.insert(name, &sheet),
                Ok(None) => {}
                Err(fault) => warnings.push(format!(
                    "{} {fault}. The original's pictures are used for it.",
                    path.display()
                )),
            }
        }
        (pictures, warnings)
    }

    /// Takes `sheet`, [`WIDTH`] x [`HEIGHT`] palette indices row after row, for `name`.
    ///
    /// # Panics
    ///
    /// If `sheet` has another size.
    pub fn insert(&mut self, name: &'static str, sheet: &[u8]) {
        assert_eq!(sheet.len(), WIDTH * HEIGHT, "{name}");
        let mut frames = Vec::with_capacity(sheet.len());
        for row in sheet.chunks(WIDTH * SIDE) {
            for left in (0..WIDTH).step_by(SIDE) {
                for line in row.chunks(WIDTH) {
                    frames.extend_from_slice(&line[left..left + SIDE]);
                }
            }
        }
        self.sheets.insert(name, frames);
    }

    /// The [`FRAMES`] pictures of sheet `name` one after another, if the player has them.
    #[must_use]
    pub fn frames(&self, name: &str) -> Option<&[u8]> {
        self.sheets.get(name).map(Vec::as_slice)
    }
}

/// The palette indices in the PNG file at `path`; `None` when there is no such file. The error
/// says what is wrong with the file, to follow its name.
fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("cannot be read: {error}")),
    };
    let broken = |error: DecodingError| format!("is damaged or not a PNG file: {error}");
    // Left to itself the decoder gives the pixels as they are stored.
    let mut decoder = Decoder::new(BufReader::new(file));
    // The header alone says whether the file can be used, before room is made for its pixels.
    let header = decoder.read_header_info().map_err(broken)?;
    let (colours, depth) = (header.color_type, header.bit_depth);
    if (colours, depth) != (ColorType::Indexed, BitDepth::Eight) {
        let kind = match colours {
            ColorType::Indexed => "indexed",
            ColorType::Grayscale | ColorType::GrayscaleAlpha => "greyscale",
            ColorType::Rgb | ColorType::Rgba => "RGB",
        };
        return Err(format!(
            "is {}-bit {kind}, and must be 8-bit indexed",
            depth as u8
        ));
    }
    if (header.width as usize, header.height as usize) != (WIDTH, HEIGHT) {
        return Err(format!(
            "is {}x{} pixels, and must be {WIDTH}x{HEIGHT}",
            header.width, header.height
        ));
    }
    let mut pixels = vec![0; WIDTH * HEIGHT];
    let mut reader = decoder.read_info().map_err(broken)?;
    reader.next_frame(&mut pixels).map_err(broken)?;
    Ok(Some(pixels))
}
