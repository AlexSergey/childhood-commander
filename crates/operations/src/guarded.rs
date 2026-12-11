//! The guard: every path of an operation goes through the reach before the executor sees it.

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use commander_core::{
    CancelToken, LineKind, Operation, OperationError, OperationKind, OperationReport, Operations, ProgressSink,
    Questions, ReportLine,
};

use crate::{ActRecord, Check, DryRun, DryRunRecord, Reach, ReachError, Role, WouldBe, would_be_acts};

/// The operations port of every composition: each item checked by the reach before the executor sees it.
pub struct GuardedOperations {
    reach: Reach,
    executor: Arc<dyn Operations>,
}

impl GuardedOperations {
    /// Puts `executor` behind `reach`.
    pub fn new(reach: Reach, executor: Arc<dyn Operations>) -> GuardedOperations {
        GuardedOperations { reach, executor }
    }

    /// Admits every path of every act; the first refusal ends the run before the executor is called.
    fn admitted_run(
        &self,
        operation: &Operation,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        for act in would_be_acts(operation) {
            each_path(&act, |path, role| self.reach.admit(path, role).map(drop))
                .map_err(|error| OperationError::Refused { reason: error.text() })?;
        }
        self.executor.run(operation, cancel, progress, questions)
    }

    /// Checks every act, logs them as one record and does nothing.
    fn dry_run(&self, dry_run: &DryRun, operation: &Operation) -> OperationReport {
        let seq = dry_run.next_seq();
        let mut lines = Vec::new();
        let mut acts = Vec::new();
        for act in would_be_acts(operation) {
            let checked = each_path(&act, |path, role| self.reach.check(path, role));
            let (check, reason) = match checked {
                Ok(()) => (Check::Ok, None),
                Err(error) => {
                    lines.push(ReportLine { kind: LineKind::Refused, text: error.text() });
                    (Check::Refused, Some(error.code().to_owned()))
                }
            };
            acts.push(ActRecord {
                act: act.act,
                from: act.from.map(|path| path.to_string_lossy().into_owned()),
                to: act.to.map(|path| path.to_string_lossy().into_owned()),
                check,
                reason,
            });
        }
        dry_run.record(&DryRunRecord { seq, operation: operation.kind(), acts });
        OperationReport { lines, dry_run: true, ..OperationReport::default() }
    }
}

impl Operations for GuardedOperations {
    fn run(
        &self,
        operation: &Operation,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        match &self.reach {
            Reach::Sandbox(_) => self.admitted_run(operation, cancel, progress, questions),
            Reach::DryRun(dry_run) => Ok(self.dry_run(dry_run, operation)),
            #[cfg(not(debug_assertions))]
            Reach::RealDisk => self.admitted_run(operation, cancel, progress, questions),
        }
    }
}

impl fmt::Debug for GuardedOperations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GuardedOperations").field("reach", &self.reach).finish_non_exhaustive()
    }
}

/// Puts each path of `act` through `check`, `from` as an existing item, then `to` as a path to be made; a copy, a
/// move, a rename or a copy under a new name with no `to` (an item with no name of its own) is not plain. The first
/// refusal is returned. A move into a new folder's item lands in the folder the run is still to make: that folder
/// (`to`'s parent) is checked as a path to be made, and `to` itself only once something is at the folder's name, so a
/// link there is refused.
fn each_path(act: &WouldBe, mut check: impl FnMut(&Path, Role) -> Result<(), ReachError>) -> Result<(), ReachError> {
    if let Some(from) = &act.from {
        check(from, Role::Existing)?;
    }
    match (&act.to, &act.from) {
        (Some(to), Some(_)) if act.act == OperationKind::MoveToNewFolder => {
            let folder = to.parent().ok_or_else(|| ReachError::NotPlain { path: to.clone() })?;
            check(folder, Role::New)?;
            match fs::symlink_metadata(folder) {
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                _ => check(to, Role::New),
            }
        }
        (Some(to), _) => check(to, Role::New),
        (None, Some(from))
            if matches!(
                act.act,
                OperationKind::Copy
                    | OperationKind::Move
                    | OperationKind::Rename
                    | OperationKind::CopyAs
                    | OperationKind::MoveToNewFolder
            ) =>
        {
            Err(ReachError::NotPlain { path: from.clone() })
        }
        (None, _) => Ok(()),
    }
}

#[cfg(test)]
mod tests;
