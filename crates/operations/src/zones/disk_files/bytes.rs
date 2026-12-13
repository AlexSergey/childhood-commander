//! The bytes of a file of the disk, read and written.

use std::fs::File;
use std::io::{self, Read, Write};

use commander_core::{ByteSize, CancelToken, NewFile, ZoneError};
use rustix::fs::{Timespec, Timestamps, UTIME_OMIT, futimens};

use super::{not_cancelled, refused};
use crate::system::{System, settled};

/// The most bytes of one read and write: the token is asked before each.
const BLOCK: u64 = 1024 * 1024;

/// Exactly the bytes a file had when it was planned: one that ends earlier is `Changed`, what it has gained is never
/// read.
pub(super) struct DiskReader<'a> {
    file: File,
    left: u64,
    cancel: &'a CancelToken,
}

impl<'a> DiskReader<'a> {
    pub(super) fn new(file: File, size: ByteSize, cancel: &'a CancelToken) -> DiskReader<'a> {
        DiskReader { file, left: size.get(), cancel }
    }
}

impl Read for DiskReader<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        not_cancelled(self.cancel).map_err(ZoneError::into_io)?;
        let most = usize::try_from(self.left).unwrap_or(usize::MAX).min(into.len());
        if most == 0 {
            return Ok(0);
        }
        match self.file.read(&mut into[..most]) {
            Ok(0) => Err(ZoneError::Changed.into_io()),
            Ok(read) => {
                self.left = self.left.saturating_sub(u64::try_from(read).unwrap_or(u64::MAX));
                Ok(read)
            }
            // The caller asks again.
            Err(error) if error.kind() == io::ErrorKind::Interrupted => Err(error),
            Err(error) => Err(refused(&error).into_io()),
        }
    }
}

/// Writes exactly `new.size` bytes of `bytes` into `file`, dates it, and returns once they are on the disk for good:
/// a move removes its source on the word of this call.
pub(super) fn send(
    system: &dyn System,
    mut file: &File,
    new: &NewFile,
    bytes: &mut dyn Read,
    cancel: &CancelToken,
    written: &mut dyn FnMut(u64),
) -> Result<(), ZoneError> {
    let mut left = new.size.get();
    let mut block = vec![0_u8; usize::try_from(left.min(BLOCK)).unwrap_or_default()];
    while left > 0 {
        not_cancelled(cancel)?;
        let most = usize::try_from(left).unwrap_or(usize::MAX).min(block.len());
        let read = match bytes.read(&mut block[..most]) {
            Ok(0) => return Err(ZoneError::Changed),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(ZoneError::of(&error)),
        };
        file.write_all(&block[..read]).map_err(|error| refused(&error))?;
        let read = u64::try_from(read).unwrap_or(u64::MAX);
        left = left.saturating_sub(read);
        written(read);
    }
    // A date that cannot be set is no failure: the item says what was read back.
    if let Some(secs) = new.modified.and_then(|date| i64::try_from(date.secs()).ok()) {
        let times = Timestamps {
            last_access: Timespec { tv_sec: 0, tv_nsec: UTIME_OMIT },
            last_modification: Timespec { tv_sec: secs, tv_nsec: 0 },
        };
        let _ = futimens(file, &times);
    }
    settled(system, file).map_err(|error| refused(&error))
}
