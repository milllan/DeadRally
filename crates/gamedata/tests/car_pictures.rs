//! The player's own car pictures: which files are taken and what is said about the others. The
//! files are made here.

use std::fs;
use std::path::Path;

use deadrally_gamedata::car_pictures::{
    CarPictures, FRAMES, HEIGHT, MENU_HEIGHT, MENU_PICTURE, MENU_SHEETS, MENU_WIDTH, SHEETS, SIDE,
    WIDTH,
};
use png::{BitDepth, ColorType, Encoder};

/// A sheet whose every picture differs, with all 256 indices in it.
fn sheet() -> Vec<u8> {
    let at = |x: usize, y: usize| (y / SIDE * 16 + x / SIDE + x % SIDE + y % SIDE * 3) as u8;
    (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| at(x, y)))
        .collect()
}

/// A PNG of `pixels` as they are stored; its palette, if it has one, all one colour.
fn png(size: (usize, usize), colours: ColorType, depth: BitDepth, pixels: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, size.0 as u32, size.1 as u32);
    encoder.set_color(colours);
    encoder.set_depth(depth);
    if colours == ColorType::Indexed {
        encoder.set_palette(vec![9; 3 << depth as u8]);
    }
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
    writer.finish().unwrap();
    bytes
}

fn indexed(size: (usize, usize), pixels: &[u8]) -> Vec<u8> {
    png(size, ColorType::Indexed, BitDepth::Eight, pixels)
}

/// Loads a folder whose `PICKUP-S.png` is `bytes` beside a good `SEDAN.png`, checks that the bad
/// file spoils nothing else, and gives the one warning.
fn refused(bytes: &[u8]) -> String {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("SEDAN.png"),
        indexed((WIDTH, HEIGHT), &sheet()),
    )
    .unwrap();
    fs::write(dir.path().join("PICKUP-S.png"), bytes).unwrap();
    let (pictures, warnings) = CarPictures::load(dir.path());
    assert!(pictures.frames("SEDAN").is_some());
    assert_eq!(pictures.frames("PICKUP-S"), None);
    let [warning] = warnings.as_slice() else {
        panic!("one warning for one file: {warnings:?}");
    };
    // The player must learn which of 13 files it is about.
    let path = dir.path().join("PICKUP-S.png");
    assert!(
        warning.starts_with(&path.display().to_string()),
        "{warning}"
    );
    warning.clone()
}

/// The race turns indices through its tables: the pixels must come as stored, although every
/// colour in this file's palette is the same, and picture after picture in the original's order.
#[test]
fn a_good_file_gives_its_indices_picture_after_picture() {
    let dir = tempfile::tempdir().unwrap();
    let sheet = sheet();
    for name in SHEETS {
        let path = dir.path().join(format!("{name}.png"));
        fs::write(path, indexed((WIDTH, HEIGHT), &sheet)).unwrap();
    }
    let (pictures, warnings) = CarPictures::load(dir.path());
    assert_eq!(warnings, Vec::<String>::new());
    for name in SHEETS {
        let frames = pictures.frames(name).unwrap();
        assert_eq!(frames.len(), FRAMES * SIDE * SIDE);
        for (frame, x, y) in [
            (0, 0, 0),
            (1, 5, 0),
            (15, 159, 159),
            (16, 0, 7),
            (95, 80, 33),
        ] {
            let in_sheet = (frame / 16 * SIDE + y) * WIDTH + frame % 16 * SIDE + x;
            let in_frames = (frame * SIDE + y) * SIDE + x;
            assert_eq!(frames[in_frames], sheet[in_sheet], "{name} {frame}");
        }
    }
}

/// The menus show picture after picture as the car turns, then the one that stands: 65 of the 72
/// there is room for. They are the menus' alone, and a wrong one is told of like any other.
#[test]
fn a_menu_file_gives_the_turn_and_the_standing_car() {
    let dir = tempfile::tempdir().unwrap();
    let (width, height) = MENU_PICTURE;
    let number = |at: usize| (at / MENU_WIDTH / height * 8 + at % MENU_WIDTH / width) as u8;
    let sheet: Vec<u8> = (0..MENU_WIDTH * MENU_HEIGHT).map(number).collect();
    let good = indexed((MENU_WIDTH, MENU_HEIGHT), &sheet);
    fs::write(dir.path().join(format!("{}.png", MENU_SHEETS[4])), good).unwrap();
    let race = indexed((WIDTH, HEIGHT), &vec![1; WIDTH * HEIGHT]);
    fs::write(dir.path().join(format!("{}.png", MENU_SHEETS[1])), race).unwrap();
    let (mut pictures, warnings) = CarPictures::load(dir.path());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("PICKUP-MENU.png is 2560x960"));
    assert!(warnings[0].contains("must be 1536x1152"));
    // A race shows the car from the side, also once the menus have theirs.
    assert_eq!(pictures.from_the_side(4), Some(&*vec![15; width * height]));
    assert_eq!(pictures.from_the_side(1), None);
    let cars = pictures.take_menu_cars();
    assert_eq!(cars.keys().collect::<Vec<_>>(), [&4]);
    let mut frames = cars[&4].chunks(width * height);
    assert!((0..=64).all(|step| frames.next().unwrap().iter().all(|&pixel| pixel == step)));
    assert_eq!(frames.next(), None);
    assert!(
        pictures.take_menu_cars().is_empty(),
        "nothing is kept twice"
    );
}

/// Most players have no such folder, and one with a single car in it is as good: neither is worth
/// a word.
#[test]
fn missing_files_are_no_fault() {
    let dir = tempfile::tempdir().unwrap();
    let missing = CarPictures::load(&dir.path().join("hd"));
    assert_eq!(missing, (CarPictures::default(), vec![]));
    let one = dir.path().join("LOTUS.png");
    fs::write(one, indexed((WIDTH, HEIGHT), &sheet())).unwrap();
    let (pictures, warnings) = CarPictures::load(dir.path());
    assert!(warnings.is_empty() && pictures.frames("LOTUS").is_some());
    assert_eq!(pictures.frames("LOTUS-S"), None);
}

#[test]
fn a_file_of_another_size_is_refused() {
    // The original's own size, which a player may well have exported.
    let warning = refused(&indexed((640, 240), &[1; 640 * 240]));
    assert!(warning.contains("640x240"), "{warning}");
    assert!(warning.contains("2560x960"), "{warning}");
}

/// A header can claim any size: 2147483647 pixels each way must be refused, not made room for.
#[test]
fn a_file_that_claims_a_huge_size_is_refused_from_its_header() {
    let mut bytes = indexed((1, 1), &[1]);
    // IHDR's width and height, and its checksum.
    bytes[16..24].copy_from_slice(&[0x7F, 0xFF, 0xFF, 0xFF, 0x7F, 0xFF, 0xFF, 0xFF]);
    let sum = crc32(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&sum.to_be_bytes());
    let warning = refused(&bytes);
    assert!(warning.contains("2147483647x2147483647"), "{warning}");
}

/// Colours cannot be turned back into the game's indices, and an editor that finds few of them
/// saves 4 bits a pixel without asking.
#[test]
fn a_file_that_is_not_8_bit_indexed_is_refused() {
    let size = (WIDTH, HEIGHT);
    let pixels = vec![1; WIDTH * HEIGHT * 3];
    for (colours, depth, len, said) in [
        (ColorType::Rgb, BitDepth::Eight, 3 * WIDTH, "8-bit RGB"),
        (
            ColorType::Grayscale,
            BitDepth::Eight,
            WIDTH,
            "8-bit greyscale",
        ),
        (
            ColorType::Indexed,
            BitDepth::Four,
            WIDTH / 2,
            "4-bit indexed",
        ),
    ] {
        let warning = refused(&png(size, colours, depth, &pixels[..len * HEIGHT]));
        assert!(warning.contains(said), "{warning}");
        assert!(warning.contains("must be 8-bit indexed"), "{warning}");
    }
}

/// Half a file, a file with a byte turned and one that is no PNG at all: the car must not show
/// with half its pictures empty.
#[test]
fn a_damaged_file_is_refused() {
    let good = indexed((WIDTH, HEIGHT), &sheet());
    let mut turned = good.clone();
    turned[good.len() / 2] ^= 0x55;
    for bytes in [&good[..good.len() / 2], &turned, b"not a picture", b""] {
        let warning = refused(bytes);
        assert!(warning.contains("damaged or not a PNG"), "{warning}");
    }
}

/// A folder in a file's place is told like any file that cannot be read.
#[test]
fn an_unreadable_file_is_told() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("KUPLA.png")).unwrap();
    let (pictures, warnings) = CarPictures::load(dir.path());
    assert_eq!(pictures, CarPictures::default());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains(&Path::new("KUPLA.png").display().to_string()));
}

/// PNG's checksum.
fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |sum, &byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| {
            (sum >> 1) ^ if sum & 1 == 1 { 0xEDB8_8320 } else { 0 }
        })
    })
}
