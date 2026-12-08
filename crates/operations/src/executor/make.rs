//! A new folder or a new file: the name asked with the module's start name proposed, checked against the volume,
//! admitted again right before the act and created exclusively, never replacing.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use commander_core::{
    EntryKind, FieldProblem, Location, NameProblem, NamePurpose, NameSet, OPERATION_REFUSED_READ_ONLY, OperationError,
    OperationReport, Phase, Question, Text, core_text, name_field, name_question,
};
use rustix::fs::{Mode, OFlags, mkdirat, open, openat};
use rustix::io::Errno;

use super::Run;
use crate::disk_copier::errno_error;
use crate::{Admitted, ReachError, Role};

/// Asks the name, then makes the folder or the empty file `purpose` says inside `parent`; lands on the new name.
pub(crate) fn run(
    run: &mut Run<'_>,
    purpose: NamePurpose,
    parent: &Location,
    name: &str,
) -> Result<OperationReport, OperationError> {
    run.tell(Phase::Planning, None);
    // The guard's check of the start name's path: `home` itself is never admitted, but a path inside it is, and the
    // walk to it refuses a link on the way.
    run.admit(&parent.path.join(name), Role::New)?;
    let folder = parent.path.as_path();
    a_folder_not_a_link(folder)?;
    let facts = run.ports.volumes.facts(folder).map_err(|_| unreadable(folder, ErrorKind::Other))?;
    if facts.read_only {
        return Err(OperationError::Refused { reason: core_text(OPERATION_REFUSED_READ_ONLY) });
    }
    let kind = if purpose == NamePurpose::NewFile { EntryKind::File } else { EntryKind::Folder };
    let mut taken = taken_names(folder)?;
    let mut question = name_question(purpose, name, kind, taken.clone());
    loop {
        run.tell(Phase::Confirming, None);
        let reply = run.ask(question)?;
        let answer = reply.values.text(name_field().as_str()).unwrap_or_default().to_owned();
        if let Err(problem) = facts.limits.check_name(&answer) {
            question = asked_again(purpose, &answer, kind, taken.clone(), problem.text(&answer));
            continue;
        }
        run.stop_if_cancelled()?;
        run.tell(Phase::Acting, Some(OsStr::new(&answer)));
        let target = run.admit(&folder.join(&answer), Role::New)?;
        match create(&target, &answer, purpose) {
            Ok(()) => {
                run.report.items_done = 1;
                run.report.land_on = Some(answer.into());
                return Ok(run.report.clone());
            }
            Err(Errno::EXIST) => {
                taken = taken_names(folder)?;
                question = asked_again(purpose, &answer, kind, taken.clone(), NameProblem::Taken.text(&answer));
            }
            Err(errno) => {
                let reason = errno_error(errno).text(&answer);
                return Err(OperationError::Failed { reason, report: Box::new(run.report.clone()) });
            }
        }
    }
}

/// The name question again, `answer` shown and `text` under the name field.
pub(super) fn asked_again(purpose: NamePurpose, answer: &str, kind: EntryKind, taken: NameSet, text: Text) -> Question {
    name_question(purpose, answer, kind, taken).with_problems(vec![FieldProblem { field: name_field(), text }])
}

/// The admitted path's folder opened without following a link, then `mkdirat` (mode `0o777` under the umask) or an
/// exclusive `openat` (mode `0o666` under the umask), closed at once.
fn create(target: &Admitted, name: &str, purpose: NamePurpose) -> Result<(), Errno> {
    let folder = target.path().parent().ok_or(Errno::INVAL)?;
    let folder = open(folder, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?;
    if purpose == NamePurpose::NewFile {
        let flags = OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        openat(&folder, name, flags, Mode::from_raw_mode(0o666)).map(drop)
    } else {
        mkdirat(&folder, name, Mode::from_raw_mode(0o777))
    }
}

/// The parent read as itself: a folder, never a link.
fn a_folder_not_a_link(path: &Path) -> Result<(), OperationError> {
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
