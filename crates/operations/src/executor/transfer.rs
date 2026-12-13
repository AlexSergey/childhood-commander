//! The move, the rename and the copy under a new name. A move within one volume renames each top item exclusively (the
//! inode kept), a conflict asked as for a copy and two folders merged item by item. Across volumes it is the copy's
//! acts, each source removed through the deletion point only after its copy is checked and on the disk for good
//! (permanently: the item exists at the destination). A rename or a copy under a new name is one item in its own
//! folder, asked by the name question.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use commander_core::{
    CopyError, CopyOptions, LineKind, Location, NameProblem, NamePurpose, OPERATION_REFUSED_READ_ONLY,
    OPERATION_STOPPED, OperationError, OperationReport, Phase, REPORT_FAILED_EXISTS, REPORT_FAILED_LOCKED,
    REPORT_FAILED_SPECIAL, REPORT_KEPT_SOURCE_CHANGED, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_CHANGED,
    REPORT_SKIPPED_KIND_DIFFERS, TextArg, Transfer, core_text, name_field, name_question,
};

use super::conflict::{Resolution, clear_lock, decide_moving, restore_flags};
use super::copy::{
    self, Acted, Acts, ItemFailure, Placed, TAKEN_ATTEMPTS, kept_at, remember, rename_existing, retry_or, sibling,
};
use super::make::{asked_again, taken_names_but, unreadable};
use super::plan::{self, PlannedAct, TransferPlan};
use super::walk::{Found, FoundKind, Identity, look, unchanged};
use super::{Run, name_of, said};
use crate::Role;
use crate::deletion::{Removal, RemoveError, RenameError, remove, rename_case, rename_new, swap};
use crate::disk_copier::io_error;
use crate::reach::io_refusal;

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

/// Each top item moved by the exclusive rename in the plan's order; `items_done` counts those moved whole.
fn move_within(run: &mut Run<'_>, plan: &TransferPlan) -> Result<(), OperationError> {
    let mut placed = Placed::new();
    for (index, act) in plan.acts.iter().enumerate() {
        run.tell(Phase::Acting, act.source.path.file_name());
        let more = index + 1 < plan.acts.len();
        match move_item(run, &mut placed, act, more) {
            Ok(true) => {
                run.report.items_done += 1;
                run.report.done.push(act.source.path.clone());
            }
            Ok(false) => {}
            Err(failure) => noted(run, failure).map_err(|failure| ended(run, &placed, &plan.destination, failure))?,
        }
    }
    run.tell(Phase::Acting, None);
    Ok(())
}

/// One item renamed to its target, a taken name asked about as for a copy (Resume never offered); true when it moved
/// whole (a merged folder whose every item moved, then removed).
fn move_item(run: &mut Run<'_>, placed: &mut Placed, act: &PlannedAct, more: bool) -> Result<bool, ItemFailure> {
    run.stop_if_cancelled()?;
    if !unchanged(&act.source) {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, &act.source.path)));
    }
    let mut target = act.target.clone();
    let mut existing = if act.exists.is_some() { look(&target).ok() } else { None };
    let mut taken = 0;
    loop {
        if let Some(there) = existing.take() {
            if placed.contains(&(there.device, there.inode)) {
                return Err(ItemFailure::Fail(said(REPORT_FAILED_EXISTS, &act.source.path)));
            }
            let here = PlannedAct { target: target.clone(), ..act.clone() };
            match decide_moving(run, &here, &there, more)? {
                Resolution::Merge => return merge(run, placed, &act.source, &target),
                Resolution::Skip(text) => return Err(ItemFailure::Skip(text)),
                Resolution::Fail(text) => return Err(ItemFailure::Fail(text)),
                Resolution::KeepBoth(name) => target = sibling(&target, &name),
                Resolution::RenameExisting(name) => {
                    rename_existing(run, placed, &target, &sibling(&target, &name))?;
                }
                Resolution::Replace { unlock, answered } => {
                    if replace(run, placed, act, &target, unlock, answered)? {
                        return Ok(true);
                    }
                }
                // Never offered: no prefix is checked for a move within one volume.
                Resolution::Resume(_) => {
                    return Err(ItemFailure::Skip(said(REPORT_SKIPPED_ANSWERED, &act.source.path)));
                }
            }
        }
        let from = run.admit(&act.source.path, Role::Existing)?;
        let to = run.admit(&target, Role::New)?;
        match rename_new(&from, &to) {
            Ok(()) => {
                placed.insert((act.source.device, act.source.inode));
                return Ok(true);
            }
            Err(RenameError::Exists) => {
                taken += 1;
                if taken >= TAKEN_ATTEMPTS {
                    return Err(ItemFailure::Fail(said(REPORT_FAILED_EXISTS, &act.source.path)));
                }
                existing = look(&target).ok();
            }
            Err(RenameError::Io(error)) => retry_or(run, act, &io_error(&error), more)?,
        }
    }
}

/// Two folders merged: each item inside the source moved into the target the same way, then the emptied source removed
/// (one still holding something, a child skipped or added, is kept silently). True when it moved whole.
fn merge(run: &mut Run<'_>, placed: &mut Placed, source: &Found, target: &Path) -> Result<bool, ItemFailure> {
    let mut names = fs::read_dir(&source.path)
        .and_then(|entries| entries.map(|entry| entry.map(|entry| entry.file_name())).collect::<Result<Vec<_>, _>>())
        .map_err(|error| ItemFailure::Fail(io_error(&error).text(&name_of(&source.path))))?;
    names.sort();
    let mut whole = true;
    for name in names {
        let path = source.path.join(&name);
        let child = match look(&path) {
            Ok(child) => child,
            Err(error) => {
                whole = false;
                run.line(LineKind::Failed, io_error(&error).text(&name_of(&path)));
                continue;
            }
        };
        let child_target = target.join(&name);
        let act = PlannedAct { exists: look(&child_target).ok(), source: child, target: child_target, top: false };
        run.tell(Phase::Acting, Some(&name));
        match move_item(run, placed, &act, true) {
            Ok(moved) => whole &= moved,
            Err(failure) => {
                whole = false;
                noted(run, failure)?;
            }
        }
    }
    Ok(whole && remove_emptied(run, &source.path)?)
}

/// A Replace within one volume: the existing file or link swapped with the source, then the old item, now at the
/// source's path, removed through the deletion point; a folder is never swapped. The lock cleared only when the user
/// answered Replace for a locked item, set back if the swap fails. False when the item the user answered about
/// (`answered`) is no longer at the name: gone (the name is free again), or another item put there since, which the
/// exclusive rename then meets and asks about.
fn replace(
    run: &mut Run<'_>,
    placed: &mut Placed,
    act: &PlannedAct,
    target: &Path,
    unlock: bool,
    answered: Identity,
) -> Result<bool, ItemFailure> {
    if act.source.kind == FoundKind::Folder {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_KIND_DIFFERS, &act.source.path)));
    }
    let Ok(existing) = look(target) else { return Ok(false) };
    if existing.identity() != answered {
        return Ok(false);
    }
    if !matches!(existing.kind, FoundKind::File | FoundKind::Link) {
        return Err(ItemFailure::Skip(said(REPORT_SKIPPED_CHANGED, target)));
    }
    let from = run.admit(&act.source.path, Role::Existing)?;
    let to = run.admit(target, Role::Existing)?;
    let failed = |error: CopyError| ItemFailure::Fail(error.text(&name_of(&act.source.path)));
    let locked = if unlock { Some(clear_lock(target).map_err(|error| failed(io_error(&error)))?) } else { None };
    if let Err(error) = swap(&from, &to) {
        if let Some(flags) = locked {
            let _ = restore_flags(target, flags);
        }
        return Err(failed(match error {
            RenameError::Io(error) => io_error(&error),
            RenameError::Exists => CopyError::Exists,
        }));
    }
    placed.insert((act.source.device, act.source.inode));
    let removal = existing.kind.removal();
    let old = match run.admit(&act.source.path, Role::Existing) {
        Ok(old) => old,
        Err(refusal) => {
            kept_at(run, target, &act.source.path);
            return Err(refusal.into());
        }
    };
    if remove(&old, removal).is_err() {
        remember(placed, &act.source.path);
        kept_at(run, target, &act.source.path);
    }
    Ok(true)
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
}

/// The stamp of `path` now; `None` when it cannot be read.
pub(super) fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = fs::symlink_metadata(path).ok()?;
    Some(Stamp {
        device: metadata.dev(),
        inode: metadata.ino(),
        mode: metadata.mode(),
        size: metadata.size(),
        modified: (metadata.mtime(), metadata.mtime_nsec()),
        changed: (metadata.ctime(), metadata.ctime_nsec()),
    })
}

/// A moved file's or link's source, its copy checked, removed through the deletion point only when it is as it was when
/// its copy began (`before`); one replaced or written since is kept, with a line saying its copy exists. `gone` holds
/// the device and the inode of each one removed. One that somebody removed already needs nothing.
pub(super) fn remove_moved(
    run: &mut Run<'_>,
    source: &Found,
    before: Option<Stamp>,
    gone: &mut HashSet<(u64, u64)>,
) -> Result<(), ItemFailure> {
    if is_gone(&source.path) {
        return Ok(());
    }
    let itself = (source.device, source.inode);
    let is_as_it_was =
        before.zip(stamp(&source.path)).is_some_and(|(before, now)| now.is_as(before, gone.contains(&itself)));
    if !is_as_it_was {
        return Err(ItemFailure::Fail(said(REPORT_KEPT_SOURCE_CHANGED, &source.path)));
    }
    let item = run.admit(&source.path, Role::Existing)?;
    remove(&item, source.kind.removal()).map_err(|error| removal_failure(&source.path, error))?;
    gone.insert(itself);
    Ok(())
}

/// Nothing is at `path`, in a folder that is there: a disk that went away took nothing from the user.
fn is_gone(path: &Path) -> bool {
    look(path).is_err_and(|error| error.kind() == ErrorKind::NotFound) && path.parent().is_some_and(Path::is_dir)
}

/// A moved folder's source, everything inside it moved, removed as an empty folder; false when something is still in
/// it.
pub(super) fn remove_moved_folder(run: &mut Run<'_>, source: &Path) -> Result<bool, ItemFailure> {
    if is_gone(source) { Ok(true) } else { remove_emptied(run, source) }
}

/// An emptied source folder removed; false when it still holds something.
fn remove_emptied(run: &mut Run<'_>, folder: &Path) -> Result<bool, ItemFailure> {
    let item = run.admit(folder, Role::Existing)?;
    match remove(&item, Removal::EmptyFolder) {
        Ok(()) => Ok(true),
        Err(RemoveError::NotEmpty) => Ok(false),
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

/// The run's end for a cancel or a refusal inside an item. The reach's own words say that nothing was done: once the
/// run changed something there are others, with its report.
pub(super) fn ended(run: &Run<'_>, placed: &Placed, destination: &Path, failure: ItemFailure) -> OperationError {
    match failure {
        ItemFailure::Refused(reason) if placed.is_empty() => OperationError::Refused { reason },
        ItemFailure::Refused(reason) => {
            let path = reason.args().get("path").cloned();
            let path = path.unwrap_or_else(|| TextArg::Path(destination.to_string_lossy().into_owned()));
            let reason = core_text(OPERATION_STOPPED).with("path", path);
            OperationError::Failed { reason, report: Box::new(run.report.clone()) }
        }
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
    let facts = run.ports.volumes.facts(&folder.path).map_err(|_| unreadable(&folder.path, ErrorKind::Other))?;
    if facts.read_only {
        return Err(OperationError::Refused { reason: core_text(OPERATION_REFUSED_READ_ONLY) });
    }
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
            _ => rename(run, &found, &target)?,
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
        }
    }
}

/// The item renamed by the exclusive rename; a taken name that is the item itself under another case of its name (a
/// change of case on a case-insensitive volume) renamed by `rename_case`.
fn rename(run: &mut Run<'_>, found: &Found, target: &Path) -> Result<Named, OperationError> {
    if !unchanged(found) {
        run.line(LineKind::Skipped, said(REPORT_SKIPPED_CHANGED, &found.path));
        return Ok(Named::Left);
    }
    run.tell(Phase::Acting, found.path.file_name());
    let from = run.admit(&found.path, Role::Existing)?;
    let to = run.admit(target, Role::New)?;
    let renamed = match rename_new(&from, &to) {
        Err(RenameError::Exists) if case_of(found, target) => rename_case(&from, &to),
        other => other,
    };
    match renamed {
        Ok(()) => {
            run.report.items_done = 1;
            run.report.done = vec![found.path.clone()];
            Ok(Named::Done)
        }
        Err(RenameError::Exists) => Ok(Named::Taken),
        Err(RenameError::Io(error)) => {
            let reason = io_error(&error).text(&name_of(&found.path));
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
        run.line(LineKind::Refused, view.reason.clone());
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
