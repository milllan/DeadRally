//! Work in pieces that do not need each other. The core starts no thread; a frontend that has some
//! may lend them ([`crate::Game::set_helpers`]), and what they make is the same as without them.

use std::fmt::Debug;
use std::sync::{Arc, Mutex, PoisonError};

/// Whoever does the pieces.
pub trait Helpers: Debug + Send + Sync {
    /// Calls `work` once with each number below `pieces`, in any order and on any thread, and comes
    /// back when all of them are done.
    fn share(&self, pieces: usize, work: &(dyn Fn(usize) + Sync));

    /// How many pieces are done at once, at most.
    fn hands(&self) -> usize;
}

/// The helpers there are, if any.
#[derive(Clone, Debug, Default)]
pub(crate) struct Helping(Option<Arc<dyn Helpers>>);

impl PartialEq for Helping {
    /// Who does the work changes nothing of it.
    fn eq(&self, _: &Helping) -> bool {
        true
    }
}

impl Helping {
    pub(crate) fn by(helpers: Arc<dyn Helpers>) -> Helping {
        Helping(Some(helpers))
    }

    /// How many pieces are done at once: one without helpers.
    pub(crate) fn hands(&self) -> usize {
        self.0.as_ref().map_or(1, |helpers| helpers.hands().max(1))
    }

    /// Does `work` for each of the `pieces`.
    pub(crate) fn each<T: Send>(
        &self,
        pieces: impl Iterator<Item = T>,
        work: impl Fn(&mut T) + Sync,
    ) {
        let Some(helpers) = &self.0 else {
            pieces.for_each(|mut piece| work(&mut piece));
            return;
        };
        // Each is one's alone, which the compiler has to be told.
        let pieces: Vec<Mutex<T>> = pieces.map(Mutex::new).collect();
        helpers.share(pieces.len(), &|at| {
            work(&mut pieces[at].lock().unwrap_or_else(PoisonError::into_inner));
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Helpers that do the pieces from the last to the first: whatever needs one before it is
    /// another picture.
    #[derive(Debug)]
    struct Backwards;

    impl Helpers for Backwards {
        fn share(&self, pieces: usize, work: &(dyn Fn(usize) + Sync)) {
            (0..pieces).rev().for_each(work);
        }

        fn hands(&self) -> usize {
            4
        }
    }

    pub(crate) fn backwards() -> Helping {
        Helping::by(Arc::new(Backwards))
    }
}
