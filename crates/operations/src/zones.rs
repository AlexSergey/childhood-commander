//! The operations that touch a zone off the disk, each side through its `ZoneFiles`: the second executor beside the
//! disk's, with its questions and its lines: every operation but the Trash, which no such zone has, and the dry run of
//! each.

mod bytes;
mod check;
mod conflict;
#[cfg(test)]
mod contract;
mod copy;
mod copy_as;
mod delete;
mod direct;
mod disk_files;
mod dry_run;
mod leftover;
mod make;
mod old_file;
mod place;
mod plan;
mod proof;
mod rename;
mod replace;
mod route;
mod run;
mod shut;
mod side;
mod transfer;
mod within;
mod write;

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use commander_core::{
    CancelToken, Destination, Location, NamePurpose, OPERATION_ZONE_GONE, Operation, OperationError, OperationReport,
    ProgressSink, Questions, RunPolicies, RunTrace, TraceEnd, Transfer, ZoneOperations, ZonePlace, ZonePlaces, Zones,
    core_text,
};

use crate::deletion::Renames;
use crate::steps::items_of;
use crate::system::{MacSystem, System};
use crate::{DiskPorts, Reach, ReachError, ZoneReach};

use disk_files::DiskFiles;
use run::ZoneRun;
use shut::Shut;
use side::Side;

/// Runs the operations that touch a zone off the disk, each side through its `ZoneFiles`.
pub struct ZoneExecutor {
    reach: ZoneReach,
    zones: Arc<dyn Zones>,
    disk: Arc<DiskPorts>,
    system: Arc<dyn System>,
    renames: Renames,
    /// The next run's number, from 1: the temporary names' `<run>`.
    runs: AtomicU64,
}

impl ZoneExecutor {
    /// The executor on `reach`: a zone off the disk through `zones`, a side on the disk through `disk`.
    pub fn new(reach: ZoneReach, zones: Arc<dyn Zones>, disk: DiskPorts) -> ZoneExecutor {
        ZoneExecutor {
            reach,
            zones,
            disk: Arc::new(disk),
            system: Arc::new(MacSystem),
            renames: Renames::System,
            runs: AtomicU64::new(1),
        }
    }

    /// The same executor over a system that a test sees or makes fail.
    #[cfg(test)]
    fn over(self, system: Arc<dyn System>) -> ZoneExecutor {
        ZoneExecutor { system, ..self }
    }

    /// The same executor over a disk that renames as `renames` says.
    #[cfg(test)]
    fn renaming(self, renames: Renames) -> ZoneExecutor {
        ZoneExecutor { renames, ..self }
    }

    /// The side of a run whose items are in `folder`, or land there, writing to the run's journal. A zone's files are
    /// asked for here alone, once a run.
    fn side(&self, End { place, folder }: End<'_>, trace: &RunTrace) -> Result<Side, OperationError> {
        if place.kind.is_on_disk() {
            let files = DiskFiles::new(self.reach.disk().clone(), Arc::clone(&self.disk), folder.to_path_buf());
            let files = files.over(Arc::clone(&self.system)).renaming(self.renames.clone());
            let files = files.tracing(trace.clone());
            return Ok(Side::on_disk(place.clone(), files));
        }
        let files = self.zones.files(&place.key).ok_or_else(zone_gone)?;
        Ok(Side::off_disk(place.clone(), files))
    }
}

impl fmt::Debug for ZoneExecutor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ZoneExecutor").field("reach", &self.reach).finish_non_exhaustive()
    }
}

impl ZoneOperations for ZoneExecutor {
    fn run(
        &self,
        operation: &Operation,
        places: &ZonePlaces,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        let Ends { from, to } = Ends::of(operation, places)?;
        if let Reach::DryRun(dry_run) = self.reach.disk() {
            let place = |end: Option<End<'_>>| end.map(|end| end.place.clone());
            return Ok(dry_run::run(dry_run, &self.reach, operation, (place(from), place(to))));
        }
        let trace = RunTrace::begin(&self.disk.trace, operation.kind(), items_of(operation));
        let result = self.run_traced(operation, (from, to), (cancel, progress, questions), &trace);
        trace.end(TraceEnd::of(&result));
        result
    }
}

impl ZoneExecutor {
    /// `run` between its begin and its end in the journal.
    fn run_traced(
        &self,
        operation: &Operation,
        (from, to): (Option<End<'_>>, Option<End<'_>>),
        (cancel, progress, questions): (&CancelToken, &mut dyn ProgressSink, &dyn Questions),
        trace: &RunTrace,
    ) -> Result<OperationReport, OperationError> {
        let side = |end: Option<End<'_>>| end.map(|end| self.side(end, trace)).transpose();
        let (from, to) = (side(from)?, side(to)?);
        let mut run = ZoneRun {
            number: self.runs.fetch_add(1, Ordering::Relaxed),
            reach: &self.reach,
            cancel,
            progress,
            questions,
            report: OperationReport::default(),
            policies: RunPolicies::default(),
            items_total: None,
            bytes_total: None,
            deleted_first: None,
            acted: false,
            shut: Shut::default(),
            has_failed: false,
            trace: trace.clone(),
        };
        match (operation, from, to) {
            (
                Operation::Copy { to: Destination::Into(_), .. }
                | Operation::Move { to: Destination::Into(_), .. }
                | Operation::MoveToNewFolder { .. }
                | Operation::Delete { .. },
                None,
                _,
            ) => Ok(run.report),
            (Operation::Copy { items, to: Destination::Into(folder), options }, Some(from), Some(to)) => {
                transfer::run(&mut run, items, (&from, &to), &folder.path, (options, Transfer::Copy))
            }
            (Operation::Move { items, to: Destination::Into(folder), options }, Some(from), Some(to)) => {
                transfer::run(&mut run, items, (&from, &to), &folder.path, (options, Transfer::Move))
            }
            (Operation::Delete { items, mode }, Some(side), _) => delete::run(&mut run, &side, items, *mode),
            (Operation::Move { items, to: to @ Destination::As { name, .. }, .. }, Some(side), _)
                if items.len() == 1 && to.is_rename_of(&items[0]) =>
            {
                rename::run(&mut run, &side, &items[0], name)
            }
            (Operation::Copy { items, to: to @ Destination::As { name, .. }, options }, Some(side), _)
                if items.len() == 1 && to.is_rename_of(&items[0]) =>
            {
                copy_as::run(&mut run, &side, &items[0], name, options)
            }
            (Operation::MoveToNewFolder { items, parent, name }, Some(from), Some(to)) => {
                make::run_into_new_folder(&mut run, items, (&from, &to), parent, name)
            }
            (Operation::MakeFolder { parent, name }, _, Some(side)) => {
                make::run(&mut run, &side, NamePurpose::NewFolder, parent, name)
            }
            (Operation::MakeFile { parent, name }, _, Some(side)) => {
                make::run(&mut run, &side, NamePurpose::NewFile, parent, name)
            }
            (Operation::WriteText { parent, name, lines }, _, Some(side)) => {
                write::run(&mut run, &side, parent, name, lines)
            }
            // As the disk's: one item under a new name stays in its own folder.
            _ => {
                let path = operation.locations().last().map(|at| at.path.clone()).unwrap_or_default();
                Err(OperationError::Refused { reason: ReachError::NotPlain { path }.text() })
            }
        }
    }
}

/// One end of an operation: a zone and the folder of it the items are in, or land in.
struct End<'a> {
    place: &'a ZonePlace,
    folder: &'a Path,
}

/// Where an operation takes its items from, if it has any, and where it puts something, if it does.
struct Ends<'a> {
    from: Option<End<'a>>,
    to: Option<End<'a>>,
}

impl<'a> Ends<'a> {
    /// The two ends of `operation`. Refused: items of two zones, as the engine hands over one panel's only, and a zone
    /// the engine could not name.
    fn of(operation: &'a Operation, places: &'a ZonePlaces) -> Result<Ends<'a>, OperationError> {
        let (items, folder): (&[Location], _) = match operation {
            Operation::MakeFolder { parent, .. }
            | Operation::MakeFile { parent, .. }
            | Operation::WriteText { parent, .. } => (&[], Some(parent)),
            Operation::Copy { items, to, .. } | Operation::Move { items, to, .. } => (items, Some(to.folder())),
            Operation::Delete { items, .. } => (items, None),
            Operation::MoveToNewFolder { items, parent, .. } => (items, Some(parent)),
        };
        let first = items.first();
        if let Some(other) = items.iter().find(|item| first.is_some_and(|first| first.zone != item.zone)) {
            let reason = ReachError::NotPlain { path: other.path.clone() }.text();
            return Err(OperationError::Refused { reason });
        }
        let end = |zone, folder| places.get(zone).map(|place| End { place, folder }).ok_or_else(zone_gone);
        Ok(Ends {
            from: first.map(|item| end(item.zone, item.path.parent().unwrap_or(&item.path))).transpose()?,
            to: folder.map(|folder| end(folder.zone, &folder.path)).transpose()?,
        })
    }
}

fn zone_gone() -> OperationError {
    OperationError::Refused { reason: core_text(OPERATION_ZONE_GONE) }
}

#[cfg(test)]
mod tests;
