//! A new folder or a new, empty file on a zone off the disk: the name asked beside the names the zone gives now, then
//! made at once under it, as an empty file is no half file. Whether the name is free the zone says by its own rule,
//! right before the act. A move into a new folder makes the folder so, then moves its items.

use std::ffi::OsStr;
use std::io;
use std::path::Path;

use commander_core::{
    ByteSize, CopyOptions, EntryKind, FieldProblem, Leftover, LineKind, Location, NameProblem, NamePurpose, NameSet,
    NewFile, OperationError, OperationReport, Phase, Question, Text, TraceAct, TraceStep, WriteFailure, ZoneError,
    ZoneItem, into_new_folder_question, name_field, name_question,
};

use super::copy::unanswered;
use super::leftover::{clean_up, left_of_a_folder};
use super::plan::{Confirmed, PlanRefusal, destination, first_one_file, folder_again, into_new, keeps_note, unread};
use super::replace::{Acted, acted};
use super::route::Route;
use super::run::{ItemEnd, ZoneRun, name_of};
use super::side::Side;
use super::transfer::{self, way_of};
use crate::steps::{of_write, of_zone};

/// Asks the name, `name` proposed, then makes the folder or the file `purpose` says inside `parent`; lands on it.
pub(crate) fn run(
    run: &mut ZoneRun<'_>,
    side: &Side,
    purpose: NamePurpose,
    parent: &Location,
    name: &str,
) -> Result<OperationReport, OperationError> {
    run.reach.may_change(&side.zone).map_err(|error| OperationError::Refused { reason: error.text() })?;
    let kind = if purpose == NamePurpose::NewFile { EntryKind::File } else { EntryKind::Folder };
    let question = |value: &str, taken| name_question(purpose, value, kind, taken);
    let made = made(run, side, kind, (&parent.path, name), question).map_err(|end| run.ended(end))?;
    run.report.items_done = 1;
    run.report.land_on = made.path.file_name().map(OsStr::to_owned);
    Ok(run.report.clone())
}

/// Asks the name of a new folder with the items named, `name` proposed, makes it in `parent`, then moves `items` into
/// it by their route; lands on it. All that can be known of the move is looked at before the question, so that no
/// folder is made for one that cannot be; a move of nothing is not asked. Once the folder is there every end of the run
/// carries the report, and the folder stays with what was moved.
pub(crate) fn run_into_new_folder(
    run: &mut ZoneRun<'_>,
    items: &[Location],
    (from, to): (&Side, &Side),
    parent: &Location,
    name: &str,
) -> Result<OperationReport, OperationError> {
    let way = way_of(run, items, (from, to), &parent.path, true)?;
    into_new_folder(run, items, (from, to), (&parent.path, name), way).map_err(|end| run.ended(end))?;
    Ok(run.report.clone())
}

fn into_new_folder(
    run: &mut ZoneRun<'_>,
    items: &[Location],
    (from, to): (&Side, &Side),
    (parent, name): (&Path, &str),
    way: Route,
) -> Result<(), ItemEnd> {
    let plan = into_new(run, items, (from, to), (parent, OsStr::new(name)), way);
    let mut plan = plan.map_err(PlanRefusal::into_end)?;
    if plan.acts.is_empty() {
        plan.say_left_out(run);
        return Ok(());
    }
    let names = plan.names();
    let kept: Vec<&ZoneItem> = plan.acts.iter().map(|act| &act.source).collect();
    // The question has one such line; the report has one for each item.
    let danger = first_one_file(&kept, from.name());
    let notes: Vec<Text> = keeps_note(from, to, way, &plan.facts).into_iter().chain(plan.room_note()).collect();
    let question = |value: &str, taken| {
        into_new_folder_question(value, taken, &names, danger.clone()).with_form_notes(notes.clone())
    };
    let folder = match made(run, to, EntryKind::Folder, (parent, name), question) {
        Ok(folder) => folder,
        Err(end) => {
            // Of a cancelled question nothing is said, as of every other one.
            if end != ItemEnd::Cancelled {
                plan.say_left_out(run);
            }
            return Err(end);
        }
    };
    run.acted = true;
    run.report.land_on = folder.path.file_name().map(OsStr::to_owned);
    // As the phone lists the parent, which may be another case of the path it was asked by.
    plan.land_at(&plan.folder.path.clone(), &folder.path);
    plan.folder = folder;
    plan.say_left_out(run);
    plan.tell_totals(run);
    transfer::into_new(run, from, &Confirmed { plan, to: to.clone(), options: CopyOptions::default() })
}

/// Asks by `question`, of a name and those that are taken, until something is made. A name the zone does not take, or
/// that is taken, is asked again under its field.
fn made(
    run: &mut ZoneRun<'_>,
    side: &Side,
    kind: EntryKind,
    (parent, name): (&Path, &str),
    question: impl Fn(&str, NameSet) -> Question,
) -> Result<ZoneItem, ItemEnd> {
    run.tell(Phase::Planning, None);
    let (mut folder, facts) = destination(run, OsStr::new(name), side, parent).map_err(PlanRefusal::into_end)?;
    let mut taken = names_in(run, side, &folder, None)?;
    let mut asked = question(name, taken.clone());
    loop {
        run.tell(Phase::Confirming, None);
        let reply = run.ask(asked)?;
        let answer = reply.values.text(name_field().as_str()).unwrap_or_default().to_owned();
        let problem = if let Err(problem) = facts.limits.check_name(&answer) {
            problem.text(&answer)
        } else {
            run.stop_if_cancelled()?;
            folder = folder_again(run, side, parent)?;
            run.tell(Phase::Acting, Some(OsStr::new(&answer)));
            let problem = match make(run, side, kind, (&folder, &answer))? {
                Ok(made) => return Ok(made),
                Err(problem) => problem,
            };
            folder = folder_again(run, side, parent)?;
            taken = names_in(run, side, &folder, None)?;
            problem
        };
        let problem = FieldProblem { field: name_field(), text: problem };
        asked = question(&answer, taken.clone()).with_problems(vec![problem]);
    }
}

/// The names in `folder` as the zone gives them now, but for the one of the item `own`.
pub(super) fn names_in(
    run: &ZoneRun<'_>,
    side: &Side,
    folder: &ZoneItem,
    own: Option<&Path>,
) -> Result<NameSet, ItemEnd> {
    let inside = side.files().children(folder, run.cancel);
    let inside = inside.map_err(|error| unread(&folder.path, &error).into_end())?;
    Ok(NameSet::new(inside.iter().filter(|item| own != Some(&item.path)).map(|item| name_of(&item.path))))
}

/// The one act. The words under the name field when the name is taken, or a `._` file is in its way: nothing was sent
/// then, so nothing was done yet.
fn make(
    run: &mut ZoneRun<'_>,
    side: &Side,
    kind: EntryKind,
    (folder, name): (&ZoneItem, &str),
) -> Result<Result<ZoneItem, Text>, ItemEnd> {
    let path = &folder.path.join(name);
    let admitted = run.reach.admit_new(&side.zone, path).map_err(|error| run.refused(path, &error))?;
    let made = if kind == EntryKind::File {
        let empty = NewFile { size: ByteSize::new(0), modified: None };
        let written = admitted.files().write_new(admitted.path(), &empty, &mut io::empty(), run.cancel, &mut |_| {});
        run.trace.step(|| TraceStep::new(TraceAct::Call("zone-write"), vec![path.clone()], of_write(&written)));
        written
    } else {
        let made = admitted.files().make_folder(admitted.path());
        run.trace.step(|| TraceStep::new(TraceAct::Call("zone-make-folder"), vec![path.clone()], of_zone(&made)));
        made.map_err(|error| WriteFailure { left: left_of_a_folder(&error), error })
    };
    let WriteFailure { error, left } = match made {
        Ok(made) => return Ok(Ok(made)),
        Err(WriteFailure { error: ZoneError::Exists, left: Leftover::Nothing }) => {
            return Ok(Err(NameProblem::Taken.text(name)));
        }
        Err(WriteFailure { error: error @ ZoneError::SidecarOf { .. }, .. }) => {
            return Ok(Err(error.text(name, side.name())));
        }
        Err(failure) => failure,
    };
    run.acted = true;
    // For the name in the lines alone.
    let new = ZoneItem { path: path.clone(), ..folder.clone() };
    let lost = clean_up(run, side, &new, &left, path);
    if let Acted::Unknown(error) = acted::<()>(Err(error.clone())) {
        return Err(unanswered(run, side, path, &error));
    }
    if error == ZoneError::Cancelled {
        return Err(ItemEnd::Cancelled);
    }
    let text = match &error {
        // It is the folder that is not the one that was looked at.
        ZoneError::Changed | ZoneError::NotFound => error.text(&name_of(&folder.path), side.name()),
        _ => error.text(&name_of(path), side.name()),
    };
    let Some(lost) = lost else { return Err(ItemEnd::Fail(text)) };
    run.line(LineKind::Failed, text);
    Err(lost)
}
