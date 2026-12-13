//! The transfer question of a plan, asked until the destination stands: a typed one is planned again and asked again
//! with the values kept; a refused one is asked again under its field.

use std::iter;
use std::path::{Component, Path, PathBuf};

use commander_core::{
    CopyOptions, DestinationAnswer, FieldId, FieldKind, FieldProblem, Location, OPERATION_UNAVAILABLE, Phase, Placing,
    Question, QuestionError, REPORT_ONE_FILE_TAKEN, Text, TextArg, Transfer, TransferFacts, ZoneFacts, ZoneItem,
    conflicts_note, core_text, destination_answer, first_notes, first_one_file_note, keep_both_no_dates_note,
    no_dates_note, one_file_note, only_content_note, transfer_fields, transfer_question, zone_note,
};

use super::super::route::Route;
use super::super::run::{ItemEnd, ZoneRun, name_of, said};
use super::super::side::Side;
use super::{PlanRefusal, ZonePlan, folder_again, plan, removes};
use crate::executor::without_dots;

const DESTINATION_FIELD: &str = "destination";
const VERIFY_FIELD: &str = "verify";

/// A plan the user confirmed.
pub(crate) struct Confirmed {
    /// The plan, made for the destination confirmed.
    pub(crate) plan: ZonePlan,
    /// The destination's side, for the folder confirmed.
    pub(crate) to: Side,
    /// The verify as confirmed.
    pub(crate) options: CopyOptions,
}

/// Plans `items` of `from` into `proposed` of `to` and asks until the destination stands. A plan that keeps nothing is
/// not asked. Once confirmed, each refused item is a `Refused` line and another folder than the proposed one is the
/// report's `written_to`.
pub(crate) fn confirm(
    run: &mut ZoneRun<'_>,
    items: &[Location],
    (from, to): (&Side, &Side),
    proposed: &Path,
    (options, transfer, way): (&CopyOptions, Transfer, Route),
) -> Result<Confirmed, ItemEnd> {
    let planned = plan(run, items, (from, to), proposed, (transfer, way)).map_err(PlanRefusal::into_end)?;
    let first_folder = planned.folder.clone();
    // A typed path belongs to the destination's zone: the sources' folder is no path of it when they are two.
    let source_folder = items.first().and_then(|item| item.path.parent()).filter(|_| from.same_zone(to));
    let relative_to = source_folder.unwrap_or(&first_folder.path).to_path_buf();
    let mut confirmed = Confirmed { plan: planned, to: to.clone(), options: options.clone() };
    let mut verify = false;
    let mut shown = shown_path(&first_folder.path);
    let mut problem = None;
    while !confirmed.plan.acts.is_empty() {
        confirmed.plan.tell_totals(run);
        run.tell(Phase::Confirming, None);
        let asked = question(&confirmed.plan, (from, to), transfer, &shown, verify);
        // The fields are the core's own, so the question is always well formed.
        let asked = asked.map_err(|_| ItemEnd::Refused(core_text(OPERATION_UNAVAILABLE)))?;
        let reply = run.ask(asked.with_problems(problem.take().into_iter().collect()))?;
        verify = reply.values.check(VERIFY_FIELD).unwrap_or(false);
        let typed = reply.values.text(DESTINATION_FIELD).unwrap_or_default();
        let target = match destination_answer(typed, &shown_path(&confirmed.plan.folder.path), &relative_to) {
            Ok(DestinationAnswer::Proposed) => {
                confirmed.options = CopyOptions { verify };
                if to.disk.is_none() {
                    folder_again(run, &confirmed.to, &confirmed.plan.folder.path)?;
                }
                break;
            }
            Ok(DestinationAnswer::Path(path)) => resolved(to, &path),
            Err(refusal) => {
                typed.clone_into(&mut shown);
                problem = under_destination(refusal.text());
                continue;
            }
        };
        let there = to.at(&target);
        match plan(run, items, (from, &there), &target, (transfer, way)) {
            Ok(again) => {
                shown = shown_path(&again.folder.path);
                (confirmed.plan, confirmed.to) = (again, there);
            }
            Err(PlanRefusal::NoFolder { problem: refusal, .. }) => {
                typed.clone_into(&mut shown);
                problem = under_destination(refusal.text());
            }
            Err(PlanRefusal::Ended(ItemEnd::Refused(reason))) => {
                typed.clone_into(&mut shown);
                problem = under_destination(reason);
            }
            Err(PlanRefusal::Ended(end)) => return Err(end),
        }
    }
    confirmed.plan.say_left_out(run);
    let folder = &confirmed.plan.folder;
    if !to.files().same_place(&first_folder, folder) {
        run.report.written_to = Some(folder.path.clone());
    }
    Ok(confirmed)
}

/// What a zone off the disk is, as a path there alone says too little, and what it keeps of an item. Where it moves its
/// items and cannot rename them, one that is kept beside another is copied.
fn zone_notes(from: &Side, to: &Side, plan: &ZonePlan) -> Vec<Text> {
    if to.disk.is_some() {
        return Vec::new();
    }
    let is_met = plan.acts.iter().any(|act| act.exists.is_some());
    let kept_beside = (may_copy_beside(plan) && is_met).then(|| keep_both_no_dates_note(to.name()));
    let keeps = keeps_note(from, to, plan.way, &plan.facts);
    iter::once(zone_note(to.name())).chain(keeps).chain(kept_beside).collect()
}

/// What `to` keeps of an item, when there is something to say. Of the dates it is known once one was written in this
/// session: until then nothing is said of them. An item that the zone moves itself keeps all it has, and a copy that
/// the device makes within itself has no date, which is known before.
pub(crate) fn keeps_note(from: &Side, to: &Side, way: Route, facts: &ZoneFacts) -> Option<Text> {
    if to.disk.is_some() || way == Route::Move {
        return None;
    }
    if way == Route::Within || facts.keeps_dates == Some(false) {
        return Some(no_dates_note(to.name()));
    }
    // Only the Mac's items have marks to lose.
    from.disk.as_ref().map(|_| only_content_note(to.name()))
}

/// Whether an item of a move by the zone itself may have to be copied: to be kept beside another where nothing can be
/// renamed.
fn may_copy_beside(plan: &ZonePlan) -> bool {
    plan.way == Route::Move && plan.facts.placing == Placing::Direct && plan.facts.copies_within
}

/// The question of a plan, `shown` in the destination field. A move says which of its items may take another entry's
/// file with them.
fn question(
    plan: &ZonePlan,
    (from, to): (&Side, &Side),
    transfer: Transfer,
    shown: &str,
    verify: bool,
) -> Result<Question, QuestionError> {
    let mut notes = zone_notes(from, to, plan);
    if removes(transfer) {
        let kept: Vec<&ZoneItem> = plan.acts.iter().map(|act| &act.source).collect();
        notes.extend(first_notes(one_file_notes(&kept, from.name())));
    }
    let conflicts = plan.conflicts();
    if conflicts > 0 {
        notes.push(conflicts_note(conflicts));
    }
    notes.extend(plan.room_note());
    let mut fields = transfer_fields(shown);
    if plan.way == Route::Move && !may_copy_beside(plan) {
        // No byte is copied, so there is nothing to compare.
        fields.retain(|field| field.id.as_str() != VERIFY_FIELD);
    }
    for field in fields.iter_mut().filter(|field| field.id.as_str() == VERIFY_FIELD) {
        field.kind = FieldKind::Check { on: verify };
    }
    let facts = TransferFacts { refused: plan.refused.clone(), notes };
    transfer_question(transfer, plan.items(), plan.size(), plan.names(), fields, facts)
}

/// A note for each item of `kept` and each other entry of its folder that may be the same file and is not kept too: what
/// is done to the one may take the other. `kept` is all that the plan keeps, also what is inside its folders.
pub(crate) fn one_file_notes(kept: &[&ZoneItem], zone: &str) -> Vec<Text> {
    let note = |item: &&ZoneItem| {
        let name = name_of(&item.path);
        others_left(item, kept).into_iter().map(move |other| one_file_note(&name, &other, zone))
    };
    kept.iter().flat_map(note).collect()
}

/// The same in one line: the first of them, and how many more items there are.
pub(crate) fn first_one_file(kept: &[&ZoneItem], zone: &str) -> Option<Text> {
    let mut shared = kept.iter().filter_map(|item| Some((item, others_left(item, kept).into_iter().next()?)));
    let (item, other) = shared.next()?;
    Some(first_one_file_note(&name_of(&item.path), &other, zone, shared.count() as u64))
}

/// The report's line for each such entry of `item`, which was renamed or moved: its file may be gone from there.
pub(crate) fn one_file_lines(item: &ZoneItem, kept: &[&ZoneItem], zone: &str) -> Vec<Text> {
    let line = |other| {
        let zone = TextArg::Text(zone.to_owned());
        said(REPORT_ONE_FILE_TAKEN, &item.path).with("other", TextArg::Text(other)).with("zone", zone)
    };
    others_left(item, kept).into_iter().map(line).collect()
}

/// The names of the other entries of the folder of `item` that may be its file and are not in `kept`.
fn others_left(item: &ZoneItem, kept: &[&ZoneItem]) -> Vec<String> {
    let others = item.one_file_with.iter().chain(&item.twins).map(|other| item.path.with_file_name(other));
    others.filter(|other| kept.iter().all(|kept| kept.path != *other)).map(|other| name_of(&other)).collect()
}

/// `.` and `..` resolved. On the disk by the rule of its own executor: behind a link `..` may be another folder. A zone
/// off the disk has no links and is asked nothing: by the words of the path, and over its root nothing is climbed.
fn resolved(side: &Side, path: &Path) -> PathBuf {
    if side.disk.is_some() {
        return without_dots(path);
    }
    let mut resolved = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            other => resolved.push(other),
        }
    }
    resolved
}

fn shown_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn under_destination(text: Text) -> Option<FieldProblem> {
    FieldId::new(DESTINATION_FIELD).ok().map(|field| FieldProblem { field, text })
}

#[cfg(test)]
mod tests;
