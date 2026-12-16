//! What both executors ask of the Mac's system that a test must be able to see or to refuse: the sync and the lock.

use std::fs::File;
use std::io;
use std::path::Path;

use rustix::fs::fsync;
use rustix::io::Errno;

use crate::executor;
use crate::executor::walk::Itself;

mod traced;
#[cfg(test)]
pub(crate) mod watched;

pub(crate) use traced::{Traced, Within};

/// The calls themselves, without a rule.
pub(crate) trait System: Send + Sync {
    /// All of `file` on the disk for good, the disk's own cache emptied too.
    fn full_sync(&self, file: &File) -> io::Result<()>;
    /// All of `file` handed to the disk.
    fn plain_sync(&self, file: &File) -> io::Result<()>;
    /// Takes the lock off the item `was` at `path`; the flags there were. `None` when another one is there: it keeps its
    /// own.
    fn clear_lock(&self, path: &Path, was: &Itself) -> io::Result<Option<u32>>;
    /// Sets the flags back.
    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()>;
}

/// The Mac's own.
pub(crate) struct MacSystem;

impl System for MacSystem {
    fn full_sync(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }

    fn plain_sync(&self, file: &File) -> io::Result<()> {
        fsync(file).map_err(io::Error::from)
    }

    fn clear_lock(&self, path: &Path, was: &Itself) -> io::Result<Option<u32>> {
        executor::clear_lock_of(path, was)
    }

    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()> {
        executor::restore_flags(path, flags)
    }
}

/// A file or a folder is on the disk for good once this is `Ok`, with all that was handed to the disk before it: the only
/// full sync of both executors. A volume that has no full sync gets a plain one; any other error is the disk's and fails
/// at once, as a move removes its source, and a Replace its old file, on this word.
pub(crate) fn settled(system: &dyn System, file: &File) -> io::Result<()> {
    match system.full_sync(file) {
        Err(error) if has_no_full_sync(&error) => system.plain_sync(file),
        synced => synced,
    }
}

/// Whether the volume only says that it does not know the call.
fn has_no_full_sync(error: &io::Error) -> bool {
    matches!(Errno::from_io_error(error), Some(Errno::NOTSUP | Errno::INVAL | Errno::NOTTY))
}
