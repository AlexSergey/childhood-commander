//! The port that reads the start of a file.

use std::path::Path;

use thiserror::Error;

/// Reads the start of a file; `commander-system` reads the local disk, `commander-testing` fakes it. Plan 013's
/// viewer reuses it.
pub trait ContentSource: Send + Sync {
    /// At most `limit` bytes from the start of the file `path`, never through a link; `whole` when the file ended
    /// within them.
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError>;
}

/// The start of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    /// The bytes read.
    pub bytes: Vec<u8>,
    /// Whether the file ended within them.
    pub whole: bool,
}

/// Why a file's start could not be read.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum ContentError {
    /// The path is not there.
    #[error("the file is not there")]
    NotFound,
    /// The path is a folder, a link or another thing that is not a file.
    #[error("it is not a file")]
    NotAFile,
    /// The system refused to open the file.
    #[error("the file may not be read")]
    PermissionDenied,
    /// Any other failure.
    #[error("the file could not be read")]
    Failed,
}
