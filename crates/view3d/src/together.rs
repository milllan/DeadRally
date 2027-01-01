//! Work on several things at once, for what would keep the player waiting for the view.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What `work` makes of each of them, in their order. Half of the computer is left to the race, which
/// goes on meanwhile.
pub fn together<T: Sync, R: Send>(things: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(things.len()));
    std::thread::scope(|scope| {
        for _ in 0..threads.div_ceil(2).min(things.len()) {
            scope.spawn(|| {
                while let Some((at, thing)) = {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    things.get(at).map(|thing| (at, thing))
                } {
                    let made = work(thing);
                    done.lock().expect("nobody fails with it").push((at, made));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("nobody fails with it");
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, made)| made).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_done_once_and_in_its_place() {
        let things: Vec<usize> = (0..100).collect();
        assert_eq!(
            together(&things, |at| at * 3),
            (0..100).map(|at| at * 3).collect::<Vec<_>>()
        );
        assert!(together(&[], |at: &usize| *at).is_empty());
    }
}
