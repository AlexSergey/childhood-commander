//! The executor: runs every operation on the disk the reach admits, in the phases told in the progress, each act's
//! paths admitted again right before it.

mod conflict;
mod copy;
mod delete;
mod make;
mod plan;
pub(crate) mod temp_name;
#[cfg(test)]
mod test_run;
mod transfer;
pub(crate) mod verify;
pub(crate) mod walk;
mod write;
pub(crate) use conflict::{clear_lock, protection_of, restore_flags};
pub(crate) use plan::without_dots;
pub(crate) use transfer::case_of;

use std::ffi::OsStr;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use commander_core::{
    ByteSize, CancelToken, Copier, CopyOptions, CoreKey, Destination, LineKind, Location, NamePurpose,
    OPERATION_STOPPED, Operation, OperationError, OperationProgress, OperationReport, Operations, Phase, ProgressSink,
    Question, Questions, Reply, ReportLine, RunPolicies, Text, TextArg, Trash, Volumes, core_text,
};

use crate::system::{MacSystem, System};
use crate::{Admitted, Reach, ReachError, Role};

/// The ports of the executor.
pub struct DiskPorts {
    /// Where a delete to the Trash goes.
    pub trash: Arc<dyn Trash>,
    /// The copy primitives.
    pub copier: Arc<dyn Copier>,
    /// What a volume is and what it takes.
    pub volumes: Arc<dyn Volumes>,
}

impl fmt::Debug for DiskPorts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiskPorts").finish_non_exhaustive()
    }
}

/// Runs every operation on the disk the reach admits; each act's paths admitted again right before it.
pub struct Executor {
    reach: Reach,
    ports: DiskPorts,
    system: Arc<dyn System>,
    /// The next run's number, from 1: the temporary names' `<run>`.
    runs: AtomicU64,
}

impl Executor {
    /// The executor on `reach`, acting through `ports`.
    pub fn new(reach: Reach, ports: DiskPorts) -> Executor {
        Executor { reach, ports, system: Arc::new(MacSystem), runs: AtomicU64::new(1) }
    }

    /// The same executor over a system that a test sees or makes fail.
    #[cfg(test)]
    fn over(self, system: Arc<dyn System>) -> Executor {
        Executor { system, ..self }
    }
}

impl fmt::Debug for Executor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Executor").field("reach", &self.reach).finish_non_exhaustive()
    }
}

impl Operations for Executor {
    fn run(
        &self,
        operation: &Operation,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        let mut run = Run {
            number: self.runs.fetch_add(1, Ordering::Relaxed),
            reach: &self.reach,
            ports: &self.ports,
            system: self.system.as_ref(),
            cancel,
            progress,
            questions,
            report: OperationReport::default(),
            has_changed: false,
            policies: RunPolicies::default(),
            items_total: None,
            bytes_total: None,
        };
        match operation {
            Operation::MakeFolder { parent, name } => make::run(&mut run, NamePurpose::NewFolder, parent, name),
            Operation::MakeFile { parent, name } => make::run(&mut run, NamePurpose::NewFile, parent, name),
            Operation::Delete { items, mode } => delete::run(&mut run, items, *mode),
            Operation::Copy { items, to: Destination::Into(folder), options } => {
                copy::run(&mut run, items, folder, options)
            }
            Operation::Move { items, to: Destination::Into(folder), options } => {
                transfer::run_move(&mut run, items, folder, options)
            }
            Operation::Copy { items, to, options } => run_as(&mut run, items, to, options, NamePurpose::CopyAs),
            Operation::Move { items, to, options } => run_as(&mut run, items, to, options, NamePurpose::Rename),
            Operation::WriteText { parent, name, lines } => write::run(&mut run, parent, name, lines),
            Operation::MoveToNewFolder { items, parent, name } => {
                make::run_into_new_folder(&mut run, items, parent, name)
            }
        }
    }
}

/// One item under a new name in its own folder (`Destination::is_rename_of`); anything else is not plain.
fn run_as(
    run: &mut Run<'_>,
    items: &[Location],
    to: &Destination,
    options: &CopyOptions,
    purpose: NamePurpose,
) -> Result<OperationReport, OperationError> {
    match (items, to) {
        ([item], Destination::As { folder, name }) if to.is_rename_of(item) => {
            transfer::run_as(run, item, folder, name, options, purpose)
        }
        _ => Err(OperationError::Refused { reason: ReachError::NotPlain { path: to.folder().path.clone() }.text() }),
    }
}

/// One run's context: the ports, the token, the sink, the asker, the answers given "for all" and the report so far.
struct Run<'a> {
    /// This run's number, taken at its start.
    number: u64,
    reach: &'a Reach,
    ports: &'a DiskPorts,
    system: &'a dyn System,
    cancel: &'a CancelToken,
    progress: &'a mut dyn ProgressSink,
    questions: &'a dyn Questions,
    report: OperationReport,
    /// The run changed something on the disk that is no item it placed: it may not end `Refused` any more.
    has_changed: bool,
    policies: RunPolicies,
    items_total: Option<u64>,
    bytes_total: Option<ByteSize>,
}

impl Run<'_> {
    /// `path` admitted for one act; a refusal refuses the run with the reach's words.
    fn admit(&self, path: &Path, role: Role) -> Result<Admitted, OperationError> {
        self.reach.admit(path, role).map_err(|error| OperationError::Refused { reason: error.text() })
    }

    /// Tells the progress so far in `phase`, handling `current`; the engine fills the time left.
    fn tell(&mut self, phase: Phase, current: Option<&OsStr>) {
        self.progress.progress(OperationProgress {
            phase,
            items_done: self.report.items_done,
            items_total: self.items_total,
            bytes_done: self.report.bytes_done,
            bytes_total: self.bytes_total,
            current: current.map(|name| name.to_string_lossy().into_owned()),
            seconds_left: None,
        });
    }

    /// `Cancelled` with the report so far once the token is set.
    fn stop_if_cancelled(&self) -> Result<(), OperationError> {
        if self.cancel.is_cancelled() { Err(self.cancelled()) } else { Ok(()) }
    }

    /// The user's reply; no answer ends the run `Cancelled` with the report so far.
    fn ask(&self, question: Question) -> Result<Reply, OperationError> {
        self.questions.ask(question).map_err(|_| self.cancelled())
    }

    /// Adds a line to the report.
    fn line(&mut self, kind: LineKind, text: Text) {
        self.report.lines.push(ReportLine { kind, text });
    }

    /// The end for a refusal of the reach inside an act. Its own words say that nothing was done: once the run changed
    /// something there are others, with its report; they name the path refused, else `folder`.
    fn refused(&self, reason: Text, folder: &Path) -> OperationError {
        if !self.has_changed {
            return OperationError::Refused { reason };
        }
        let path = reason.args().get("path").cloned();
        let path = path.unwrap_or_else(|| TextArg::Path(folder.to_string_lossy().into_owned()));
        let reason = core_text(OPERATION_STOPPED).with("path", path);
        OperationError::Failed { reason, report: Box::new(self.report.clone()) }
    }

    fn cancelled(&self) -> OperationError {
        OperationError::Cancelled { report: self.report.clone() }
    }
}

/// The last component's name, `to_string_lossy`; the path itself when it has none.
fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// `key` with the entry's name as `name`.
fn said(key: CoreKey, path: &Path) -> Text {
    core_text(key).with("name", TextArg::Text(name_of(path)))
}
