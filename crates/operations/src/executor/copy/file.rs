//! A file or a link copied: written under a temporary name in its target's folder, checked, then given its real name by
//! the exclusive rename (a name taken meanwhile is asked as a conflict, the temporary file kept) or by the swap of a
//! Replace; a Resume appends to the existing file in place. Any failure removes the temporary file through the deletion
//! point, so no half file ever has a real name. A copy that stands for something that goes, the old item of a Replace
//! or the source of a move, is handed to the disk before it takes its name; the old item then waits for `settle.rs`.

use std::fs;
use std::io;
use std::path::Path;

use commander_core::{
    ByteSize, CopyError, DataTarget, OperationError, Phase, Prefix, REPORT_FAILED_CHANGED, REPORT_FAILED_VERIFY,
    REPORT_SKIPPED_CHANGED, REPORT_SKIPPED_KIND_DIFFERS, RunTrace, Text, TraceAct, TraceStep,
};
use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, UTIME_OMIT, readlinkat, statat, symlinkat, utimensat};

use super::super::conflict::{Resolution, clear_lock, prefix_of, still_taken, unlocked};
use super::super::ours::{self, Ours};
use super::super::plan::PlannedAct;
use super::super::temp_name::temp_name;
use super::super::verify::same_content;
use super::super::walk::{Found, FoundKind, Itself, look, renamed_to, unchanged};
use super::super::{Run, folder_of, name_of, said};
use super::{
    Acting, ItemFailure, KEEP, OldItem, Stopped, TAKEN_ATTEMPTS, again_or, free_aside, named_taken, put_away, remember,
    report_kept, resolve, sibling, stopped,
};
use crate::deletion::{RenameError, rename_new, swap};
use crate::disk_copier::{errno_error, io_error};
use crate::sidecar::left_beside;
use crate::steps::{chose, of_copy};
use crate::{Admitted, Role};

/// How a written temporary file takes its real name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// The exclusive rename.
    New,
    /// The swap with the existing item the user answered about (`answered`), whose lock is cleared first when
    /// `unlock`.
    Replace { unlock: bool, answered: Itself },
}

/// Why one attempt stopped: an error of the copy (asked by the error policy), or the item's end.
enum Failure {
    Copy(CopyError),
    Item(ItemFailure),
    /// The item failed, with these words, and what is at the temporary name is, or may be, the user's old file: it is
    /// said where it is, and nobody touches it.
    OldThere(Text),
}

/// A copy written and checked under its temporary name.
struct Written {
    temp: Admitted,
    /// Opened before it got the permissions of its source, which may not let it be read.
    ours: Ours,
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
        Resolution::RenameExisting { name, answered } => {
            let free = sibling(&act.target, &name);
            super::rename_existing(run, &mut acting.placed, (&act.target, answered), &free)?;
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
            .and_then(|written| place(run, acting, act, written, target, placement, more));
        match attempt {
            Ok(copied) => return Ok(copied),
            Err(failure) => {
                run.report.bytes_done = bytes;
                match failure {
                    Failure::Copy(error) => again_or(run, acting, act, &error, more)?,
                    Failure::Item(failure) => return Err(failure),
                    Failure::OldThere(text) => return Err(ItemFailure::Fail(text)),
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
        // What this attempt made at that name, from the moment it did.
        let mut made = None;
        let written = if taken {
            Err(Failure::Copy(CopyError::Exists))
        } else {
            run.still_on_the_disk(folder).map_err(|_| ItemFailure::Gone)?;
            match act.source.kind {
                FoundKind::Link => write_link(&act.source.path, temp.path(), &mut made),
                _ => write_file(run, acting, act, &temp, &mut made),
            }
        };
        match written {
            Ok(()) => {}
            // Someone else's item at that name: nothing of ours to remove.
            Err(Failure::Copy(CopyError::Exists)) => {
                n = n.checked_add(1).ok_or(Failure::Copy(CopyError::Exists))?;
                continue;
            }
            // A failure before the write made it (the source could not be opened) leaves nothing to remove.
            Err(failure) => {
                if let Some(made) = made {
                    discard(run, act, &temp, made.ok());
                }
                return Err(failure);
            }
        }
        // A copier that did not tell when it made the file.
        let made = made.unwrap_or_else(|| Ours::made_at(temp.path()));
        let mut ours = match made {
            Ok(ours) => ours,
            Err(error) => {
                discard(run, act, &temp, None);
                return Err(Failure::Copy(io_error(&error)));
            }
        };
        let checked = check(run, acting, act, &temp);
        let checked = checked.and_then(|()| ours.is_whole_now().map_err(|error| Failure::Copy(io_error(&error))));
        if let Err(failure) = checked {
            discard(run, act, &temp, Some(ours));
            return Err(failure);
        }
        return Ok(Written { temp, ours });
    }
}

/// A file's bytes into `temp`: a clone within one APFS volume (a refused clone falls back), else the data in blocks,
/// `bytes_done` growing with each, then the metadata but the flags. `made` is the file from the moment it is there.
fn write_file(
    run: &mut Run<'_>,
    acting: &Acting<'_>,
    act: &PlannedAct,
    temp: &Admitted,
    made: &mut Option<io::Result<Ours>>,
) -> Result<(), Failure> {
    let ports = run.ports;
    let cancel = run.cancel;
    let source = &act.source.path;
    let both = || vec![source.clone(), temp.path().to_path_buf()];
    let why_bytes = if acting.same_apfs {
        run.trace.step(|| chose("clone", "same-apfs-volume", both()));
        let cloned = ports.copier.clone_file(source, temp.path());
        run.trace.step(|| TraceStep::new(TraceAct::Call("clone"), both(), of_copy(&cloned)));
        match cloned {
            Ok(()) => {
                *made = Some(Ours::made_at(temp.path()));
                // A clone keeps the source's lock, which would refuse the rename; the flags come back after it.
                clear_lock(temp.path()).map_err(|error| Failure::Copy(io_error(&error)))?;
                add_bytes(run, act.source.size);
                return Ok(());
            }
            Err(CopyError::CloneUnsupported) => "clone-unsupported",
            Err(error) => return Err(Failure::Copy(error)),
        }
    } else {
        "other-volume"
    };
    run.trace.step(|| chose("bytes", why_bytes, both()));
    let name = source.file_name();
    let copied = ports.copier.copy_data(source, temp.path(), DataTarget::New, cancel, &mut |block| {
        if block == 0 {
            *made = Some(Ours::made_at(temp.path()));
            return;
        }
        add_bytes(run, block);
        run.tell(Phase::Acting, name);
    });
    run.trace.step(|| TraceStep::new(TraceAct::Call("copy-bytes"), both(), of_copy(&copied)));
    copied.map_err(Failure::Copy)?;
    ports.copier.copy_metadata(source, temp.path(), &KEEP).map_err(Failure::Copy)
}

/// A link as itself: its target read and written as a new link at `temp`, its dates set on the link; the target is
/// never read. `made` as of `write_file`.
fn write_link(source: &Path, temp: &Path, made: &mut Option<io::Result<Ours>>) -> Result<(), Failure> {
    let copy = |errno| Failure::Copy(errno_error(errno));
    let points_to = readlinkat(CWD, source, Vec::new()).map_err(copy)?;
    symlinkat(points_to.as_c_str(), CWD, temp).map_err(copy)?;
    *made = Some(Ours::made_at(temp));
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
    Written { temp, ours }: Written,
    target: &Path,
    placement: Placement,
    more: bool,
) -> Result<Found, Failure> {
    // A link is an entry of its folder alone.
    let mut is_unsynced = act.source.kind == FoundKind::File;
    let mut target = target.to_path_buf();
    let mut placement = placement;
    let mut taken = 0;
    let mut replaced = None;
    loop {
        if let Placement::Replace { answered, .. } = placement {
            replaced = Some(answered);
        }
        if is_unsynced && (acting.acts.moves() || placement != Placement::New) {
            is_unsynced = false;
            if let Err(error) = run.system.plain_sync(ours.file()) {
                discard(run, act, &temp, Some(ours));
                return Err(Failure::Copy(io_error(&error)));
            }
        }
        let placed = match placement {
            Placement::New => rename_into_place(run, acting, act, (&temp, &ours), &target),
            Placement::Replace { unlock, answered } => {
                swap_into_place(run, acting, act, (&temp, &ours), &target, unlock, answered)
            }
        };
        let copy = match placed {
            Ok(Some(copy)) => copy,
            // The item to replace is gone, or another item took its name: the exclusive rename meets that one, asked
            // about as a name taken meanwhile.
            Ok(None) if placement != Placement::New => {
                placement = Placement::New;
                continue;
            }
            Ok(None) if named_taken(acting, act) => {
                discard(run, act, &temp, Some(ours));
                return Err(ItemFailure::Taken.into());
            }
            Ok(None) => {
                taken += 1;
                if taken >= TAKEN_ATTEMPTS {
                    discard(run, act, &temp, Some(ours));
                    return Err(ItemFailure::Fail(still_taken(&act.source.path, &target, replaced.as_ref())).into());
                }
                // The name is taken: what is there now is asked about.
                let Ok(existing) = look(&target) else { continue };
                let here = PlannedAct { target: target.clone(), ..act.clone() };
                let resolution = match resolve(run, acting, &here, &existing, more) {
                    Ok(resolution) => resolution,
                    Err(error) => {
                        discard(run, act, &temp, Some(ours));
                        return Err(error.into());
                    }
                };
                match resolution {
                    Resolution::Replace { unlock, answered } => placement = Placement::Replace { unlock, answered },
                    Resolution::KeepBoth(name) => {
                        target = sibling(&target, &name);
                        replaced = None;
                    }
                    Resolution::RenameExisting { name, answered } => {
                        let free = sibling(&target, &name);
                        let existing = (target.as_path(), answered);
                        if let Err(failure) = super::rename_existing(run, &mut acting.placed, existing, &free) {
                            discard(run, act, &temp, Some(ours));
                            return Err(failure.into());
                        }
                    }
                    other => {
                        discard(run, act, &temp, Some(ours));
                        return apply(run, acting, &here, other, more).map_err(Failure::Item);
                    }
                }
                continue;
            }
            Err(failure @ Failure::OldThere(_)) => return Err(failure),
            Err(failure) => {
                discard(run, act, &temp, Some(ours));
                return Err(failure);
            }
        };
        // Another program's file that is there by now gets no flags of ours.
        if Itself::at(&target).is_ok_and(|now| now.identity() == copy.identity()) {
            finish(run, acting, act, &target);
            // Looked at again, as after a rename: its flags, once set, gave an empty file on FAT another inode.
            let now = renamed_to(&target, &copy.itself());
            acting.dues.looked_again(&copy, &now);
            return Ok(now);
        }
        remember(&mut acting.placed, &target);
        return Ok(copy);
    }
}

/// The temporary file as it is right before it is renamed. Another file that came to its name, as a question may have
/// waited, is none of ours and never gets the user's name.
fn before_its_rename(act: &PlannedAct, (temp, ours): (&Admitted, &Ours), trace: &RunTrace) -> Result<Itself, Failure> {
    let now = Itself::at(temp.path()).map_err(|error| Failure::Copy(io_error(&error)))?;
    if ours.is(&now, trace) {
        Ok(now)
    } else {
        Err(ItemFailure::Fail(said(REPORT_FAILED_CHANGED, &act.source.path)).into())
    }
}

/// `rename_new(temp, target)`: the copy as it was looked at right after; none when the name is taken.
fn rename_into_place(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    (temp, ours): (&Admitted, &Ours),
    target: &Path,
) -> Result<Option<Found>, Failure> {
    let to = run.admit(target, Role::New)?;
    let before = before_its_rename(act, (temp, ours), &run.trace)?;
    run.still_on_the_disk(folder_of(target)).map_err(|_| ItemFailure::Gone)?;
    match rename_new(run.renames, &run.trace, temp, &to, acting.plan.facts.sidecars) {
        Ok(()) => Ok(Some(renamed_to(target, &before))),
        Err(RenameError::Exists) => Ok(None),
        Err(RenameError::Sidecar(clash)) => Err(ItemFailure::of_clash(&clash, &act.source.path).into()),
        // No other try: it would meet our own empty file.
        Err(error @ RenameError::LeftEmpty { .. }) => {
            remember(&mut acting.placed, target);
            Err(ItemFailure::Fail(run.not_renamed(error).text(&name_of(&act.source.path))).into())
        }
        Err(error) => {
            // It may have been done all the same: no later item replaces it then.
            if Itself::at(target).is_ok_and(|now| now.is_renamed_from(&before)) {
                remember(&mut acting.placed, target);
            }
            Err(Failure::Copy(run.not_renamed(error)))
        }
    }
}

/// A Replace: the existing item's lock cleared only now when the user answered Replace for it, the temporary file
/// swapped with it; the old item, now at the temporary name, goes once the new one is on the disk for good. A failed
/// swap sets the lock back; one that was done though it answered an error keeps both files, and so does one that
/// stopped with the old item aside. The copy as it was looked at right after the swap; none when the item the user
/// answered about (`answered`) is no longer at the name: gone, written to, or another item put there since, which is
/// never swapped out without its own answer. One that is no longer a file or a link (Replace is never offered for a
/// folder) is not swapped.
fn swap_into_place(
    run: &mut Run<'_>,
    acting: &mut Acting<'_>,
    act: &PlannedAct,
    (temp, ours): (&Admitted, &Ours),
    target: &Path,
    unlock: bool,
    answered: Itself,
) -> Result<Option<Found>, Failure> {
    let Ok(existing) = look(target) else { return Ok(None) };
    if existing.itself() != answered {
        return Ok(None);
    }
    if !matches!(existing.kind, FoundKind::File | FoundKind::Link) {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, target)).into());
    }
    // The system would remove a file `._x` of the user's with the old `x`.
    if let Some(text) = acting.plan.facts.sidecars.then(|| left_beside(target)).flatten() {
        return Err(ItemFailure::Fail(text).into());
    }
    let to = run.admit(target, Role::Existing)?;
    let before = before_its_rename(act, (temp, ours), &run.trace)?;
    run.still_on_the_disk(folder_of(target)).map_err(|_| ItemFailure::Gone)?;
    let unlocked = unlocked(run.system, target, &answered, unlock).map_err(|error| Failure::Copy(io_error(&error)))?;
    let Some((was, locked)) = unlocked.ready_or_said(run, target) else { return Ok(None) };
    let limits = &acting.plan.facts.limits;
    let sidecars = acting.plan.facts.sidecars;
    if let Err(error) = swap(run.renames, &run.trace, temp, &to, &was, sidecars, || free_aside(run, target, limits)) {
        let words = |error: CopyError| error.text(&name_of(&act.source.path));
        let (from, old) = ((temp.path(), &before), (target, &was, locked));
        return match stopped(run, &mut acting.placed, error, from, old) {
            Stopped::Taken => Ok(None),
            Stopped::Unchanged(error) => Err(Failure::Copy(error)),
            Stopped::Failed(error) => Err(ItemFailure::Fail(words(error)).into()),
            Stopped::Done(error) => {
                remember(&mut acting.placed, target);
                put_away(run, &mut acting.placed, &OldItem::swapped(temp.path(), target, &was, locked), false);
                Err(Failure::OldThere(words(error)))
            }
            Stopped::Unknown(error) => Err(Failure::OldThere(words(error))),
            Stopped::Placed => Ok(Some(renamed_to(target, &before))),
            Stopped::Sidecar(clash) => Err(ItemFailure::of_clash(&clash, &act.source.path).into()),
        };
    }
    let copy = renamed_to(target, &before);
    let old = OldItem::swapped(temp.path(), target, &was, locked);
    acting.dues.old(old, existing.size, &copy, &act.source.path);
    Ok(Some(copy))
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
        // Looked at before the folder's device is asked: the file opened for the append must still be on its device.
        let looked = looked_for_append(run, target.path(), &act.source.path)?;
        add_bytes(run, length);
        let ports = run.ports;
        let cancel = run.cancel;
        let name = act.source.path.file_name();
        let into = DataTarget::Append { offset: length, device: looked.device };
        let both = || vec![act.source.path.clone(), target.path().to_path_buf()];
        run.trace.step(|| chose("append", "resume", both()));
        let appended = ports.copier.copy_data(&act.source.path, target.path(), into, cancel, &mut |block| {
            add_bytes(run, block);
            run.tell(Phase::Acting, name);
        });
        run.trace.step(|| TraceStep::new(TraceAct::Call("copy-bytes"), both(), of_copy(&appended)));
        if let Err(CopyError::Gone) = appended {
            run.report.bytes_done = bytes;
            return Err(ItemFailure::Gone);
        }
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
        report_kept(run, acting.plan.facts.keeps, &act.source.path, placed);
    }
    remember(&mut acting.placed, placed);
}

/// `target`, the file to append to, looked at, and its folder asked to be on the planned disk: a target that cannot be
/// looked at on a disk that went is a disk that went, else it has changed.
fn looked_for_append(run: &Run<'_>, target: &Path, source: &Path) -> Result<Found, ItemFailure> {
    let looked = look(target);
    run.still_on_the_disk(folder_of(target)).map_err(|_| ItemFailure::Gone)?;
    looked.map_err(|_| ItemFailure::Fail(said(REPORT_FAILED_CHANGED, source)))
}

/// This attempt's temporary file of `act`, if it is `ours`, removed (`ours::discard`).
fn discard(run: &mut Run<'_>, act: &PlannedAct, temp: &Admitted, ours: Option<Ours>) {
    ours::discard(run, &act.source.path, temp, ours);
}

fn add_bytes(run: &mut Run<'_>, bytes: u64) {
    run.report.bytes_done = ByteSize::new(run.report.bytes_done.get().saturating_add(bytes));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::{LineKind, REPORT_KEPT_TEMPORARY, ReportLine, TextArg};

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
        fn a_target_that_cannot_be_looked_at_on_a_disk_that_went_is_a_disk_that_went() {
            let sandbox = test_sandbox();

            let failure = with_run(&sandbox, Vec::new(), |run| {
                run.device = Some(crate::same_disk::SameDisk::on(run.ports.volumes.as_ref(), 2));
                looked_for_append(run, &sandbox.path("home/dst/missing.txt"), &sandbox.path("home/a.txt"))
            });

            assert!(matches!(failure, Err(ItemFailure::Gone)), "{failure:?}");
        }

        #[test]
        fn a_target_that_cannot_be_looked_at_on_a_disk_that_stays_has_changed() {
            let sandbox = test_sandbox();

            let failure = with_run(&sandbox, Vec::new(), |run| {
                looked_for_append(run, &sandbox.path("home/dst/missing.txt"), &sandbox.path("home/a.txt"))
            });

            let Err(ItemFailure::Fail(text)) = failure else { unreachable!("{failure:?}") };
            assert_eq!(text, said(REPORT_FAILED_CHANGED, &sandbox.path("home/a.txt")));
        }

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
                discard(run, &act, &temp, None);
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
        fn a_target_on_the_disk_is_looked_at() {
            let sandbox = test_sandbox();
            fs::create_dir_all(sandbox.path("home/dst")).unwrap();
            fs::write(sandbox.path("home/dst/b.txt"), "ab").unwrap();

            let looked = with_run(&sandbox, Vec::new(), |run| {
                looked_for_append(run, &sandbox.path("home/dst/b.txt"), &sandbox.path("home/a.txt"))
            });

            assert_eq!(looked.unwrap().size, 2);
        }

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
                discard(run, &act, &temp, None);
                run.report.lines.clone()
            });

            assert_eq!(lines, []);
        }
    }
}
