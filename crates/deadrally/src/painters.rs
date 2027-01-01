//! The game's threads besides its own, for what can be done side by side: an HD race's picture is
//! painted in bands of rows ([`deadrally_core::Helpers`]), and a frame is turned into the colours the
//! texture gets, no row of which needs another one ([`deadrally_core::Rows`]). They are there as
//! long as the game and sleep between the frames; on a computer with one processor there are none,
//! and all is done as it always was.

use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread::available_parallelism;

use deadrally_core::{Frame, Helpers, Rows};
use rayon_core::{ThreadPool, ThreadPoolBuilder};

/// So many at most, the game's own among them. More gain little, as the memory is the same one, and
/// take the processors from what else runs.
const MOST: usize = 4;
/// How many rows one takes at a time: whoever has done its rows takes the next, so that one the
/// system holds up holds up few. A multiple of the 32 whose rain is drawn at once.
const ROWS: usize = 64;
/// The bytes of the smallest frame it is done for, a sharp menu's of 1280 by 960 pixels: to wake
/// the threads for one of the original's takes as long as to turn it.
const LEAST: usize = 1280 * 800 * 4;

#[derive(Debug)]
pub struct Painters {
    /// Those besides the game's own thread.
    others: Option<ThreadPool>,
}

impl Painters {
    /// As many as there are processors, up to [`MOST`].
    pub fn new() -> Painters {
        Painters::of(available_parallelism().map_or(1, NonZero::get).min(MOST))
    }

    /// `count` threads, the calling one among them.
    pub fn of(count: usize) -> Painters {
        let others = (count > 1).then(|| {
            let threads = ThreadPoolBuilder::new().num_threads(count - 1);
            threads.thread_name(|_| "painter".to_owned()).build().ok()
        });
        Painters {
            others: others.flatten(),
        }
    }

    /// The same as [`Frame::write_rgba`].
    pub fn write_rgba(&self, frame: &Frame, rgba: &mut [u8]) {
        let Some(others) = self.others.as_ref().filter(|_| rgba.len() >= LEAST) else {
            frame.write_rgba(rgba);
            return;
        };
        let parts = rgba.chunks_mut(ROWS * frame.width as usize * 4);
        let parts = Mutex::new((0..).step_by(ROWS).zip(parts));
        let turn = |mut rows: Rows| {
            let next = || parts.lock().unwrap_or_else(PoisonError::into_inner).next();
            while let Some((first, part)) = next() {
                rows.write(first, part);
            }
        };
        let rows = frame.rows();
        together(others, &|| turn(rows.clone()));
    }
}

/// Has each of the `others` and the calling thread do `work`, and comes back when all have.
fn together(others: &ThreadPool, work: &(dyn Fn() + Sync)) {
    others.in_place_scope(|scope| {
        for _ in 0..others.current_num_threads() {
            scope.spawn(move |_| work());
        }
        work();
    });
}

impl Helpers for Painters {
    fn share(&self, pieces: usize, work: &(dyn Fn(usize) + Sync)) {
        let Some(others) = self.others.as_ref().filter(|_| pieces > 1) else {
            (0..pieces).for_each(work);
            return;
        };
        let next = AtomicUsize::new(0);
        together(others, &|| {
            let mine = std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed));
            mine.take_while(|&at| at < pieces).for_each(work);
        });
    }

    fn hands(&self) -> usize {
        let others = self
            .others
            .as_ref()
            .map_or(0, ThreadPool::current_num_threads);
        others + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever does a row, and however many there are, it is the same: a seam, or rows in another
    /// one's place, would show in every frame.
    #[test]
    fn many_threads_make_the_frame_one_makes() {
        let palette = std::array::from_fn(|entry| [entry as u8 % 64, entry as u8 / 4, 7]);
        let (width, height) = (1537, 801);
        let pixels: Vec<u8> = (0..width * height).map(|at| (at % 251) as u8).collect();
        let frame = Frame {
            width: width as u32,
            height: height as u32,
            pixels: &pixels,
            palette: &palette,
            aspect: (16, 10),
            layer: None,
            painting: None,
            film: None,
            sides: None,
        };
        let shown = |painters: &Painters| {
            let mut rgba = vec![0; width * height * 4];
            painters.write_rgba(&frame, &mut rgba);
            rgba
        };
        let one = shown(&Painters::of(1));
        for count in [2, 5] {
            let painters = Painters::of(count);
            assert!((0..3).all(|_| shown(&painters) == one), "{count}");
        }
    }

    /// Every piece is done, and once, before the painting goes on: a band left out would show the
    /// last frame's, and one done twice would darken its shadows twice.
    #[test]
    fn every_piece_is_done_once() {
        for count in [1, 2, 5] {
            let painters = Painters::of(count);
            for pieces in [0, 1, 13, 200] {
                let done: Vec<AtomicUsize> = (0..pieces).map(|_| AtomicUsize::new(0)).collect();
                painters.share(pieces, &|at| {
                    done[at].fetch_add(1, Ordering::Relaxed);
                });
                let once = |done: &AtomicUsize| done.load(Ordering::Relaxed) == 1;
                assert!(done.iter().all(once), "{count} {pieces}");
            }
        }
    }
}
