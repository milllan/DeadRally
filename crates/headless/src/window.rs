//! A frame as the original's window shows it with `-window -nogl`, so it can be compared with
//! the reference runner's screenshots (spec M1a §8 and §9, M7): the window is always 640x480
//! and its software path is `Frame::write_window_rgba`. (Its default OpenGL path stretches
//! 320x200 over the whole window instead, as DeadRally's frontend does without `-nogl`.)

use deadrally_core::host::letterbox;
use deadrally_core::{Frame, WINDOW_HEIGHT, WINDOW_WIDTH};

use crate::rgb::Rgb;

pub const WIDTH: u32 = WINDOW_WIDTH;
pub const HEIGHT: u32 = WINDOW_HEIGHT;

/// The window's picture of `frame`, smoothed as `-smooth` smooths it when `smooth`.
pub fn present(frame: &Frame<'_>, smooth: bool) -> Result<Rgb, String> {
    let mut rgba = vec![0; (WIDTH * HEIGHT * 4) as usize];
    frame.write_window_rgba(smooth, &mut rgba)?;
    Ok(Rgb {
        width: WIDTH,
        height: HEIGHT,
        pixels: rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, _]| [r, g, b])
            .collect(),
    })
}

/// `frame` as DeadRally's frontend shows it, unsmoothed, on a `screen` of this size: scaled to
/// its aspect, black round it; frames as wide as the menus' or wider are filtered.
pub fn on_screen(frame: &Frame<'_>, screen: (u32, u32)) -> Rgb {
    let view = letterbox(screen.0, screen.1, frame.aspect);
    let mut rgba = vec![0; frame.width as usize * frame.height as usize * 4];
    frame.write_rgba(&mut rgba);
    let mut pixels = vec![0; (screen.0 * screen.1 * 3) as usize];
    for y in 0..view.height {
        for x in 0..view.width {
            let to = ((view.y + y) * screen.0 + view.x + x) as usize * 3;
            let to = &mut pixels[to..to + 3];
            if frame.width >= WIDTH {
                let across = between(x, view.width, frame.width);
                let down = between(y, view.height, frame.height);
                to.copy_from_slice(&filtered(&rgba, frame.width, across, down));
            } else {
                let from =
                    y * frame.height / view.height * frame.width + x * frame.width / view.width;
                to.copy_from_slice(&rgba[from as usize * 4..][..3]);
            }
        }
    }
    Rgb {
        width: screen.0,
        height: screen.1,
        pixels,
    }
}

/// The two pixels of `from` whose middles pixel `at` of `to` lies between, and how far from
/// the first to the second, in 256ths.
fn between(at: u32, to: u32, from: u32) -> (u32, u32, u32) {
    let place = (u64::from(2 * at + 1) * u64::from(from) * 128 / u64::from(to)) as u32;
    let place = place.saturating_sub(128);
    let first = (place >> 8).min(from - 1);
    (first, (first + 1).min(from - 1), place & 0xFF)
}

/// The colour between four pixels of an RGBA picture `width` wide, as a GPU's linear filter
/// takes it.
fn filtered(
    rgba: &[u8],
    width: u32,
    (left, right, across): (u32, u32, u32),
    (above, below, down): (u32, u32, u32),
) -> [u8; 3] {
    std::array::from_fn(|channel| {
        let at = |x: u32, y: u32| u32::from(rgba[((y * width + x) * 4) as usize + channel]);
        let row = |y: u32| at(left, y) * (256 - across) + at(right, y) * across;
        ((row(above) * (256 - down) + row(below) * down) >> 16) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_frame_fills_a_screen_of_its_shape() {
        // A picture checked by eye at the wrong shape would hide a race that is stretched.
        let mut palette = [[0; 3]; 256];
        palette[7] = [1, 2, 3];
        let pixels = vec![7; 384 * 200];
        let frame = Frame {
            width: 384,
            height: 200,
            pixels: &pixels,
            palette: &palette,
            aspect: (384 * 5, 200 * 6),
            layer: None,
            painting: None,
            film: None,
            sides: None,
        };
        let shown = on_screen(&frame, (960, 600));
        assert!(shown.pixels.chunks(3).all(|rgb| rgb == [4, 8, 12]));
        let shown = on_screen(&frame, (1000, 600));
        assert_eq!(shown.pixels[..3], [0, 0, 0], "a bar at the side");
        assert_eq!(shown.pixels[20 * 3..][..3], [4, 8, 12]);
    }

    #[test]
    fn an_hd_frame_is_filtered_between_its_pixels() {
        // As the frontend's GPU shows it: judged from unfiltered pixels, an HD race would look
        // rougher than a player sees it.
        let mut palette = [[0; 3]; 256];
        palette[1] = [40, 40, 40];
        let pixels: Vec<u8> = (0..1280 * 800).map(|at| (at % 2) as u8).collect();
        let frame = Frame {
            width: 1280,
            height: 800,
            pixels: &pixels,
            palette: &palette,
            aspect: (4, 3),
            layer: None,
            painting: None,
            film: None,
            sides: None,
        };
        let shown = on_screen(&frame, (2560, 1920));
        let row: Vec<u8> = shown.pixels[..18].chunks(3).map(|rgb| rgb[0]).collect();
        assert_eq!(row, [0, 40, 120, 120, 40, 40]);
    }

    #[test]
    fn the_picture_is_the_windows_without_alpha() {
        // The screenshots are RGB; a stray alpha byte would shift every pixel after the first.
        let mut palette = [[0; 3]; 256];
        palette[7] = [1, 2, 3];
        let pixels = vec![7; 640 * 480];
        let frame = Frame {
            width: 640,
            height: 480,
            pixels: &pixels,
            palette: &palette,
            aspect: (4, 3),
            layer: None,
            painting: None,
            film: None,
            sides: None,
        };
        let window = present(&frame, false).unwrap();
        assert_eq!(window.pixels.len(), 640 * 480 * 3);
        assert_eq!(window.pixels[..6], [4, 8, 12, 4, 8, 12]);
    }
}
