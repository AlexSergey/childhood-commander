//! A change of case read back. A disk may answer the plain rename onto another case of an item's own name as done and
//! keep the old case (NTFS through a driver that writes, measured): what the folder lists is read, by the folder opened
//! for it. One the disk did not take goes by a free hidden name of ours, each step `rename_new`, which never replaces,
//! and is read back again; else the item gets its first name back, and the answer says where it is when it could not.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use commander_core::RunTrace;
use rustix::fs::{AtFlags, Dir, statat};
use rustix::io::Errno;

use super::by_name::{io_error, place_of};
use super::{RenameError, Renames, folder_itself, rename_new};
use crate::Admitted;
use crate::executor::walk::Itself;
use crate::steps::{chose, paths};

/// How the folder lists the item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Listed {
    /// Under its first name, spelled as it was.
    AsItWas,
    /// Not under its first name, and the new one is the item: the disk changed the name, to the new case or to its own
    /// spelling of it (another Unicode form).
    Changed,
    /// Neither name is the item any more.
    Elsewhere,
}

/// After the plain rename of `from` onto `to`, another case of its name, which answered done. `item`: the item as it
/// was right before. `aside` gives a free hidden name in its folder.
pub(super) fn read_back(
    renames: &Renames,
    trace: &RunTrace,
    (from, to): (&Admitted, &Admitted),
    sidecars: bool,
    item: &Itself,
    aside: impl FnOnce() -> Option<Admitted>,
) -> Result<(), RenameError> {
    // A folder nobody could read again: the change is not said done.
    match listed(from, to, item).map_err(io_error)? {
        Listed::Changed => return Ok(()),
        Listed::AsItWas => {}
        Listed::Elsewhere => return Err(io_error(Errno::NOENT)),
    }
    trace.step(|| chose("case-by-hidden-name", "case-not-taken", paths(&[from, to])));
    let Some(hidden) = aside() else { return Err(not_taken(None, Vec::new())) };
    let mut empty = Vec::new();
    let mut step = |from: &Admitted, to: &Admitted| match rename_new(renames, trace, from, to, sidecars) {
        Ok(()) => true,
        Err(error) => {
            if let RenameError::LeftEmpty { path, .. } = error {
                empty.push(path);
            }
            false
        }
    };
    let is_aside = step(from, &hidden);
    if is_aside && step(&hidden, to) {
        match listed(from, to, item) {
            Ok(Listed::Changed) if empty.is_empty() => return Ok(()),
            Ok(Listed::AsItWas) => return Err(not_taken(None, empty)),
            // Looked for below.
            Ok(Listed::Changed | Listed::Elsewhere) | Err(_) => {}
        }
    }
    put_back(renames, trace, (from, to, &hidden), (sidecars, is_aside), item, empty)
}

/// The answer that the disk did not take the case: the item is at `kept` when not at its first name, and `empty` names
/// the empty files of ours the steps left.
fn not_taken(kept: Option<&Admitted>, empty: Vec<PathBuf>) -> RenameError {
    RenameError::CaseNotTaken { kept: kept.map(|kept| kept.path().to_path_buf()), empty }
}

/// A step of the way by the hidden name failed, or was not read back: the item, wherever it is now, gets its first name
/// back. Called done only where it is listed under its new name after all, and no empty file of ours stays. Once it
/// went aside (`is_aside`), or anything is at the hidden name, an end that does not find it at its first or its new
/// name points to the hidden one.
fn put_back(
    renames: &Renames,
    trace: &RunTrace,
    (from, to, hidden): (&Admitted, &Admitted, &Admitted),
    (sidecars, is_aside): (bool, bool),
    item: &Itself,
    mut empty: Vec<PathBuf>,
) -> Result<(), RenameError> {
    // An empty file of ours that stays at the hidden name is never taken for the item.
    let is_ours = empty.iter().any(|path| path == hidden.path());
    match if is_ours { Ok(false) } else { is_at(hidden.path(), item) } {
        Ok(true) => {}
        // The hidden name cannot be looked at: the item may be there.
        Err(()) => return Err(not_taken(Some(hidden), empty)),
        Ok(false) => {
            let is_aside = is_aside || !is_ours && Itself::there(hidden.path()).map_or(true, |now| now.is_some());
            return match listed(from, to, item) {
                Ok(Listed::Changed) if empty.is_empty() => Ok(()),
                // Done, but an empty file of ours stays: it has its line, and the change is not said done.
                Ok(Listed::Changed) => Err(not_taken(Some(to), empty)),
                Ok(Listed::AsItWas) => Err(not_taken(None, empty)),
                Ok(Listed::Elsewhere) | Err(_) if is_aside => Err(not_taken(Some(hidden), empty)),
                Ok(Listed::Elsewhere) => Err(io_error(Errno::NOENT)),
                Err(errno) => Err(io_error(errno)),
            };
        }
    }
    // The way back never replaces: an item of another program's that took the name meanwhile stays.
    let back = rename_new(renames, trace, hidden, from, sidecars);
    let is_back = || is_at(hidden.path(), item) == Ok(false) && is_at(from.path(), item) == Ok(true);
    let kept = if back.is_ok() || is_back() { None } else { Some(hidden) };
    if let Err(RenameError::LeftEmpty { path, .. }) = back {
        empty.push(path);
    }
    Err(not_taken(kept, empty))
}

/// Whether what is at `path` is `item`; `Err` when nobody can look.
fn is_at(path: &Path, item: &Itself) -> Result<bool, ()> {
    let now = Itself::there(path).map_err(|_| ())?;
    Ok(now.is_some_and(|now| is(&now, item)))
}

/// `now` is `item`, renamed or not: an empty file on FAT gets another inode at a rename.
fn is(now: &Itself, item: &Itself) -> bool {
    now.identity() == item.identity() || now.is_renamed_from(item)
}

/// How the folder of `from` lists `item`, whose name was `from` and is to be `to`, read by the folder opened.
fn listed(from: &Admitted, to: &Admitted, item: &Itself) -> Result<Listed, Errno> {
    let ((folder, old), (_, new)) = (place_of(from).ok_or(Errno::INVAL)?, place_of(to).ok_or(Errno::INVAL)?);
    let opened = folder_itself(folder)?;
    let is_item = |name: &OsStr| match statat(&opened, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => Ok(is(&Itself::of_stat(&stat), item)),
        Err(Errno::NOENT) => Ok(false),
        Err(errno) => Err(errno),
    };
    let mut has_old = false;
    for entry in Dir::read_from(&opened)? {
        has_old |= OsStr::from_bytes(entry?.file_name().to_bytes()) == old;
    }
    Ok(if has_old && is_item(old)? {
        Listed::AsItWas
    } else if is_item(new)? {
        Listed::Changed
    } else {
        Listed::Elsewhere
    })
}
