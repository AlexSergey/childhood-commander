//! The delete. To the Trash: each item checked again and handed to the deletion point's `trash`; a Trash that cannot
//! take an item asks the no-Trash question for it and every item left before any permanent delete. Permanently: the
//! walked entries removed post-order, a folder only when empty, a locked item never unlocked.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::PathBuf;

use commander_core::{
    ByteSize, CopyError, DeleteMode, ErrorDecision, LineKind, Location, OperationError, OperationReport, Phase,
    REPORT_DELETED_PERMANENTLY, REPORT_FAILED_LOCKED, REPORT_FAILED_SPECIAL, REPORT_KEPT_NEW_ITEMS,
    REPORT_SKIPPED_CHANGED, TrashError, delete_question, no_trash_question,
};

use super::make::unreadable;
use super::walk::{Found, FoundKind, WalkError, look, same_item, unchanged, walk};
use super::{Run, name_of, said};
use crate::deletion::{self, Removal, RemoveError};
use crate::io_kind::io_kind;
use crate::{Admitted, Role};

/// Deletes `items` to the Trash or permanently, as `mode` says, after the delete's question.
pub(crate) fn run(run: &mut Run<'_>, items: &[Location], mode: DeleteMode) -> Result<OperationReport, OperationError> {
    run.tell(Phase::Planning, None);
    match mode {
        DeleteMode::Trash => to_the_trash(run, items),
        DeleteMode::Permanent => permanently(run, items),
    }
}

/// Each item looked at without a walk, the Trash's question, then each item to the Trash in the plan's order.
fn to_the_trash(run: &mut Run<'_>, items: &[Location]) -> Result<OperationReport, OperationError> {
    let mut plan = Vec::new();
    for item in items {
        run.admit(&item.path, Role::Existing)?;
        let found = look(&item.path).map_err(|error| unreadable(&item.path, error.kind()))?;
        if found.kind == FoundKind::Special {
            run.line(LineKind::Refused, said(REPORT_FAILED_SPECIAL, &found.path));
        } else {
            plan.push(found);
        }
    }
    if plan.is_empty() {
        return Ok(run.report.clone());
    }
    let size = files_size(&plan);
    run.items_total = Some(plan.len() as u64);
    run.bytes_total = size;
    run.tell(Phase::Confirming, None);
    run.ask(delete_question(DeleteMode::Trash, plan.len() as u64, size, names(&plan)))?;
    for (index, found) in plan.iter().enumerate() {
        run.tell(Phase::Acting, found.path.file_name());
        let more = index + 1 < plan.len();
        let name = name_of(&found.path);
        // Each attempt, a Retry's too, checks the item again and admits it right before the act.
        loop {
            run.stop_if_cancelled()?;
            let Some(item) = admitted_unchanged(run, found) else { break };
            match deletion::trash(&item, run.ports.trash.as_ref()) {
                Ok(_) => {
                    run.report.items_done += 1;
                    run.report.done.push(found.path.clone());
                    add_bytes(run, found.size);
                }
                Err(TrashError::Unavailable { detail }) => return no_trash(run, &plan[index..], &detail),
                Err(error @ TrashError::Refused) => run.line(LineKind::Failed, error.text(&name)),
                Err(error @ TrashError::Failed { .. }) => {
                    match run.policies.error(&found.path, error.text(&name), more, run.questions) {
                        Ok(ErrorDecision::Retry) => continue,
                        Ok(ErrorDecision::Skip) => run.line(LineKind::Skipped, error.text(&name)),
                        Err(_) => return Err(run.cancelled()),
                    }
                }
            }
            break;
        }
    }
    Ok(run.report.clone())
}

/// The Trash could not take `left[0]`: walks it and every item after it, then asks the no-Trash question for them.
/// Confirm deletes permanently exactly what that walk listed, a line for each item deleted so; Cancel leaves them in
/// place and ends the run `Cancelled` with the Trash's line.
fn no_trash(run: &mut Run<'_>, left: &[Found], detail: &str) -> Result<OperationReport, OperationError> {
    let mut plan = Vec::new();
    for found in left {
        let entries = match walk(&found.path, run.cancel) {
            Ok(entries) => entries,
            Err(WalkError::Cancelled) => return Err(run.cancelled()),
            Err(WalkError::Io { path, error }) => {
                let text = CopyError::Failed { kind: io_kind(&error) }.text(&name_of(&path));
                run.line(LineKind::Failed, text);
                continue;
            }
        };
        match entries.first() {
            Some(root) if same_item(root, found) => plan.push(entries),
            _ => run.line(LineKind::Skipped, said(REPORT_SKIPPED_CHANGED, &found.path)),
        }
    }
    let roots: Vec<Found> = plan.iter().filter_map(|entries| entries.first().cloned()).collect();
    if roots.is_empty() {
        return Ok(run.report.clone());
    }
    run.tell(Phase::Confirming, None);
    let question = no_trash_question(roots.len() as u64, files_size(&roots), names(&roots), detail);
    if run.questions.ask(question).is_err() {
        let error = TrashError::Unavailable { detail: detail.to_owned() };
        run.line(LineKind::Failed, error.text(&name_of(&roots[0].path)));
        return Err(run.cancelled());
    }
    for (index, entries) in plan.iter().enumerate() {
        run.tell(Phase::Acting, roots[index].path.file_name());
        if remove_tree(run, entries, index + 1 < plan.len())? {
            run.line(LineKind::DeletedPermanently, said(REPORT_DELETED_PERMANENTLY, &roots[index].path));
        }
    }
    Ok(run.report.clone())
}

/// Each item walked, the permanent delete's question (default Cancel), then each item's entries removed post-order.
fn permanently(run: &mut Run<'_>, items: &[Location]) -> Result<OperationReport, OperationError> {
    let mut plan = Vec::new();
    for item in items {
        run.admit(&item.path, Role::Existing)?;
        let entries = match walk(&item.path, run.cancel) {
            Ok(entries) => entries,
            Err(WalkError::Cancelled) => return Err(run.cancelled()),
            Err(WalkError::Io { path, error }) => return Err(unreadable(&path, error.kind())),
        };
        match entries.first() {
            Some(root) if root.kind == FoundKind::Special => {
                run.line(LineKind::Refused, said(REPORT_FAILED_SPECIAL, &root.path));
            }
            Some(_) => plan.push(entries),
            None => {}
        }
    }
    let roots: Vec<Found> = plan.iter().filter_map(|entries| entries.first().cloned()).collect();
    if roots.is_empty() {
        return Ok(run.report.clone());
    }
    let size = ByteSize::new(plan.iter().flatten().map(|found| found.size).fold(0, u64::saturating_add));
    run.items_total = Some(roots.len() as u64);
    run.bytes_total = Some(size);
    run.tell(Phase::Confirming, None);
    run.ask(delete_question(DeleteMode::Permanent, roots.len() as u64, Some(size), names(&roots)))?;
    for (index, entries) in plan.iter().enumerate() {
        run.tell(Phase::Acting, roots[index].path.file_name());
        remove_tree(run, entries, index + 1 < plan.len())?;
    }
    Ok(run.report.clone())
}

/// One item's walked entries removed in reverse of the walk's order (post-order); an entry not removed keeps its
/// folders, silently. The item counts as done only when its root was removed; true then.
fn remove_tree(run: &mut Run<'_>, entries: &[Found], more_items: bool) -> Result<bool, OperationError> {
    let mut root_removed = false;
    let mut keep: HashSet<PathBuf> = HashSet::new();
    for (position, found) in entries.iter().enumerate().rev() {
        run.stop_if_cancelled()?;
        let removed = !keep.contains(&found.path) && remove_entry(run, found, position > 0 || more_items)?;
        if removed {
            if position == 0 {
                run.report.items_done += 1;
                run.report.done.push(found.path.clone());
                root_removed = true;
            }
        } else if position > 0
            && let Some(parent) = found.path.parent()
        {
            keep.insert(parent.to_path_buf());
        }
    }
    Ok(root_removed)
}

/// Removes one entry through the deletion point; `false` (with its line) when it stays.
fn remove_entry(run: &mut Run<'_>, found: &Found, more: bool) -> Result<bool, OperationError> {
    let removal = match found.kind {
        FoundKind::File => Removal::File,
        FoundKind::Link => Removal::Link,
        FoundKind::Folder => Removal::EmptyFolder,
        FoundKind::Special => {
            run.line(LineKind::Refused, said(REPORT_FAILED_SPECIAL, &found.path));
            return Ok(false);
        }
    };
    let name = name_of(&found.path);
    // Each attempt, a Retry's too, checks the entry again and admits it right before the act.
    loop {
        let Some(item) = admitted_unchanged(run, found) else { return Ok(false) };
        match deletion::remove(&item, removal) {
            Ok(()) => {
                add_bytes(run, found.size);
                return Ok(true);
            }
            Err(RemoveError::NotEmpty) => run.line(LineKind::Skipped, said(REPORT_KEPT_NEW_ITEMS, &found.path)),
            Err(RemoveError::Locked) => run.line(LineKind::Failed, said(REPORT_FAILED_LOCKED, &found.path)),
            Err(RemoveError::Io(error)) => {
                let text = CopyError::Failed { kind: io_kind(&error) }.text(&name);
                if error.kind() == ErrorKind::PermissionDenied {
                    match run.policies.error(&found.path, text.clone(), more, run.questions) {
                        Ok(ErrorDecision::Retry) => {
                            run.stop_if_cancelled()?;
                            continue;
                        }
                        Ok(ErrorDecision::Skip) => run.line(LineKind::Skipped, text),
                        Err(_) => return Err(run.cancelled()),
                    }
                } else {
                    run.line(LineKind::Failed, text);
                }
            }
        }
        return Ok(false);
    }
}

/// The entry admitted for its act when it is still what the plan saw; else its line (`skipped.changed`, or the
/// reach's refusal) and `None`.
fn admitted_unchanged(run: &mut Run<'_>, found: &Found) -> Option<Admitted> {
    if !unchanged(found) {
        run.line(LineKind::Skipped, said(REPORT_SKIPPED_CHANGED, &found.path));
        return None;
    }
    match run.reach.admit(&found.path, Role::Existing) {
        Ok(item) => Some(item),
        Err(refusal) => {
            run.line(LineKind::Refused, refusal.text());
            None
        }
    }
}

/// The items' bytes when every one is a file; else unknown.
fn files_size(found: &[Found]) -> Option<ByteSize> {
    found
        .iter()
        .all(|found| found.kind == FoundKind::File)
        .then(|| ByteSize::new(found.iter().map(|found| found.size).fold(0, u64::saturating_add)))
}

fn add_bytes(run: &mut Run<'_>, size: u64) {
    run.report.bytes_done = ByteSize::new(run.report.bytes_done.get().saturating_add(size));
}

fn names(found: &[Found]) -> Vec<String> {
    found.iter().map(|found| name_of(&found.path)).collect()
}
