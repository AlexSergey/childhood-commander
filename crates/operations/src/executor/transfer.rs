//! The move, the rename and the copy under a new name. A move within one volume renames each top item exclusively (the
//! inode kept), a conflict asked as for a copy and two folders merged item by item. Across volumes it is the copy's
//! acts, each source removed through the deletion point only after its copy is checked and on the disk for good
//! (permanently: the item exists at the destination). A rename or a copy under a new name is one item in its own
//! folder, asked by the name question.

use std::cell::OnceCell;
use std::collections::{BTreeSet, HashSet};
use std::ffi::OsStr;
use std::fs::{self, File, Metadata};
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use commander_core::{
    CopyError, CopyOptions, DestinationLimits, LineKind, Location, NameProblem, NamePurpose,
    OPERATION_REFUSED_READ_ONLY, OperationError, OperationReport, Phase, REPORT_FAILED_CASE_NOT_TAKEN,
    REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS, REPORT_FAILED_LOCKED, REPORT_FAILED_SPECIAL,
    REPORT_KEPT_CASE_NOT_TAKEN, REPORT_KEPT_NEW_ITEMS, REPORT_KEPT_SOURCE_CHANGED, REPORT_KEPT_SOURCE_DISK_GONE,
    REPORT_REFUSED_MOUNT_POINT, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_CHANGED, REPORT_SKIPPED_KIND_DIFFERS, Text,
    TextArg, Transfer, core_text, name_field, name_question,
};

use super::conflict::{Resolution, decide_moving, open_as_itself, still_taken, unlocked};
use super::copy::{
    self, Acted, Acts, ItemFailure, OldItem, Placed, Stopped, TAKEN_ATTEMPTS, free_aside, kept_at, lost, not_on_disk,
    put_away, remember, rename_existing, retry_or, sibling, stopped,
};
use super::make::{asked_again, taken_names_but, unreadable};
use super::ours::relock;
use super::plan::{self, PlannedAct, TransferPlan};
use super::walk::{Found, FoundKind, Itself, is_mounted, look, names_in, renamed_to, unchanged};
use super::{Run, folder_of, name_of, said};
use crate::Role;
use crate::deletion::{Removal, RemoveError, RenameError, Swapped, remove, rename_case, rename_new, swap};
use crate::disk_copier::io_error;
use crate::reach::io_refusal;
use crate::same_disk::SameDisk;
use crate::sidecar::{Beside, Clash, left_beside, owner_of, sidecars_of_others};

/// Plans `items` into `to`, asks the transfer question, then moves: a rename within one volume, a copy and a removal of
/// each checked source across volumes.
pub(crate) fn run_move(
    run: &mut Run<'_>,
    items: &[Location],
    to: &Location,
    options: &CopyOptions,
) -> Result<OperationReport, OperationError> {
    if items.is_empty() {
        return Ok(run.report.clone());
    }
    let confirmed = plan::confirm(run, items, to, options, Transfer::Move)?;
    if confirmed.plan.acts.is_empty() {
        return Ok(run.report.clone());
    }
    move_planned(run, &confirmed.plan, &confirmed.options)?;
    Ok(run.report.clone())
}

/// The confirmed plan acted as a move: renames within one volume (`move_within`), else the copy's acts with
/// `Acts::Move`.
pub(super) fn move_planned(
    run: &mut Run<'_>,
    plan: &TransferPlan,
    options: &CopyOptions,
) -> Result<(), OperationError> {
    if plan.same_volume { move_within(run, plan) } else { copy::act(run, plan, options, Acts::Move).map(drop) }
}

/// Each top item moved by the exclusive rename in the plan's order; `items_done` counts those moved whole. A `._x` of
/// its own that the system took along with its `x` is moved too.
fn move_within(run: &mut Run<'_>, plan: &TransferPlan) -> Result<(), OperationError> {
    let mut placed = Placed::new();
    let mut moved = HashSet::new();
    for (index, act) in plan.acts.iter().enumerate() {
        run.trace.next_item();
        run.tell(Phase::Acting, act.source.path.file_name());
        let more = index + 1 < plan.acts.len();
        let went = if went_along(run, &act.source.path, &act.target, &moved) {
            Ok(true)
        } else {
            move_item(run, &mut placed, act, more, &plan.facts.limits)
        };
        match went {
            Ok(true) => {
                moved.insert(act.source.path.clone());
                run.report.finished(act.source.path.clone());
            }
            Ok(false) => {}
            Err(failure) => noted(run, failure).map_err(|failure| ended(run, &placed, &plan.destination, failure))?,
        }
    }
    run.tell(Phase::Acting, None);
    Ok(())
}

/// One item renamed to its target, a taken name asked about as for a copy (Resume never offered); true when it moved
/// whole (a merged folder whose every item moved, then removed). A folder there at which another volume is mounted
/// leaves the item out.
fn move_item(
    run: &mut Run<'_>,
    placed: &mut Placed,
    act: &PlannedAct,
    more: bool,
    limits: &DestinationLimits,
) -> Result<bool, ItemFailure> {
    run.stop_if_cancelled()?;
    if !unchanged(&act.source) {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, &act.source.path)));
    }
    let mut target = act.target.clone();
    let mut existing = if act.exists.is_some() { look(&target).ok() } else { None };
    let mut taken = 0;
    let mut replaced = None;
    loop {
        if let Some(there) = existing.take() {
            if placed.contains(&(there.device, there.inode)) {
                return Err(ItemFailure::Fail(said(REPORT_FAILED_EXISTS, &act.source.path)));
            }
            if is_mounted(run.ports.volumes.as_ref(), &there) {
                return Err(ItemFailure::Skip(said(REPORT_REFUSED_MOUNT_POINT, &there.path)));
            }
            let here = PlannedAct { target: target.clone(), ..act.clone() };
            match decide_moving(run, &here, &there, more)? {
                Resolution::Merge => return merge(run, placed, &act.source, &target, limits),
                Resolution::Skip(text) => return Err(ItemFailure::Skip(text)),
                Resolution::Fail(text) => return Err(ItemFailure::Fail(text)),
                Resolution::KeepBoth(name) => {
                    target = sibling(&target, &name);
                    replaced = None;
                }
                Resolution::RenameExisting { name, answered } => {
                    rename_existing(run, placed, (&target, answered), &sibling(&target, &name))?;
                }
                Resolution::Replace { unlock, answered } => {
                    if replace(run, placed, act, &target, (unlock, answered), limits)? {
                        return Ok(true);
                    }
                    replaced = Some(answered);
                }
                // Never offered: no prefix is checked for a move within one volume.
                Resolution::Resume(_) => {
                    return Err(ItemFailure::Skip(said(REPORT_SKIPPED_ANSWERED, &act.source.path)));
                }
            }
        }
        let from = run.admit(&act.source.path, Role::Existing)?;
        let to = run.admit(&target, Role::New)?;
        let before = match Itself::at(from.path()) {
            Ok(before) => before,
            Err(error) => {
                retry_or(run, act, &io_error(&error), more)?;
                continue;
            }
        };
        // A question may have waited: another item that came to the source's place is never moved.
        if before.identity() != act.source.identity() {
            return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, &act.source.path)));
        }
        run.still_on_the_disk(folder_of(to.path())).map_err(|_| ItemFailure::Gone)?;
        match rename_new(run.renames, &run.trace, &from, &to, run.sidecars_of(to.path())) {
            Ok(()) => {
                let moved = renamed_to(to.path(), &before);
                placed.insert((moved.device, moved.inode));
                return Ok(true);
            }
            Err(RenameError::Sidecar(clash)) => return Err(ItemFailure::of_clash(&clash, &act.source.path)),
            Err(RenameError::Exists) => {
                taken += 1;
                if taken >= TAKEN_ATTEMPTS {
                    return Err(ItemFailure::Fail(still_taken(&act.source.path, &target, replaced.as_ref())));
                }
                existing = look(&target).ok();
            }
            // No other try: it would meet our own empty file.
            Err(error @ RenameError::LeftEmpty { .. }) => {
                remember(placed, to.path());
                return Err(ItemFailure::Fail(run.not_renamed(error).text(&name_of(&act.source.path))));
            }
            Err(error) => {
                // It may have been done all the same: no later item replaces it then.
                if Itself::at(to.path()).is_ok_and(|now| now.is_renamed_from(&before)) {
                    remember(placed, to.path());
                }
                let error = run.not_renamed(error);
                retry_or(run, act, &error, more)?;
            }
        }
    }
}

/// Two folders merged: each item inside the source moved into the target the same way, then the emptied source removed
/// (one still holding something is kept: a child left has its own line, and one added since gets `kept.new-items`); a
/// child at which another volume is mounted stays, with its line. True when it moved whole.
fn merge(
    run: &mut Run<'_>,
    placed: &mut Placed,
    source: &Found,
    target: &Path,
    limits: &DestinationLimits,
) -> Result<bool, ItemFailure> {
    // A `._x` with marks goes with its `x`: moved first, it would lie alone, and be lost when `x` comes. A `._x` of its
    // own comes after its `x`, which takes it along.
    let sidecars = run.sidecars_in(&source.path);
    let names = names_in(&source.path, sidecars, Beside::After)
        .map_err(|error| ItemFailure::Fail(io_error(&error).text(&name_of(&source.path))))?;
    let mut whole = true;
    let mut moved = HashSet::new();
    for name in names {
        run.trace.next_item();
        let path = source.path.join(&name);
        let child_target = target.join(&name);
        if went_along(run, &path, &child_target, &moved) {
            continue;
        }
        // It would turn into the marks of the `x` there: asked about, it could be neither replaced nor given back.
        if let Some(of) =
            sidecars.then(|| sidecars_of_others(&[child_target.as_path()])).and_then(|met| met.into_values().next())
        {
            whole = false;
            run.line(LineKind::Skipped, Clash::Of { of }.text(&name_of(&path)));
            continue;
        }
        let child = match look(&path) {
            Ok(child) => child,
            Err(error) => {
                whole = false;
                run.line(LineKind::Failed, io_error(&error).text(&name_of(&path)));
                continue;
            }
        };
        if is_mounted(run.ports.volumes.as_ref(), &child) {
            whole = false;
            run.line(LineKind::Refused, said(REPORT_REFUSED_MOUNT_POINT, &path));
            continue;
        }
        let act = PlannedAct { exists: look(&child_target).ok(), source: child, target: child_target, top: false };
        run.tell(Phase::Acting, Some(&name));
        match move_item(run, placed, &act, true, limits) {
            Ok(true) => {
                if act.source.kind == FoundKind::Folder {
                    run.report.moved_folder(&path);
                }
                moved.insert(path);
            }
            Ok(false) => whole = false,
            Err(failure) => {
                whole = false;
                noted(run, failure)?;
            }
        }
    }
    if !whole {
        return Ok(false);
    }
    stands_alone(run, &source.path)?;
    remove_emptied(run, &source.path)?;
    Ok(true)
}

/// `source`, a `._x` of its own, went with its `x`, which this run renamed within the volume (`moved`): nothing is at
/// `source` any more, and something is at `target`.
fn went_along(run: &Run<'_>, source: &Path, target: &Path, moved: &HashSet<PathBuf>) -> bool {
    let Some(owner) = source.file_name().and_then(owner_of) else { return false };
    moved.contains(&source.with_file_name(owner))
        && matches!(taken_away(run, source, run.device), Ok(true))
        && look(target).is_ok()
}

/// A Replace within one volume: the existing file or link swapped with the source, then the old item, now at the
/// source's path, removed through the deletion point, only when it is the one looked at right before the swap and the
/// moved one is in its place, looked at right before: else what is there stays, with the lock it had and a line; a
/// folder is never swapped, nor what came to the source's place since the plan. After three renames the old one goes
/// only once the disk has the moved one (`is_moved_for_good`). The lock cleared only when the user answered Replace for
/// a locked item, set back if the swap fails. False when the item the user answered about (`answered`) is no longer at
/// the name: gone (the name is free again), written to, or another item put there since, which the exclusive rename
/// then meets and asks about. A swap that stopped with the old item aside is told by `stopped`.
fn replace(
    run: &mut Run<'_>,
    placed: &mut Placed,
    act: &PlannedAct,
    target: &Path,
    (unlock, answered): (bool, Itself),
    limits: &DestinationLimits,
) -> Result<bool, ItemFailure> {
    if act.source.kind == FoundKind::Folder {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_KIND_DIFFERS, &act.source.path)));
    }
    let Ok(existing) = look(target) else { return Ok(false) };
    if existing.itself() != answered {
        return Ok(false);
    }
    if !matches!(existing.kind, FoundKind::File | FoundKind::Link) {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, target)));
    }
    // The system would remove a file `._x` of the user's with the old `x`.
    let sidecars = run.sidecars_of(target);
    if let Some(text) = sidecars.then(|| left_beside(target)).flatten() {
        return Err(ItemFailure::Fail(text));
    }
    let from = run.admit(&act.source.path, Role::Existing)?;
    let to = run.admit(target, Role::Existing)?;
    let failed = |error: CopyError| ItemFailure::Fail(error.text(&name_of(&act.source.path)));
    let before = Itself::at(from.path()).map_err(|error| failed(io_error(&error)))?;
    if before.identity() != act.source.identity() {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, &act.source.path)));
    }
    run.still_on_the_disk(folder_of(target)).map_err(|_| ItemFailure::Gone)?;
    let unlocked = unlocked(run.system, target, &answered, unlock).map_err(|error| failed(io_error(&error)))?;
    let Some((was, locked)) = unlocked.ready_or_said(run, target) else { return Ok(false) };
    // Where three renames hide the old one on the way.
    let aside = OnceCell::new();
    let swapped = swap(run.renames, &run.trace, &from, &to, &was, sidecars, || {
        let free = free_aside(run, target, limits);
        if let Some(free) = &free {
            aside.get_or_init(|| free.path().to_path_buf());
        }
        free
    });
    let is_in_place = |target: &Path| {
        // One that is still written to while it moves is the moved one all the same.
        Itself::at(target).is_ok_and(|now| now.identity() == before.identity() || now.is_renamed_from(&before))
    };
    let stays = |run: &mut Run<'_>, placed: &mut Placed| {
        relock(run, &act.source.path, &was, locked);
        remember(placed, &act.source.path);
        kept_at(run, target, &act.source.path);
    };
    let how = match swapped {
        Ok(how) => how,
        Err(error) => {
            return match stopped(run, placed, error, (from.path(), &before), (target, &was, locked)) {
                Stopped::Taken => Ok(false),
                Stopped::Unchanged(error) | Stopped::Failed(error) | Stopped::Unknown(error) => Err(failed(error)),
                // Nothing goes on the word of such a disk.
                Stopped::Done(error) => {
                    remember(placed, target);
                    stays(run, placed);
                    Err(failed(error))
                }
                Stopped::Placed => {
                    remember(placed, target);
                    Ok(true)
                }
                Stopped::Sidecar(clash) => Err(ItemFailure::of_clash(&clash, &act.source.path)),
            };
        }
    };
    let moved = renamed_to(target, &before);
    placed.insert((moved.device, moved.inode));
    let changed = || ItemFailure::Fail(said(REPORT_FAILED_CHANGED, &act.source.path));
    if how == Swapped::ByRenames {
        let is_replaced = is_moved_for_good(run, &moved);
        // What came to the source's path meanwhile is where its owner put it.
        let is_another = Itself::at(&act.source.path)
            .is_ok_and(|now| !now.is_renamed_from(&was) && now.identity() != was.identity());
        if is_another {
            moved_on(run, placed, target, aside.get(), (&was, locked));
        } else {
            let old = OldItem::swapped(&act.source.path, target, &was, locked);
            put_away(run, placed, &old, is_replaced);
        }
        return if is_in_place(target) { Ok(true) } else { Err(changed()) };
    }
    let old = match run.admit(&act.source.path, Role::Existing) {
        Ok(old) => old,
        Err(refusal) => {
            stays(run, placed);
            return Err(refusal.into());
        }
    };
    let is_old = Itself::at(old.path()).is_ok_and(|now| now.is_renamed_from(&was));
    let is_in_place = is_in_place(target);
    if !is_old || !is_in_place || remove(&run.trace, &old, was.kind().removal()).is_err() {
        stays(run, placed);
    }
    if is_in_place { Ok(true) } else { Err(changed()) }
}

/// The old item `was` of a Replace of `target` by three renames, which the last one put at the source's path, is not
/// there any more: another item is, which is never named nor locked as it. Back at its hidden path `aside` it gets a
/// visible name and its line; else the line says that where it is is not known.
fn moved_on(
    run: &mut Run<'_>,
    placed: &mut Placed,
    target: &Path,
    aside: Option<&PathBuf>,
    (was, locked): (&Itself, Option<u32>),
) {
    let is_old =
        |at: &Path| Itself::at(at).is_ok_and(|now| now.is_renamed_from(was) || now.identity() == was.identity());
    match aside.filter(|aside| is_old(aside)) {
        Some(aside) => put_away(run, placed, &OldItem::swapped(aside, target, was, locked), false),
        None => lost(run, target, locked),
    }
}

/// `moved`, which took its name by one of three renames, is in its place and on the disk for good. One atomic swap needs
/// no such word, as the file system keeps the order of its changes; a disk without a journal may write the end of the
/// old item before the name of the new one.
fn is_moved_for_good(run: &Run<'_>, moved: &Found) -> bool {
    let target = moved.path.as_path();
    // A link is an entry of its folder alone.
    let is_handed_over = moved.kind == FoundKind::Link
        || open_as_itself(target).map(File::from).is_ok_and(|file| {
            let is_it = file.metadata().is_ok_and(|held| Itself::of(&held).identity() == moved.identity());
            is_it && run.system.plain_sync(&file).is_ok()
        });
    is_handed_over
        && not_on_disk(run, target.parent().unwrap_or(target), &BTreeSet::new()).is_empty()
        && look(target).is_ok_and(|now| now.is_still(moved))
}

/// What a source is, read without following a link: the same item (device, inode, type) with the same size, the same
/// modification and the same status change, or it was written meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    device: u64,
    inode: u64,
    mode: u32,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    /// The same item, not written since. `unlinked`: the run removed another name of it (a hard link), which changes
    /// its status, so that is not compared.
    pub(super) fn is_as(self, before: Stamp, unlinked: bool) -> bool {
        let changed = if unlinked { before.changed } else { self.changed };
        Stamp { changed, ..self } == before
    }

    /// The same item, whatever was done to it.
    pub(super) fn is_one_with(self, other: Stamp) -> bool {
        (self.device, self.inode) == (other.device, other.inode)
    }

    /// The stamp of the item that `metadata` is of.
    pub(super) fn of(metadata: &Metadata) -> Stamp {
        Stamp {
            device: metadata.dev(),
            inode: metadata.ino(),
            mode: metadata.mode(),
            size: metadata.size(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
        }
    }
}

/// The stamp of `path` now; `None` when it cannot be read.
pub(super) fn stamp(path: &Path) -> Option<Stamp> {
    fs::symlink_metadata(path).ok().map(|metadata| Stamp::of(&metadata))
}

/// A moved file's or link's source, its copy checked, removed through the deletion point only when it is as it was when
/// its copy began (`before`); one replaced or written since is kept, with a line saying its copy exists. `gone` holds
/// the device and the inode of each one removed. One that somebody removed already needs nothing; one whose disk
/// (`disk`, that of its top item's folder) went stays on it, with its line.
pub(super) fn remove_moved(
    run: &mut Run<'_>,
    source: &Found,
    before: Option<Stamp>,
    gone: &mut HashSet<(u64, u64)>,
    disk: Option<SameDisk>,
) -> Result<(), ItemFailure> {
    if taken_away(run, &source.path, disk)? {
        return Ok(());
    }
    let itself = (source.device, source.inode);
    let is_as_it_was =
        before.zip(stamp(&source.path)).is_some_and(|(before, now)| now.is_as(before, gone.contains(&itself)));
    if !is_as_it_was {
        return Err(ItemFailure::Fail(said(REPORT_KEPT_SOURCE_CHANGED, &source.path)));
    }
    stands_alone(run, &source.path)?;
    let item = run.admit(&source.path, Role::Existing)?;
    remove(&run.trace, &item, source.kind.removal()).map_err(|error| removal_failure(&source.path, error))?;
    run.has_changed = true;
    gone.insert(itself);
    Ok(())
}

/// Whether nothing is at the source `path`, in a folder that is there on `disk`, the disk the source was on: somebody
/// took it away. One whose folder is on another disk now, or on none that can be told, stays where it was, with its
/// line: a disk that went away took nothing from the user, and another one at its path never stands for it.
fn taken_away(run: &Run<'_>, path: &Path, disk: Option<SameDisk>) -> Result<bool, ItemFailure> {
    let Some(folder) = path.parent().filter(|folder| folder.is_dir()) else { return Ok(false) };
    if !look(path).is_err_and(|error| error.kind() == ErrorKind::NotFound) {
        return Ok(false);
    }
    if disk.is_some_and(|disk| disk.holds(run.ports.volumes.as_ref(), folder)) {
        Ok(true)
    } else {
        Err(ItemFailure::Fail(said(REPORT_KEPT_SOURCE_DISK_GONE, path)))
    }
}

/// A moved folder's source, everything inside it moved, removed as an empty folder; one that still holds something
/// stays, with its line, and so does one whose disk went, as `remove_moved` says.
pub(super) fn remove_moved_folder(run: &mut Run<'_>, source: &Path, disk: Option<SameDisk>) -> Result<(), ItemFailure> {
    if taken_away(run, source, disk)? {
        return Ok(());
    }
    stands_alone(run, source)?;
    remove_emptied(run, source)
}

/// No file `._x` of the user's is beside the source `x` on a volume with `._` files, which the system would remove with
/// it; else it stays, with that line.
fn stands_alone(run: &Run<'_>, source: &Path) -> Result<(), ItemFailure> {
    match run.sidecars_of(source).then(|| left_beside(source)).flatten() {
        Some(text) => Err(ItemFailure::Fail(text)),
        None => Ok(()),
    }
}

/// An emptied source folder removed. Everything in it moved, so what is there still stays with it, and says so: a
/// source that stays always has a line.
fn remove_emptied(run: &mut Run<'_>, folder: &Path) -> Result<(), ItemFailure> {
    let item = run.admit(folder, Role::Existing)?;
    match remove(&run.trace, &item, Removal::EmptyFolder) {
        Ok(()) => {
            run.has_changed = true;
            Ok(())
        }
        Err(RemoveError::NotEmpty) => Err(ItemFailure::Skip(said(REPORT_KEPT_NEW_ITEMS, folder))),
        Err(error) => Err(removal_failure(folder, error)),
    }
}

fn removal_failure(path: &Path, error: RemoveError) -> ItemFailure {
    ItemFailure::Fail(match error {
        RemoveError::Locked => said(REPORT_FAILED_LOCKED, path),
        RemoveError::NotEmpty => said(REPORT_FAILED_EXISTS, path),
        RemoveError::Io(error) => io_error(&error).text(&name_of(path)),
    })
}

/// A skip or a failure written as the report's line; a cancel or a refusal handed back.
fn noted(run: &mut Run<'_>, failure: ItemFailure) -> Result<(), ItemFailure> {
    match failure {
        ItemFailure::Skip(text) => run.line(LineKind::Skipped, text),
        ItemFailure::Fail(text) => run.line(LineKind::Failed, text),
        other => return Err(other),
    }
    Ok(())
}

/// The run's end for a cancel or a refusal inside an item; what it `placed` is a change too.
pub(super) fn ended(run: &mut Run<'_>, placed: &Placed, destination: &Path, failure: ItemFailure) -> OperationError {
    run.has_changed |= !placed.is_empty();
    match failure {
        ItemFailure::Refused(reason) => run.refused(reason, destination),
        ItemFailure::Gone => run.gone(),
        _ => run.cancelled(),
    }
}

/// How a rename or a copy under a new name ended.
enum Named {
    /// Done: the cursor lands on the new name.
    Done,
    /// The name was taken meanwhile: asked again under the field.
    Taken,
    /// Not done, with the report's line.
    Left,
    /// Not done, as a `._` file is in the way of the name: asked again, with these words under the field.
    Clash(Text),
}

/// `Copy` or `Move` with `Destination::As`: one item, asked by the name question.
pub(crate) fn run_as(
    run: &mut Run<'_>,
    item: &Location,
    folder: &Location,
    name: &OsStr,
    options: &CopyOptions,
    purpose: NamePurpose,
) -> Result<OperationReport, OperationError> {
    run.tell(Phase::Planning, None);
    run.admit(&item.path, Role::Existing)?;
    let found = look(&item.path)
        .map_err(|error| OperationError::Refused { reason: io_refusal(item.path.clone(), &error).text() })?;
    if found.kind == FoundKind::Special {
        return Err(OperationError::Refused { reason: said(REPORT_FAILED_SPECIAL, &item.path) });
    }
    let (facts, disk) = run.facts_and_disk(&folder.path).map_err(|_| unreadable(&folder.path, ErrorKind::Other))?;
    if facts.read_only {
        return Err(OperationError::Refused { reason: core_text(OPERATION_REFUSED_READ_ONLY) });
    }
    run.device = Some(disk);
    let own = item.path.file_name().unwrap_or_default();
    let kind = found.kind.entry_kind();
    let mut taken = taken_names_but(&folder.path, Some(own))?;
    let mut question = name_question(purpose, &name.to_string_lossy(), kind, taken.clone());
    loop {
        run.tell(Phase::Confirming, None);
        let reply = run.ask(question)?;
        let answer = reply.values.text(name_field().as_str()).unwrap_or_default().to_owned();
        if answer == own.to_string_lossy() {
            return Ok(run.report.clone());
        }
        if let Err(problem) = facts.limits.check_name(&answer) {
            question = asked_again(purpose, &answer, kind, taken.clone(), problem.text(&answer));
            continue;
        }
        run.stop_if_cancelled()?;
        let target = folder.path.join(&answer);
        let named = match purpose {
            NamePurpose::CopyAs => copy_as(run, item, folder, OsStr::new(&answer), options)?,
            _ => rename(run, &found, &target, &facts.limits)?,
        };
        match named {
            Named::Done => {
                run.report.land_on = Some(answer.into());
                return Ok(run.report.clone());
            }
            Named::Left => return Ok(run.report.clone()),
            Named::Taken => {
                taken = taken_names_but(&folder.path, Some(own))?;
                question = asked_again(purpose, &answer, kind, taken.clone(), NameProblem::Taken.text(&answer));
            }
            Named::Clash(text) => {
                taken = taken_names_but(&folder.path, Some(own))?;
                question = asked_again(purpose, &answer, kind, taken.clone(), text);
            }
        }
    }
}

/// The item renamed by the exclusive rename; a taken name that is the item itself under another case of its name (a
/// change of case on a case-insensitive volume) renamed by `rename_case`, by a free hidden name in `limits` where the
/// disk did not take it at once.
fn rename(
    run: &mut Run<'_>,
    found: &Found,
    target: &Path,
    limits: &DestinationLimits,
) -> Result<Named, OperationError> {
    if !unchanged(found) {
        run.line(LineKind::Skipped, said(REPORT_SKIPPED_CHANGED, &found.path));
        return Ok(Named::Left);
    }
    run.tell(Phase::Acting, found.path.file_name());
    let from = run.admit(&found.path, Role::Existing)?;
    let to = run.admit(target, Role::New)?;
    let sidecars = run.sidecars_of(target);
    run.still_on_the_disk(folder_of(target))?;
    let renamed = match rename_new(run.renames, &run.trace, &from, &to, sidecars) {
        Err(RenameError::Exists) if case_of(found, target) => {
            rename_case(run.renames, &run.trace, &from, &to, sidecars, || free_aside(run, &found.path, limits))
        }
        other => other,
    };
    match renamed {
        Ok(()) => {
            run.report.items_done = 1;
            run.report.done = vec![found.path.clone()];
            Ok(Named::Done)
        }
        Err(RenameError::Exists) => Ok(Named::Taken),
        Err(RenameError::Sidecar(clash)) => Ok(Named::Clash(clash.text(&name_of(target)))),
        Err(RenameError::CaseNotTaken { kept, empty }) => {
            for path in &empty {
                run.left_empty(path);
            }
            if let Some(kept) = kept {
                run.has_changed = true;
                let at = TextArg::Path(kept.to_string_lossy().into_owned());
                run.line(LineKind::Failed, said(REPORT_KEPT_CASE_NOT_TAKEN, &found.path).with("kept", at));
            }
            let reason = said(REPORT_FAILED_CASE_NOT_TAKEN, &found.path);
            Err(OperationError::Failed { reason, report: Box::new(run.report.clone()) })
        }
        Err(error) => {
            let reason = run.not_renamed(error).text(&name_of(&found.path));
            Err(OperationError::Failed { reason, report: Box::new(run.report.clone()) })
        }
    }
}

/// `target` names `found` itself, its name differing only by case.
pub(crate) fn case_of(found: &Found, target: &Path) -> bool {
    let lower = |path: &Path| path.file_name().map(|name| name.to_string_lossy().to_lowercase());
    lower(&found.path) == lower(target)
        && look(target).is_ok_and(|there| (there.device, there.inode) == (found.device, found.inode))
}

/// The item planned as a copy into its own folder under `name` and acted as a copy; a name taken by then, at the plan
/// or right before the act, is asked again, never as a conflict.
fn copy_as(
    run: &mut Run<'_>,
    item: &Location,
    folder: &Location,
    name: &OsStr,
    options: &CopyOptions,
) -> Result<Named, OperationError> {
    let planned = plan::plan(run, std::slice::from_ref(item), &folder.path, Transfer::Copy, Some(name))
        .map_err(|refusal| refusal.into_error(run))?;
    if planned.acts.iter().any(|act| act.top && act.exists.is_some()) {
        return Ok(Named::Taken);
    }
    let lines = run.report.lines.len();
    for view in &planned.refused {
        run.line(view.left_out.line_kind(), view.reason.clone());
    }
    run.items_total = Some(planned.items());
    run.bytes_total = planned.size();
    match copy::act(run, &planned, options, Acts::CopyAs)? {
        // Planned again under the next answer, with its own lines.
        Acted::Taken => {
            run.report.lines.truncate(lines);
            return Ok(Named::Taken);
        }
        Acted::Nothing => {}
        Acted::Done => run.report.partly = run.report.items_done == 0 || !planned.refused.is_empty(),
    }
    Ok(if run.report.items_done > 0 { Named::Done } else { Named::Left })
}
