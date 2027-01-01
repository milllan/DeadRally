use std::fmt;

/// Why there is no view in 3D, or no more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The computer has no graphics chip that can do it.
    NoChip(String),
    /// It could, and something went wrong.
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoChip(what) => write!(f, "no graphics chip for the 3D view: {what}"),
            Error::Failed(what) => write!(f, "the 3D view failed: {what}"),
        }
    }
}

impl std::error::Error for Error {}
