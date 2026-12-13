//! A copy of one item under another name in its own folder, on a zone off the disk: the name asked as that of a rename
//! is, then the copy of every item (`copy.rs`), by its route. A name that is taken, when it was typed or by the time
//! the copy gets it, is asked again under its field, never as a conflict.

use std::ffi::OsStr;
use std::path::Path;

use commander_core::{
    CopyOptions, FieldProblem, LineKind, Location, NamePurpose, OperationError, OperationReport, Phase,
    REPORT_FAILED_SPECIAL, REPORT_SKIPPED_CHANGED, Text, ZoneFacts, ZoneItem, name_field, name_question,
};

use super::copy::{Acting, act_all};
use super::make::names_in;
use super::plan::{PlanRefusal, as_shown, beside_itself, destination, folder_again, keeps_note};
use super::route::Route;
use super::run::{ItemEnd, ZoneRun, said};
use super::side::Side;
use super::transfer::way_of;

/// Asks the name of the copy of `item`, `name` proposed, and makes it; lands on it. A device that cannot copy within
/// itself is refused before the question.
pub(crate) fn run(
    run: &mut ZoneRun<'_>,
    side: &Side,
    item: &Location,
    name: &OsStr,
    options: &CopyOptions,
) -> Result<OperationReport, OperationError> {
    let path = &item.path;
    let way = way_of(run, std::slice::from_ref(item), (side, side), path.parent().unwrap_or(path), false)?;
    copied(run, side, path, name, (options, way)).map_err(|end| run.ended(end))?;
    Ok(run.report.clone())
}

/// Asks until the copy is over, done or not; the item's own name does nothing.
fn copied(
    run: &mut ZoneRun<'_>,
    side: &Side,
    path: &Path,
    name: &OsStr,
    (options, way): (&CopyOptions, Route),
) -> Result<(), ItemEnd> {
    run.tell(Phase::Planning, None);
    let own = path.file_name().unwrap_or_default();
    let parent = path.parent().unwrap_or(path);
    let (folder, facts) = destination(run, own, side, parent).map_err(PlanRefusal::into_end)?;
    let item = match as_shown(run, side, path).map_err(PlanRefusal::into_end)? {
        Ok(item) => item,
        Err(text) => {
            run.line(LineKind::Skipped, text);
            return Ok(());
        }
    };
    if side.is_special(&item) {
        return Err(ItemEnd::Refused(said(REPORT_FAILED_SPECIAL, path)));
    }
    let purpose = NamePurpose::CopyAs;
    let mut taken = names_in(run, side, &folder, Some(path))?;
    let notes: Vec<Text> = keeps_note(side, side, way, &facts).into_iter().collect();
    let question = |value: &str, taken| name_question(purpose, value, item.kind, taken).with_form_notes(notes.clone());
    let mut asked = question(&name.to_string_lossy(), taken.clone());
    loop {
        run.tell(Phase::Confirming, None);
        let reply = run.ask(asked)?;
        let answer = reply.values.text(name_field().as_str()).unwrap_or_default().to_owned();
        if answer == own.to_string_lossy() {
            return Ok(());
        }
        let problem = if let Err(problem) = facts.limits.check_name(&answer) {
            problem.text(&answer)
        } else {
            run.stop_if_cancelled()?;
            let Some(now) = own_folder(run, side, path, parent)? else { return Ok(()) };
            let Some(text) = copy(run, side, &item, (&now, &answer), (&facts, options, way))? else {
                return Ok(());
            };
            let Some(now) = own_folder(run, side, path, parent)? else { return Ok(()) };
            taken = names_in(run, side, &now, Some(path))?;
            text
        };
        let problem = FieldProblem { field: name_field(), text: problem };
        asked = question(&answer, taken.clone()).with_problems(vec![problem]);
    }
}

/// The folder `parent` of the item at `path`, once more. `None` with the item's line when the folder has another path by
/// now: so has the item, and under the old one its copy would meet it.
fn own_folder(run: &mut ZoneRun<'_>, side: &Side, path: &Path, parent: &Path) -> Result<Option<ZoneItem>, ItemEnd> {
    let folder = folder_again(run, side, parent)?;
    if folder.path == parent {
        return Ok(Some(folder));
    }
    run.line(LineKind::Skipped, said(REPORT_SKIPPED_CHANGED, path));
    Ok(None)
}

/// `item` and all that is in it copied as `name` of `folder`. The words for the field when the name is another item's:
/// nothing has it then but that one. What stayed of the try all the same is in the report.
fn copy(
    run: &mut ZoneRun<'_>,
    side: &Side,
    item: &ZoneItem,
    (folder, name): (&ZoneItem, &str),
    (facts, options, way): (&ZoneFacts, &CopyOptions, Route),
) -> Result<Option<Text>, ItemEnd> {
    let target = folder.path.join(name);
    let mut plan = beside_itself(run, side, item, (folder, facts), way).map_err(PlanRefusal::into_end)?;
    plan.land_at(&item.path, &target);
    plan.tell_totals(run);
    let mut acting = Acting::new(side, side, facts, options.verify);
    (acting.way, acting.typed) = (way, Some(target));
    let is_whole = match act_all(run, &mut acting, &plan.acts, None, false) {
        Err(ItemEnd::Taken(text)) => return Ok(Some(text)),
        ended => ended,
    };
    plan.say_left_out(run);
    let is_whole = is_whole?;
    // A name that is shut may hold the copy all the same.
    let is_there = acting.has_placed() || run.has_shut();
    run.report.partly = is_there && (!is_whole || !plan.refused.is_empty());
    if is_whole && run.report.items_done > 0 {
        run.report.land_on = Some(name.into());
    }
    run.tell(Phase::Acting, None);
    Ok(None)
}
