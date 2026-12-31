use std::sync::Arc;

use crate::layer::{Dark, Layer, look_up};

/// The picture the core hands to a frontend: 8-bit indexed pixels, the 6-bit VGA palette they
/// index into, and the aspect ratio the picture must be shown at.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub width: u32,
    pub height: u32,
    /// Indexed pixels, row-major and tightly packed: `pixels.len() == width * height`, but for a
    /// sharp `film`'s, which are the original's, and for those with `sides`.
    pub pixels: &'a [u8],
    /// 256 RGB entries with 6-bit components (0..=63), as on VGA hardware.
    pub palette: &'a [[u8; 3]; 256],
    /// Display aspect ratio as (width, height). 320x200 is shown at 4:3, so its pixels are not
    /// square; frontends must scale to this ratio, not to the pixel dimensions.
    pub aspect: (u32, u32),
    /// True colours over the pixels, as many, where the picture has any: an HD race's only.
    pub layer: Option<&'a Layer>,
    /// Which painting of an HD race its pixels and its layer are: they change only with it, so it
    /// tells two frames apart without a look at them.
    pub painting: Option<&'a Arc<()>>,
    /// `width * height` pixels in red, green, blue and alpha that show in the place of the others:
    /// a film's frame made sharp, which has more colours than a palette. They follow from
    /// `pixels` and `palette`, so frames that have those alike are alike.
    pub film: Option<&'a [[u8; 4]]>,
    /// What shows left and right of the pixels, which are the columns between: wide menus only.
    pub sides: Option<Sides<'a>>,
}

/// The menus' picture where it runs on past the original's, on both sides of it.
#[derive(Clone, Copy, Debug)]
pub struct Sides<'a> {
    /// As many rows as the frame has, each the left side's indexed pixels and then as many of the
    /// right side's. They change seldom, and then they are others: the same ones are alike.
    pub pixels: &'a Arc<[u8]>,
    /// How many columns of each side show, those next to the frame's pixels.
    pub columns: u32,
}

impl Sides<'_> {
    /// Row `y` of a frame with `height` rows: what shows of it left and right.
    fn row(&self, y: usize, height: usize) -> [&[u8]; 2] {
        let columns = self.columns as usize;
        let across = self.pixels.len() / height / 2;
        let (left, right) = self.pixels[y * 2 * across..][..2 * across].split_at(across);
        [&left[across - columns..], &right[..columns]]
    }
}

impl<'a> Frame<'a> {
    /// Converts the frame to RGBA8 (4 bytes per pixel, alpha 255). Every frontend uses this one
    /// conversion so colours are identical everywhere.
    ///
    /// # Panics
    ///
    /// If `out.len() != width * height * 4`.
    pub fn write_rgba(&self, out: &mut [u8]) {
        assert_eq!(
            out.len(),
            self.width as usize * self.height as usize * 4,
            "RGBA buffer has the wrong size"
        );
        self.rows().write(0, out);
    }

    /// The same for some of its rows at a time.
    #[must_use]
    pub fn rows(&self) -> Rows<'a> {
        let palette = colours(self.palette);
        let ahead = self.layer.and_then(|layer| layer.ahead(self.palette));
        Rows {
            frame: *self,
            palette,
            ahead: ahead.unwrap_or((0, &[])),
            dark: self.layer.and_then(|layer| layer.dark(&palette)),
        }
    }
}

/// Turns a frame's rows into RGBA8, as [`Frame::write_rgba`] all of them. No row needs another one,
/// so a frontend may have several threads turn some each, with a clone of this for each thread; best
/// some multiple of 32 rows, whose rain is worked out at once.
#[derive(Clone, Debug)]
pub struct Rows<'a> {
    frame: Frame<'a>,
    palette: [[u8; 4]; 256],
    /// How many columns of each row are worked out ahead, and those of all rows.
    ahead: (usize, &'a [[u8; 4]]),
    /// What it takes besides in the dark.
    dark: Option<Dark<'a>>,
}

impl Rows<'_> {
    /// The rows from `first` on, as many as `out` has room for.
    pub fn write(&mut self, first: usize, out: &mut [u8]) {
        let out = out.as_chunks_mut::<4>().0;
        let (frame, palette) = (&self.frame, &self.palette);
        let width = (frame.width as usize).max(1);
        if let Some(film) = frame.film {
            out.copy_from_slice(&film[first * width..][..out.len()]);
            return;
        }
        let rows = (first..).zip(out.chunks_mut(width));
        if let Some(sides) = frame.sides {
            let columns = sides.columns as usize;
            let across = width - 2 * columns;
            for ((y, rgba), pixels) in rows.zip(frame.pixels.chunks(across).skip(first)) {
                let [left, right] = sides.row(y, frame.height as usize);
                let (rgba_left, rgba) = rgba.split_at_mut(columns);
                let (rgba, rgba_right) = rgba.split_at_mut(across);
                look_up(rgba_left, left, palette);
                look_up(rgba, pixels, palette);
                look_up(rgba_right, right, palette);
            }
            return;
        }
        let (left, ahead) = self.ahead;
        for ((y, rgba), pixels) in rows.zip(frame.pixels.chunks(width).skip(first)) {
            rgba[..left].copy_from_slice(&ahead[y * left..][..left]);
            let Some(layer) = frame.layer else {
                look_up(&mut rgba[left..], &pixels[left..], palette);
                continue;
            };
            if let Some(dark) = &mut self.dark {
                layer.write_dark((y, left), rgba, pixels, dark);
                continue;
            }
            layer.write_row((y, left), rgba, pixels, palette);
            // Row by row, while the processor still has the row at hand.
            layer.lay_over(y, rgba, palette, left == 0);
        }
    }
}

/// A palette's colours in 8-bit red, green, blue and alpha.
pub(crate) fn colours(palette: &[[u8; 3]; 256]) -> [[u8; 4]; 256] {
    palette.map(|[r, g, b]| [expand_6bit(r), expand_6bit(g), expand_6bit(b), 255])
}

/// The original's window with `-nogl`: always 640x480 (`SDL_SetVideoMode(640, 480, 32, ...)`).
pub const WINDOW_WIDTH: u32 = 640;
pub const WINDOW_HEIGHT: u32 = 480;
/// Where its software path puts a 320x200 screen.
const LOW_RES_TOP: usize = 40;

impl Frame<'_> {
    /// The frame as the original's window shows it with `-nogl` (`refreshScreen` 0x43B580's
    /// software path), in RGBA8: 640x480 screens as they are; 320x200 screens from row 40,
    /// black above and below, each pixel doubled or, `smooth` (`-smooth`, 0x43BA99), on the
    /// even columns of the even rows with the means of its neighbours between. The reference
    /// runner's screenshots are of this picture.
    ///
    /// # Errors
    ///
    /// If the frame is neither 640x480 nor 320x200, which the original never shows.
    ///
    /// # Panics
    ///
    /// If `out.len() != 640 * 480 * 4`.
    pub fn write_window_rgba(&self, smooth: bool, out: &mut [u8]) -> Result<(), String> {
        let (width, height) = (WINDOW_WIDTH as usize, WINDOW_HEIGHT as usize);
        assert_eq!(
            out.len(),
            width * height * 4,
            "RGBA buffer has the wrong size"
        );
        // As the original keeps them: 0x00RRGGBB.
        let lut: [u32; 256] = std::array::from_fn(|i| {
            let [r, g, b] = self.palette[i].map(|c| u32::from(expand_6bit(c)));
            r << 16 | g << 8 | b
        });
        let mut window = vec![0u32; width * height];
        match (self.width, self.height) {
            (WINDOW_WIDTH, WINDOW_HEIGHT) => {
                for (slot, &index) in window.iter_mut().zip(self.pixels) {
                    *slot = lut[usize::from(index)];
                }
            }
            (320, 200) => {
                for (y, source) in self.pixels.chunks(320).enumerate() {
                    let start = (LOW_RES_TOP + 2 * y) * width;
                    let row = &mut window[start..start + width];
                    for (x, &index) in source.iter().enumerate() {
                        let colour = lut[usize::from(index)];
                        row[2 * x] = colour;
                        if !smooth {
                            row[2 * x + 1] = colour;
                        }
                    }
                }
                let picture = LOW_RES_TOP..LOW_RES_TOP + 400;
                if smooth {
                    let mean = |a: u32, b: u32| ((a & 0xFC_FCFC) + (b & 0xFC_FCFC)) >> 1;
                    // Each odd column but the last, then each odd row but its last column.
                    for y in picture.clone().step_by(2) {
                        let row = &mut window[y * width..(y + 1) * width];
                        for x in (1..width - 1).step_by(2) {
                            row[x] = mean(row[x - 1], row[x + 1]);
                        }
                    }
                    for y in picture.skip(1).step_by(2) {
                        for x in 0..width - 1 {
                            let above = window[(y - 1) * width + x];
                            let below = window[(y + 1) * width + x];
                            window[y * width + x] = mean(above, below);
                        }
                    }
                } else {
                    for y in picture.skip(1).step_by(2) {
                        window.copy_within((y - 1) * width..y * width, y * width);
                    }
                }
            }
            (width, height) => {
                return Err(format!("the original has no {width}x{height} screen"));
            }
        }
        for (rgba, colour) in out.as_chunks_mut::<4>().0.iter_mut().zip(window) {
            let [_, r, g, b] = colour.to_be_bytes();
            *rgba = [r, g, b, 255];
        }
        Ok(())
    }
}

/// Expands a 6-bit VGA colour component to 8 bits the way the Windows version does: a plain
/// shift, so 63 becomes 252, not 255 (`setPaletteAndGetValue`, 0x43C0A0). The top two bits are
/// ignored, as the VGA DAC ignores them.
#[must_use]
pub fn expand_6bit(component: u8) -> u8 {
    (component & 0x3F) << 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame<'a>(
        width: u32,
        height: u32,
        pixels: &'a [u8],
        palette: &'a [[u8; 3]; 256],
    ) -> Frame<'a> {
        Frame {
            width,
            height,
            pixels,
            palette,
            aspect: (4, 3),
            layer: None,
            painting: None,
            film: None,
            sides: None,
        }
    }

    #[test]
    fn a_wide_frame_shows_what_is_next_to_its_pixels_on_both_sides() {
        // Cut at the wrong end, a side would show what belongs at the screen's edge at the old one.
        let palette = std::array::from_fn(|entry| [entry as u8; 3]);
        let sides = Arc::from([1, 2, 3, 6, 7, 8, 11, 12, 13, 16, 17, 18]);
        let sides = Sides {
            pixels: &sides,
            columns: 2,
        };
        let frame = Frame {
            sides: Some(sides),
            ..frame(6, 2, &[4, 5, 14, 15], &palette)
        };
        let mut out = vec![0; 6 * 2 * 4];
        frame.write_rgba(&mut out);
        let shown = out.as_chunks::<4>().0.iter().map(|rgba| rgba[0] / 4);
        assert!(shown.eq([2, 3, 4, 5, 6, 7, 12, 13, 14, 15, 16, 17]));
        // Its second row alone, as a thread of a frontend may be given it.
        let mut second = vec![0; 6 * 4];
        frame.rows().write(1, &mut second);
        assert_eq!(second, out[6 * 4..]);
    }

    fn window(frame: &Frame<'_>, smooth: bool) -> Vec<[u8; 4]> {
        let mut out = vec![0; (WINDOW_WIDTH * WINDOW_HEIGHT * 4) as usize];
        frame.write_window_rgba(smooth, &mut out).unwrap();
        out.as_chunks::<4>().0.to_vec()
    }

    fn at(window: &[[u8; 4]], x: u32, y: u32) -> [u8; 4] {
        window[(y * WINDOW_WIDTH + x) as usize]
    }

    #[test]
    fn low_resolution_screens_are_doubled_between_black_bands() {
        // Measured on the original under Wine: the intro fills rows 40..440, two by two.
        let mut palette = [[0; 3]; 256];
        palette[1] = [63, 0, 0];
        let mut pixels = vec![0; 320 * 200];
        pixels[0] = 1;
        let window = window(&frame(320, 200, &pixels, &palette), false);
        assert_eq!(at(&window, 0, 39), [0, 0, 0, 255]);
        for (x, y) in [(0, 40), (1, 40), (0, 41), (1, 41)] {
            assert_eq!(at(&window, x, y), [252, 0, 0, 255], "({x}, {y})");
        }
        assert_eq!(at(&window, 2, 40), [0, 0, 0, 255]);
    }

    #[test]
    fn full_resolution_screens_are_copied_as_they_are() {
        // The menus are drawn at the window's size; any scaling or smoothing of them in the
        // software picture would blur the original's text (0x43BBF9 copies them).
        let mut palette = [[0; 3]; 256];
        palette[7] = [1, 2, 3];
        let pixels = vec![7; 640 * 480];
        for smooth in [false, true] {
            let window = window(&frame(640, 480, &pixels, &palette), smooth);
            assert!(window.iter().all(|rgba| *rgba == [4, 8, 12, 255]));
        }
    }

    #[test]
    fn other_sizes_are_rejected() {
        // The original has no other screen; a frame of another size is a bug to report,
        // not a picture to guess at.
        let palette = [[0; 3]; 256];
        let pixels = vec![0; 640 * 360];
        let mut out = vec![0; (WINDOW_WIDTH * WINDOW_HEIGHT * 4) as usize];
        assert!(
            frame(640, 360, &pixels, &palette)
                .write_window_rgba(false, &mut out)
                .is_err()
        );
    }

    #[test]
    fn smoothing_puts_the_means_of_the_neighbours_between_the_pixels() {
        // With -smooth the original's software picture (0x43BA99) is not doubled: a player
        // who asks for it sees each pixel once with the means of its neighbours between,
        // each channel's low two bits dropped before a mean is taken.
        let mut palette = [[0; 3]; 256];
        palette[1] = [1, 0, 0];
        palette[2] = [2, 0, 63];
        let mut pixels = vec![0; 320 * 200];
        pixels[0] = 1;
        pixels[1] = 2;
        let window = window(&frame(320, 200, &pixels, &palette), true);
        assert_eq!(at(&window, 0, 40), [4, 0, 0, 255]);
        assert_eq!(at(&window, 2, 40), [8, 0, 252, 255]);
        assert_eq!(at(&window, 1, 40), [6, 0, 126, 255]);
        // The row under is the mean of the one above and the black one below; 6 loses its
        // low bits first.
        assert_eq!(at(&window, 0, 41), [2, 0, 0, 255]);
        assert_eq!(at(&window, 1, 41), [2, 0, 62, 255]);
        assert_eq!(at(&window, 3, 40), [4, 0, 126, 255]);
    }

    #[test]
    fn smoothing_leaves_the_last_column_black_and_halves_the_last_row() {
        // Measured on the original under Wine (`-nogl -smooth`): column 639 is never written,
        // and the last row is a mean with the black row under the picture.
        let mut palette = [[0; 3]; 256];
        palette[5] = [40, 40, 40];
        let pixels = vec![5; 320 * 200];
        let window = window(&frame(320, 200, &pixels, &palette), true);
        assert_eq!(at(&window, 638, 100), [160, 160, 160, 255]);
        assert_eq!(at(&window, 639, 100), [0, 0, 0, 255]);
        assert_eq!(at(&window, 100, 438), [160, 160, 160, 255]);
        assert_eq!(at(&window, 100, 439), [80, 80, 80, 255]);
        assert_eq!(at(&window, 100, 39), [0, 0, 0, 255]);
        assert_eq!(at(&window, 100, 440), [0, 0, 0, 255]);
    }
}
