//! A conflict of a copy: an existing target asked about (a protected one asked first) or decided by an answer given
//! "for all", and what the decision does to it; the lock of an existing item, cleared only after a Replace answer.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io;
use std::ops::ControlFlow;
use std::os::fd::AsFd;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use commander_core::{
    ByteSize, CancelToken, ConflictDecision, ConflictPair, EntryKind, ItemFacts, MetadataFacts, NameSet,
    OperationError, Prefix, ProtectedDecision, REPORT_FAILED_NO_FREE_NAME, REPORT_FAILED_NOT_RENAMED,
    REPORT_FAILED_SPECIAL, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_NOT_OWNER, Text, Why, free_name,
};
use rustix::fs::{Mode, OFlags, fstat, open};

use super::make::taken_names;
use super::plan::PlannedAct;
use super::walk::{Found, FoundKind, Identity};
use super::{Run, name_of, said};
use crate::disk_copier::regular_file;
use crate::{PrefixError, is_prefix_of};

/// The owner's write bit.
const OWNER_WRITE: u32 = 0o200;

/// What to do with one existing target.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Resolution {
    /// Leave the incoming item out, with the report's words.
    Skip(Text),
    /// Fail the incoming item, with the report's words: no free name is left.
    Fail(Text),
    /// Write the incoming item in full, then swap it with the existing one; `unlock` when the user answered Replace
    /// for a locked existing item, whose lock is cleared only then, right before the swap.
    Replace {
        /// Clear the existing item's lock right before the swap.
        unlock: bool,
        /// The item the user answered about: anything else at the name by the swap is asked about again.
        answered: Identity,
    },
    /// Write the incoming item under this free name.
    KeepBoth(OsString),
    /// Give the existing item this free name, then write the incoming one as new.
    RenameExisting(OsString),
    /// Append to the existing file from this length, after its prefix is checked again.
    Resume(u64),
    /// Two folders: the incoming one's content goes into the existing one, each item asked on its own.
    Merge,
}

/// Asks (or applies a stored answer) and returns what to do with one existing target. Two folders merge without a
/// question; a FIFO, a socket or a device is left alone. The existing item is read with the copier: another user's is
/// skipped without a question, a locked or read-only one asks the protected question first; then the conflict's
/// question, Resume offered only when the existing file is a checked start of the incoming one.
pub(crate) fn decide(
    run: &mut Run<'_>,
    act: &PlannedAct,
    existing: &Found,
    more: bool,
) -> Result<Resolution, OperationError> {
    resolve(run, act, existing, more, true)
}

/// As `decide` for a move within one volume: the item is renamed, never appended to, so no prefix is checked and Resume
/// is never offered.
pub(crate) fn decide_moving(
    run: &mut Run<'_>,
    act: &PlannedAct,
    existing: &Found,
    more: bool,
) -> Result<Resolution, OperationError> {
    resolve(run, act, existing, more, false)
}

fn resolve(
    run: &mut Run<'_>,
    act: &PlannedAct,
    existing: &Found,
    more: bool,
    resumable: bool,
) -> Result<Resolution, OperationError> {
    if act.source.kind == FoundKind::Folder && existing.kind == FoundKind::Folder {
        return Ok(Resolution::Merge);
    }
    if existing.kind == FoundKind::Special {
        return Ok(Resolution::Skip(said(REPORT_FAILED_SPECIAL, &existing.path)));
    }
    let copier = run.ports.copier.as_ref();
    let there = copier.read_metadata(&existing.path).ok();
    let incoming = copier.read_metadata(&act.source.path).ok();
    let unlock = match protected_first(run, existing, &act.source.path, more)? {
        ControlFlow::Continue(unlock) => unlock,
        ControlFlow::Break(skip) => return Ok(skip),
    };
    let prefix = if resumable
        && existing.kind == FoundKind::File
        && act.source.kind == FoundKind::File
        && existing.size < act.source.size
    {
        match prefix_of(&existing.path, &act.source.path, existing.size, run.cancel) {
            Ok(prefix) => prefix,
            Err(PrefixError::Cancelled) => return Err(run.cancelled()),
            Err(PrefixError::Read(_)) => Prefix::NotChecked,
        }
    } else {
        Prefix::NotChecked
    };
    let pair = ConflictPair {
        existing: facts(existing, there.as_ref()),
        incoming: facts(&act.source, incoming.as_ref()),
        prefix,
    };
    let decision = run.policies.conflict(&pair, more, run.questions).map_err(|_| run.cancelled())?;
    resolution_of(decision, existing, unlock, &act.target, act.source.kind, &act.source.path)
}

/// What to do with the file `existing` a written text would take the name of: the protected question first (another
/// user's file skipped without a question), then the conflict's question with `incoming`, no Resume
/// (`Prefix::NotChecked`), no "for all" (`more` false). Merge and Resume never come back.
pub(crate) fn decide_written(
    run: &mut Run<'_>,
    existing: &Found,
    incoming: ItemFacts,
) -> Result<Resolution, OperationError> {
    let unlock = match protected_first(run, existing, &existing.path, false)? {
        ControlFlow::Continue(unlock) => unlock,
        ControlFlow::Break(skip) => return Ok(skip),
    };
    let there = run.ports.copier.read_metadata(&existing.path).ok();
    let pair = ConflictPair { existing: facts(existing, there.as_ref()), incoming, prefix: Prefix::NotChecked };
    let decision = run.policies.conflict(&pair, false, run.questions).map_err(|_| run.cancelled())?;
    resolution_of(decision, existing, unlock, &existing.path, FoundKind::File, &existing.path)
}

/// The protected question for `existing`, when it is protected, asked before the conflict's: `Break` with the skip of
/// the item `named` (another user's without a question), else `Continue` with whether a lock is to be cleared before
/// the swap.
fn protected_first(
    run: &mut Run<'_>,
    existing: &Found,
    named: &Path,
    more: bool,
) -> Result<ControlFlow<Resolution, bool>, OperationError> {
    let Some(why) = protection_of(&existing.path) else { return Ok(ControlFlow::Continue(false)) };
    match run.policies.protected(&existing.path, why, more, run.questions) {
        Ok(ProtectedDecision::Replace) => Ok(ControlFlow::Continue(why == Why::Locked)),
        Ok(ProtectedDecision::Skip) if why == Why::NotOwner => {
            Ok(ControlFlow::Break(Resolution::Skip(said(REPORT_SKIPPED_NOT_OWNER, named))))
        }
        Ok(ProtectedDecision::Skip) => Ok(ControlFlow::Break(Resolution::Skip(said(REPORT_SKIPPED_ANSWERED, named)))),
        Err(_) => Err(run.cancelled()),
    }
}

/// What the conflict's `decision` does to `existing`, for the incoming item of `kind` meant for `target`, the report's
/// words naming the item `named`.
fn resolution_of(
    decision: ConflictDecision,
    existing: &Found,
    unlock: bool,
    target: &Path,
    kind: FoundKind,
    named: &Path,
) -> Result<Resolution, OperationError> {
    Ok(match decision {
        ConflictDecision::Skip(Some(reason)) => Resolution::Skip(reason.text(&name_of(named))),
        ConflictDecision::Skip(None) => Resolution::Skip(said(REPORT_SKIPPED_ANSWERED, named)),
        ConflictDecision::Replace => Resolution::Replace { unlock, answered: existing.identity() },
        ConflictDecision::KeepBoth => match free(target, kind)? {
            Some(name) => Resolution::KeepBoth(name),
            None => Resolution::Fail(said(REPORT_FAILED_NO_FREE_NAME, named)),
        },
        ConflictDecision::RenameExisting => {
            let (Some(folder), Some(name)) = (existing.path.parent(), existing.path.file_name()) else {
                return Ok(Resolution::Fail(said(REPORT_FAILED_NO_FREE_NAME, named)));
            };
            renaming(name, existing.kind, &taken_names(folder)?, named)
        }
        ConflictDecision::Resume => Resolution::Resume(existing.size),
    })
}

/// Whether `existing` (shorter) is the start of `incoming`, both opened without following a link and read in blocks,
/// `cancel` between them.
pub(super) fn prefix_of(
    existing: &Path,
    incoming: &Path,
    len: u64,
    cancel: &CancelToken,
) -> Result<Prefix, PrefixError> {
    let open = |path| regular_file(path).map(File::from).map_err(|_| PrefixError::Read(io::ErrorKind::Other.into()));
    is_prefix_of(open(existing)?, open(incoming)?, len, cancel)
}

/// Clears `UF_IMMUTABLE` on `path`, opened as itself (a link is never followed); the flags it had.
pub(crate) fn clear_lock(path: &Path) -> io::Result<u32> {
    let item = open_as_itself(path)?;
    let flags = fstat(&item).map_err(io::Error::from)?.st_flags;
    commander_macos::set_flags(item.as_fd(), flags & !commander_macos::UF_IMMUTABLE)?;
    Ok(flags)
}

/// Sets `flags` back on `path`, opened as itself.
pub(crate) fn restore_flags(path: &Path, flags: u32) -> io::Result<()> {
    commander_macos::set_flags(open_as_itself(path)?.as_fd(), flags)
}

fn open_as_itself(path: &Path) -> io::Result<std::os::fd::OwnedFd> {
    let flags = OFlags::RDONLY | OFlags::SYMLINK | OFlags::NONBLOCK | OFlags::CLOEXEC;
    open(path, flags, Mode::empty()).map_err(io::Error::from)
}

/// Why the existing item at `path` is protected, its owner, flags and mode read with `symlink_metadata` (no read
/// access needed, so an item the user cannot read is still judged). One whose metadata cannot be read at all is asked
/// as read-only: never replaced without the protected question.
pub(crate) fn protection_of(path: &Path) -> Option<Why> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            protection(metadata.uid(), metadata.st_flags(), metadata.mode(), commander_macos::effective_uid())
        }
        Err(_) => Some(Why::ReadOnly),
    }
}

/// Why an item of `owner`, `flags` and `mode` is protected for the user `me`: another user's first (skipped without a
/// question), then locked, then read-only.
fn protection(owner: u32, flags: u32, mode: u32, me: u32) -> Option<Why> {
    if owner != me {
        Some(Why::NotOwner)
    } else if commander_macos::is_locked(flags) {
        Some(Why::Locked)
    } else if mode & OWNER_WRITE == 0 {
        Some(Why::ReadOnly)
    } else {
        None
    }
}

/// What the question says of one item: its lossy name, kind, a file's size and the modification date read back.
fn facts(found: &Found, metadata: Option<&MetadataFacts>) -> ItemFacts {
    let kind = found.kind.entry_kind();
    ItemFacts {
        name: name_of(&found.path),
        kind,
        size: (found.kind == FoundKind::File).then(|| ByteSize::new(found.size)),
        modified: metadata.and_then(|metadata| metadata.modified),
    }
}

/// A free name for the incoming item at `path` in its folder, the folder's names read now; a name that is not UTF-8
/// numbers its lossy text (the new item's name only; the exclusive rename refuses a clash).
fn free(path: &Path, kind: FoundKind) -> Result<Option<OsString>, OperationError> {
    let Some(folder) = path.parent() else { return Ok(None) };
    let taken = taken_names(folder)?;
    Ok(free_name(&name_of(path), entry_kind(kind), &taken).map(OsString::from))
}

/// Rename the existing for the user's item named `existing`: its exact name numbered. A name that is not UTF-8 is never
/// renamed to a numbered lossy text: the incoming item fails (`core.report.failed.not-renamed`), as it does when no
/// number is left (`core.report.failed.no-free-name`).
fn renaming(existing: &OsStr, kind: FoundKind, taken: &NameSet, incoming: &Path) -> Resolution {
    let Some(name) = existing.to_str() else {
        return Resolution::Fail(said(REPORT_FAILED_NOT_RENAMED, incoming));
    };
    match free_exact(name, kind, taken) {
        Some(name) => Resolution::RenameExisting(name),
        None => Resolution::Fail(said(REPORT_FAILED_NO_FREE_NAME, incoming)),
    }
}

/// `name`, an exact UTF-8 name of the user's item, numbered until free in `taken`.
pub(super) fn free_exact(name: &str, kind: FoundKind, taken: &NameSet) -> Option<OsString> {
    free_name(name, entry_kind(kind), taken).map(OsString::from)
}

fn entry_kind(kind: FoundKind) -> EntryKind {
    if kind == FoundKind::Folder { EntryKind::Folder } else { EntryKind::File }
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    fn taken(names: &[&str]) -> NameSet {
        NameSet::new(names.iter().map(|name| (*name).to_owned()))
    }

    mod negative {
        use super::*;

        #[test]
        fn a_name_that_is_not_utf8_is_never_renamed() {
            let resolution =
                renaming(OsStr::from_bytes(b"a\xff.txt"), FoundKind::File, &taken(&[]), Path::new("/d/a.txt"));

            assert_eq!(resolution, Resolution::Fail(said(REPORT_FAILED_NOT_RENAMED, Path::new("/d/a.txt"))));
        }

        #[test]
        fn another_users_item_is_protected_first() {
            let locked = commander_macos::UF_IMMUTABLE;

            assert_eq!(protection(501, locked, 0o444, 502), Some(Why::NotOwner));
        }

        #[test]
        fn a_locked_item_is_protected_before_a_read_only_one() {
            assert_eq!(protection(501, commander_macos::UF_IMMUTABLE, 0o444, 501), Some(Why::Locked));
        }

        #[test]
        fn an_item_without_the_owners_write_bit_is_read_only() {
            assert_eq!(protection(501, 0, 0o000, 501), Some(Why::ReadOnly));
        }

        #[test]
        fn an_item_whose_metadata_cannot_be_read_is_protected() {
            let sandbox = crate::test_sandbox::test_sandbox();

            assert_eq!(protection_of(&sandbox.path("home/missing.txt")), Some(Why::ReadOnly));
        }

        #[test]
        fn no_number_left_fails() {
            let resolution =
                renaming(OsStr::new("a (9999).txt"), FoundKind::File, &taken(&[]), Path::new("/d/a (9999).txt"));

            assert_eq!(resolution, Resolution::Fail(said(REPORT_FAILED_NO_FREE_NAME, Path::new("/d/a (9999).txt"))));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_owners_writable_item_is_not_protected() {
            assert_eq!(protection(501, 0, 0o644, 501), None);
        }

        #[test]
        fn the_exact_name_is_numbered() {
            let resolution =
                renaming(OsStr::new("a.txt"), FoundKind::File, &taken(&["a.txt", "a (2).txt"]), Path::new("/d/a.txt"));

            assert_eq!(resolution, Resolution::RenameExisting(OsString::from("a (3).txt")));
        }
    }
}
