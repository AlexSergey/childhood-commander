//! A new folder or a new file: the name asked with the module's start name proposed, checked against the volume,
//! admitted again right before the act and created exclusively, never replacing. A move into a new folder makes the
//! folder so, then moves its items into it.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use commander_core::{
    CopyOptions, EntryKind, FieldProblem, Location, NameProblem, NamePurpose, NameSet, OPERATION_REFUSED_READ_ONLY,
    OperationError, OperationReport, Phase, Question, RunTrace, Text, TraceAct, TraceStep, Transfer, core_text,
    into_new_folder_question, name_field, name_question,
};
use rustix::fs::{Mode, OFlags, mkdirat, open, openat};
use rustix::io::Errno;

use super::plan::TransferPlan;
use super::{Run, name_of, plan, transfer};
use crate::disk_copier::errno_error;
use crate::sidecar::{Clash, clash_where, is_at};
use crate::steps::{of_errno, paths};
use crate::{Admitted, ReachError, Role};

/// Asks the name, then makes the folder or the empty file `purpose` says inside `parent`; lands on the new name.
pub(crate) fn run(
    run: &mut Run<'_>,
    purpose: NamePurpose,
    parent: &Location,
    name: &str,
) -> Result<OperationReport, OperationError> {
    let kind = if purpose == NamePurpose::NewFile { EntryKind::File } else { EntryKind::Folder };
    run.trace.next_item();
    let made = made(run, purpose, parent, name, |value, taken| name_question(purpose, value, kind, taken))?;
    run.report.items_done = 1;
    run.report.land_on = Some(made.into());
    Ok(run.report.clone())
}

/// Asks the new folder's name with the items named (`into_new_folder_question`), makes the folder in `parent`
/// exclusively, then plans `items` into it and moves them, with no transfer question; lands on the folder. A failure
/// after the folder was made, a refused plan or a refused move included, ends `Failed` and leaves the folder, with what
/// was moved.
pub(crate) fn run_into_new_folder(
    run: &mut Run<'_>,
    items: &[Location],
    parent: &Location,
    name: &str,
) -> Result<OperationReport, OperationError> {
    if items.is_empty() {
        return Ok(run.report.clone());
    }
    let names: Vec<String> = items.iter().map(|item| name_of(&item.path)).collect();
    let purpose = NamePurpose::MoveToNewFolder;
    let made = made(run, purpose, parent, name, |value, taken| into_new_folder_question(value, taken, &names, None))?;
    let folder = parent.path.join(&made);
    run.report.land_on = Some(made.into());
    // The folder is made: a refusal now ends the run failed, its report landing on the folder.
    let plan = match plan::plan(run, items, &folder, Transfer::Move, None) {
        Ok(plan) => TransferPlan { is_destination_new: true, ..plan },
        Err(refusal) => {
            let error = refusal.into_error(run);
            return Err(failed_once_made(run, error));
        }
    };
    for view in &plan.refused {
        run.line(view.left_out.line_kind(), view.reason.clone());
    }
    if plan.acts.is_empty() {
        return Ok(run.report.clone());
    }
    run.items_total = Some(plan.items());
    run.bytes_total = plan.size();
    transfer::move_planned(run, &plan, &CopyOptions::default()).map_err(|error| failed_once_made(run, error))?;
    Ok(run.report.clone())
}

/// After the new folder is made the run is no longer one that never started: a refusal ends it `Failed` with the
/// report so far (what was moved, the folder to land on).
fn failed_once_made(run: &Run<'_>, error: OperationError) -> OperationError {
    match error {
        OperationError::Refused { reason } => OperationError::Failed { reason, report: Box::new(run.report.clone()) },
        other => other,
    }
}

/// The name asked by `question(value, taken)`, then the folder or the empty file `purpose` says made in `parent`
/// exclusively; the name it was made under. A name the volume refuses, or one taken at the act, is asked again with
/// the problem under the field.
fn made(
    run: &mut Run<'_>,
    purpose: NamePurpose,
    parent: &Location,
    name: &str,
    question: impl Fn(&str, NameSet) -> Question,
) -> Result<String, OperationError> {
    run.tell(Phase::Planning, None);
    // The guard's check of the start name's path: `home` itself is never admitted, but a path inside it is, and the
    // walk to it refuses a link on the way.
    run.admit(&parent.path.join(name), Role::New)?;
    let folder = parent.path.as_path();
    a_folder_not_a_link(folder)?;
    let (facts, disk) = run.facts_and_disk(folder).map_err(|_| unreadable(folder, ErrorKind::Other))?;
    if facts.read_only {
        return Err(OperationError::Refused { reason: core_text(OPERATION_REFUSED_READ_ONLY) });
    }
    run.device = Some(disk);
    let mut taken = taken_names(folder)?;
    let mut asked = question(name, taken.clone());
    loop {
        run.tell(Phase::Confirming, None);
        let reply = run.ask(asked)?;
        let answer = reply.values.text(name_field().as_str()).unwrap_or_default().to_owned();
        if let Err(problem) = facts.limits.check_name(&answer) {
            asked = question(&answer, taken.clone()).with_problems(under_the_field(problem.text(&answer)));
            continue;
        }
        run.stop_if_cancelled()?;
        run.tell(Phase::Acting, Some(OsStr::new(&answer)));
        let target = run.admit(&folder.join(&answer), Role::New)?;
        run.still_on_the_disk(folder)?;
        match create(&run.trace, &target, &answer, purpose, facts.sidecars) {
            Ok(Some(clash)) => {
                taken = taken_names(folder)?;
                asked = question(&answer, taken.clone()).with_problems(under_the_field(clash.text(&answer)));
            }
            Ok(None) => return Ok(answer),
            Err(Errno::EXIST) => {
                taken = taken_names(folder)?;
                asked =
                    question(&answer, taken.clone()).with_problems(under_the_field(NameProblem::Taken.text(&answer)));
            }
            Err(errno) => {
                let reason = errno_error(errno).text(&answer);
                return Err(OperationError::Failed { reason, report: Box::new(run.report.clone()) });
            }
        }
    }
}

/// `text` under the name field.
fn under_the_field(text: Text) -> Vec<FieldProblem> {
    vec![FieldProblem { field: name_field(), text }]
}

/// The name question again, `answer` shown and `text` under the name field.
pub(super) fn asked_again(purpose: NamePurpose, answer: &str, kind: EntryKind, taken: NameSet, text: Text) -> Question {
    name_question(purpose, answer, kind, taken).with_problems(under_the_field(text))
}

/// The admitted path's folder opened without following a link, then, on a volume with `._` files (`sidecars`), what
/// the name meets there, then `mkdirat` (mode `0o777` under the umask) or an exclusive `openat` (mode `0o666` under the
/// umask), closed at once, written to the run's journal. A clash: nothing was made.
fn create(
    trace: &RunTrace,
    target: &Admitted,
    name: &str,
    purpose: NamePurpose,
    sidecars: bool,
) -> Result<Option<Clash>, Errno> {
    let folder = target.path().parent().ok_or(Errno::INVAL)?;
    let folder = open(folder, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?;
    // Something at the name is `EEXIST`, as without `._` files.
    if let Some(clash) = clash_where(sidecars, folder.as_fd(), OsStr::new(name))?
        && !is_at(folder.as_fd(), OsStr::new(name))?
    {
        return Ok(Some(clash));
    }
    let (call, made) = if purpose == NamePurpose::NewFile {
        let flags = OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        ("make-file", openat(&folder, name, flags, Mode::from_raw_mode(0o666)).map(drop))
    } else {
        ("make-folder", mkdirat(&folder, name, Mode::from_raw_mode(0o777)))
    };
    trace.step(|| TraceStep::new(TraceAct::Call(call), paths(&[target]), of_errno(&made)));
    made.map(|()| None)
}

/// The parent read as itself: a folder, never a link.
pub(super) fn a_folder_not_a_link(path: &Path) -> Result<(), OperationError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(OperationError::Refused {
            reason: ReachError::ThroughLink { path: path.to_path_buf(), link: path.to_path_buf() }.text(),
        }),
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(unreadable(path, ErrorKind::NotADirectory)),
        Err(error) => Err(unreadable(path, error.kind())),
    }
}

/// The folder's names now, each `to_string_lossy`.
pub(super) fn taken_names(folder: &Path) -> Result<NameSet, OperationError> {
    taken_names_but(folder, None)
}

/// The folder's names now, each `to_string_lossy`, the exact name `left_out` left out.
pub(super) fn taken_names_but(folder: &Path, left_out: Option<&OsStr>) -> Result<NameSet, OperationError> {
    let names = || -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(folder)? {
            let name = entry?.file_name();
            if Some(name.as_os_str()) != left_out {
                names.push(name.to_string_lossy().into_owned());
            }
        }
        Ok(names)
    };
    names().map(NameSet::new).map_err(|error| unreadable(folder, error.kind()))
}

/// The reach's words for a path it could not read, refusing the run.
pub(super) fn unreadable(path: &Path, kind: ErrorKind) -> OperationError {
    OperationError::Refused { reason: ReachError::Unreadable { path: PathBuf::from(path), kind }.text() }
}
