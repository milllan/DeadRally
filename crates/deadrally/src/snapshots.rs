//! The key that saves a picture of the game: what is on the screen, without the notes laid over
//! it, as a PNG in the folder DeadRally of the player's pictures, named by the date and the time.
//! It is written on a thread of its own, so that no race waits for the disk.

use std::fs::{self, File};
use std::io::{BufWriter, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use directories::UserDirs;
use png::{BitDepth, ColorType, Encoder};
use sdl3::keyboard::Scancode;

/// The rows of every saved picture, those of the sharp menus. A race's rows are higher than its
/// columns are wide, so that its 800 show on as many as well.
const ROWS: usize = 960;

/// What is on the screen: pixels in red, green, blue and alpha, `size` of them, shown in the shape
/// `aspect`, and `smoothed` where they are larger than the screen's or as they are.
#[derive(Clone, Debug)]
pub struct Shown {
    pub rgba: Vec<u8>,
    pub size: (u32, u32),
    pub aspect: (u32, u32),
    pub smoothed: bool,
}

/// Insert, and for keyboards without it the key left of 1. The game knows neither, so that no
/// control can be on them.
pub fn is_key(key: Scancode) -> bool {
    matches!(key, Scancode::Insert | Scancode::Grave)
}

pub struct Snapshots {
    folder: Option<PathBuf>,
    /// How each picture has gone, from the threads that write them.
    written: (Sender<bool>, Receiver<bool>),
    writing: Vec<JoinHandle<()>>,
}

impl Snapshots {
    /// Into the folder DeadRally of the system's pictures folder.
    pub fn new() -> Snapshots {
        let folder = UserDirs::new().map(|dirs| {
            // A Linux without the file that names it has it here too.
            let usual = || dirs.home_dir().join("Pictures");
            dirs.picture_dir().map_or_else(usual, Path::to_path_buf)
        });
        Snapshots::into(folder.map(|folder| folder.join("DeadRally")))
    }

    fn into(folder: Option<PathBuf>) -> Snapshots {
        Snapshots {
            folder,
            written: channel(),
            writing: Vec::new(),
        }
    }

    /// Saves `shown`, in its own time.
    pub fn take(&mut self, shown: Shown) {
        let now = jiff::Timestamp::now();
        let (folder, written) = (self.folder.clone(), self.written.0.clone());
        self.writing.retain(|thread| !thread.is_finished());
        self.writing.push(std::thread::spawn(move || {
            // Which files tell the time zone is looked up the first time.
            let now = now.to_zoned(jiff::tz::TimeZone::system());
            let name = now.strftime("%Y-%m-%d %H-%M-%S").to_string();
            let saved = match folder {
                Some(folder) => save(&folder, &name, &shown),
                None => Err("no pictures folder".to_owned()),
            };
            if let Err(problem) = &saved {
                eprintln!("warning: the picture is not saved: {problem}");
            }
            // Nobody listens once the game has ended.
            let _ = written.send(saved.is_ok());
        }));
    }

    /// What to say of a picture that has been written since the last call, or could not be.
    pub fn answer(&self) -> Option<&'static str> {
        let saved = self.written.1.try_recv().ok()?;
        Some(if saved {
            "PICTURE SAVED"
        } else {
            "PICTURE NOT SAVED"
        })
    }
}

/// A picture taken just before the game ends is written whole.
impl Drop for Snapshots {
    fn drop(&mut self) {
        for thread in self.writing.drain(..) {
            let _ = thread.join();
        }
    }
}

/// Writes `shown` into `folder` under `name`, with a number after it when there is one already.
fn save(folder: &Path, name: &str, shown: &Shown) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let (path, file) = (1..)
        .find_map(|number| {
            let more = match number {
                1 => String::new(),
                number => format!(" ({number})"),
            };
            let path = folder.join(format!("DeadRally {name}{more}.png"));
            match File::create_new(&path) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => None,
                file => Some((path, file)),
            }
        })
        .expect("some number is free");
    let fail = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let file = file.map_err(|error| fail(&error))?;
    let (width, rgb) = as_shown(shown);
    let mut encoder = Encoder::new(BufWriter::new(file), width as u32, ROWS as u32);
    encoder.set_color(ColorType::Rgb);
    encoder.set_depth(BitDepth::Eight);
    let written = encoder.write_header().and_then(|mut writer| {
        writer.write_image_data(&rgb)?;
        writer.finish()
    });
    written.map_err(|error| {
        // What there is of it is no picture.
        let _ = fs::remove_file(&path);
        fail(&error)
    })
}

/// `shown` in its shape and [`ROWS`] high, as the screen has it: its width, and its pixels in red,
/// green and blue.
fn as_shown(shown: &Shown) -> (usize, Vec<u8>) {
    let [columns, rows] = [shown.size.0, shown.size.1].map(|size| size as usize);
    let width = ROWS * shown.aspect.0 as usize / shown.aspect.1 as usize;
    let across = places(columns, width, shown.smoothed);
    let down = places(rows, ROWS, shown.smoothed);
    let pixels = shown.rgba.as_chunks::<4>().0;
    let mut rgb = Vec::with_capacity(width * ROWS * 3);
    for (above, below, down) in down {
        let [above, below] = [above, below].map(|row| &pixels[row * columns..][..columns]);
        for &(left, right, across) in &across {
            for k in 0..3 {
                let of = |row: &[[u8; 4]]| {
                    let [left, right] = [left, right].map(|at| u32::from(row[at][k]));
                    left * (PART - across) + right * across
                };
                let sum = of(above) * (PART - down) + of(below) * down;
                rgb.push(((sum + PART * PART / 2) / (PART * PART)) as u8);
            }
        }
    }
    (width, rgb)
}

/// A whole pixel, in the parts two are mixed by.
const PART: u32 = 256;

/// For each of `to` places along a side of `from` pixels the two pixels it lies between, and how
/// much of the second it has; of one alone unless `smoothed`.
fn places(from: usize, to: usize, smoothed: bool) -> Vec<(usize, usize, u32)> {
    let place = |at: usize| {
        if !smoothed {
            let pixel = at * from / to;
            return (pixel, pixel, 0);
        }
        // From the middle of the first pixel to that of the last, in parts.
        let part = PART as usize;
        let middle = (2 * at + 1) * from * part / (2 * to);
        let at = middle.saturating_sub(part / 2).min((from - 1) * part);
        let first = at / part;
        (first, (first + 1).min(from - 1), (at % part) as u32)
    };
    (0..to).map(place).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap;

    fn shown(size: (u32, u32), aspect: (u32, u32), smoothed: bool) -> Shown {
        let pixel = |at: u32| [(at % size.0) as u8, (at / size.0) as u8, 200, 255];
        Shown {
            rgba: (0..size.0 * size.1).flat_map(pixel).collect(),
            size,
            aspect,
            smoothed,
        }
    }

    fn read(path: &Path) -> (u32, u32, Vec<u8>) {
        let file = std::io::BufReader::new(File::open(path).unwrap());
        let mut reader = png::Decoder::new(file).read_info().unwrap();
        let mut rgb = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut rgb).unwrap();
        (info.width, info.height, rgb)
    }

    #[test]
    fn a_saved_picture_has_the_shape_it_has_on_the_screen() {
        // A race's pixels and a film's are higher than wide: saved one for one the cars would be
        // squat. The original's small picture comes as large as the others, its pixels whole.
        for (size, aspect, width) in [
            ((1280, 960), (4, 3), 1280),
            ((1280, 800), (4, 3), 1280),
            ((1696, 800), (424 * 5, 1200), 1696),
            ((1536, 960), (1536, 960), 1536),
            ((640, 480), (4, 3), 1280),
        ] {
            let (across, rgb) = as_shown(&shown(size, aspect, true));
            assert_eq!((across, rgb.len()), (width, width * 960 * 3), "{size:?}");
        }
        let menu = shown((1280, 960), (4, 3), true);
        let (_, rgb) = as_shown(&menu);
        let same = menu.rgba.chunks(4).zip(rgb.chunks(3));
        assert!(same.clone().all(|(from, to)| from[..3] == *to));
        let (_, rgb) = as_shown(&shown((320, 200), (4, 3), false));
        for (x, y) in [(0, 0), (3, 4), (4, 5), (1279, 959)] {
            let from = [(x / 4) as u8, (y * 200 / 960) as u8, 200];
            assert_eq!(rgb[(y * 1280 + x) * 3..][..3], from, "({x}, {y})");
        }
    }

    #[test]
    fn two_pictures_of_one_second_are_both_kept_and_the_note_tells_of_each() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Pictures").join("DeadRally");
        let mut snapshots = Snapshots::into(Some(folder.clone()));
        for _ in 0..3 {
            snapshots.take(shown((320, 200), (4, 3), false));
        }
        for thread in snapshots.writing.drain(..) {
            thread.join().unwrap();
        }
        for _ in 0..3 {
            assert_eq!(snapshots.answer(), Some("PICTURE SAVED"));
        }
        assert_eq!(snapshots.answer(), None);
        let files: Vec<_> = fs::read_dir(&folder).unwrap().map(Result::unwrap).collect();
        assert_eq!(files.len(), 3);
        for file in files {
            let name = file.file_name().into_string().unwrap();
            assert!(name.starts_with("DeadRally 20") && name.ends_with(".png"));
            let (width, height, rgb) = read(&file.path());
            assert_eq!((width, height), (1280, 960));
            assert_eq!(rgb[..3], [0, 0, 200]);
        }
    }

    #[test]
    fn a_picture_that_cannot_be_written_says_so() {
        // A player who believes it is there finds out when the moment has gone.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a file");
        fs::write(&file, "in the folder's place").unwrap();
        for folder in [Some(file.join("DeadRally")), None] {
            let mut snapshots = Snapshots::into(folder);
            snapshots.take(shown((320, 200), (4, 3), false));
            snapshots.writing.pop().unwrap().join().unwrap();
            assert_eq!(snapshots.answer(), Some("PICTURE NOT SAVED"));
        }
    }

    #[test]
    fn no_control_can_be_on_its_keys() {
        // A key the player drives with must go on driving.
        for key in [Scancode::Insert, Scancode::Grave] {
            assert!(is_key(key) && keymap::key(key).is_none());
        }
    }
}
