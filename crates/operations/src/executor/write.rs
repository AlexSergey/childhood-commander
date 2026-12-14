//! A written text (a saved list): every line and its `\n` written under a temporary name in the folder, then given its
//! name by the exclusive rename or, after the conflict question answered Replace, by the swap, the old file put away
//! through the deletion point once the new one is on the disk for good. A folder or a link at the name refuses the run;
//! no link is ever followed.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::Path;

use commander_core::{
    ByteSize, CommandError, DestinationLimits, EntryKind, ItemFacts, LineKind, Location, OPERATION_REFUSED_NOT_A_FILE,
    OPERATION_REFUSED_READ_ONLY, OperationError, OperationReport, Phase, REPORT_FAILED_EXISTS, REPORT_KEPT_TEMPORARY,
    Text, TextArg, core_text,
};
use rustix::fs::{Mode, OFlags, open, openat};
use rustix::io::Errno;

use super::conflict::{Resolution, clear_lock, decide_written, restore_flags};
use super::copy::{ItemFailure, OldItem, Placed, not_on_disk, put_away, rename_existing};
use super::make::{a_folder_not_a_link, unreadable};
use super::temp_name::temp_name;
use super::walk::{Found, FoundKind, Identity, look};
use super::{Run, name_of, said};
use crate::deletion::{self, Removal, RenameError, rename_new, swap};
use crate::disk_copier::{errno_error, io_error};
use crate::system::settled;
use crate::{Admitted, Role};

/// How the written temporary file takes its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// The exclusive rename onto a free name.
    New,
    /// The swap with the file the user answered Replace for (`answered`), its lock cleared first when `unlock`.
    Replace { unlock: bool, answered: Identity },
}

/// Writes `lines`, each followed by `\n`, as the file `name` in `parent`: under a temporary name, then renamed into
/// place; an existing file is asked about first. Lands on the written name.
pub(crate) fn run(
    run: &mut Run<'_>,
    parent: &Location,
    name: &str,
    lines: &[String],
) -> Result<OperationReport, OperationError> {
    run.tell(Phase::Planning, None);
    let folder = parent.path.as_path();
    let named = folder.join(name);
    // The walk to the name refuses a link on the way.
    run.admit(&named, Role::New)?;
    a_folder_not_a_link(folder)?;
    let facts = run.ports.volumes.facts(folder).map_err(|_| unreadable(folder, ErrorKind::Other))?;
    if facts.read_only {
        return Err(OperationError::Refused { reason: core_text(OPERATION_REFUSED_READ_ONLY) });
    }
    facts.limits.check_name(name).map_err(|problem| OperationError::Refused { reason: problem.text(name) })?;
    let bytes = text_of(lines);
    let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let (target, placement) = match look(&named) {
        Err(error) if error.kind() == ErrorKind::NotFound => (named, Placement::New),
        Err(error) => return Err(unreadable(&named, error.kind())),
        Ok(found) if found.kind == FoundKind::File => {
            run.tell(Phase::Confirming, None);
            let size = Some(ByteSize::new(length));
            let incoming = ItemFacts { name: name.to_owned(), kind: EntryKind::File, size, modified: None };
            match decide_written(run, &found, incoming)? {
                Resolution::Skip(text) => {
                    run.line(LineKind::Skipped, text);
                    return Ok(run.report.clone());
                }
                Resolution::Fail(text) => return Err(failed(run, text)),
                Resolution::KeepBoth(free) => (folder.join(free), Placement::New),
                Resolution::RenameExisting(free) => {
                    rename_existing(run, &mut Placed::new(), &named, &folder.join(free))
                        .map_err(|failure| ended(run, folder, failure))?;
                    (named, Placement::New)
                }
                Resolution::Replace { unlock, answered } => (named, Placement::Replace { unlock, answered }),
                Resolution::Merge | Resolution::Resume(_) => return Err(failed(run, CommandError::Internal.text())),
            }
        }
        // A folder, a link (never followed) or a special file: never written over.
        Ok(_) => return Err(OperationError::Refused { reason: said(OPERATION_REFUSED_NOT_A_FILE, &named) }),
    };
    run.stop_if_cancelled()?;
    run.tell(Phase::Acting, target.file_name());
    let temp = temporary(run, folder, name, &bytes, &facts.limits).map_err(|error| refused(run, folder, error))?;
    run.report.bytes_done = ByteSize::new(length);
    place(run, &temp, &target, placement).map_err(|error| refused(run, folder, error))?;
    run.report.items_done = 1;
    run.report.land_on = target.file_name().map(OsStr::to_os_string);
    Ok(run.report.clone())
}

/// Every line followed by `\n`.
fn text_of(lines: &[String]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(lines.iter().map(|line| line.len() + 1).sum());
    for line in lines {
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
    }
    bytes
}

/// `bytes` written in full, synced and closed under a free temporary name of `name` in `folder`: created exclusively
/// (never following a link) in the folder opened as itself, `n` grown while the name is someone else's. A failed write
/// removes what it made through the deletion point.
fn temporary(
    run: &mut Run<'_>,
    folder: &Path,
    name: &str,
    bytes: &[u8],
    limits: &DestinationLimits,
) -> Result<Admitted, OperationError> {
    let opened = open(folder, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty());
    let at = opened.map_err(|errno| failed(run, errno_error(errno).text(name)))?;
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut n: u32 = 1;
    loop {
        let temp_name = temp_name(OsStr::new(name), run.number, n, limits);
        let temp = run.admit(&folder.join(&temp_name), Role::New)?;
        let fd = match openat(&at, temp_name.as_os_str(), flags, Mode::from_raw_mode(0o666)) {
            Ok(fd) => fd,
            // Someone else's item at that name: never written to, never removed.
            Err(Errno::EXIST) => {
                n = n.checked_add(1).ok_or_else(|| failed(run, errno_error(Errno::EXIST).text(name)))?;
                continue;
            }
            Err(errno) => return Err(failed(run, errno_error(errno).text(name))),
        };
        let mut file = File::from(fd);
        let written = file.write_all(bytes).and_then(|()| settled(run.system, &file));
        drop(file);
        if let Err(error) = written {
            discard(run, &temp, &folder.join(name));
            return Err(failed(run, io_error(&error).text(name)));
        }
        return Ok(temp);
    }
}

/// The written temporary file given the name `target`: the exclusive rename, or the swap of a Replace with the file the
/// user answered about, still there (its lock cleared only now, set back on a failed swap), the old file then put away
/// through the deletion point once the folder is on the disk for good, else kept. A failure before the placing removes
/// the temporary file.
fn place(run: &mut Run<'_>, temp: &Admitted, target: &Path, placement: Placement) -> Result<(), OperationError> {
    let Placement::Replace { unlock, answered } = placement else {
        let placed = run.admit(target, Role::New).and_then(|to| {
            rename_new(temp, &to).map_err(|error| match error {
                RenameError::Exists => failed(run, said(REPORT_FAILED_EXISTS, target)),
                RenameError::Io(error) => failed(run, io_error(&error).text(&name_of(target))),
            })
        });
        return placed.map_err(|error| discarded(run, temp, target, error));
    };
    if !look(target).is_ok_and(|now| now.identity() == answered) {
        let error = failed(run, said(REPORT_FAILED_EXISTS, target));
        return Err(discarded(run, temp, target, error));
    }
    let to = run.admit(target, Role::Existing).map_err(|error| discarded(run, temp, target, error))?;
    let new = match look(temp.path()) {
        Ok(new) => Found { path: target.to_path_buf(), ..new },
        Err(error) => {
            let error = failed(run, io_error(&error).text(&name_of(target)));
            return Err(discarded(run, temp, target, error));
        }
    };
    let locked = match unlock.then(|| clear_lock(target)).transpose() {
        Ok(locked) => locked,
        Err(error) => {
            let error = failed(run, io_error(&error).text(&name_of(target)));
            return Err(discarded(run, temp, target, error));
        }
    };
    if let Err(error) = swap(temp, &to) {
        if let Some(flags) = locked {
            let _ = restore_flags(target, flags);
        }
        let error = match error {
            RenameError::Exists => failed(run, said(REPORT_FAILED_EXISTS, target)),
            RenameError::Io(error) => failed(run, io_error(&error).text(&name_of(target))),
        };
        return Err(discarded(run, temp, target, error));
    }
    let old = OldItem::swapped(temp.path(), target, Removal::File, locked);
    let folder = target.parent().unwrap_or(target);
    let is_replaced = not_on_disk(run, folder, &BTreeSet::new()).is_empty() && look(target).is_ok_and(|now| now == new);
    put_away(run, &mut Placed::new(), &old, is_replaced);
    Ok(())
}

/// The temporary file removed after `error`, handed back with the report so far (a temporary file that stays has its
/// line in it).
fn discarded(run: &mut Run<'_>, temp: &Admitted, target: &Path, error: OperationError) -> OperationError {
    discard(run, temp, target);
    match error {
        OperationError::Failed { reason, .. } => failed(run, reason),
        other => other,
    }
}

/// The temporary file of `target` removed through the deletion point; one that stays is never left in silence: a line
/// names its hidden path.
fn discard(run: &mut Run<'_>, temp: &Admitted, target: &Path) {
    if deletion::remove(temp, Removal::File).is_err() && look(temp.path()).is_ok() {
        let at = TextArg::Path(temp.path().to_string_lossy().into_owned());
        run.has_changed = true;
        run.line(LineKind::Failed, said(REPORT_KEPT_TEMPORARY, target).with("kept", at));
    }
}

/// The run's end for a failure inside the act: a refusal stays one while nothing was changed, a cancel ends it
/// `Cancelled`, anything else fails it with its words.
fn ended(run: &Run<'_>, folder: &Path, failure: ItemFailure) -> OperationError {
    match failure {
        ItemFailure::Fail(text) | ItemFailure::Skip(text) => failed(run, text),
        ItemFailure::Refused(reason) => run.refused(reason, folder),
        ItemFailure::Cancelled | ItemFailure::Taken => run.cancelled(),
    }
}

/// `error`, but a refusal after the existing file was renamed, or while a temporary file stays, ends the run failed.
fn refused(run: &Run<'_>, folder: &Path, error: OperationError) -> OperationError {
    match error {
        OperationError::Refused { reason } => run.refused(reason, folder),
        other => other,
    }
}

/// `Failed` with `reason` and the report so far.
fn failed(run: &Run<'_>, reason: Text) -> OperationError {
    OperationError::Failed { reason, report: Box::new(run.report.clone()) }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use commander_testing::apfs_volume;

    use super::*;
    use crate::executor::test_run::with_run;
    use crate::test_sandbox::test_sandbox;

    mod negative {
        use super::*;

        #[test]
        fn a_temporary_name_already_there_is_never_written_to() {
            let sandbox = test_sandbox();
            let home = sandbox.path("home");
            fs::write(home.join(".selection.txt.ccpart-1-1"), "theirs").unwrap();

            let temp = with_run(&sandbox, Vec::new(), |run| {
                temporary(run, &home, "selection.txt", b"a\n", &apfs_volume(1).limits).unwrap()
            });

            assert_eq!(fs::read_to_string(home.join(".selection.txt.ccpart-1-1")).unwrap(), "theirs");
            assert_eq!(temp.path(), home.join(".selection.txt.ccpart-1-2"));
            assert_eq!(fs::read_to_string(temp.path()).unwrap(), "a\n");
        }

        #[test]
        fn a_link_at_the_temporary_name_is_never_followed() {
            let sandbox = test_sandbox();
            let home = sandbox.path("home");
            symlink(home.join("a.txt"), home.join(".selection.txt.ccpart-1-1")).unwrap();
            let before = fs::read(home.join("a.txt")).unwrap();

            let temp = with_run(&sandbox, Vec::new(), |run| {
                temporary(run, &home, "selection.txt", b"a\n", &apfs_volume(1).limits).unwrap()
            });

            assert_eq!(fs::read(home.join("a.txt")).unwrap(), before);
            assert_eq!(temp.path(), home.join(".selection.txt.ccpart-1-2"));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn every_line_ends_with_a_line_end() {
            assert_eq!(text_of(&["a.txt".to_owned(), "b c".to_owned()]), b"a.txt\nb c\n");
            assert_eq!(text_of(&[]), b"");
        }

        #[test]
        fn the_temporary_file_holds_every_byte_under_a_hidden_name() {
            let sandbox = test_sandbox();
            let home = sandbox.path("home");

            let temp = with_run(&sandbox, Vec::new(), |run| {
                temporary(run, &home, "selection.txt", b"a\nb\n", &apfs_volume(1).limits).unwrap()
            });

            assert_eq!(temp.path(), home.join(".selection.txt.ccpart-1-1"));
            assert_eq!(fs::read_to_string(temp.path()).unwrap(), "a\nb\n");
        }
    }
}
