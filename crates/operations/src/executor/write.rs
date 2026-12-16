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
    OPERATION_REFUSED_READ_ONLY, OperationError, OperationReport, Phase, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS,
    Text, core_text,
};
use rustix::fs::{Mode, OFlags, open, openat};
use rustix::io::Errno;

use super::conflict::{Resolution, decide_written, still_taken, unlocked};
use super::copy::{ItemFailure, OldItem, Placed, Stopped, free_aside, not_on_disk, put_away, rename_existing, stopped};
use super::make::{a_folder_not_a_link, unreadable};
use super::ours::{Ours, discard};
use super::temp_name::temp_name;
use super::walk::{FoundKind, Itself, look, renamed_to};
use super::{Run, folder_of, name_of, said};
use crate::deletion::{RenameError, rename_new, swap};
use crate::disk_copier::{errno_error, io_error};
use crate::sidecar::left_beside;
use crate::system::settled;
use crate::{Admitted, Role};

/// How the written temporary file takes its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// The exclusive rename onto a free name.
    New,
    /// The swap with the file the user answered Replace for (`answered`), its lock cleared first when `unlock`.
    Replace { unlock: bool, answered: Itself },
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
    let (facts, disk) = run.facts_and_disk(folder).map_err(|_| unreadable(folder, ErrorKind::Other))?;
    if facts.read_only {
        return Err(OperationError::Refused { reason: core_text(OPERATION_REFUSED_READ_ONLY) });
    }
    facts.limits.check_name(name).map_err(|problem| OperationError::Refused { reason: problem.text(name) })?;
    run.device = Some(disk);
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
                Resolution::RenameExisting { name: free, answered } => {
                    rename_existing(run, &mut Placed::new(), (&named, answered), &folder.join(free))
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
    run.trace.next_item();
    run.tell(Phase::Acting, target.file_name());
    let (temp, ours) =
        temporary(run, folder, name, &bytes, &facts.limits).map_err(|error| refused(run, folder, error))?;
    run.report.bytes_done = ByteSize::new(length);
    place(run, (&temp, ours), &target, placement, &facts.limits).map_err(|error| refused(run, folder, error))?;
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

/// `bytes` written in full and synced under a free temporary name of `name` in `folder`: created exclusively
/// (never following a link) in the folder opened as itself, `n` grown while the name is someone else's. A failed write
/// removes what it made through the deletion point. The file is held open until it has its name.
fn temporary(
    run: &mut Run<'_>,
    folder: &Path,
    name: &str,
    bytes: &[u8],
    limits: &DestinationLimits,
) -> Result<(Admitted, Ours), OperationError> {
    let opened = open(folder, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty());
    let at = opened.map_err(|errno| failed(run, errno_error(errno).text(name)))?;
    let flags = OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut n: u32 = 1;
    loop {
        let temp_name = temp_name(OsStr::new(name), run.number, n, limits);
        let temp = run.admit(&folder.join(&temp_name), Role::New)?;
        run.still_on_the_disk(folder)?;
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
        let mut ours = Ours::of(file, temp.path());
        if let Err(error) = written.and_then(|()| ours.is_whole_now()) {
            discard(run, &folder.join(name), &temp, Some(ours));
            return Err(failed(run, io_error(&error).text(name)));
        }
        return Ok((temp, ours));
    }
}

/// The written temporary file given the name `target`: the exclusive rename, or the swap of a Replace with the file the
/// user answered about, still as it was (its lock cleared only now, set back on a failed swap), the old file then put
/// away through the deletion point once the folder is on the disk for good, else kept. A failure before the placing
/// removes the temporary file; one that left the old file aside has its line, and the list is saved when it has the name.
fn place(
    run: &mut Run<'_>,
    (temp, ours): (&Admitted, Ours),
    target: &Path,
    placement: Placement,
    limits: &DestinationLimits,
) -> Result<(), OperationError> {
    let before = match Itself::at(temp.path()) {
        Ok(before) if ours.is(&before, &run.trace) => before,
        // Another file came to the hidden name: it is neither renamed nor removed.
        looked => {
            let reason = looked
                .map_or_else(|error| io_error(&error).text(&name_of(target)), |_| said(REPORT_FAILED_CHANGED, target));
            let error = failed(run, reason);
            return Err(discarded(run, (temp, ours), target, error));
        }
    };
    let sidecars = run.sidecars_of(target);
    let Placement::Replace { unlock, answered } = placement else {
        let placed = run.admit(target, Role::New).and_then(|to| {
            run.still_on_the_disk(folder_of(target))?;
            rename_new(run.renames, &run.trace, temp, &to, sidecars).map_err(|error| not_placed(run, error, target))
        });
        return placed.map_err(|error| discarded(run, (temp, ours), target, error));
    };
    let taken = || still_taken(target, target, Some(&answered));
    if Itself::at(target).ok() != Some(answered) {
        let error = failed(run, taken());
        return Err(discarded(run, (temp, ours), target, error));
    }
    // The system would remove a file `._x` of the user's with the old `x`.
    if let Some(text) = sidecars.then(|| left_beside(target)).flatten() {
        let error = failed(run, text);
        return Err(discarded(run, (temp, ours), target, error));
    }
    let to =
        match run.admit(target, Role::Existing).and_then(|to| run.still_on_the_disk(folder_of(target)).map(|()| to)) {
            Ok(to) => to,
            Err(error) => return Err(discarded(run, (temp, ours), target, error)),
        };
    let unlocked = unlocked(run.system, target, &answered, unlock).map(|unlocked| unlocked.ready_or_said(run, target));
    let (was, locked) = match unlocked {
        Ok(Some(unlocked)) => unlocked,
        Ok(None) => {
            let error = failed(run, taken());
            return Err(discarded(run, (temp, ours), target, error));
        }
        Err(error) => {
            let error = failed(run, io_error(&error).text(&name_of(target)));
            return Err(discarded(run, (temp, ours), target, error));
        }
    };
    if let Err(error) = swap(run.renames, &run.trace, temp, &to, &was, sidecars, || free_aside(run, target, limits)) {
        let placed = &mut Placed::new();
        let reason = match stopped(run, placed, error, (temp.path(), &before), (target, &was, locked)) {
            Stopped::Placed => return Ok(()),
            Stopped::Done(error) => {
                put_away(run, placed, &OldItem::swapped(temp.path(), target, &was, locked), false);
                return Err(failed(run, error.text(&name_of(target))));
            }
            // What is at the temporary name may be the old list.
            Stopped::Unknown(error) => return Err(failed(run, error.text(&name_of(target)))),
            Stopped::Taken => taken(),
            Stopped::Unchanged(error) | Stopped::Failed(error) => error.text(&name_of(target)),
            Stopped::Sidecar(clash) => clash.text(&name_of(target)),
        };
        let error = failed(run, reason);
        return Err(discarded(run, (temp, ours), target, error));
    }
    let new = renamed_to(target, &before);
    let old = OldItem::swapped(temp.path(), target, &was, locked);
    let folder = folder_of(target);
    let is_replaced =
        not_on_disk(run, folder, &BTreeSet::new()).is_empty() && look(target).is_ok_and(|now| now.is_still(&new));
    put_away(run, &mut Placed::new(), &old, is_replaced);
    Ok(())
}

/// The run's end when the list did not get the name `target`.
fn not_placed(run: &mut Run<'_>, error: RenameError, target: &Path) -> OperationError {
    let reason = match error {
        RenameError::Exists => said(REPORT_FAILED_EXISTS, target),
        RenameError::Sidecar(clash) => clash.text(&name_of(target)),
        error => run.not_renamed(error).text(&name_of(target)),
    };
    failed(run, reason)
}

/// The temporary file removed after `error`, handed back with the report so far (a temporary file that stays has its
/// line in it).
fn discarded(
    run: &mut Run<'_>,
    (temp, ours): (&Admitted, Ours),
    target: &Path,
    error: OperationError,
) -> OperationError {
    discard(run, target, temp, Some(ours));
    match error {
        OperationError::Failed { reason, .. } => failed(run, reason),
        other => other,
    }
}

/// The run's end for a failure inside the act: a refusal stays one while nothing was changed, a cancel ends it
/// `Cancelled`, anything else fails it with its words.
fn ended(run: &Run<'_>, folder: &Path, failure: ItemFailure) -> OperationError {
    match failure {
        ItemFailure::Fail(text) | ItemFailure::Skip(text) => failed(run, text),
        ItemFailure::Refused(reason) => run.refused(reason, folder),
        ItemFailure::Gone => run.gone(),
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

            let (temp, _) = with_run(&sandbox, Vec::new(), |run| {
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

            let (temp, _) = with_run(&sandbox, Vec::new(), |run| {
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

            let (temp, _) = with_run(&sandbox, Vec::new(), |run| {
                temporary(run, &home, "selection.txt", b"a\nb\n", &apfs_volume(1).limits).unwrap()
            });

            assert_eq!(temp.path(), home.join(".selection.txt.ccpart-1-1"));
            assert_eq!(fs::read_to_string(temp.path()).unwrap(), "a\nb\n");
        }
    }
}
