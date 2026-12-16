//! The delete. To the Trash: each item checked again and handed to the deletion point's `trash`; a Trash that cannot
//! take an item asks the no-Trash question for it and every item left before any permanent delete. Permanently: the
//! walked entries removed post-order, a folder only when empty, a locked item never unlocked. Each entry is still the
//! one the question named: by its inode, and on FAT and exFAT, where a freed inode goes to the next file, by all that
//! tells it (`Hold::Whole`). A folder at which another volume is mounted is never entered nor removed, and keeps the
//! folders above it; no entry on another device than its item's folder is removed either.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, CopyError, DeleteMode, ErrorDecision, LineKind, Location, OPERATION_REFUSED_READ_ONLY, OperationError,
    OperationReport, Phase, REPORT_DELETED_PERMANENTLY, REPORT_FAILED_LOCKED, REPORT_KEPT_MARKS, REPORT_KEPT_NEW_ITEMS,
    REPORT_REFUSED_MOUNT_POINT, REPORT_SKIPPED_CHANGED, TextArg, TrashError, core_text, delete_question,
    no_trash_question,
};

use super::make::unreadable;
use super::walk::{Found, FoundKind, WalkError, crosses, device_above, look, same_item, walk};
use super::{Run, name_of, said};
use crate::deletion::{self, Removal, RemoveError};
use crate::io_kind::io_kind;
use crate::sidecar::{Beside, left_beside, owner_of, paired, sidecar_items};
use crate::{Admitted, Role};

/// Deletes `items` to the Trash or permanently, as `mode` says, after the delete's question.
pub(crate) fn run(run: &mut Run<'_>, items: &[Location], mode: DeleteMode) -> Result<OperationReport, OperationError> {
    run.tell(Phase::Planning, None);
    if run.on_a_read_only_volume(items) {
        return Err(OperationError::Refused { reason: core_text(OPERATION_REFUSED_READ_ONLY) });
    }
    // A `._x` with marks goes with its `x`, which is an item too; where `x` stays, so does it.
    let paths: Vec<&Path> = items.iter().map(|item| item.path.as_path()).collect();
    let marks = Marks(sidecar_items(&paths, |folder| run.sidecars_in(folder)));
    let items = items.iter().filter(|item| !marks.0.contains_key(&item.path)).cloned().collect();
    let items = paired(items, |item: &Location| item.path.as_path(), |_| Beside::Before);
    match mode {
        DeleteMode::Trash => to_the_trash(run, &items, &marks),
        DeleteMode::Permanent => permanently(run, &items, &marks),
    }
}

/// Each `._x` with marks left out of the items, with its `x`.
struct Marks(HashMap<PathBuf, PathBuf>);

impl Marks {
    /// The item `item` stays, after its own line: each `._x` of it that is still there stays too, and has its line.
    fn stay_with(&self, run: &mut Run<'_>, item: &Path) {
        let mut stay: Vec<&PathBuf> =
            self.0.iter().filter(|(marks, of)| *of == item && look(marks).is_ok()).map(|(marks, _)| marks).collect();
        stay.sort();
        for marks in stay {
            let text = said(REPORT_KEPT_MARKS, marks).with("of", TextArg::Text(name_of(item)));
            run.line(LineKind::Skipped, text);
        }
    }
}

/// Each item looked at without a walk, the Trash's question, then each item to the Trash in the plan's order.
fn to_the_trash(run: &mut Run<'_>, items: &[Location], marks: &Marks) -> Result<OperationReport, OperationError> {
    let mut plan = Vec::new();
    for item in items {
        run.admit(&item.path, Role::Existing)?;
        let found = look(&item.path).map_err(|error| unreadable(&item.path, error.kind()))?;
        if found.kind == FoundKind::Special {
            left_alone(run, &found);
            marks.stay_with(run, &found.path);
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
        run.trace.next_item();
        run.tell(Phase::Acting, found.path.file_name());
        let more = index + 1 < plan.len();
        let name = name_of(&found.path);
        let mut trashed = false;
        // Each attempt, a Retry's too, checks the item again and admits it right before the act.
        loop {
            run.stop_if_cancelled()?;
            let Some(item) = admitted_unchanged(run, found, Hold::Inode) else { break };
            match deletion::trash(&run.trace, &item, run.ports.trash.as_ref()) {
                Ok(_) => {
                    run.report.items_done += 1;
                    run.report.done.push(found.path.clone());
                    add_bytes(run, found.size);
                    trashed = true;
                }
                Err(TrashError::Unavailable { detail }) => return no_trash(run, &plan[index..], &detail, marks),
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
        if !trashed {
            marks.stay_with(run, &found.path);
        }
    }
    Ok(run.report.clone())
}

/// The Trash could not take `left[0]`: walks it and every item after it, then asks the no-Trash question for them.
/// Confirm deletes permanently exactly what that walk listed, a line for each item deleted so; Cancel leaves them in
/// place and ends the run `Cancelled` with the Trash's line.
fn no_trash(run: &mut Run<'_>, left: &[Found], detail: &str, marks: &Marks) -> Result<OperationReport, OperationError> {
    let mut plan = Vec::new();
    let mut known = HashMap::new();
    for found in left {
        let entries = match walk(&found.path, run.ports.volumes.as_ref(), run.sidecars_of(&found.path), run.cancel) {
            Ok(entries) => entries,
            Err(WalkError::Cancelled) => return Err(run.cancelled()),
            Err(WalkError::Io { path, error }) => {
                let text = CopyError::Failed { kind: io_kind(&error) }.text(&name_of(&path));
                run.line(LineKind::Failed, text);
                marks.stay_with(run, &found.path);
                continue;
            }
        };
        match entries.first() {
            Some(root) if root.kind == FoundKind::Mounted => left_alone(run, root),
            Some(root) if same_item(root, found) => {
                plan.push((hold(run, &found.path, &mut known), entries));
                continue;
            }
            _ => run.line(LineKind::Skipped, said(REPORT_SKIPPED_CHANGED, &found.path)),
        }
        marks.stay_with(run, &found.path);
    }
    let roots: Vec<Found> = plan.iter().filter_map(|(_, entries)| entries.first().cloned()).collect();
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
    for (index, (hold, entries)) in plan.iter().enumerate() {
        // The item the Trash could not take was numbered by the Trash's loop.
        if left.first().is_none_or(|first| first.path != roots[index].path) {
            run.trace.next_item();
        }
        run.tell(Phase::Acting, roots[index].path.file_name());
        if remove_tree(run, entries, *hold, index + 1 < plan.len())? {
            run.line(LineKind::DeletedPermanently, said(REPORT_DELETED_PERMANENTLY, &roots[index].path));
        } else {
            marks.stay_with(run, &roots[index].path);
        }
    }
    Ok(run.report.clone())
}

/// Each item walked, the permanent delete's question (default Cancel), then each item's entries removed post-order.
fn permanently(run: &mut Run<'_>, items: &[Location], marks: &Marks) -> Result<OperationReport, OperationError> {
    let mut plan = Vec::new();
    let mut known = HashMap::new();
    for item in items {
        run.admit(&item.path, Role::Existing)?;
        let entries = match walk(&item.path, run.ports.volumes.as_ref(), run.sidecars_of(&item.path), run.cancel) {
            Ok(entries) => entries,
            Err(WalkError::Cancelled) => return Err(run.cancelled()),
            Err(WalkError::Io { path, error }) => return Err(unreadable(&path, error.kind())),
        };
        match entries.first() {
            Some(root) if root.kind.left_alone().is_some() => {
                left_alone(run, root);
                marks.stay_with(run, &root.path);
            }
            Some(_) => plan.push((hold(run, &item.path, &mut known), entries)),
            None => {}
        }
    }
    let roots: Vec<Found> = plan.iter().filter_map(|(_, entries)| entries.first().cloned()).collect();
    if roots.is_empty() {
        return Ok(run.report.clone());
    }
    let size = plan.iter().flat_map(|(_, entries)| entries).map(|found| found.size).fold(0, u64::saturating_add);
    let size = ByteSize::new(size);
    run.items_total = Some(roots.len() as u64);
    run.bytes_total = Some(size);
    run.tell(Phase::Confirming, None);
    run.ask(delete_question(DeleteMode::Permanent, roots.len() as u64, Some(size), names(&roots)))?;
    for (index, (hold, entries)) in plan.iter().enumerate() {
        run.trace.next_item();
        run.tell(Phase::Acting, roots[index].path.file_name());
        if !remove_tree(run, entries, *hold, index + 1 < plan.len())? {
            marks.stay_with(run, &roots[index].path);
        }
    }
    Ok(run.report.clone())
}

/// How an entry is told to be the one the question named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hold {
    /// By its kind, device and inode.
    Inode,
    /// A file or a link by all that tells it (kind, device, inode, size, date); a folder, whose date changes as its
    /// content goes, by its inode.
    Whole,
}

/// The file systems where a freed inode goes to the next file, by the name `fstatfs` gives.
const INODES_GIVEN_AGAIN: [&str; 2] = ["msdos", "exfat"];

/// How the entries of `item` are held: `Whole` on FAT and exFAT, and where the volume cannot be read. The volume is
/// read once per folder: `known` holds what was said of the folders met so far.
fn hold(run: &Run<'_>, item: &Path, known: &mut HashMap<PathBuf, Hold>) -> Hold {
    let folder = item.parent().unwrap_or(item);
    *known.entry(folder.to_path_buf()).or_insert_with(|| {
        let gives_inodes_again =
            run.facts(folder).map_or(true, |facts| INODES_GIVEN_AGAIN.contains(&facts.file_system.as_str()));
        if gives_inodes_again { Hold::Whole } else { Hold::Inode }
    })
}

/// One item's walked entries removed in reverse of the walk's order (post-order); an entry not removed keeps its
/// folders, silently. The item counts as done only when its root was removed; true then.
fn remove_tree(run: &mut Run<'_>, entries: &[Found], hold: Hold, more_items: bool) -> Result<bool, OperationError> {
    let mut root_removed = false;
    let mut keep: HashSet<PathBuf> = HashSet::new();
    let Some(root) = entries.first() else { return Ok(false) };
    let sidecars = run.sidecars_of(&root.path);
    // Looked at before anything in it goes, and again right before it goes itself.
    if !is_alone(run, root, sidecars) {
        return Ok(false);
    }
    // The device of the folder whose volume `hold` and `sidecars` were read of: no entry on another is removed.
    let above = device_above(&root.path);
    let across: HashSet<&Path> =
        entries.iter().filter(|found| crosses(found.device, above)).map(|found| found.path.as_path()).collect();
    for position in removal_order(entries, sidecars) {
        let found = &entries[position];
        run.stop_if_cancelled()?;
        let removed = if across.contains(found.path.as_path()) {
            // Its line names the first of its branch, as the walk met them.
            if !found.path.parent().is_some_and(|folder| across.contains(folder)) {
                run.line(LineKind::Refused, said(REPORT_REFUSED_MOUNT_POINT, &found.path));
            }
            false
        } else {
            !keep.contains(&found.path)
                && is_alone(run, found, sidecars)
                && remove_entry(run, found, hold, position > 0 || more_items)?
        };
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

/// The positions of `entries` in the order they are removed: post-order, and with `sidecars` each `._x` of its own right
/// before its `x`, which the walk lists right after it: so nothing is left that the system would remove with `x`.
fn removal_order(entries: &[Found], sidecars: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..entries.len()).rev().collect();
    if !sidecars {
        return order;
    }
    let is_pair = |sidecar: &Found, item: &Found| {
        sidecar.path.parent() == item.path.parent()
            && sidecar.path.file_name().and_then(owner_of) == item.path.file_name()
    };
    for at in 1..order.len() {
        let (item, sidecar) = (order[at - 1], order[at]);
        if is_pair(&entries[sidecar], &entries[item]) {
            order.swap(at - 1, at);
        }
    }
    order
}

/// No file `._x` of its own is beside the entry `x` on a volume with `._` files, which the system would remove with it;
/// else it stays, with its line.
fn is_alone(run: &mut Run<'_>, found: &Found, sidecars: bool) -> bool {
    let Some(text) = sidecars.then(|| left_beside(&found.path)).flatten() else { return true };
    run.line(LineKind::Failed, text);
    false
}

/// Removes one entry through the deletion point; `false` (with its line) when it stays.
fn remove_entry(run: &mut Run<'_>, found: &Found, hold: Hold, more: bool) -> Result<bool, OperationError> {
    let removal = match found.kind {
        FoundKind::File => Removal::File,
        FoundKind::Link => Removal::Link,
        FoundKind::Folder => Removal::EmptyFolder,
        FoundKind::Special | FoundKind::Mounted => {
            left_alone(run, found);
            return Ok(false);
        }
    };
    let name = name_of(&found.path);
    // Each attempt, a Retry's too, checks the entry again and admits it right before the act.
    loop {
        let Some(item) = admitted_unchanged(run, found, hold) else { return Ok(false) };
        match deletion::remove(&run.trace, &item, removal) {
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

/// The `Refused` line of an entry that no delete takes: a special file, another volume.
fn left_alone(run: &mut Run<'_>, found: &Found) {
    if let Some(key) = found.kind.left_alone() {
        run.line(LineKind::Refused, said(key, &found.path));
    }
}

/// The entry admitted for its act when it is still what the plan saw, held as `hold` says; else its line
/// (`skipped.changed`, or the reach's refusal) and `None`.
fn admitted_unchanged(run: &mut Run<'_>, found: &Found, hold: Hold) -> Option<Admitted> {
    let is_still = |now: &Found| match hold {
        Hold::Inode => same_item(now, found),
        Hold::Whole => now.is_still(found),
    };
    if !look(&found.path).is_ok_and(|now| is_still(&now)) {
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

#[cfg(test)]
mod tests {
    use std::fs;

    use commander_core::{CancelToken, ReportLine};
    use commander_testing::FakeVolumes;

    use super::*;
    use crate::executor::test_run::with_run;
    use crate::test_sandbox::test_sandbox;

    mod negative {
        use super::*;

        #[test]
        fn an_entry_on_another_device_than_its_items_folder_is_never_removed() {
            let sandbox = test_sandbox();
            for file in ["home/t/a.txt", "home/t/n/x.txt", "home/t/n/y/z.txt"] {
                fs::create_dir_all(sandbox.path(file).parent().unwrap()).unwrap();
                fs::write(sandbox.path(file), "1").unwrap();
            }
            let mut entries = walk(&sandbox.path("home/t"), &FakeVolumes::new(), false, &CancelToken::new()).unwrap();
            // `n` and all below it on another device, as a volume mounted over `t` while it was walked shows them.
            for entry in entries.iter_mut().filter(|entry| entry.path.starts_with(sandbox.path("home/t/n"))) {
                entry.device += 1;
            }

            let (removed, lines) = with_run(&sandbox, Vec::new(), |run| {
                (remove_tree(run, &entries, Hold::Inode, false).unwrap(), run.report.lines.clone())
            });

            assert!(!removed);
            let refused = said(REPORT_REFUSED_MOUNT_POINT, &sandbox.path("home/t/n"));
            assert_eq!(lines, [ReportLine { kind: LineKind::Refused, text: refused }]);
            assert!(!sandbox.path("home/t/a.txt").exists());
            for kept in ["home/t/n/x.txt", "home/t/n/y/z.txt"] {
                assert!(sandbox.path(kept).exists(), "{kept}");
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_item_on_the_device_of_its_folder_is_removed_whole() {
            let sandbox = test_sandbox();

            let (removed, lines) = with_run(&sandbox, Vec::new(), |run| {
                let entries = walk(&sandbox.path("home/docs"), &FakeVolumes::new(), false, &CancelToken::new());
                (remove_tree(run, &entries.unwrap(), Hold::Inode, false).unwrap(), run.report.lines.clone())
            });

            assert!(removed && lines.is_empty());
            assert!(!sandbox.path("home/docs").exists());
        }
    }
}
