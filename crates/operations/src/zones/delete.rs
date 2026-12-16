//! The delete on a zone off the disk. Such a zone has no Trash, so one to the Trash is refused and never turned into
//! another. For good: everything that may go is walked before the question, then it goes entry by entry, children first,
//! each on a token of its own and each found still itself by the zone right before. A folder goes only when the zone
//! finds it empty then, as a phone deletes one with all that is in it.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use commander_core::{
    ByteSize, DeleteMode, ErrorDecision, ItemId, LineKind, Location, OPERATION_REFUSED_NO_TRASH, OperationError,
    OperationReport, Phase, REPORT_FAILED_LOCKED, REPORT_FAILED_SPECIAL, REPORT_NOT_LOOKED_AGAIN, Text, TextArg,
    ZoneError, ZoneItem, core_text, delete_question,
};

use super::copy::unanswered;
use super::disk_files::LOCKED;
use super::plan::{PlanRefusal, as_shown, one_file_notes, walk, writable};
use super::replace::{Acted, acted};
use super::run::{ItemEnd, ZoneRun, name_of, said};
use super::side::Side;
use crate::deletion::remove_in_zone;

/// One of the operation's items: itself first, then everything in it, a folder before its content.
type Walked = Vec<ZoneItem>;

/// Deletes `items` for good after their question; to the Trash nothing is asked, neither of the zone nor of the user.
pub(crate) fn run(
    run: &mut ZoneRun<'_>,
    side: &Side,
    items: &[Location],
    mode: DeleteMode,
) -> Result<OperationReport, OperationError> {
    run.reach.may_change(&side.zone).map_err(|error| OperationError::Refused { reason: error.text() })?;
    if mode == DeleteMode::Trash {
        let reason = core_text(OPERATION_REFUSED_NO_TRASH).with("zone", TextArg::Text(side.name().to_owned()));
        return Err(OperationError::Refused { reason });
    }
    permanently(run, side, items).map_err(|end| run.ended(end))?;
    Ok(run.report.clone())
}

/// What the walk named is all that may go: what is listed once more at the end only corrects the count.
fn permanently(run: &mut ZoneRun<'_>, side: &Side, items: &[Location]) -> Result<(), ItemEnd> {
    let planned = plan(run, side, items).map_err(PlanRefusal::into_end)?;
    let tops: Vec<&ZoneItem> = planned.iter().filter_map(|entries| entries.first()).collect();
    if tops.is_empty() {
        return Ok(());
    }
    let entries: Vec<&ZoneItem> = planned.iter().flatten().collect();
    let bytes = ByteSize::new(entries.iter().map(|entry| entry.size.get()).fold(0, u64::saturating_add));
    let count = tops.len() as u64;
    run.items_total = Some(count);
    run.bytes_total = Some(bytes);
    run.tell(Phase::Confirming, None);
    let names = tops.iter().map(|top| name_of(&top.path)).collect();
    let question = delete_question(DeleteMode::Permanent, count, Some(bytes), names);
    run.ask(question.with_delete_notes(one_file_notes(&entries, side.name())))?;
    let mut went = Vec::new();
    for (index, (entries, top)) in planned.iter().zip(tops).enumerate() {
        if remove_tree(run, side, entries, index + 1 < planned.len())? {
            went.push(top);
        }
    }
    look_again(run, side, &went)
}

/// Each item looked at, then walked; a special file of the Mac's is left out with its line.
fn plan(run: &mut ZoneRun<'_>, side: &Side, items: &[Location]) -> Result<Vec<Walked>, PlanRefusal> {
    run.tell(Phase::Planning, None);
    let Some(first) = items.first() else { return Ok(Vec::new()) };
    writable(side, &first.path)?;
    let mut tops = Vec::with_capacity(items.len());
    for item in items {
        run.tell(Phase::Planning, item.path.file_name());
        match as_shown(run, side, &item.path)? {
            Ok(top) => tops.push(top),
            Err(text) => run.line(LineKind::Skipped, text),
        }
    }
    let mut planned = Vec::with_capacity(tops.len());
    for top in tops {
        if side.is_special(&top) {
            run.line(LineKind::Refused, said(REPORT_FAILED_SPECIAL, &top.path));
        } else {
            planned.push(walk(run, side, top)?);
        }
    }
    Ok(planned)
}

/// The entries of one item, the last of the walk first. One that stays keeps its folders, which are not tried and have
/// no line. The item counts only when it went itself: `true` then.
fn remove_tree(run: &mut ZoneRun<'_>, side: &Side, entries: &[ZoneItem], more_items: bool) -> Result<bool, ItemEnd> {
    let mut kept: HashSet<&Path> = HashSet::new();
    let mut went = false;
    for (position, entry) in entries.iter().enumerate().rev() {
        let is_top = position == 0;
        if !kept.contains(entry.path.as_path()) {
            run.tell(Phase::Acting, entry.path.file_name());
            run.stop_if_cancelled()?;
            if remove_entry(run, side, entry, !is_top || more_items)? {
                run.report.bytes_done = ByteSize::new(run.report.bytes_done.get().saturating_add(entry.size.get()));
                if is_top {
                    went = true;
                    run.report.items_done += 1;
                    run.report.done.push(entry.path.clone());
                }
                continue;
            }
        }
        kept.extend(entry.path.parent());
    }
    Ok(went)
}

/// Removes one entry; `false`, with its line, when it stays. An act that nobody answered ends the run and is not sent
/// again.
fn remove_entry(run: &mut ZoneRun<'_>, side: &Side, entry: &ZoneItem, more: bool) -> Result<bool, ItemEnd> {
    let path = &entry.path;
    run.next_item();
    if side.is_special(entry) {
        run.line(LineKind::Refused, said(REPORT_FAILED_SPECIAL, path));
        return Ok(false);
    }
    // Each attempt, a Retry's too, has a token of its own, and the zone checks the entry again inside the act.
    loop {
        let admitted = run.reach.admit_item(&side.zone, entry).map_err(|error| run.refused(path, &error))?;
        run.acted = true;
        let error = match acted(remove_in_zone(&run.trace, &admitted)) {
            Acted::Done(()) => return Ok(true),
            Acted::OnlySaid => ZoneError::OnlySaid,
            Acted::Unknown(error) => return Err(unanswered(run, side, path, &error)),
            Acted::Refused(ZoneError::Cancelled) => return Err(ItemEnd::Cancelled),
            Acted::Refused(error) => error,
        };
        let text = words(&error, side, path);
        let kind = match error {
            ZoneError::Changed | ZoneError::NotFound | ZoneError::NotEmpty => LineKind::Skipped,
            ZoneError::PermissionDenied => match run.policies.error(path, text.clone(), more, run.questions) {
                Ok(ErrorDecision::Retry) => {
                    run.stop_if_cancelled()?;
                    continue;
                }
                Ok(ErrorDecision::Skip) => LineKind::Skipped,
                Err(_) => return Err(ItemEnd::Cancelled),
            },
            _ => LineKind::Failed,
        };
        run.line(kind, text);
        return Ok(false);
    }
}

/// The items `went`, each answered as done, looked for once more by one listing of their folder: a phone may call the
/// delete of an entry done and list it on, as it does with another entry of a file that is gone. Such a one is said as
/// unknown and is not counted. Told by the id, which another item of its name does not share. An entry inside a folder is
/// not looked for: listed on, it keeps its folder. A cancel leaves the look out; a zone lost in it ends the run.
fn look_again(run: &mut ZoneRun<'_>, side: &Side, went: &[&ZoneItem]) -> Result<(), ItemEnd> {
    // A panel shows one folder, so there is one.
    let folders: BTreeSet<&Path> = went.iter().filter_map(|item| item.path.parent()).collect();
    for folder in folders {
        if run.cancel.is_cancelled() {
            return Ok(());
        }
        run.next_item();
        let listed = match listed_in(run, side, folder) {
            Ok(listed) => listed,
            Err(ZoneError::Cancelled) => return Ok(()),
            Err(error) => {
                if let Some(end) = ItemEnd::of_run(&error) {
                    return Err(end);
                }
                let zone = TextArg::Text(side.name().to_owned());
                run.line(LineKind::Failed, said(REPORT_NOT_LOOKED_AGAIN, folder).with("zone", zone));
                continue;
            }
        };
        for item in went.iter().filter(|item| item.path.parent() == Some(folder) && listed.contains(&item.id)) {
            run.report.items_done = run.report.items_done.saturating_sub(1);
            run.report.done.retain(|path| *path != item.path);
            run.report.bytes_done = ByteSize::new(run.report.bytes_done.get().saturating_sub(item.size.get()));
            run.next_item();
            run.line(LineKind::Failed, words(&ZoneError::OnlySaid, side, &item.path));
        }
    }
    Ok(())
}

/// The ids of what the zone lists in `folder` now; none when the folder is gone too.
fn listed_in(run: &ZoneRun<'_>, side: &Side, folder: &Path) -> Result<HashSet<ItemId>, ZoneError> {
    let Some(folder) = side.files().look(folder, run.cancel)? else { return Ok(HashSet::new()) };
    Ok(side.files().children(&folder, run.cancel)?.into_iter().map(|item| item.id).collect())
}

/// What the report says of an entry that stays.
fn words(error: &ZoneError, side: &Side, path: &Path) -> Text {
    match error {
        ZoneError::Failed { kind } if kind == LOCKED => said(REPORT_FAILED_LOCKED, path),
        // Its own words are those of a copy.
        ZoneError::OnlySaid => ZoneError::Unconfirmed.text(&name_of(path), side.name()),
        error => error.text(&name_of(path), side.name()),
    }
}
