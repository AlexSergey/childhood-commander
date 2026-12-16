//! A name on a disk that refuses the rename that never replaces (`rename_new`) with `ENOTSUP`, whatever its file
//! system is called: FAT and exFAT, and NTFS through a driver that writes, were measured so. A file or a link: an empty
//! file of our own takes the name, exclusively, and the finished file is renamed onto it. A folder: nothing is at the
//! name, then the plain rename, which the system refuses onto a file and onto a folder with something in it.
//!
//! Both folders are opened once, and everything goes by them: a disk that goes meanwhile never turns into a folder of
//! the Mac's own. Each look holds on what a disk of either kind keeps: an item's inode, its kind, its size and its
//! date; an empty file renamed may have another inode (FAT), or keep its own (NTFS), so neither is taken for proof. No
//! file of anybody else's is removed or written over but in the instant between the last look at our empty file and
//! the rename (docs/restrictions/deletion-safety.md, "No half file under a real name").

use std::ffi::OsStr;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;

use commander_core::{RunTrace, TraceAct, TraceStep};
use rustix::fs::{AtFlags, FileType, Mode, OFlags, Stat, StatFs, fstat, fstatfs, openat, statat, statfs};
use rustix::io::Errno;

use super::{Looks, Removal, RenameError, Renames, folder_itself, remove_at, rename_plainly};
use crate::Admitted;
use crate::executor::temp_name::is_a_name_of_ours;
use crate::sidecar::{Clash, clash, holds_marks_at, is_marks_name, sidecar_of};
use crate::steps::{chose, of_errno, paths};

/// Whether the file system `fstatfs` or `statfs` named is one of `measured`.
fn is_one_of(stat: &StatFs, measured: &[&str]) -> bool {
    let name = stat.f_fstypename.map(i8::cast_unsigned);
    let name = name.split(|byte| *byte == 0).next().unwrap_or_default();
    measured.iter().any(|known| known.as_bytes() == name)
}

/// A name in a folder that is open.
pub(super) type At<'a> = (BorrowedFd<'a>, &'a OsStr);

impl Renames {
    /// Whether the file system of the opened `folder` is one of `measured`; an error when nobody can tell.
    pub(super) fn is_on(&self, folder: BorrowedFd<'_>, measured: &[&str]) -> Result<bool, Errno> {
        match self {
            Renames::System => Ok(is_one_of(&fstatfs(folder)?, measured)),
            #[cfg(test)]
            Renames::Plain(plain) => Ok(measured.contains(&plain.file_system()?)),
        }
    }

    /// As `is_on`, of the folder at `path` (`statfs`), for one that cannot be opened.
    pub(super) fn is_at(&self, path: &Path, measured: &[&str]) -> Result<bool, Errno> {
        match self {
            Renames::System => Ok(is_one_of(&statfs(path)?, measured)),
            #[cfg(test)]
            Renames::Plain(plain) => Ok(measured.contains(&plain.file_system()?)),
        }
    }

    /// What is at the name, never through a link; `None` when nothing is.
    pub(super) fn look(&self, at: At<'_>) -> Result<Option<Stat>, Errno> {
        match self {
            Renames::System => look(at),
            #[cfg(test)]
            Renames::Plain(plain) => plain.looked(|| look(at)),
        }
    }

    /// What the name would meet among the `._` files of its folder (`sidecar::clash`).
    fn clash(&self, at: At<'_>) -> io::Result<Option<Clash>> {
        match self {
            Renames::System => clash(at.0, at.1),
            #[cfg(test)]
            Renames::Plain(plain) => plain
                .looked(|| clash(at.0, at.1).map_err(|error| Errno::from_io_error(&error).unwrap_or(Errno::IO)))
                .map_err(io::Error::from),
        }
    }

    /// A new, empty file, opened; `EEXIST` when anything is at the name.
    fn make_empty(&self, at: At<'_>) -> Result<OwnedFd, Errno> {
        match self {
            Renames::System => make_empty(at),
            #[cfg(test)]
            Renames::Plain(plain) => plain.made(|| make_empty(at)),
        }
    }

    fn rename_plainly(&self, from: At<'_>, to: At<'_>) -> Result<(), Errno> {
        match self {
            Renames::System => rename_plainly(from, to),
            #[cfg(test)]
            Renames::Plain(plain) => plain.renamed(to, || rename_plainly(from, to)),
        }
    }

    fn remove_empty(&self, at: At<'_>) -> Result<(), Errno> {
        match self {
            Renames::System => remove_at(at.0, at.1, Removal::File),
            #[cfg(test)]
            Renames::Plain(plain) => plain.removed(|| remove_at(at.0, at.1, Removal::File)),
        }
    }
}

fn make_empty((folder, name): At<'_>) -> Result<OwnedFd, Errno> {
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    openat(folder, name, flags, Mode::from_raw_mode(0o600))
}

fn look((folder, name): At<'_>) -> Result<Option<Stat>, Errno> {
    match statat(folder, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => Ok(Some(stat)),
        Err(Errno::NOENT) => Ok(None),
        Err(errno) => Err(errno),
    }
}

/// What tells an item from another one.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Seen {
    kind: FileType,
    device: i32,
    inode: u64,
    size: i64,
    modified: (i64, i64),
}

impl Seen {
    fn of(stat: &Stat) -> Seen {
        Seen {
            kind: FileType::from_raw_mode(stat.st_mode),
            device: stat.st_dev,
            inode: stat.st_ino,
            size: stat.st_size,
            modified: (stat.st_mtime, stat.st_mtime_nsec),
        }
    }

    fn at(renames: &Renames, at: At<'_>) -> Result<Option<Seen>, Errno> {
        Ok(renames.look(at)?.as_ref().map(Seen::of))
    }

    fn is_empty_file(self) -> bool {
        self.kind == FileType::RegularFile && self.size == 0
    }
}

/// Our empty file, held open while it has the name: so no other file gets its inode, and the handle tells it.
struct Empty(OwnedFd);

impl Empty {
    /// `now` is this very file, and nobody wrote to it.
    fn is(&self, now: Seen) -> Result<bool, Errno> {
        let held = Seen::of(&fstat(&self.0)?);
        Ok(now.is_empty_file() && (now.device, now.inode) == (held.device, held.inode))
    }
}

/// On a volume with `._` files, before `rename_new` asks anything: the free name `to` is no `._x` whose `x` is there. A
/// name of ours is not looked at; one that is taken is the rename's `Exists`, as without `._` files.
pub(super) fn nothing_beside(renames: &Renames, to: &Admitted) -> Result<(), RenameError> {
    let Some((folder, name)) = place_of(to) else { return Err(io_error(Errno::INVAL)) };
    if is_a_name_of_ours(name) {
        return Ok(());
    }
    let folder = folder_itself(folder).map_err(io_error)?;
    let at = (folder.as_fd(), name);
    if Seen::at(renames, at).map_err(io_error)?.is_some() {
        return Ok(());
    }
    match renames.clash(at).map_err(RenameError::Io)? {
        Some(clash) => Err(RenameError::Sidecar(clash)),
        None => Ok(()),
    }
}

/// `rename_new` where the exclusive rename failed with `refused`, `ENOTSUP`, on any file system: the disk's answer
/// chooses the way, never its name. Where the folder of the new name cannot be opened, or is on another device than the
/// item by then, that error stays the answer. `looks`: as `rename_new` was told.
pub(super) fn take_name(
    renames: &Renames,
    trace: &RunTrace,
    (from, to): (&Admitted, &Admitted),
    refused: io::Error,
    looks: Looks,
) -> Result<(), RenameError> {
    trace.step(|| chose("plain-rename", "exclusive-unsupported", paths(&[from, to])));
    let (Some((from_folder, from_name)), Some((to_folder, to_name))) = (place_of(from), place_of(to)) else {
        return Err(RenameError::Io(refused));
    };
    let Ok(to_folder) = folder_itself(to_folder) else { return Err(RenameError::Io(refused)) };
    let from_folder = folder_itself(from_folder).map_err(io_error)?;
    let (from_at, to_at) = ((from_folder.as_fd(), from_name), (to_folder.as_fd(), to_name));
    let item = Seen::at(renames, from_at).map_err(io_error)?.ok_or_else(|| io_error(Errno::NOENT))?;
    // The refusal came from one disk, which held both: a folder of another one at the path by now gets nothing.
    if fstat(&to_folder).map_err(io_error)?.st_dev != item.device {
        return Err(RenameError::Io(refused));
    }
    // Only a name that is free is looked at: one that is taken is `Exists`, as without `._` files.
    if Seen::at(renames, to_at).map_err(io_error)?.is_some() {
        return Err(RenameError::Exists);
    }
    if looks == Looks::Everything && !is_a_name_of_ours(to_name) {
        // Before anything is made, and again so after `rename_new`'s look: a name `._x` would turn into the marks of
        // `x`.
        if let Some(clash) = renames.clash(to_at).map_err(RenameError::Io)? {
            return Err(RenameError::Sidecar(clash));
        }
    }
    let named = Named { trace, from, to };
    if item.kind == FileType::Directory {
        return name_folder(renames, &named, from_at, to_at);
    }
    let left = |errno: Errno| RenameError::LeftEmpty { path: to.path().to_path_buf(), error: errno.into() };
    name_file(renames, &named, (from_at, item), (to_at, looks), left)
}

pub(super) fn place_of(item: &Admitted) -> Option<(&Path, &OsStr)> {
    item.path().parent().zip(item.path().file_name())
}

pub(super) fn io_error(errno: Errno) -> RenameError {
    RenameError::Io(errno.into())
}

/// The item that takes a name by the way round, its run's journal and its two admitted paths.
struct Named<'a> {
    trace: &'a RunTrace,
    from: &'a Admitted,
    to: &'a Admitted,
}

impl Named<'_> {
    /// The plain rename, written.
    fn rename(&self, renames: &Renames, from: At<'_>, to: At<'_>) -> Result<(), Errno> {
        let answer = renames.rename_plainly(from, to);
        self.trace
            .step(|| TraceStep::new(TraceAct::Call("rename-plain"), paths(&[self.from, self.to]), of_errno(&answer)));
        answer
    }

    /// The empty file of ours that holds the name, written.
    fn make_empty(&self, renames: &Renames, to: At<'_>) -> Result<OwnedFd, Errno> {
        let made = renames.make_empty(to);
        self.trace.step(|| TraceStep::new(TraceAct::Call("make-empty"), paths(&[self.to]), of_errno(&made)));
        made
    }

    /// The removal of our empty file, written.
    fn remove_empty(&self, renames: &Renames, to: At<'_>) -> Result<(), Errno> {
        let removed = renames.remove_empty(to);
        self.trace.step(|| TraceStep::new(TraceAct::Call("remove"), paths(&[self.to]), of_errno(&removed)));
        removed
    }
}

/// Between the look and the rename an empty folder may be made at the name: it goes, and nothing else can.
fn name_folder(renames: &Renames, named: &Named<'_>, from: At<'_>, to: At<'_>) -> Result<(), RenameError> {
    if Seen::at(renames, to).map_err(io_error)?.is_some() {
        return Err(RenameError::Exists);
    }
    named.rename(renames, from, to).map_err(|errno| match errno {
        Errno::NOTDIR | Errno::NOTEMPTY | Errno::EXIST => RenameError::Exists,
        errno => io_error(errno),
    })
}

/// The file of marks `._N` of our own hidden file `N` removed, only when it holds marks.
///
/// A removal that fails has no line, as nothing here has a report: the deletion point answers for the rename alone,
/// which was done. What stays is the marks of a hidden name of ours, never a file of the user's, and nothing of the
/// user's is lost by it: a later run that meets it at `._._x` takes it for a file like any other. The removal is
/// written to the run's journal with the path beside `of`, the admitted path of `N`.
fn drop_marks_of_ours((folder, name): At<'_>, trace: &RunTrace, of: &Admitted) {
    let sidecar = sidecar_of(name);
    if holds_marks_at(folder, &sidecar) {
        // One that cannot be removed stays, with no line: see above.
        let removed = remove_at(folder, &sidecar, Removal::File);
        let path = || vec![of.path().with_file_name(&sidecar)];
        trace.step(|| TraceStep::new(TraceAct::Call("remove"), path(), of_errno(&removed)));
    }
}

/// `item` is what is at `from`; `left` is the failure that says that our empty file stays at `to`. `looks`: on a volume
/// without `._` files (`Looks::Nothing`) none is looked at.
fn name_file(
    renames: &Renames,
    named: &Named<'_>,
    (from, item): (At<'_>, Seen),
    (to, looks): (At<'_>, Looks),
    left: impl Fn(Errno) -> RenameError,
) -> Result<(), RenameError> {
    let empty = match named.make_empty(renames, to) {
        Ok(made) => Empty(made),
        Err(Errno::EXIST) => return Err(RenameError::Exists),
        Err(errno) => {
            // It may have been made all the same. Nothing was at the name a moment ago, so an empty file there is told;
            // no handle proves it ours, so it stays.
            let is_made = matches!(Seen::at(renames, to), Ok(Some(now)) if now.is_empty_file());
            return Err(if is_made { left(errno) } else { io_error(errno) });
        }
    };
    // The marks of our own hidden file would be carried to a name of marks, `._._x`, where nobody looks for them.
    if looks != Looks::Nothing && is_a_name_of_ours(from.1) && is_marks_name(to.1) {
        drop_marks_of_ours(from, named.trace, named.from);
    }
    // Dropped before the last look at our empty file, so that nothing else lies between that look and the rename.
    let is_ours = || Seen::at(renames, to).and_then(|now| now.map_or(Ok(false), |now| empty.is(now)));
    match is_ours() {
        Ok(true) => {}
        // Somebody took it: it is left.
        Ok(false) => return Err(RenameError::Exists),
        Err(errno) => return Err(left(errno)),
    }
    let Err(failed) = named.rename(renames, from, to) else {
        // The marks the system gave our empty file stay beside the hidden name: a file of marks has none of its own.
        if looks != Looks::Nothing && is_marks_name(from.1) && is_a_name_of_ours(to.1) {
            drop_marks_of_ours(to, named.trace, named.to);
        }
        return Ok(());
    };
    // It may have been done all the same: what is at the name is the finished file then.
    let is_there = Seen::at(renames, from).map(|now| now == Some(item));
    let ours = is_ours();
    // An empty file that was renamed may have any inode. One with something in it is not the empty one at the name.
    let may_be_finished = is_there == Ok(false) && (ours.is_err() || item.is_empty_file());
    if ours == Ok(false) || may_be_finished {
        return Err(io_error(failed));
    }
    let is_ours_for_sure = (is_there, ours) == (Ok(true), Ok(true));
    // A removal that answered an error may have been done too.
    let is_removed = || named.remove_empty(renames, to).is_ok() || Seen::at(renames, to) == Ok(None);
    if is_ours_for_sure && is_removed() {
        return Err(io_error(failed));
    }
    Err(left(failed))
}
