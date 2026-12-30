//! The player's own pictures of the cars for HD races and the menus before and after them: PNG
//! files in a folder, each in the place of one of the original's sheets. DeadRally ships none.
//!
//! A file holds palette indices, not colours: the race moves the car's colour entries to each
//! driver's own and fades and lights the picture through tables of indices, and the menus colour
//! their cars by the palette too. So only 8-bit indexed files are taken, and their raw pixels,
//! never what their own palette makes of them.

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

/// The files for the menus, by the game's numbers of the cars. The Adversary's is in no menu.
pub const MENU_SHEETS: [&str; 6] = [
    "KUPLA-MENU",
    "PICKUP-MENU",
    "SEDAN-MENU",
    "CAMARO-MENU",
    "PORCHE-MENU",
    "LOTUS-MENU",
];
/// A menu picture's width and height, twice those of the original's.
pub const MENU_PICTURE: (usize, usize) = (192, 128);
/// The pictures in rows of 8 from the top left: the car in the steps of a turn, as the
/// original's, then the car standing. What is after that is not looked at.
pub const MENU_STEPS: usize = 64;
/// The step in which a car faces right, its nose a little nearer: the one that is most like the
/// original's pictures of the cars on the status bar.
const FROM_THE_SIDE: usize = 15;
/// A menu sheet's columns and rows.
pub const MENU_WIDTH: usize = MENU_PICTURE.0 * 8;
pub const MENU_HEIGHT: usize = MENU_PICTURE.1 * 9;

/// The menus' pictures of the cars the player has some for, by the car's number:
/// [`MENU_STEPS`] and one, one after another.
pub type MenuCars = BTreeMap<usize, Vec<u8>>;

/// The sheets the player has pictures for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CarPictures {
    /// Each sheet's pictures one after another, as the original's are.
    sheets: BTreeMap<&'static str, Vec<u8>>,
    menu_cars: MenuCars,
    /// Each car's picture from the side, which the races show too.
    from_the_side: MenuCars,
}

impl CarPictures {
    /// The sheets in `dir`, `KUPLA.png` for `KUPLA`, and a warning for each file that cannot be
    /// used. A missing file, or a missing folder, is no fault: that sheet stays the original's.
    #[must_use]
    pub fn load(dir: &Path) -> (CarPictures, Vec<String>) {
        let mut pictures = CarPictures::default();
        let mut warnings = Vec::new();
        let mut sheet = |name: &str, size| {
            let path = dir.join(format!("{name}.png"));
            read(&path, size).unwrap_or_else(|fault| {
                warnings.push(format!(
                    "{} {fault}. The original's pictures are used for it.",
                    path.display()
                ));
                None
            })
        };
        for name in SHEETS {
            if let Some(sheet) = sheet(name, (WIDTH, HEIGHT)) {
                pictures.insert(name, &sheet);
            }
        }
        for (car, name) in MENU_SHEETS.into_iter().enumerate() {
            if let Some(sheet) = sheet(name, (MENU_WIDTH, MENU_HEIGHT)) {
                pictures.insert_menu(car, &sheet);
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
        self.sheets
            .insert(name, one_after_another(sheet, WIDTH, (SIDE, SIDE)));
    }

    /// Takes `sheet`, [`MENU_WIDTH`] x [`MENU_HEIGHT`] palette indices, for `car` in the menus.
    ///
    /// # Panics
    ///
    /// If `sheet` has another size.
    pub fn insert_menu(&mut self, car: usize, sheet: &[u8]) {
        assert_eq!(sheet.len(), MENU_WIDTH * MENU_HEIGHT, "car {car}");
        let mut frames = one_after_another(sheet, MENU_WIDTH, MENU_PICTURE);
        frames.truncate((MENU_STEPS + 1) * MENU_PICTURE.0 * MENU_PICTURE.1);
        let size = MENU_PICTURE.0 * MENU_PICTURE.1;
        let side = frames[FROM_THE_SIDE * size..][..size].to_vec();
        self.from_the_side.insert(car, side);
        self.menu_cars.insert(car, frames);
    }

    /// `car` from its right side and a little from the front, [`MENU_PICTURE`] large, if the player
    /// has it.
    #[must_use]
    pub fn from_the_side(&self, car: usize) -> Option<&[u8]> {
        self.from_the_side.get(&car).map(Vec::as_slice)
    }

    /// The menus' pictures, which need no keeping here once the menus have made them theirs.
    pub fn take_menu_cars(&mut self) -> MenuCars {
        std::mem::take(&mut self.menu_cars)
    }

    /// The [`FRAMES`] pictures of sheet `name` one after another, if the player has them.
    #[must_use]
    pub fn frames(&self, name: &str) -> Option<&[u8]> {
        self.sheets.get(name).map(Vec::as_slice)
    }
}

/// The pictures of `size` in the rows of a `sheet` that is `across` wide, one after another.
fn one_after_another(sheet: &[u8], across: usize, size: (usize, usize)) -> Vec<u8> {
    let mut frames = Vec::with_capacity(sheet.len());
    for row in sheet.chunks(across * size.1) {
        for left in (0..across).step_by(size.0) {
            for line in row.chunks(across) {
                frames.extend_from_slice(&line[left..left + size.0]);
            }
        }
    }
    frames
}

/// The palette indices in the PNG file at `path`, which must be `width` x `height`; `None` when
/// there is no such file. The error says what is wrong with the file, to follow its name.
fn read(path: &Path, (width, height): (usize, usize)) -> Result<Option<Vec<u8>>, String> {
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
    if (header.width as usize, header.height as usize) != (width, height) {
        return Err(format!(
            "is {}x{} pixels, and must be {width}x{height}",
            header.width, header.height
        ));
    }
    let mut pixels = vec![0; width * height];
    let mut reader = decoder.read_info().map_err(broken)?;
    reader.next_frame(&mut pixels).map_err(broken)?;
    Ok(Some(pixels))
}
