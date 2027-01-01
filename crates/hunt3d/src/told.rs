//! What the tool says: what is odd, with pictures of the first of each kind, and how often all came about.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use deadrally_headless::monkey::Tally;

use crate::watch::USUAL;

/// Where what is odd is told, and how often.
pub struct Told {
    pub name: String,
    out: PathBuf,
    pictures: u32,
    counts: BTreeMap<String, u32>,
    pub tally: Tally,
    /// The screen's columns and rows.
    pub size: [u32; 2],
    /// The frame before the one that shows, which is kept beside it where the two are an odd pair.
    pub last: Vec<u8>,
}

impl Told {
    pub fn new(name: String, out: &Path, pictures: u32) -> Told {
        Told {
            name,
            out: out.to_owned(),
            pictures,
            counts: BTreeMap::new(),
            tally: Tally::new(),
            size: USUAL,
            last: Vec::new(),
        }
    }

    pub fn count(&mut self, what: &str) {
        *self.tally.entry(what.to_owned()).or_default() += 1;
    }

    /// The most of something, in hundredths.
    pub fn most(&mut self, what: &str, value: f32) {
        let most = self
            .tally
            .entry(format!("longest: {what}, in hundredths"))
            .or_default();
        *most = (*most).max((value * 100.0).clamp(0.0, 1e9) as u64);
    }

    /// Something odd in the frame of this `tick`, `screen` what shows. Whether that is kept as a picture.
    pub fn odd(&mut self, kind: &str, (tick, told): (u32, &str), screen: Option<&[u8]>) -> bool {
        self.count(&format!("odd: {kind}"));
        let count = self.counts.entry(kind.to_owned()).or_default();
        *count += 1;
        println!("ODD {} tick {tick}: {kind}: {told}", self.name);
        let Some(screen) = screen.filter(|_| *count <= self.pictures) else {
            return false;
        };
        let name = format!("{}-{tick}", kind.replace(' ', "-"));
        self.picture(&name, (screen, self.size));
        if self.last.len() == screen.len() {
            self.picture(&format!("{name}-before"), (&self.last, self.size));
        }
        true
    }

    /// Keeps a picture of so many columns and rows, which a saved one has more of than the screen.
    pub fn picture(&self, name: &str, (rgba, size): (&[u8], [u32; 2])) {
        let path = self.out.join(format!("{}-{name}.png", self.name));
        if let Err(error) = save(&path, rgba, size) {
            eprintln!("warning: {}: {error}", path.display());
        }
    }
}

pub fn save(path: &Path, rgba: &[u8], size: [u32; 2]) -> Result<(), Box<dyn std::error::Error>> {
    let mut encoder = png::Encoder::new(std::fs::File::create(path)?, size[0], size[1]);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::Fast);
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, _]| [r, g, b])
        .collect();
    encoder.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture saved of a frame of 1200 rows is larger than the screen, and the one to look at where it
    /// is odd.
    #[test]
    fn a_picture_keeps_its_own_size() {
        let out = std::env::temp_dir().join(format!("hunt3d-told-{}", std::process::id()));
        std::fs::create_dir(&out).unwrap();
        let told = Told::new("a-drive".to_owned(), &out, 1);
        let size = [USUAL[0] + 64, USUAL[1] + 40];
        told.picture("saved", (&vec![7; (size[0] * size[1] * 4) as usize], size));
        let file = std::fs::File::open(out.join("a-drive-saved.png")).unwrap();
        let reader = png::Decoder::new(std::io::BufReader::new(file)).read_info();
        let kept = reader.map(|png| [png.info().width, png.info().height]);
        std::fs::remove_dir_all(&out).unwrap();
        assert_eq!(kept.unwrap(), size);
    }
}
