//! The single deletion point: the only code that removes, replaces or renames onto a name. Every function takes
//! `Admitted` paths. It holds the exclusive rename, the atomic swap, the removal of one entry and the one call of the
//! Trash and the change of case.

use std::fs;
use std::io;
use std::os::macos::fs::MetadataExt;
use std::path::PathBuf;

use commander_core::{Trash, TrashError};
use commander_macos::is_locked;
use rustix::fs::{AtFlags, CWD, Mode, OFlags, RenameFlags, open, renameat, renameat_with, unlinkat};
use rustix::io::Errno;

use crate::Admitted;

/// What one removal removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Removal {
    /// A file.
    File,
    /// A link, as itself.
    Link,
    /// A folder, only when it is empty.
    EmptyFolder,
}

/// Why a removal did not happen.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RemoveError {
    /// The folder still holds something (`ENOTEMPTY`, `EEXIST`); nothing was removed.
    #[error("the folder is not empty")]
    NotEmpty,
    /// The item is locked (`EPERM` with `UF_IMMUTABLE` or `SF_IMMUTABLE` set); it is never unlocked.
    #[error("the item is locked")]
    Locked,
    /// Any other failure.
    #[error("the item could not be removed")]
    Io(#[from] io::Error),
}

/// Why an exclusive rename did not happen.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RenameError {
    /// Something is already at the new name; nothing was replaced.
    #[error("the name is taken")]
    Exists,
    /// Any other failure.
    #[error("the item could not be renamed")]
    Io(#[from] io::Error),
}

/// `renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)` (macOS' `RENAME_EXCL`): `from` takes the name `to`
/// only if nothing is there; never follows a link.
pub(crate) fn rename_new(from: &Admitted, to: &Admitted) -> Result<(), RenameError> {
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let renamed = renameat_with(CWD, from.path(), CWD, to.path(), RenameFlags::NOREPLACE);
    match renamed {
        Ok(()) => Ok(()),
        Err(Errno::EXIST) => Err(RenameError::Exists),
        Err(errno) => Err(RenameError::Io(io::Error::from(errno))),
    }
}

/// `renameat_with(CWD, from, CWD, to, RenameFlags::EXCHANGE)` (macOS' `RENAME_SWAP`): `from` and `to` swap atomically,
/// both must be there; never follows a link. A Replace: the old item, now at `from`, is then `remove`d.
pub(crate) fn swap(from: &Admitted, to: &Admitted) -> Result<(), RenameError> {
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let swapped = renameat_with(CWD, from.path(), CWD, to.path(), RenameFlags::EXCHANGE);
    swapped.map_err(|errno| RenameError::Io(io::Error::from(errno)))
}

/// A change of case only: `to` must resolve to the same device and inode as `from`, checked right before the
/// rename (`renameat` without `RENAME_EXCL`); anything else at `to` is `Exists`. Nothing at `to` is the exclusive rename.
pub(crate) fn rename_case(from: &Admitted, to: &Admitted) -> Result<(), RenameError> {
    let source = fs::symlink_metadata(from.path())?;
    let there = match fs::symlink_metadata(to.path()) {
        Ok(there) => there,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return rename_new(from, to),
        Err(error) => return Err(RenameError::Io(error)),
    };
    if (there.st_dev(), there.st_ino()) != (source.st_dev(), source.st_ino()) {
        return Err(RenameError::Exists);
    }
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let renamed = renameat(CWD, from.path(), CWD, to.path());
    renamed.map_err(|errno| RenameError::Io(io::Error::from(errno)))
}

/// `unlinkat` on the item's folder (opened `O_DIRECTORY | O_NOFOLLOW`) with the item's file name, `AT_REMOVEDIR` for
/// `EmptyFolder`; a link is removed as itself, never followed.
pub(crate) fn remove(item: &Admitted, removal: Removal) -> Result<(), RemoveError> {
    let path = item.path();
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(RemoveError::Io(io::Error::from(io::ErrorKind::InvalidInput)));
    };
    let folder = open(folder, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())
        .map_err(io::Error::from)?;
    let flags = if removal == Removal::EmptyFolder { AtFlags::REMOVEDIR } else { AtFlags::empty() };
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let removed = unlinkat(&folder, name, flags);
    match removed {
        Ok(()) => Ok(()),
        Err(Errno::NOTEMPTY | Errno::EXIST) => Err(RemoveError::NotEmpty),
        Err(Errno::PERM) if fs::symlink_metadata(path).is_ok_and(|metadata| is_locked(metadata.st_flags())) => {
            Err(RemoveError::Locked)
        }
        Err(errno) => Err(RemoveError::Io(io::Error::from(errno))),
    }
}

/// The only call of `Trash::trash`: the admitted item handed to the port.
pub(crate) fn trash(item: &Admitted, trash: &dyn Trash) -> Result<PathBuf, TrashError> {
    trash.trash(item.path())
}

#[cfg(test)]
mod tests;
