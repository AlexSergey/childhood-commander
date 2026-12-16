//! The single deletion point: the only code that removes, replaces or renames onto a name. Every function takes
//! `Admitted` paths. It holds the exclusive rename, the atomic swap, the removal of one entry and the one call of the
//! Trash and the change of case. Where a disk has no exclusive rename, the way round is in `deletion/by_name.rs`; where
//! it has no swap, in `deletion/by_renames.rs`. A side of a run that touches a zone off the disk goes through the four
//! functions on `ZoneAdmitted` tokens, which check them before they call the zone.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::macos::fs::MetadataExt;
use std::path::{Path, PathBuf};

use commander_core::{RunTrace, TraceAct, TraceStep, Trash, TrashError, ZoneError, ZoneItem};
use commander_macos::is_locked;
use rustix::fs::{AtFlags, CWD, Dir, Mode, OFlags, RenameFlags, open, openat, renameat, renameat_with, unlinkat};
use rustix::io::Errno;

use crate::Admitted;
use crate::executor::walk::Itself;
use crate::sidecar::Clash;
use crate::steps::{chose, of_errno, of_rename, of_trash, of_zone, paths};
use crate::zone_reach::ZoneAdmitted;

mod by_case;
mod by_name;
mod by_renames;
#[cfg(test)]
pub(crate) mod plain;

/// The file systems never asked for a swap: there it is three renames at once (`swap`). Any other disk is asked, and
/// its `ENOTSUP` goes the three renames too.
const SWAPPED_BY_RENAMES: [&str; 3] = ["msdos", "exfat", "hfs"];

/// What a rename onto a free name looks for among the `._` files of its folder first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Looks {
    /// Nothing: the volume has no `._` files.
    Nothing,
    /// A name `._x` that would turn into the marks of `x`. A `._x` that lies alone is looked for by nobody: the system
    /// removes it, or takes it for the marks of `x`, as in Finder (the user's decision).
    Everything,
    /// None, on a volume with `._` files: an item that held the name a moment ago gets it back as it was.
    Back,
}

impl Looks {
    /// What is looked for on a volume with `._` files, or without them.
    fn of(sidecars: bool) -> Looks {
        if sidecars { Looks::Everything } else { Looks::Nothing }
    }
}

/// How this disk is asked to rename. `System` outside the tests.
#[derive(Clone, Debug)]
pub(crate) enum Renames {
    /// The calls of the Mac's own.
    System,
    /// The system's calls as another file system answers them.
    #[cfg(test)]
    Plain(std::sync::Arc<plain::Plain>),
}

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

/// How two items changed places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Swapped {
    /// By the system's one call.
    AtOnce,
    /// By three renames: the disk may have written any of them, or none.
    ByRenames,
}

/// Why an exclusive rename, or a swap, did not happen.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RenameError {
    /// Something is already at the new name; nothing was replaced.
    #[error("the name is taken")]
    Exists,
    /// Any other failure.
    #[error("the item could not be renamed")]
    Io(#[from] io::Error),
    /// The rename failed with `error`, and the empty file of ours that held the name `path` could not be removed.
    #[error("an empty file was left")]
    LeftEmpty {
        /// Where it is.
        path: PathBuf,
        /// Why the rename failed.
        error: io::Error,
    },
    /// Nothing was renamed, for a `._` file.
    #[error("a file of marks is in the way")]
    Sidecar(Clash),
    /// A Replace stopped for `error` with the old item at `path`. Never tried again, and `swap` removed nothing.
    #[error("the old item was left aside")]
    LeftAside {
        /// Where the old item was seen last.
        path: PathBuf,
        /// The other place it may be at instead, when nobody could look after a rename that may have moved it.
        or_at: Option<PathBuf>,
        /// The new one has the name.
        placed: bool,
        /// An empty file of ours that stays too.
        empty: Option<PathBuf>,
        /// Why it stopped.
        error: io::Error,
    },
    /// A change of case the disk answered as done and did not take, nor by a hidden name of ours: the item has its
    /// first name again, or, where it could not get it back, is at `kept`.
    #[error("the disk did not take the new case")]
    CaseNotTaken {
        /// Where the item is, when it is not at its first name.
        kept: Option<PathBuf>,
        /// The empty files of ours that a step left and that could not be removed.
        empty: Vec<PathBuf>,
    },
}

/// `renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)` (macOS' `RENAME_EXCL`): `from` takes the name `to`
/// only if nothing is there; never follows a link. Its `ENOTSUP`, and only that, goes the way round of `by_name`, on any
/// file system: the disk's answer chooses it, never the disk's name. On a volume with `._` files (`sidecars`, the rule of
/// `VolumeFacts::sidecars`) a free name `._x` is looked at first: one whose `x` is there is never taken
/// (`RenameError::Sidecar`).
pub(crate) fn rename_new(
    renames: &Renames,
    trace: &RunTrace,
    from: &Admitted,
    to: &Admitted,
    sidecars: bool,
) -> Result<(), RenameError> {
    rename_looking(renames, trace, (from, to), Looks::of(sidecars))
}

/// `rename_new`, looking for what `looks` says.
fn rename_looking(
    renames: &Renames,
    trace: &RunTrace,
    (from, to): (&Admitted, &Admitted),
    looks: Looks,
) -> Result<(), RenameError> {
    if looks == Looks::Everything {
        by_name::nothing_beside(renames, to)?;
    }
    let answer = match renames {
        Renames::System => rename_exclusively(from, to),
        #[cfg(test)]
        Renames::Plain(plain) => plain.done(plain::Call::Exclusive, (from, to), rename_exclusively),
    };
    trace.step(|| TraceStep::new(TraceAct::Call("rename-exclusive"), paths(&[from, to]), of_rename(&answer)));
    match answer {
        Err(RenameError::Io(refused)) if Errno::from_io_error(&refused) == Some(Errno::NOTSUP) => {
            by_name::take_name(renames, trace, (from, to), refused, looks)
        }
        answer => answer,
    }
}

fn rename_exclusively(from: &Admitted, to: &Admitted) -> Result<(), RenameError> {
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let renamed = renameat_with(CWD, from.path(), CWD, to.path(), RenameFlags::NOREPLACE);
    match renamed {
        Ok(()) => Ok(()),
        Err(Errno::EXIST) => Err(RenameError::Exists),
        Err(errno) => Err(RenameError::Io(io::Error::from(errno))),
    }
}

/// `new` and `old` change places: `renameat_with(CWD, new, CWD, old, RenameFlags::EXCHANGE)` (macOS' `RENAME_SWAP`),
/// atomically, both must be there; never follows a link. A Replace: the old item, now at the path of `new`, is then
/// `remove`d. Where the disk has no swap it is `by_renames`, three renames that never replace: at once on FAT, exFAT
/// and HFS+, on any other disk after the swap's `ENOTSUP`, and only that error, asked again for every item. Only there
/// `answered`, the old item as it was when the user was asked, is compared, and `aside` is called: it gives a free
/// hidden name in the folder of `old`. Where nobody can tell the file system nothing is done. `sidecars`: as for
/// `rename_new`, of the volume of `old`.
pub(crate) fn swap(
    renames: &Renames,
    trace: &RunTrace,
    new: &Admitted,
    old: &Admitted,
    answered: &Itself,
    sidecars: bool,
    aside: impl FnOnce() -> Option<Admitted>,
) -> Result<Swapped, RenameError> {
    let (folder_path, _) = by_name::place_of(old).ok_or_else(|| by_name::io_error(Errno::INVAL))?;
    // Asked before the call, never after its `ENOTSUP`: on FAT a refused swap makes the next one of the same name hang in
    // the kernel for good (measured on macOS 27.2). The folder is held open over the call; one that can be written but
    // not read is asked by its path, and the three renames, which need it open, are not tried there.
    let folder = match folder_itself(folder_path) {
        Ok(folder) => {
            if renames.is_on(folder.as_fd(), &SWAPPED_BY_RENAMES).map_err(by_name::io_error)? {
                trace.step(|| chose("three-renames", "file-system-without-swap", paths(&[new, old])));
                return by_renames::replace(renames, trace, (new, old), (folder.as_fd(), sidecars), answered, aside);
            }
            Some(folder)
        }
        // A folder that cannot be told either keeps the `EACCES`.
        Err(Errno::ACCESS) if matches!(renames.is_at(folder_path, &SWAPPED_BY_RENAMES), Ok(false)) => None,
        Err(errno) => return Err(by_name::io_error(errno)),
    };
    trace.step(|| chose("swap", "file-system-has-swap", paths(&[new, old])));
    let swapped = match renames {
        Renames::System => exchange(new, old),
        #[cfg(test)]
        Renames::Plain(plain) => plain.done(plain::Call::Swap, (new, old), exchange),
    };
    trace.step(|| TraceStep::new(TraceAct::Call("rename-swap"), paths(&[new, old]), of_rename(&swapped)));
    match (swapped, folder) {
        (Ok(()), _) => Ok(Swapped::AtOnce),
        // The disk has no swap, whatever it is called: the three renames, in the folder held open over its answer.
        (Err(RenameError::Io(refused)), Some(folder)) if Errno::from_io_error(&refused) == Some(Errno::NOTSUP) => {
            trace.step(|| chose("three-renames", "swap-unsupported", paths(&[new, old])));
            by_renames::replace(renames, trace, (new, old), (folder.as_fd(), sidecars), answered, aside)
        }
        (Err(error), _) => Err(error),
    }
}

fn exchange(from: &Admitted, to: &Admitted) -> Result<(), RenameError> {
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let swapped = renameat_with(CWD, from.path(), CWD, to.path(), RenameFlags::EXCHANGE);
    swapped.map_err(|errno| RenameError::Io(io::Error::from(errno)))
}

/// A change of case only: `to` must resolve to the same device and inode as `from`, checked right before the
/// rename (`renameat` without `RENAME_EXCL`); anything else at `to` is `Exists`. Nothing at `to` is the exclusive rename,
/// `sidecars` as it says. Then the folder is read: a disk that answered done and kept the old case gets the new one by
/// a free hidden name of ours that `aside` gives in the folder (`by_case`), or the answer is `CaseNotTaken`.
pub(crate) fn rename_case(
    renames: &Renames,
    trace: &RunTrace,
    from: &Admitted,
    to: &Admitted,
    sidecars: bool,
    aside: impl FnOnce() -> Option<Admitted>,
) -> Result<(), RenameError> {
    let source = fs::symlink_metadata(from.path())?;
    let there = match fs::symlink_metadata(to.path()) {
        Ok(there) => there,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return rename_new(renames, trace, from, to, sidecars),
        Err(error) => return Err(RenameError::Io(error)),
    };
    if (there.st_dev(), there.st_ino()) != (source.st_dev(), source.st_ino()) {
        return Err(RenameError::Exists);
    }
    let item = Itself::of(&source);
    let answer = match renames {
        Renames::System => rename_onto(from, to),
        #[cfg(test)]
        Renames::Plain(plain) => plain.done(plain::Call::Case, (from, to), rename_onto),
    };
    trace.step(|| TraceStep::new(TraceAct::Call("rename-case"), paths(&[from, to]), of_rename(&answer)));
    answer?;
    by_case::read_back(renames, trace, (from, to), sidecars, &item, aside)
}

/// The plain rename: only `rename_case` calls it, right after its check.
fn rename_onto(from: &Admitted, to: &Admitted) -> Result<(), RenameError> {
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let renamed = renameat(CWD, from.path(), CWD, to.path());
    renamed.map_err(|errno| RenameError::Io(io::Error::from(errno)))
}

/// `renameat` without a flag, both folders opened before: the one plain rename onto a name. Whatever file is at `to`
/// is gone then, so only `by_name` calls it, right after it found its own empty file there or, for a folder, nothing.
fn rename_plainly(from: (BorrowedFd<'_>, &OsStr), to: (BorrowedFd<'_>, &OsStr)) -> Result<(), Errno> {
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let renamed = renameat(from.0, from.1, to.0, to.1);
    renamed
}

/// The folder at `path` opened as itself, never through a link.
fn folder_itself(path: &Path) -> Result<OwnedFd, Errno> {
    open(path, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())
}

/// `unlinkat` on the item's folder (opened `O_DIRECTORY | O_NOFOLLOW`) with the item's file name, `AT_REMOVEDIR` for
/// `EmptyFolder`; a link is removed as itself, never followed.
pub(crate) fn remove(trace: &RunTrace, item: &Admitted, removal: Removal) -> Result<(), RemoveError> {
    let path = item.path();
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(RemoveError::Io(io::Error::from(io::ErrorKind::InvalidInput)));
    };
    let folder = folder_itself(folder).map_err(io::Error::from)?;
    // macOS removes a folder that holds `._` files alone with them, whatever they hold: one is a file of the user's.
    if removal == Removal::EmptyFolder {
        match holds_anything((folder.as_fd(), name)) {
            Ok(true) => return Err(RemoveError::NotEmpty),
            // No folder is there: the removal answers as it always did.
            Ok(false) | Err(Errno::NOENT | Errno::NOTDIR | Errno::LOOP) => {}
            // One that cannot be read is not removed: what is in it is unknown.
            Err(errno) => return Err(RemoveError::Io(errno.into())),
        }
    }
    let removed = remove_at(folder.as_fd(), name, removal);
    let call = if removal == Removal::EmptyFolder { "remove-folder" } else { "remove" };
    trace.step(|| TraceStep::new(TraceAct::Call(call), paths(&[item]), of_errno(&removed)));
    match removed {
        Ok(()) => Ok(()),
        Err(Errno::NOTEMPTY | Errno::EXIST) => Err(RemoveError::NotEmpty),
        Err(Errno::PERM) if fs::symlink_metadata(path).is_ok_and(|metadata| is_locked(metadata.st_flags())) => {
            Err(RemoveError::Locked)
        }
        Err(errno) => Err(RemoveError::Io(io::Error::from(errno))),
    }
}

/// Whether the folder `name` in the opened `folder` holds any entry, read without following a link.
fn holds_anything((folder, name): (BorrowedFd<'_>, &OsStr)) -> Result<bool, Errno> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let opened = openat(folder, name, flags, Mode::empty())?;
    for entry in Dir::read_from(&opened)? {
        let entry = entry?;
        if !matches!(entry.file_name().to_bytes(), b"." | b"..") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `unlinkat` in the opened folder: the second half of `remove`, which opens it and calls this.
fn remove_at(folder: BorrowedFd<'_>, name: &OsStr, removal: Removal) -> Result<(), Errno> {
    let flags = if removal == Removal::EmptyFolder { AtFlags::REMOVEDIR } else { AtFlags::empty() };
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let removed = unlinkat(folder, name, flags);
    removed
}

/// The only call of `Trash::trash`: the admitted item handed to the port.
pub(crate) fn trash(trace: &RunTrace, item: &Admitted, trash: &dyn Trash) -> Result<PathBuf, TrashError> {
    let trashed = trash.trash(item.path());
    trace.step(|| TraceStep::new(TraceAct::Call("trash"), paths(&[item]), of_trash(&trashed)));
    trashed
}

/// Removes a file, or a folder the zone finds empty right before. Never a folder with something in it (`NotEmpty`).
pub(crate) fn remove_in_zone(trace: &RunTrace, item: &ZoneAdmitted) -> Result<(), ZoneError> {
    let admitted = item.item().ok_or_else(wrong_token)?;
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let removed = item.files().remove(admitted);
    trace.step(|| TraceStep::new(TraceAct::Call("zone-remove"), vec![admitted.path.clone()], of_zone(&removed)));
    removed
}

/// `item` takes the free name `to`, in its own folder. Never replaces (`Exists`).
pub(crate) fn rename_in_zone(trace: &RunTrace, item: &ZoneAdmitted, to: &ZoneAdmitted) -> Result<ZoneItem, ZoneError> {
    let (admitted, path) = item_and_new(item, to)?;
    let name = path.file_name().filter(|_| path.parent() == admitted.path.parent()).ok_or_else(wrong_token)?;
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let renamed = item.files().rename(admitted, name);
    let paths = || vec![admitted.path.clone(), path.to_path_buf()];
    trace.step(|| TraceStep::new(TraceAct::Call("zone-rename"), paths(), of_zone(&renamed)));
    renamed
}

/// `item` goes into `folder`, landing on `to` under its own name. Never replaces.
pub(crate) fn move_in_zone(
    trace: &RunTrace,
    item: &ZoneAdmitted,
    folder: &ZoneItem,
    to: &ZoneAdmitted,
) -> Result<ZoneItem, ZoneError> {
    let (admitted, path) = item_and_new(item, to)?;
    let name = admitted.path.file_name().ok_or_else(wrong_token)?;
    if path != folder.path.join(name) {
        return Err(wrong_token());
    }
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let moved = item.files().move_to(admitted, folder);
    let paths = || vec![admitted.path.clone(), path.to_path_buf()];
    trace.step(|| TraceStep::new(TraceAct::Call("zone-move"), paths(), of_zone(&moved)));
    moved
}

/// `new` and `old` change places atomically (the disk alone); the old item is then at `new`'s path.
pub(crate) fn swap_in_zone(trace: &RunTrace, new: &ZoneAdmitted, old: &ZoneAdmitted) -> Result<(), ZoneError> {
    let (Some(new_item), Some(old_item), true) = (new.item(), old.item(), new.same_zone(old)) else {
        return Err(wrong_token());
    };
    #[expect(clippy::disallowed_methods, reason = "the single deletion point")]
    let swapped = new.files().swap(new_item, old_item);
    let paths = || vec![new_item.path.clone(), old_item.path.clone()];
    trace.step(|| TraceStep::new(TraceAct::Call("zone-swap"), paths(), of_zone(&swapped)));
    swapped
}

/// The item of `item` and the new path of `to`, both of one zone; else nothing is called.
fn item_and_new<'a>(item: &'a ZoneAdmitted, to: &'a ZoneAdmitted) -> Result<(&'a ZoneItem, &'a Path), ZoneError> {
    match (item.item(), to.new_path()) {
        (Some(admitted), Some(path)) if item.same_zone(to) => Ok((admitted, path)),
        _ => Err(wrong_token()),
    }
}

/// A token that does not fit the act: a mistake of the code, told before the zone is asked anything.
fn wrong_token() -> ZoneError {
    ZoneError::Failed { kind: "wrong-token".to_owned() }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod zone_tests;
