//! The game ends with the desktop it is on. SDL tells of that as if the player had closed the window. But with
//! vsync under Wayland SDL may never get that far: if the connection breaks while the news of the last frame
//! is still to be read, `Wayland_GLES_SwapWindow` waits for it for ever, with a core busy
//! (<https://github.com/libsdl-org/SDL/issues/17111>). Nothing brings it back from there, so a thread of
//! its own holds a second connection to the compositor, and ends the game if its loop stands once that is gone.

use std::io::{self, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// How long the loop must have stood after the compositor's end. Without the fault the game has ended by then.
const STANDS: Duration = Duration::from_secs(3);

/// How often the loop may still go round without its compositor: twice at most in the tries, since SDL tells of
/// the end as it next looks for events. One that has gone round more often has its compositor: the connection
/// that ended was another's, or ended alone.
const WITHOUT: u32 = 10;

/// The loop has one while it runs.
pub struct Watch {
    passes: Arc<AtomicU32>,
}

impl Watch {
    /// Calls `end`, on another thread, if the loop no longer [passes](Watch::pass) after the `compositor` has gone.
    /// A loop that goes on is let go.
    pub fn new(
        compositor: impl Read + Send + 'static,
        end: impl FnOnce() + Send + 'static,
    ) -> Watch {
        Watch::with(compositor, STANDS, end)
    }

    fn with(
        mut compositor: impl Read + Send + 'static,
        stands: Duration,
        end: impl FnOnce() + Send + 'static,
    ) -> Watch {
        let passes = Arc::new(AtomicU32::new(0));
        let watched = Arc::downgrade(&passes);
        std::thread::spawn(move || {
            // A compositor that is asked for nothing says nothing: this lasts until it is gone.
            let _ = io::copy(&mut compositor, &mut io::sink());
            let count = || Some(watched.upgrade()?.load(Ordering::Relaxed));
            let Some(at_end) = count() else { return };
            let mut before = at_end;
            loop {
                std::thread::sleep(stands);
                // None once the loop is over.
                let Some(now) = count() else { return };
                if now == before {
                    return end();
                }
                if now.wrapping_sub(at_end) > WITHOUT {
                    return;
                }
                before = now;
            }
        });
        Watch { passes }
    }

    /// The loop has gone round once more.
    pub fn pass(&self) {
        self.passes.fetch_add(1, Ordering::Relaxed);
    }
}

/// A connection to the Wayland compositor SDL is on, found as libwayland finds it.
#[cfg(unix)]
pub fn compositor() -> Option<impl Read + Send + 'static> {
    let name = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| "wayland-0".into());
    let folder = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
    // A name that is a whole path stays as it is.
    let path = std::path::PathBuf::from(folder).join(name);
    std::os::unix::net::UnixStream::connect(path).ok()
}

/// There is no Wayland here.
#[cfg(not(unix))]
pub fn compositor() -> Option<impl Read + Send + 'static> {
    None::<io::Empty>
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::{RecvTimeoutError, channel};

    const SHORT: Duration = Duration::from_millis(200);

    /// Else a desktop that crashes leaves a program nobody sees, which keeps a core busy, also when its loop
    /// goes round once or twice more before it stands. And an orderly end is not cut short before all is saved.
    #[test]
    fn only_a_loop_that_stands_without_its_compositor_is_ended() {
        let (ours, compositor) = UnixStream::pair().unwrap();
        let (tell, told) = channel();
        let watch = Watch::with(ours, SHORT, move || tell.send(()).unwrap());
        // It stands, as in a long load, but the compositor is there.
        assert_eq!(told.recv_timeout(SHORT * 5), Err(RecvTimeoutError::Timeout));
        drop(compositor);
        std::thread::sleep(SHORT / 2);
        watch.pass();
        watch.pass();
        assert_eq!(told.recv_timeout(SHORT * 50), Ok(()));

        let (ours, compositor) = UnixStream::pair().unwrap();
        let (tell, told) = channel();
        let watch = Watch::with(ours, SHORT, move || tell.send(()).unwrap());
        drop((watch, compositor));
        // The thread is gone, and what it would have called with it.
        let gone = Err(RecvTimeoutError::Disconnected);
        assert_eq!(told.recv_timeout(SHORT * 50), gone);
    }

    /// The connection that ended was not the game's own: a long load an hour later must not end a race.
    #[test]
    fn a_loop_that_goes_on_is_let_go() {
        let (ours, compositor) = UnixStream::pair().unwrap();
        let (tell, told) = channel();
        let watch = Watch::with(ours, SHORT, move || tell.send(()).unwrap());
        drop(compositor);
        let told = loop {
            watch.pass();
            match told.recv_timeout(SHORT / 20) {
                Err(RecvTimeoutError::Timeout) => {}
                told => break told,
            }
        };
        // Without a word, and the loop still has its watch.
        assert_eq!(told, Err(RecvTimeoutError::Disconnected));
        drop(watch);
    }
}
