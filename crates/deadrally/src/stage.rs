//! How the game's pictures get on the screen, of which there are two whole ways: SDL's renderer, which
//! every computer has, and the graphics chip by itself ([`deadrally_view3d::Screen`]), for which a frame
//! in 3D need not come back into memory first (docs/design/2027-01-01-present-design.md). Which it is
//! is chosen once, as the window is made; only if the chip fails does SDL's renderer take its place.
//! What is shown is laid by either in the same few steps, and looks the same.

use std::cell::OnceCell;
use std::error::Error;

use deadrally_view3d::rwh::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use deadrally_view3d::{Adapters, Lay, Screen};
use sdl3::pixels::{Color, PixelFormat};
use sdl3::rect::Rect;
use sdl3::render::{BlendMode, FRect, ScaleMode, Texture, TextureCreator, WindowCanvas};
use sdl3::video::{Window, WindowContext};
use send_wrapper::SendWrapper;

/// What SDL's textures are made by; it has to be there for longer than they are.
pub type Creator = OnceCell<TextureCreator<WindowContext>>;

pub struct Stage<'a> {
    creator: &'a Creator,
    way: Way,
}

enum Way {
    Sdl(WindowCanvas),
    /// The screen goes before the window.
    Chip(Box<Screen>, Window),
}

/// A picture to be laid on the screen, as large as it was made.
pub struct Sheet<'a> {
    pub size: [u32; 2],
    /// Whether what lies under it shows where it is see-through.
    over: bool,
    of: Of<'a>,
}

enum Of<'a> {
    Sdl(Texture<'a>),
    Chip(deadrally_view3d::Sheet),
}

/// How much of a sheet shows, of 255: of its light, and of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Much {
    pub light: u8,
    pub there: u8,
}

pub const ALL: Much = Much {
    light: 255,
    there: 255,
};

/// The window for the chip's surface, which holds on to it. wgpu lets other threads have that, and SDL's
/// windows belong to one; no other ever asks it for anything, and if one did the game would end there.
struct Held(SendWrapper<Window>);

impl HasWindowHandle for Held {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for Held {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

/// Whether the window is one that a chip can show its pictures in: SDL's crate knows no others.
fn has_handle(window: &Window) -> bool {
    let driver = window.subsystem().current_video_driver();
    ["wayland", "x11", "windows", "cocoa"].contains(&driver)
}

impl<'a> Stage<'a> {
    /// By SDL's renderer.
    pub fn sdl(canvas: WindowCanvas, creator: &'a Creator) -> Stage<'a> {
        creator.get_or_init(|| canvas.texture_creator());
        let way = Way::Sdl(canvas);
        Stage { creator, way }
    }

    /// By the chip, or what is against it, and then the window is as it was.
    pub fn chip(
        window: &Window,
        creator: &'a Creator,
        (adapters, vsync): (Adapters, bool),
    ) -> Result<Stage<'a>, Box<dyn Error>> {
        if !has_handle(window) {
            return Err("no graphics chip shows anything in such a window".into());
        }
        let held = Held(SendWrapper::new(window.clone()));
        let screen = Screen::new(adapters, held, vsync)?;
        let way = Way::Chip(Box::new(screen), window.clone());
        Ok(Stage { creator, way })
    }

    /// By the chip into a picture, so large, that [`Stage::read`] reads, for tools that compare the two.
    pub fn unseen(
        window: &Window,
        creator: &'a Creator,
        (adapters, size): (Adapters, [u32; 2]),
    ) -> Result<Stage<'a>, Box<dyn Error>> {
        let way = Way::Chip(Box::new(Screen::off(adapters, size)?), window.clone());
        Ok(Stage { creator, way })
    }

    /// The chip's own screen, if that is the way.
    pub fn screen(&self) -> Option<&Screen> {
        match &self.way {
            Way::Sdl(_) => None,
            Way::Chip(screen, _) => Some(screen),
        }
    }

    pub fn window(&self) -> &Window {
        match &self.way {
            Way::Sdl(canvas) => canvas.window(),
            Way::Chip(_, window) => window,
        }
    }

    pub fn window_mut(&mut self) -> &mut Window {
        match &mut self.way {
            Way::Sdl(canvas) => canvas.window_mut(),
            Way::Chip(_, window) => window,
        }
    }

    /// The screen's columns and rows.
    pub fn size(&self) -> Result<(u32, u32), sdl3::Error> {
        match &self.way {
            Way::Sdl(canvas) => canvas.output_size(),
            Way::Chip(_, window) => Ok(window.size_in_pixels()),
        }
    }

    /// Waits until the window takes another picture, where that is not done as the last one is shown; to be
    /// called before the keys are read, or they would be as old as the wait is long. Whether it takes
    /// one.
    pub fn wait(&mut self) -> Result<bool, Box<dyn Error>> {
        let Way::Chip(screen, window) = &mut self.way else {
            return Ok(true);
        };
        let (width, height) = window.size_in_pixels();
        Ok(screen.wait([width, height])?)
    }

    /// A new picture of so many columns and rows, which are `over` others or hide them.
    pub fn sheet(&self, size: [u32; 2], over: bool) -> Result<Sheet<'a>, Box<dyn Error>> {
        let of = match &self.way {
            Way::Sdl(canvas) => {
                let creator = self.creator.get_or_init(|| canvas.texture_creator());
                let format = PixelFormat::RGBA32;
                let mut texture = creator.create_texture_streaming(format, size[0], size[1])?;
                texture.set_blend_mode(if over {
                    BlendMode::Blend
                } else {
                    BlendMode::None
                });
                Of::Sdl(texture)
            }
            Way::Chip(screen, _) => Of::Chip(screen.sheet(size)),
        };
        Ok(Sheet { size, over, of })
    }

    /// Puts pixels into the part of `sheet` that begins at this column and row and is so wide and high;
    /// from one row to the next are `row` bytes.
    pub fn put(
        &self,
        sheet: &mut Sheet,
        part: [u32; 4],
        (bytes, row): (&[u8], usize),
    ) -> Result<(), Box<dyn Error>> {
        match (&mut sheet.of, &self.way) {
            (Of::Sdl(texture), _) => {
                let [x, y] = [part[0], part[1]].map(|at| at as i32);
                texture.update(Rect::new(x, y, part[2], part[3]), bytes, row)?;
            }
            (Of::Chip(sheet), Way::Chip(screen, _)) => screen.put(sheet, part, (bytes, row)),
            (Of::Chip(_), Way::Sdl(_)) => return Err("a picture of a chip that is gone".into()),
        }
        Ok(())
    }

    /// The whole screen in one colour, before anything is laid; the chip's begins black.
    pub fn clear(&mut self, [r, g, b]: [u8; 3]) {
        if let Way::Sdl(canvas) = &mut self.way {
            canvas.set_draw_color(Color::RGB(r, g, b));
            canvas.clear();
        }
    }

    /// Lays `sheet` into this part of the screen, over what is there, mixed between its pixels if that is to
    /// be `soft`.
    pub fn lay(
        &mut self,
        sheet: &mut Sheet,
        (at, soft): (FRect, bool),
        much: Much,
    ) -> Result<(), sdl3::Error> {
        match (&mut sheet.of, &mut self.way) {
            (Of::Sdl(texture), Way::Sdl(canvas)) => {
                texture.set_scale_mode(if soft {
                    ScaleMode::Linear
                } else {
                    ScaleMode::Nearest
                });
                texture.set_color_mod(much.light, much.light, much.light);
                texture.set_alpha_mod(much.there);
                canvas.copy(texture, None, Some(at))?;
            }
            (Of::Chip(chips), Way::Chip(screen, _)) => {
                screen.lay(chips, place(at, (soft, sheet.over), much));
            }
            _ => {}
        }
        Ok(())
    }

    /// The same of the frame in 3D that lies on the chip, drawn by a view of its own screen.
    pub fn lay_frame(&mut self, frame: &deadrally_view3d::Sheet, at: FRect, light: u8) {
        if let Way::Chip(screen, _) = &mut self.way {
            screen.lay(frame, place(at, (true, false), Much { light, ..ALL }));
        }
    }

    /// Shows all that has been laid.
    pub fn present(&mut self) -> Result<(), Box<dyn Error>> {
        match &mut self.way {
            Way::Sdl(canvas) => {
                canvas.present();
                Ok(())
            }
            Way::Chip(screen, _) => Ok(screen.show()?),
        }
    }

    /// What SDL has laid, as far as `size` goes, or the chip has shown, its rows one right after the other: for
    /// tools.
    pub fn read(&self, size: [u32; 2]) -> Result<Vec<u8>, Box<dyn Error>> {
        let canvas = match &self.way {
            Way::Sdl(canvas) => canvas,
            Way::Chip(screen, _) => return Ok(screen.read()?),
        };
        let read = canvas.read_pixels(Rect::new(0, 0, size[0], size[1]))?;
        let read = read.convert_format(PixelFormat::RGBA32)?;
        let (row, across) = (read.pitch() as usize, size[0] as usize * 4);
        Ok(read.with_lock(|bytes| {
            let rows = bytes.chunks(row).take(size[1] as usize);
            rows.flat_map(|row| &row[..across]).copied().collect()
        }))
    }

    /// SDL's renderer from now on: the chip has failed. Every [`Sheet`] has to be made anew. SDL makes the
    /// window itself anew for that where the system cannot have it changed, which is seen.
    pub fn fall_back(self) -> Stage<'a> {
        match self.way {
            Way::Sdl(_) => self,
            Way::Chip(screen, window) => {
                screen.leave();
                Stage::sdl(window.into_canvas(), self.creator)
            }
        }
    }
}

fn place(at: FRect, (soft, over): (bool, bool), much: Much) -> Lay {
    Lay {
        at: [at.x, at.y, at.w, at.h],
        soft,
        over,
        light: f32::from(much.light) / 255.0,
        there: f32::from(much.there) / 255.0,
    }
}
