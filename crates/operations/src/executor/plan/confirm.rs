//! The transfer question of a plan, asked until the destination stands: an edited destination or mask is planned again
//! and asked again with the values kept; a refused typed destination is asked again under its field.

use std::fs;
use std::path::{Component, Path, PathBuf};

use commander_core::{
    ByteSize, CopyOptions, DestinationAnswer, FieldId, FieldKind, FieldProblem, LineKind, Location, NamePattern,
    OperationError, Phase, Question, QuestionError, Text, Transfer, TransferFacts, conflicts_note, destination_answer,
    space_note, transfer_fields, transfer_question,
};

use super::super::Run;
use super::{PlanRefusal, TransferPlan, mask, plan};

const DESTINATION_FIELD: &str = "destination";
const ONLY_FIELD: &str = "only";
const VERIFY_FIELD: &str = "verify";

/// The answers kept when the question is asked again (not the core's `Kept`, which is about metadata).
pub(crate) struct TransferValues {
    /// The mask's text.
    pub only: String,
    /// Read every written file back.
    pub verify: bool,
}

/// A plan the user confirmed.
pub(crate) struct Confirmed {
    /// The plan, made against the destination confirmed.
    pub plan: TransferPlan,
    /// The mask and the verify as confirmed.
    pub options: CopyOptions,
}

/// The question of a plan, `shown` in the destination field and `only` and `verify` as `values` say.
fn question(
    plan: &TransferPlan,
    transfer: Transfer,
    shown: &str,
    values: &TransferValues,
) -> Result<Question, QuestionError> {
    let mut notes = Vec::new();
    let conflicts = plan.conflicts();
    if conflicts > 0 {
        notes.push(conflicts_note(conflicts));
    }
    let needed = ByteSize::new(plan.needed(transfer));
    if let Some(free) = plan.facts.free
        && free < needed
    {
        notes.push(space_note(needed, free));
    }
    let mut fields = transfer_fields(shown);
    for field in &mut fields {
        match &mut field.kind {
            FieldKind::Text { value, .. } if field.id.as_str() == ONLY_FIELD => values.only.clone_into(value),
            FieldKind::Check { on } if field.id.as_str() == VERIFY_FIELD => *on = values.verify,
            _ => {}
        }
    }
    let facts = TransferFacts { refused: plan.refused.clone(), notes };
    transfer_question(transfer, plan.items(), plan.size(), plan.names(), fields, facts)
}

/// Asks until the destination stands: an edited destination or mask is planned again, a refused destination asked
/// again under its field. A plan that keeps nothing is not asked. Once confirmed, each refused item is a `Refused` line
/// and a destination other than the proposed one is the report's `written_to`.
pub(crate) fn confirm(
    run: &mut Run<'_>,
    items: &[Location],
    proposed: &Location,
    options: &CopyOptions,
    transfer: Transfer,
) -> Result<Confirmed, OperationError> {
    let source_folder = items.first().and_then(|item| item.path.parent()).unwrap_or(&proposed.path).to_path_buf();
    let mut planned_with = options.clone();
    let mut planned =
        plan(run, items, &proposed.path, &planned_with, transfer, None).map_err(|refusal| refusal.into_error(run))?;
    let mut values = TransferValues { only: "*".to_owned(), verify: false };
    let mut shown = shown_path(&proposed.path);
    let mut problems = Vec::new();
    let mut confirmed = planned_with.clone();
    while !planned.acts.is_empty() {
        run.items_total = Some(planned.items());
        run.bytes_total = planned.size();
        run.tell(Phase::Confirming, None);
        // The fields are the core's own, so the question is always well formed.
        let asked = question(&planned, transfer, &shown, &values).map_err(|_| OperationError::Unavailable)?;
        let reply = run.ask(asked.with_problems(std::mem::take(&mut problems)))?;
        values = TransferValues {
            only: reply.values.text(ONLY_FIELD).unwrap_or("*").to_owned(),
            verify: reply.values.check(VERIFY_FIELD).unwrap_or(false),
        };
        // The field's `TextRule::Pattern` refused a mask that does not parse.
        let wanted = CopyOptions { only: NamePattern::parse(&values.only).ok(), verify: values.verify };
        let typed = reply.values.text(DESTINATION_FIELD).unwrap_or_default();
        let target = match destination_answer(typed, &shown_path(&planned.destination), &source_folder) {
            Ok(DestinationAnswer::Proposed) if mask(&wanted) == mask(&planned_with) => {
                confirmed = wanted;
                break;
            }
            Ok(DestinationAnswer::Proposed) => planned.destination.clone(),
            Ok(DestinationAnswer::Path(path)) => without_dots(&path),
            Err(problem) => {
                typed.clone_into(&mut shown);
                problems = under_destination(problem.text());
                continue;
            }
        };
        match plan(run, items, &target, &wanted, transfer, None) {
            Ok(again) => {
                shown = shown_path(&again.destination);
                planned = again;
                planned_with = wanted;
            }
            Err(PlanRefusal::Cancelled) => return Err(run.cancelled()),
            Err(refusal) => {
                typed.clone_into(&mut shown);
                problems = refusal.under_the_field().map(under_destination).unwrap_or_default();
            }
        }
    }
    for view in &planned.refused {
        run.line(LineKind::Refused, view.reason.clone());
    }
    if !same_folder(&planned.destination, &proposed.path) {
        run.report.written_to = Some(planned.destination.clone());
    }
    Ok(Confirmed { plan: planned, options: confirmed })
}

/// `..` resolved by the path's own words where it climbs out of a real folder; a link or anything unreadable on the
/// way keeps the path as typed, for the reach to refuse.
fn without_dots(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                let a_folder = fs::symlink_metadata(&resolved).is_ok_and(|metadata| metadata.is_dir());
                if !a_folder || !resolved.pop() {
                    return path.to_path_buf();
                }
            }
            other => resolved.push(other),
        }
    }
    resolved
}

fn shown_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn under_destination(text: Text) -> Vec<FieldProblem> {
    FieldId::new(DESTINATION_FIELD).map(|field| FieldProblem { field, text }).into_iter().collect()
}

/// Two spellings of one folder (`DST` for `dst` on a case-insensitive volume) are the same folder.
fn same_folder(one: &Path, other: &Path) -> bool {
    one == other || fs::canonicalize(one).is_ok_and(|one| fs::canonicalize(other).ok() == Some(one))
}
