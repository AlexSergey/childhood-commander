//! The rename of one item on a zone off the disk, in its own folder: the name asked beside the names the zone gives
//! now, then one act, and the item read under its new name, as a zone may call done what changed its list alone. A zone
//! that cannot rename is refused; no copy and delete ever stands for a rename.

use std::ffi::OsStr;
use std::path::Path;

use commander_core::{
    FieldProblem, LineKind, Location, NameProblem, NamePurpose, OPERATION_REFUSED_NO_RENAME, OPERATION_RENAME_NOT_SURE,
    OperationError, OperationReport, Phase, Placing, REPORT_FAILED_SPECIAL, REPORT_SKIPPED_CHANGED, TextArg, ZoneError,
    ZoneItem, core_text, name_field, name_question,
};

use super::check::answered_about;
use super::leftover::may_be_at;
use super::make::names_in;
use super::plan::{PlanRefusal, as_shown, destination, folder_again, one_file_lines, unread};
use super::replace::{Renamed, rename_proved};
use super::run::{ItemEnd, ZoneRun, name_of, said};
use super::side::Side;

/// Asks the new name of `item`, `name` proposed, and gives it; lands on it.
pub(crate) fn run(
    run: &mut ZoneRun<'_>,
    side: &Side,
    item: &Location,
    name: &OsStr,
) -> Result<OperationReport, OperationError> {
    run.reach.may_change(&side.zone).map_err(|error| OperationError::Refused { reason: error.text() })?;
    renamed(run, side, &item.path, name).map_err(|end| run.ended(end))?;
    Ok(run.report.clone())
}

/// Asks until the rename is over, done or not. A name the zone does not take, or that is taken, is asked again under its
/// field; the item's own name does nothing.
fn renamed(run: &mut ZoneRun<'_>, side: &Side, path: &Path, name: &OsStr) -> Result<(), ItemEnd> {
    run.tell(Phase::Planning, None);
    let own = path.file_name().unwrap_or_default();
    let parent = path.parent().unwrap_or(path);
    let (mut folder, facts) = destination(run, own, side, parent).map_err(PlanRefusal::into_end)?;
    if facts.placing == Placing::Direct {
        let zone = TextArg::Text(side.name().to_owned());
        return Err(ItemEnd::Refused(core_text(OPERATION_REFUSED_NO_RENAME).with("zone", zone)));
    }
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
    let purpose = NamePurpose::Rename;
    let mut taken = names_in(run, side, &folder, Some(path))?;
    let mut asked = name_question(purpose, &name.to_string_lossy(), item.kind, taken.clone());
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
            folder_again(run, side, parent)?;
            let problem = match rename(run, side, &item, &path.with_file_name(&answer))? {
                Named::Over => return Ok(()),
                Named::Taken => NameProblem::Taken.text(&answer),
                Named::Clash(error) => error.text(&answer, side.name()),
            };
            folder = folder_again(run, side, parent)?;
            taken = names_in(run, side, &folder, Some(path))?;
            problem
        };
        let problem = FieldProblem { field: name_field(), text: problem };
        asked = name_question(purpose, &answer, item.kind, taken.clone()).with_problems(vec![problem]);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Named {
    /// Renamed, or not and said: nothing more is tried.
    Over,
    /// The name is another item's: nothing was sent.
    Taken,
    /// The name is `._x` and `x` is there (`ZoneError::SidecarOf`): nothing was sent.
    Clash(ZoneError),
}

/// The one act: `item`, if it is still the very one the question was about, gets the name `to` and is read there. One
/// that was not ends the run, with a line that names each name the item may have now.
fn rename(run: &mut ZoneRun<'_>, side: &Side, item: &ZoneItem, to: &Path) -> Result<Named, ItemEnd> {
    let path = &item.path;
    let now = side.files().look(path, run.cancel).map_err(|error| unread(path, &error).into_end())?;
    let Some(now) = now.filter(|now| now.path == *path && answered_about(item, now)) else {
        run.line(LineKind::Skipped, said(REPORT_SKIPPED_CHANGED, path));
        return Ok(Named::Over);
    };
    run.tell(Phase::Acting, path.file_name());
    match rename_proved(run, side, &now, to, None)? {
        Renamed::Done(renamed) => {
            run.report.items_done = 1;
            run.report.done = vec![path.clone()];
            run.report.land_on = renamed.path.file_name().map(OsStr::to_owned);
            for text in one_file_lines(&now, &[&now], side.name()) {
                run.line(LineKind::Note, text);
            }
        }
        Renamed::NotDone(ZoneError::Exists) => {
            // The zone said so before it did anything, so the run has not begun.
            run.acted = false;
            return Ok(Named::Taken);
        }
        Renamed::NotDone(error @ ZoneError::SidecarOf { .. }) => {
            run.acted = false;
            return Ok(Named::Clash(error));
        }
        // Nothing was sent.
        Renamed::NotDone(ZoneError::NotFound | ZoneError::Changed) => {
            run.line(LineKind::Skipped, said(REPORT_SKIPPED_CHANGED, path));
        }
        // Read at its old name again.
        Renamed::GivenBack => {
            run.line(LineKind::Failed, ZoneError::Unconfirmed.text(&name_of(path), side.name()));
            return Err(not_sure(path));
        }
        Renamed::NotDone(error) => {
            let words = || ItemEnd::Fail(error.text(&name_of(path), side.name()));
            return Err(ItemEnd::of_run(&error).unwrap_or_else(words));
        }
        Renamed::Unproved => {
            may_be_at(run, side, path, (path, to));
            // It is listed there, and the user is to look at it.
            run.report.land_on = to.file_name().map(OsStr::to_owned);
            return Err(not_sure(path));
        }
        Renamed::Elsewhere => {
            may_be_at(run, side, path, (path, to));
            return Err(not_sure(path));
        }
        Renamed::Unknown(error) => {
            may_be_at(run, side, path, (path, to));
            return Err(ItemEnd::lost(&error));
        }
    }
    Ok(Named::Over)
}

/// The end of the run after a rename of `path` that was not proved.
fn not_sure(path: &Path) -> ItemEnd {
    ItemEnd::Fail(said(OPERATION_RENAME_NOT_SURE, path))
}
