//! What a side on the disk asks of the system that a test must be able to see or to refuse: the sync and the lock.

use std::fs::File;
use std::io;
use std::path::Path;

use commander_core::ZoneError;
use rustix::fs::fsync;
use rustix::io::Errno;

use super::refused;
use crate::executor;

/// The calls themselves, without a rule.
pub(super) trait System: Send + Sync {
    /// All of `file` on the disk for good, the disk's own cache emptied too.
    fn full_sync(&self, file: &File) -> io::Result<()>;
    /// All of `file` handed to the disk.
    fn plain_sync(&self, file: &File) -> io::Result<()>;
    /// Takes the lock off; the flags there were.
    fn clear_lock(&self, path: &Path) -> io::Result<u32>;
    /// Sets the flags back.
    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()>;
}

/// The Mac's own.
pub(super) struct MacSystem;

impl System for MacSystem {
    fn full_sync(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }

    fn plain_sync(&self, file: &File) -> io::Result<()> {
        fsync(file).map_err(io::Error::from)
    }

    fn clear_lock(&self, path: &Path) -> io::Result<u32> {
        executor::clear_lock(path)
    }

    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()> {
        executor::restore_flags(path, flags)
    }
}

/// A file or a folder is on the disk for good once this is `Ok`: the only sync of this side. A volume that has no full
/// sync gets a plain one; any other error is the disk's and fails at once, as a move removes its source on this word.
pub(super) fn settled(system: &dyn System, file: &File) -> Result<(), ZoneError> {
    let synced = match system.full_sync(file) {
        Err(error) if has_no_full_sync(&error) => system.plain_sync(file),
        synced => synced,
    };
    synced.map_err(|error| refused(&error))
}

/// Whether the volume only says that it does not know the call.
fn has_no_full_sync(error: &io::Error) -> bool {
    matches!(Errno::from_io_error(error), Some(Errno::NOTSUP | Errno::INVAL | Errno::NOTTY))
}
