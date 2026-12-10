//! The programs' guard: a user command's program, its folder and its path arguments go through the reach first.

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use commander_core::{Invocation, InvocationArg, ProgramEnd, ProgramError, Programs};

use crate::reach::io_refusal;
use crate::{Check, DryRun, ProgramRecord, Reach, ReachError, Role, SandboxRoot};

/// The programs port of every composition: the reach checks a user command's program, its folder and every
/// `InvocationArg::Path` before the program runs. A `Literal` is never a path and the `AppFile` is the app's own.
pub struct GuardedPrograms {
    reach: Reach,
    programs: Arc<dyn Programs>,
}

impl GuardedPrograms {
    /// Puts `programs` behind `reach`.
    pub fn new(reach: Reach, programs: Arc<dyn Programs>) -> GuardedPrograms {
        GuardedPrograms { reach, programs }
    }
}

impl Programs for GuardedPrograms {
    /// `Sandbox`: the program is admitted by `reach.admit(path, Role::Existing)`; the folder, then each path argument
    /// in order, is `home` itself or admitted by the reach; none may be a link nor resolve outside `home`; the
    /// first refusal → `ProgramError::Refused { reason: error.text() }` and the program is not run; else
    /// `programs.run`. `DryRun`: `reach.check(path, Role::Existing)` for the same paths, all of them; one
    /// `ProgramRecord` logged (`check: Refused` and the first refusal's code when one refused); answers `Refused` with
    /// the first refusal's text, else `ProgramEnd { code: None, output: None, dry_run: true }`; `programs` is never
    /// called. `RealDisk`: `programs.run` as it is (the user's own program, chosen by an absolute path).
    fn run(&self, invocation: &Invocation) -> Result<ProgramEnd, ProgramError> {
        match &self.reach {
            Reach::Sandbox(root) => {
                self.admit_in_sandbox(root, invocation).map_err(|error| refused(&error))?;
                self.programs.run(invocation)
            }
            Reach::DryRun(dry_run) => self.dry_run(dry_run, invocation),
            #[cfg(not(debug_assertions))]
            Reach::RealDisk => self.programs.run(invocation),
        }
    }
}

impl GuardedPrograms {
    /// The program inside `home`; the folder and each path argument `home` itself or inside it; none a link.
    fn admit_in_sandbox(&self, root: &SandboxRoot, invocation: &Invocation) -> Result<(), ReachError> {
        let program = invocation.program.as_path();
        self.reach.admit(program, Role::Existing)?;
        stays_home(root, program)?;
        for path in checked_paths(invocation).skip(1) {
            if path == root.home() {
                home_itself(root)?;
            } else {
                self.reach.admit(path, Role::Existing)?;
                stays_home(root, path)?;
            }
        }
        Ok(())
    }

    /// Checks every path, logs the program as one record and starts nothing.
    fn dry_run(&self, dry_run: &DryRun, invocation: &Invocation) -> Result<ProgramEnd, ProgramError> {
        let seq = dry_run.next_seq();
        let refusals: Vec<ReachError> =
            checked_paths(invocation).filter_map(|path| self.reach.check(path, Role::Existing).err()).collect();
        let first_refusal = refusals.into_iter().next();
        let text = |path: &Path| path.to_string_lossy().into_owned();
        dry_run.record_program(&ProgramRecord {
            seq,
            program: text(&invocation.program),
            args: invocation.args.iter().map(|arg| text(arg_path(arg))).collect(),
            folder: text(&invocation.folder),
            check: if first_refusal.is_some() { Check::Refused } else { Check::Ok },
            reason: first_refusal.as_ref().map(|error| error.code().to_owned()),
        });
        match first_refusal {
            Some(error) => Err(refused(&error)),
            None => Ok(ProgramEnd { code: None, output: None, dry_run: true }),
        }
    }
}

/// A path the reach admitted in a sandbox (the program, the folder or a path argument) is handed to the program only
/// if it is not a link itself and its resolved path is strictly inside `home`: the reach never follows the last
/// component, but `exec`, `current_dir` and the program do.
fn stays_home(root: &SandboxRoot, path: &Path) -> Result<(), ReachError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| io_refusal(path.to_path_buf(), &error))?;
    if metadata.file_type().is_symlink() {
        return Err(ReachError::ThroughLink { path: path.to_path_buf(), link: path.to_path_buf() });
    }
    let resolved = fs::canonicalize(path).map_err(|error| io_refusal(path.to_path_buf(), &error))?;
    let home = root.home();
    if resolved.starts_with(&home) && resolved != home {
        Ok(())
    } else {
        Err(ReachError::OutsideSandbox { path: path.to_path_buf() })
    }
}

/// The sandbox's `home` as a program's folder or argument: the marker still valid, a folder and not a link.
fn home_itself(root: &SandboxRoot) -> Result<(), ReachError> {
    root.check_marker().map_err(|_| ReachError::Marker)?;
    let home = root.home();
    match fs::symlink_metadata(&home) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(ReachError::Unreadable { path: home, kind: ErrorKind::NotADirectory }),
        Err(error) => Err(io_refusal(home, &error)),
    }
}

/// The paths the reach checks, in order: the program, the folder, then each `InvocationArg::Path`.
fn checked_paths(invocation: &Invocation) -> impl Iterator<Item = &Path> {
    let paths = invocation.args.iter().filter_map(|arg| match arg {
        InvocationArg::Path(path) => Some(path.as_path()),
        InvocationArg::Literal(_) | InvocationArg::AppFile(_) => None,
    });
    [invocation.program.as_path(), invocation.folder.as_path()].into_iter().chain(paths)
}

/// An argument's text as a path, for the log: every kind is written as it is.
fn arg_path(arg: &InvocationArg) -> &Path {
    match arg {
        InvocationArg::Literal(text) => Path::new(text),
        InvocationArg::Path(path) | InvocationArg::AppFile(path) => path,
    }
}

fn refused(error: &ReachError) -> ProgramError {
    ProgramError::Refused { reason: error.text() }
}

impl fmt::Debug for GuardedPrograms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GuardedPrograms").field("reach", &self.reach).finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
