//! A file or a link copied: written under a temporary name in its target's folder, checked, then given its real name by
//! the exclusive rename (a name taken meanwhile is asked as a conflict, the temporary file kept) or by the swap of a
//! Replace; a Resume appends to the existing file in place. Any failure removes the temporary file through the deletion
//! point, so no half file ever has a real name. A copy that stands for something that goes, the old item of a Replace
//! or the source of a move, is handed to the disk before it takes its name; the old item then waits for `settle.rs`.

use std::fs::{self, File};
use std::path::Path;

use commander_core::{
    ByteSize, CopyError, LineKind, OperationError, Phase, Prefix, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS,
    REPORT_FAILED_VERIFY, REPORT_KEPT_TEMPORARY, REPORT_SKIPPED_CHANGED, REPORT_SKIPPED_KIND_DIFFERS, TextArg,
};
use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, UTIME_OMIT, readlinkat, statat, symlinkat, utimensat};

use super::super::conflict::{Resolution, clear_lock, prefix_of, restore_flags};
use super::super::plan::PlannedAct;
use super::super::temp_name::temp_name;
use super::super::verify::same_content;
use super::super::walk::{Found, FoundKind, Identity, look, unchanged};
use super::super::{Run, said};
use super::{
    Acting, ItemFailure, KEEP, OldItem, TAKEN_ATTEMPTS, again_or, named_taken, remember, report_kept, resolve, sibling,
};
use crate::deletion::{self, RenameError, rename_new, swap};
use crate::disk_copier::{errno_error, io_error, regular_file};
use crate::{Admitted, Role};

/// How a written temporary file takes its real name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// The exclusive rename.
    New,
    /// The swap with the existing item the user answered about (`answered`), whose lock is cleared first when
    /// `unlock`.
    Replace { unlock: bool, answered: Identity },
}

/// Why one attempt stopped: an error of the copy (asked by the error policy), or the item's end.
enum Failure {
    Copy(CopyError),
    Item(ItemFailure),
}

/// A copy written and checked under its temporary name.
struct Written {
    temp: Admitted,
    /// The file itself, opened before it got the permissions of its source, which may not let it be read; none of a
    /// link, which is an entry of its folder alone. One that could not be opened fails the item only where it has to be
    /// synced.
    file: Option<Result<File, CopyError>>,
}

impl From<ItemFailure> for Failure {
    fn from(failure: ItemFailure) -> Self {
        Failure::Item(failure)
    }
}

impl From<OperationError> for Failure {
    fn from(error: OperationError) -> Self {
        Failure::Item(error.into())
    }
}

/// One file (or link) into the temporary name, checked, renamed into place; the temporary file removed on any failure.
/// A target planned taken is asked about first. The copy as it was placed.
pub(super) fn copy_file(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    more: bool,
) -> Result<Found, ItemFailure> {
    run.stop_if_cancelled()?;
    if !unchanged(&act.source) {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, &act.source.path)));
    }
    match act.exists.as_ref().and_then(|_| look(&act.target).ok()) {
        None => written(run, acting, act, &act.target, Placement::New, more),
        Some(existing) => {
            let resolution = resolve(run, acting, act, &existing, more)?;
            apply(run, acting, act, resolution, more)
        }
    }
}

/// What a conflict's resolution does before anything is written.
fn apply(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    resolution: Resolution,
    more: bool,
) -> Result<Found, ItemFailure> {
    match resolution {
        Resolution::Skip(text) => Err(ItemFailure::Skip(text)),
        Resolution::Fail(text) => Err(ItemFailure::Fail(text)),
        // Two folders only: a file never merges.
        Resolution::Merge => Err(ItemFailure::Skip(said(REPORT_SKIPPED_KIND_DIFFERS, &act.source.path))),
        Resolution::Replace { unlock, answered } => {
            written(run, acting, act, &act.target, Placement::Replace { unlock, answered }, more)
        }
        Resolution::KeepBoth(name) => written(run, acting, act, &sibling(&act.target, &name), Placement::New, more),
        Resolution::RenameExisting(name) => {
            super::rename_existing(run, &mut acting.placed, &act.target, &sibling(&act.target, &name))?;
            written(run, acting, act, &act.target, Placement::New, more)
        }
        Resolution::Resume(length) => resume(run, acting, act, length, more),
    }
}

/// Written in full under a temporary name, checked, then placed at `target`; an error asks the error policy, whose
/// Retry starts the write again. The bytes told for a failed attempt are taken back.
fn written(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    target: &Path,
    placement: Placement,
    more: bool,
) -> Result<Found, ItemFailure> {
    let bytes = run.report.bytes_done;
    loop {
        let attempt = temporary(run, acting, act, target)
            .and_then(|written| place(run, acting, act, &written, target, placement, more));
        match attempt {
            Ok(copied) => return Ok(copied),
            Err(failure) => {
                run.report.bytes_done = bytes;
                match failure {
                    Failure::Copy(error) => again_or(run, acting, act, &error, more)?,
                    Failure::Item(failure) => return Err(failure),
                }
            }
        }
    }
}

/// The source written and checked under a free temporary name in `target`'s folder, `n` grown while the exclusive
/// create meets a name taken. A failure removes what was written.
fn temporary(run: &mut Run<'_>, acting: &Acting<'_>, act: &PlannedAct, target: &Path) -> Result<Written, Failure> {
    // The target's folder walked: no link on the way.
    run.admit(target, Role::New)?;
    let (Some(folder), Some(name)) = (target.parent(), target.file_name()) else {
        return Err(Failure::Copy(CopyError::Failed { kind: "invalid-input".to_owned() }));
    };
    let mut n = 1;
    loop {
        let temp = run.admit(&folder.join(temp_name(name, run.number, n, &acting.plan.facts.limits)), Role::New)?;
        // An item already at that name is someone else's (a leftover, an old item kept hidden, another run's): never
        // written to, never removed.
        let taken = look(temp.path()).is_ok();
        let written = if taken {
            Err(Failure::Copy(CopyError::Exists))
        } else {
            match act.source.kind {
                FoundKind::Link => write_link(&act.source.path, temp.path()).map(|()| None),
                _ => write_file(run, acting, act, &temp).map(Some),
            }
        };
        let file = match written {
            Ok(file) => file,
            // Someone else's item at that name: nothing of ours to remove.
            Err(Failure::Copy(CopyError::Exists)) => {
                n = n.checked_add(1).ok_or(Failure::Copy(CopyError::Exists))?;
                continue;
            }
            // The name was free before this attempt: what is there now, if anything, this attempt made. A failure
            // before the write made it (the source could not be opened) leaves nothing to remove.
            Err(failure) => {
                if look(temp.path()).is_ok() {
                    discard(run, act, &temp);
                }
                return Err(failure);
            }
        };
        if let Err(failure) = check(run, acting, act, &temp) {
            discard(run, act, &temp);
            return Err(failure);
        }
        return Ok(Written { temp, file });
    }
}

/// A file's bytes into `temp`: a clone within one APFS volume (a refused clone falls back), else the data in blocks,
/// `bytes_done` growing with each, then the metadata but the flags. The file written, opened.
fn write_file(
    run: &mut Run<'_>,
    acting: &Acting<'_>,
    act: &PlannedAct,
    temp: &Admitted,
) -> Result<Result<File, CopyError>, Failure> {
    let opened = || regular_file(temp.path()).map(File::from);
    let ports = run.ports;
    let cancel = run.cancel;
    let source = &act.source.path;
    if acting.same_apfs {
        match ports.copier.clone_file(source, temp.path()) {
            Ok(()) => {
                // A clone keeps the source's lock, which would refuse the rename; the flags come back after it.
                clear_lock(temp.path()).map_err(|error| Failure::Copy(io_error(&error)))?;
                add_bytes(run, act.source.size);
                return Ok(opened());
            }
            Err(CopyError::CloneUnsupported) => {}
            Err(error) => return Err(Failure::Copy(error)),
        }
    }
    let name = source.file_name();
    ports
        .copier
        .copy_data(source, temp.path(), 0, cancel, &mut |block| {
            add_bytes(run, block);
            run.tell(Phase::Acting, name);
        })
        .map_err(Failure::Copy)?;
    let file = opened();
    ports.copier.copy_metadata(source, temp.path(), &KEEP).map_err(Failure::Copy)?;
    Ok(file)
}

/// A link as itself: its target read and written as a new link at `temp`, its dates set on the link; the target is
/// never read.
fn write_link(source: &Path, temp: &Path) -> Result<(), Failure> {
    let copy = |errno| Failure::Copy(errno_error(errno));
    let points_to = readlinkat(CWD, source, Vec::new()).map_err(copy)?;
    symlinkat(points_to.as_c_str(), CWD, temp).map_err(copy)?;
    let stat = statat(CWD, source, AtFlags::SYMLINK_NOFOLLOW).map_err(copy)?;
    let times = Timestamps {
        last_access: Timespec { tv_sec: 0, tv_nsec: UTIME_OMIT },
        last_modification: Timespec { tv_sec: stat.st_mtime, tv_nsec: stat.st_mtime_nsec },
    };
    // A date not set is no half item: the link is whole.
    let _ = utimensat(CWD, temp, &times, AtFlags::SYMLINK_NOFOLLOW);
    Ok(())
}

/// A written file checked: with the verify, its hash read back past the cache against the source's; without it, its
/// size against the plan's.
fn check(run: &mut Run<'_>, acting: &Acting<'_>, act: &PlannedAct, temp: &Admitted) -> Result<(), Failure> {
    if act.source.kind != FoundKind::File {
        return Ok(());
    }
    if acting.verify {
        run.tell(Phase::Verifying, act.source.path.file_name());
        let ports = run.ports;
        return match same_content(ports.copier.as_ref(), &act.source.path, temp.path(), run.cancel) {
            Ok(true) => Ok(()),
            Ok(false) => Err(ItemFailure::Fail(said(REPORT_FAILED_VERIFY, &act.source.path)).into()),
            Err(error) => Err(Failure::Copy(error)),
        };
    }
    match fs::symlink_metadata(temp.path()) {
        Ok(metadata) if metadata.len() == act.source.size => Ok(()),
        Ok(_) => Err(ItemFailure::Fail(said(REPORT_FAILED_CHANGED, &act.source.path)).into()),
        Err(error) => Err(Failure::Copy(io_error(&error))),
    }
}

/// The checked temporary file given its real name: the exclusive rename, or the swap of a Replace. A name taken
/// meanwhile is asked as a conflict, the temporary file kept and the answer applied to it; one this run placed itself
/// (two spellings of one name the plan did not catch) fails the item, never replaced. Before a copy takes the name of
/// an old item, and before one of a move takes any, its bytes are handed to the disk, once.
fn place(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    Written { temp, file }: &Written,
    target: &Path,
    placement: Placement,
    more: bool,
) -> Result<Found, Failure> {
    let itself = match look(temp.path()) {
        Ok(itself) => itself,
        Err(error) => {
            discard(run, act, temp);
            return Err(Failure::Copy(io_error(&error)));
        }
    };
    let mut unsynced = file.as_ref();
    let mut target = target.to_path_buf();
    let mut placement = placement;
    let mut taken = 0;
    loop {
        if (acting.acts.moves() || placement != Placement::New)
            && let Some(file) = unsynced.take()
        {
            let synced = file.as_ref().map_err(Clone::clone);
            let synced = synced.and_then(|file| run.system.plain_sync(file).map_err(|error| io_error(&error)));
            if let Err(error) = synced {
                discard(run, act, temp);
                return Err(Failure::Copy(error));
            }
        }
        let placed = match placement {
            Placement::New => rename_into_place(run, temp, &target),
            Placement::Replace { unlock, answered } => {
                let copy = Found { path: target.clone(), ..itself.clone() };
                swap_into_place(run, acting, act, (temp, &copy), &target, unlock, answered)
            }
        };
        match placed {
            Ok(true) => {}
            // The item to replace is gone, or another item took its name: the exclusive rename meets that one, asked
            // about as a name taken meanwhile.
            Ok(false) if placement != Placement::New => {
                placement = Placement::New;
                continue;
            }
            Ok(false) if named_taken(acting, act) => {
                discard(run, act, temp);
                return Err(ItemFailure::Taken.into());
            }
            Ok(false) => {
                taken += 1;
                if taken >= TAKEN_ATTEMPTS {
                    discard(run, act, temp);
                    return Err(ItemFailure::Fail(said(REPORT_FAILED_EXISTS, &act.source.path)).into());
                }
                // The name is taken: what is there now is asked about.
                let Ok(existing) = look(&target) else { continue };
                let here = PlannedAct { target: target.clone(), ..act.clone() };
                let resolution = match resolve(run, acting, &here, &existing, more) {
                    Ok(resolution) => resolution,
                    Err(error) => {
                        discard(run, act, temp);
                        return Err(error.into());
                    }
                };
                match resolution {
                    Resolution::Replace { unlock, answered } => placement = Placement::Replace { unlock, answered },
                    Resolution::KeepBoth(name) => target = sibling(&target, &name),
                    Resolution::RenameExisting(name) => {
                        let free = sibling(&target, &name);
                        if let Err(failure) = super::rename_existing(run, &mut acting.placed, &target, &free) {
                            discard(run, act, temp);
                            return Err(failure.into());
                        }
                    }
                    other => {
                        discard(run, act, temp);
                        return apply(run, acting, &here, other, more).map_err(Failure::Item);
                    }
                }
                continue;
            }
            Err(failure) => {
                discard(run, act, temp);
                return Err(failure);
            }
        }
        finish(run, acting, act, &target);
        return Ok(Found { path: target, ..itself });
    }
}

/// `rename_new(temp, target)`; false when the name is taken.
fn rename_into_place(run: &mut Run<'_>, temp: &Admitted, target: &Path) -> Result<bool, Failure> {
    let to = run.admit(target, Role::New)?;
    match rename_new(temp, &to) {
        Ok(()) => Ok(true),
        Err(RenameError::Exists) => Ok(false),
        Err(RenameError::Io(error)) => Err(Failure::Copy(io_error(&error))),
    }
}

/// A Replace: the existing item's lock cleared only now when the user answered Replace for it, the temporary file
/// swapped with it; the old item, now at the temporary name, goes once the new one is on the disk for good. A failed
/// swap sets the lock back. False when the item the user answered about (`answered`) is no longer at the name: gone, or
/// another item put there since, which is never swapped out without its own answer. One that is no longer a file or a
/// link (Replace is never offered for a folder) is not swapped.
fn swap_into_place(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    (temp, copy): (&Admitted, &Found),
    target: &Path,
    unlock: bool,
    answered: Identity,
) -> Result<bool, Failure> {
    let Ok(existing) = look(target) else { return Ok(false) };
    if existing.identity() != answered {
        return Ok(false);
    }
    if !matches!(existing.kind, FoundKind::File | FoundKind::Link) {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, target)).into());
    }
    let to = run.admit(target, Role::Existing)?;
    let locked = if unlock { Some(clear_lock(target).map_err(|error| Failure::Copy(io_error(&error)))?) } else { None };
    if let Err(error) = swap(temp, &to) {
        if let Some(flags) = locked {
            let _ = restore_flags(target, flags);
        }
        return Err(Failure::Copy(match error {
            RenameError::Io(error) => io_error(&error),
            RenameError::Exists => CopyError::Exists,
        }));
    }
    let old = OldItem::swapped(temp.path(), target, existing.kind.removal(), locked);
    acting.dues.old(old, existing.size, copy, &act.source.path);
    Ok(true)
}

/// A Resume: right before the append, the existing file checked again as the start of the source; one that changed is
/// asked again as a conflict (Resume no longer offered). Then the rest appended in place: the existing bytes are the
/// user's and stay.
fn resume(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    length: u64,
    more: bool,
) -> Result<Found, ItemFailure> {
    loop {
        run.stop_if_cancelled()?;
        let prefix = match prefix_of(&act.target, &act.source.path, length, run.cancel) {
            Ok(prefix) => prefix,
            Err(crate::PrefixError::Cancelled) => return Err(ItemFailure::Cancelled),
            Err(crate::PrefixError::Read(_)) => Prefix::Differs,
        };
        if prefix != Prefix::Matches {
            let Ok(existing) = look(&act.target) else {
                return written(run, acting, act, &act.target, Placement::New, more);
            };
            let resolution = resolve(run, acting, act, &existing, more)?;
            return apply(run, acting, act, resolution, more);
        }
        let bytes = run.report.bytes_done;
        let target = run.admit(&act.target, Role::Existing)?;
        add_bytes(run, length);
        let ports = run.ports;
        let cancel = run.cancel;
        let name = act.source.path.file_name();
        let appended = ports.copier.copy_data(&act.source.path, target.path(), length, cancel, &mut |block| {
            add_bytes(run, block);
            run.tell(Phase::Acting, name);
        });
        if let Err(error) = appended {
            run.report.bytes_done = bytes;
            // What was appended before the failure stays.
            run.has_changed |= look(target.path()).map_or(true, |now| now.size != length);
            again_or(run, acting, act, &error, more)?;
            continue;
        }
        let Some(now) = look(&act.target).ok().filter(|now| now.size == act.source.size) else {
            return Err(ItemFailure::Fail(said(REPORT_FAILED_CHANGED, &act.source.path)));
        };
        // A failure to set it is seen by the read-back and reported as a loss.
        let _ = ports.copier.copy_metadata(&act.source.path, target.path(), &KEEP);
        finish(run, acting, act, &act.target);
        return Ok(now);
    }
}

/// After the rename into place: a file's flags (a locked copy would have refused the rename), then its metadata read
/// back; the item remembered as placed by this run.
fn finish(run: &mut Run<'_>, acting: &mut Acting<'_>, act: &PlannedAct, placed: &Path) {
    if act.source.kind == FoundKind::File {
        // A failure to set them is seen by the read-back and reported as a loss.
        let _ = run.ports.copier.copy_flags(&act.source.path, placed);
        report_kept(run, &act.source.path, placed);
    }
    remember(&mut acting.placed, placed);
}

/// This attempt's temporary file of `act` removed through the deletion point; one that stays is never left in silence:
/// a line names its hidden path.
fn discard(run: &mut Run<'_>, act: &PlannedAct, temp: &Admitted) {
    if deletion::remove(temp, act.source.kind.removal()).is_err() && look(temp.path()).is_ok() {
        let at = TextArg::Path(temp.path().to_string_lossy().into_owned());
        run.has_changed = true;
        run.line(LineKind::Failed, said(REPORT_KEPT_TEMPORARY, &act.source.path).with("kept", at));
    }
}

fn add_bytes(run: &mut Run<'_>, bytes: u64) {
    run.report.bytes_done = ByteSize::new(run.report.bytes_done.get().saturating_add(bytes));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::ReportLine;

    use super::*;
    use crate::executor::test_run::with_run;
    use crate::test_sandbox::{TestSandbox, test_sandbox};

    /// `home/dst/<name>` (the new item) and, at its temporary name, a folder holding a file: an old item that
    /// `remove(.., File)` cannot remove.
    fn swapped(name: &str) -> (TestSandbox, PathBuf, PathBuf) {
        let sandbox = test_sandbox();
        let target = sandbox.path("home/dst").join(name);
        let hidden = sandbox.path("home/dst").join(format!(".{name}.ccpart-1-1"));
        fs::create_dir_all(&hidden).unwrap();
        fs::write(hidden.join("inside"), "old").unwrap();
        fs::write(&target, "new").unwrap();
        (sandbox, target, hidden)
    }

    mod negative {
        use super::*;

        #[test]
        fn a_temporary_file_that_cannot_be_removed_is_reported_where_it_hides() {
            let (sandbox, _, hidden) = swapped("a.txt");
            let act = PlannedAct {
                source: look(&sandbox.path("home/a.txt")).unwrap(),
                target: sandbox.path("home/dst/a.txt"),
                top: true,
                exists: None,
            };

            let lines = with_run(&sandbox, Vec::new(), |run| {
                let temp = run.admit(&hidden, Role::Existing).unwrap();
                discard(run, &act, &temp);
                run.report.lines.clone()
            });

            let at = TextArg::Path(hidden.to_string_lossy().into_owned());
            let text = said(REPORT_KEPT_TEMPORARY, &sandbox.path("home/a.txt")).with("kept", at);
            assert_eq!(lines, [ReportLine { kind: LineKind::Failed, text }]);
            assert!(hidden.join("inside").exists());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_temporary_file_never_made_leaves_no_line() {
            let sandbox = test_sandbox();
            let act = PlannedAct {
                source: look(&sandbox.path("home/a.txt")).unwrap(),
                target: sandbox.path("home/a 2.txt"),
                top: true,
                exists: None,
            };

            let lines = with_run(&sandbox, Vec::new(), |run| {
                let temp = run.admit(&sandbox.path("home/.a 2.txt.ccpart-1-1"), Role::New).unwrap();
                discard(run, &act, &temp);
                run.report.lines.clone()
            });

            assert_eq!(lines, []);
        }
    }
}
