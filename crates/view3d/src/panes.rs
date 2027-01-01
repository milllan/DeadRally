//! A window's surface, and the pictures it takes one after the other. To wait for the next, and with some
//! systems to give one back too, takes as long as nobody sees the window: a thread does that, and the game
//! goes on.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use wgpu::{
    Adapter, CurrentSurfaceTexture, PresentMode, Surface, SurfaceConfiguration, SurfaceTexture,
    TextureFormat,
};

use crate::Error;
use crate::chip::Chip;

/// What the window takes: bytes as they are, in the order that is there.
const FORMATS: [TextureFormat; 2] = [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm];
/// So long the game waits for the window at most, as SDL does: one that nobody sees may take no picture for
/// hours.
pub const LONGEST: Duration = Duration::from_millis(50);

pub struct Panes {
    surface: Arc<Surface<'static>>,
    adapter: Adapter,
    vsync: bool,
    config: Option<SurfaceConfiguration>,
    /// The next one, once the window has one that is free.
    next: Option<SurfaceTexture>,
    /// Shows one, if it gets one, and asks the window for the next; and whether it is at that.
    ask: Option<Sender<Option<SurfaceTexture>>>,
    told: Receiver<CurrentSurfaceTexture>,
    is_asked: bool,
    thread: Option<JoinHandle<()>>,
}

impl Panes {
    /// Those of the window that `surface` is on, which the chip was found for.
    pub fn new(chip: &Chip, (surface, adapter): (Surface<'static>, Adapter), vsync: bool) -> Panes {
        let surface = Arc::new(surface);
        let (ask, asked) = channel::<Option<SurfaceTexture>>();
        let (tell, told) = channel();
        let (of_thread, queue) = (Arc::clone(&surface), chip.queue.clone());
        let thread = std::thread::spawn(move || {
            for shown in asked {
                if let Some(shown) = shown {
                    queue.present(shown);
                }
                if tell.send(of_thread.get_current_texture()).is_err() {
                    break;
                }
            }
        });
        Panes {
            surface,
            adapter,
            vsync,
            config: None,
            next: None,
            ask: Some(ask),
            told,
            is_asked: false,
            thread: Some(thread),
        }
    }

    /// Has the next one got, and `shown` shown before that.
    fn ask(&mut self, shown: Option<SurfaceTexture>) {
        if let Some(ask) = &self.ask {
            // Nobody hears it only once that thread is gone, which the next answer tells.
            let _ = ask.send(shown);
            self.is_asked = true;
        }
    }

    /// The one to draw on now, if [`Panes::wait`] has got it; [`Panes::show`] takes it back.
    pub fn take(&mut self) -> Option<SurfaceTexture> {
        self.next.take()
    }

    /// Shows `drawn`, and the next one is waited for from then on.
    pub fn show(&mut self, drawn: SurfaceTexture) {
        self.ask(Some(drawn));
    }

    /// Ends the thread, whose last wait has to end for that; whether it has within so long.
    pub fn end(&mut self, most: Duration) -> bool {
        (self.ask, self.next) = (None, None);
        let start = Instant::now();
        let goes_on = |thread: &JoinHandle<()>| !thread.is_finished();
        while self.thread.as_ref().is_some_and(goes_on) {
            if start.elapsed() > most {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.thread = None;
        true
    }

    /// Waits a while for the next one, which is as large as the window is now. Whether it is there.
    pub fn wait(&mut self, chip: &Chip, size: [u32; 2]) -> Result<bool, Error> {
        if size.contains(&0) {
            return Ok(false);
        }
        let lost = || Error::Failed("the window is lost".to_owned());
        let start = Instant::now();
        loop {
            if self.is_asked {
                let left = LONGEST.saturating_sub(start.elapsed());
                let told = match self.told.recv_timeout(left) {
                    Ok(told) => told,
                    Err(RecvTimeoutError::Timeout) => return Ok(false),
                    Err(RecvTimeoutError::Disconnected) => return Err(lost()),
                };
                self.is_asked = false;
                match told {
                    CurrentSurfaceTexture::Success(next)
                    | CurrentSurfaceTexture::Suboptimal(next) => self.next = Some(next),
                    CurrentSurfaceTexture::Outdated => self.config = None,
                    CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => {
                        return Ok(false);
                    }
                    CurrentSurfaceTexture::Lost | CurrentSurfaceTexture::Validation => {
                        return Err(chip.sound().err().unwrap_or_else(lost));
                    }
                }
            }
            let known = self.config.as_ref();
            if !known.is_some_and(|known| [known.width, known.height] == size) {
                // It has to be gone before that.
                self.next = None;
                let config = self.configuration(size).ok_or_else(lost)?;
                self.surface.configure(&chip.device, &config);
                chip.sound()?;
                self.config = Some(config);
            }
            if self.next.is_some() {
                return Ok(true);
            }
            self.ask(None);
        }
    }

    /// How the window takes pictures of this size, if it does.
    fn configuration(&self, [width, height]: [u32; 2]) -> Option<SurfaceConfiguration> {
        let can = self.surface.get_capabilities(&self.adapter);
        let usual = self
            .surface
            .get_default_config(&self.adapter, width, height)?;
        // Without the wait, and without a picture torn in two where that can be had.
        let free = [PresentMode::Mailbox, PresentMode::Immediate];
        let free = free
            .into_iter()
            .find(|mode| !self.vsync && can.present_modes.contains(mode));
        Some(SurfaceConfiguration {
            format: format(&can.formats)?,
            present_mode: free.unwrap_or(PresentMode::Fifo),
            desired_maximum_frame_latency: 1,
            ..usual
        })
    }
}

impl Drop for Panes {
    /// The window belongs to this thread, so its surface goes here and not as the other one ends. If that
    /// waits for a window that nobody sees, both stay until the program has ended.
    fn drop(&mut self) {
        if !self.end(LONGEST * 20) {
            std::mem::forget(Arc::clone(&self.surface));
        }
    }
}

/// What a surface that `can` have these is to get.
pub fn format(can: &[TextureFormat]) -> Option<TextureFormat> {
    FORMATS.into_iter().find(|format| can.contains(format))
}
