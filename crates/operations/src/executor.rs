//! The executor: runs every operation on the disk the reach admits, in the phases told in the progress, each act's
//! paths admitted again right before it.

pub(crate) mod became;
mod conflict;
mod copy;
mod delete;
mod make;
#[cfg(test)]
mod other_disks;
mod ours;
mod plan;
mod read_only;
pub(crate) mod temp_name;
#[cfg(test)]
mod test_disk;
#[cfg(test)]
mod test_run;
#[cfg(test)]
mod traced;
mod transfer;
pub(crate) mod verify;
pub(crate) mod walk;
mod write;
pub(crate) use conflict::{Unlocked, clear_lock_of, lock_again, protection_of, restore_flags, unlocked};
pub(crate) use plan::without_dots;
pub(crate) use transfer::case_of;

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use commander_core::{
    ByteSize, CancelToken, Copier, CopyError, CopyOptions, CoreKey, Destination, LineKind, Location, NamePurpose,
    OPERATION_STOPPED, OPERATION_ZONE_GONE, Operation, OperationError, OperationProgress, OperationReport, Operations,
    Phase, ProgressSink, Question, Questions, REPORT_LEFT_EMPTY, Reply, ReportLine, RunPolicies, RunTrace, Text,
    TextArg, Trace, TraceEnd, Trash, VolumeError, VolumeFacts, Volumes, core_text,
};

use crate::deletion::{RenameError, Renames};
use crate::disk_copier::io_error;
use crate::same_disk::SameDisk;
use crate::sidecar::SidecarVolumes;
use crate::steps::items_of;
use crate::system::{MacSystem, System, Traced, Within};
use crate::{Admitted, Reach, ReachError, Role};

/// The ports of the executor.
pub struct DiskPorts {
    /// Where a delete to the Trash goes.
    pub trash: Arc<dyn Trash>,
    /// The copy primitives.
    pub copier: Arc<dyn Copier>,
    /// What a volume is and what it takes.
    pub volumes: Arc<dyn Volumes>,
    /// The debug journal's writer: every run of both executors begins its `RunTrace` from it.
    pub trace: Arc<dyn Trace>,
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
    renames: Renames,
    /// The next run's number, from 1: the temporary names' `<run>`.
    runs: AtomicU64,
}

impl Executor {
    /// The executor on `reach`, acting through `ports`.
    pub fn new(reach: Reach, ports: DiskPorts) -> Executor {
        Executor { reach, ports, system: Arc::new(MacSystem), renames: Renames::System, runs: AtomicU64::new(1) }
    }

    /// The same executor over a system that a test sees or makes fail.
    #[cfg(test)]
    fn over(self, system: Arc<dyn System>) -> Executor {
        Executor { system, ..self }
    }

    /// The same executor on a disk that renames as `renames` says.
    #[cfg(test)]
    fn renaming(self, renames: Renames) -> Executor {
        Executor { renames, ..self }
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
        let trace = RunTrace::begin(&self.ports.trace, operation.kind(), items_of(operation));
        let system = Traced::new(self.system.as_ref(), trace.clone(), Within::Run(operation));
        let mut run = Run {
            number: self.runs.fetch_add(1, Ordering::Relaxed),
            reach: &self.reach,
            ports: &self.ports,
            system: &system,
            renames: &self.renames,
            cancel,
            progress,
            questions,
            report: OperationReport::default(),
            has_changed: false,
            said_by_the_disk: Vec::new(),
            policies: RunPolicies::default(),
            items_total: None,
            bytes_total: None,
            sidecars: SidecarVolumes::default(),
            device: None,
            trace: trace.clone(),
        };
        let result = match operation {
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
        };
        trace.end(TraceEnd::of(&result));
        result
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
    renames: &'a Renames,
    cancel: &'a CancelToken,
    progress: &'a mut dyn ProgressSink,
    questions: &'a dyn Questions,
    report: OperationReport,
    /// The run changed something on the disk that is no item it placed: it may not end `Refused` any more.
    has_changed: bool,
    /// What the lines of the run said the destination disk keeps of no file.
    said_by_the_disk: Vec<Text>,
    policies: RunPolicies,
    items_total: Option<u64>,
    bytes_total: Option<ByteSize>,
    /// Whether the volumes met have `._` files, asked once per device.
    sidecars: SidecarVolumes,
    /// The disk of the folder the run writes into, taken when it is planned.
    device: Option<SameDisk>,
    /// The run's debug journal: off, it builds no step.
    trace: RunTrace,
}

impl Run<'_> {
    /// `path` admitted for one act; a refusal refuses the run with the reach's words.
    fn admit(&self, path: &Path, role: Role) -> Result<Admitted, OperationError> {
        self.reach.admit(path, role).map_err(|error| OperationError::Refused { reason: error.text() })
    }

    /// Whether the volume of the folder `folder` keeps marks in `._` files (`VolumeFacts::sidecars`), asked once per
    /// device in the run; one that cannot be read is taken as one that does.
    fn sidecars_in(&self, folder: &Path) -> bool {
        self.sidecars.of(self.ports.volumes.as_ref(), folder)
    }

    /// The facts of the folder `folder`'s volume, read once: what they say of its `._` files is kept for the run.
    fn facts(&self, folder: &Path) -> Result<VolumeFacts, VolumeError> {
        self.facts_and_disk(folder).map(|(facts, _)| facts)
    }

    /// The facts as `facts`, and the disk the run takes to write on, with the epoch read before them: taken before any
    /// question.
    fn facts_and_disk(&self, folder: &Path) -> Result<(VolumeFacts, SameDisk), VolumeError> {
        let (facts, disk) = SameDisk::read(self.ports.volumes.as_ref(), folder)?;
        self.sidecars.know(disk, &facts);
        Ok((facts, disk))
    }

    /// As `sidecars_in`, of the folder of `item`.
    fn sidecars_of(&self, item: &Path) -> bool {
        self.sidecars_in(folder_of(item))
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
            written_to: self.report.written_to.clone(),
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

    /// An empty file of ours stays at `path`: its line, and the run changed something.
    fn left_empty(&mut self, path: &Path) {
        self.has_changed = true;
        self.line(LineKind::Failed, said(REPORT_LEFT_EMPTY, path));
    }

    /// Why an item was not renamed; an empty file of ours that stays has its line.
    fn not_renamed(&mut self, error: RenameError) -> CopyError {
        let why = why_not_renamed(&error);
        match error {
            RenameError::Exists | RenameError::Io(_) | RenameError::Sidecar(_) | RenameError::CaseNotTaken { .. } => {}
            RenameError::LeftEmpty { path, .. } => self.left_empty(&path),
            RenameError::LeftAside { empty, .. } => {
                self.has_changed = true;
                if let Some(path) = empty {
                    self.left_empty(&path);
                }
            }
        }
        why
    }

    fn cancelled(&self) -> OperationError {
        OperationError::Cancelled { report: Box::new(self.report.clone()) }
    }

    /// `folder` is on the disk that was planned for; else the run ends `core.operation.zone-gone`. Its device is looked
    /// at by its path, never through a link, right before a name is made in it, and the epoch the disks' table gives
    /// that device: one that cannot be read is gone too, and so is another disk given the same device number.
    fn still_on_the_disk(&self, folder: &Path) -> Result<(), OperationError> {
        match self.device {
            Some(planned) if planned.holds(self.ports.volumes.as_ref(), folder) => Ok(()),
            _ => Err(self.gone()),
        }
    }

    /// Whether one of `items` lies in a folder whose volume says it is read only: nothing of it is taken away. Only the
    /// flag is read, once per device (`read_only::on_a_read_only_volume`).
    fn on_a_read_only_volume(&self, items: &[Location]) -> bool {
        let folders: BTreeSet<&Path> = items.iter().map(|item| folder_of(&item.path)).collect();
        read_only::on_a_read_only_volume(self.ports.volumes.as_ref(), folders)
    }

    /// The end of a run whose disk went, or that another disk took the place of, with the report so far.
    fn gone(&self) -> OperationError {
        OperationError::Failed { reason: core_text(OPERATION_ZONE_GONE), report: Box::new(self.report.clone()) }
    }
}

/// The words of a rename that failed, without a word about what it left.
fn why_not_renamed(error: &RenameError) -> CopyError {
    match error {
        // Its callers say a `._` file in the way by its own words (`ItemFailure::of_clash`).
        RenameError::Exists | RenameError::Sidecar(_) => CopyError::Exists,
        RenameError::Io(error) | RenameError::LeftEmpty { error, .. } | RenameError::LeftAside { error, .. } => {
            io_error(error)
        }
        // Only a change of case meets it, and its callers say it by its own words.
        RenameError::CaseNotTaken { .. } => CopyError::Failed { kind: "case-not-taken".to_owned() },
    }
}

/// The folder of `item`; the path itself when it has none.
fn folder_of(item: &Path) -> &Path {
    item.parent().unwrap_or(item)
}

/// The last component's name, `to_string_lossy`; the path itself when it has none.
fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// `key` with the entry's name as `name`.
fn said(key: CoreKey, path: &Path) -> Text {
    core_text(key).with("name", TextArg::Text(name_of(path)))
}
