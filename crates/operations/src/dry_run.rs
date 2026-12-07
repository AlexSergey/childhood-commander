//! The dry run: every act of an operation checked, none made, each operation's would-be acts logged as a line.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use commander_core::{DeleteMode, Location, Operation};
use serde::Serialize;

use crate::{JsonlRunLog, RunLogError};

/// A dry run's state, shared by every clone.
#[derive(Debug)]
struct DryRunInner {
    log: Option<JsonlRunLog>,
    seq: AtomicU64,
    failed: AtomicBool,
    log_stopped: fn(&RunLogError),
}

/// The reach of a dry run: nothing is admitted, the acts are only logged.
#[derive(Clone, Debug)]
pub struct DryRun(Arc<DryRunInner>);

impl DryRun {
    /// `log_stopped` is the composition's: it is handed the error of the append that stopped the log, once. The crate
    /// itself never prints.
    pub fn new(log: Option<JsonlRunLog>, log_stopped: fn(&RunLogError)) -> DryRun {
        DryRun(Arc::new(DryRunInner { log, seq: AtomicU64::new(0), failed: AtomicBool::new(false), log_stopped }))
    }

    /// The next record's number: 1, 2, ..., shared by every clone.
    pub fn next_seq(&self) -> u64 {
        self.0.seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Logs one operation's would-be acts; the first append that fails stops the log and goes to `log_stopped`. A
    /// log that cannot be written never stops the dry run.
    pub fn record(&self, record: &DryRunRecord) {
        let Some(log) = &self.0.log else { return };
        if self.0.failed.load(Ordering::SeqCst) {
            return;
        }
        if let Err(error) = log.append(record)
            && !self.0.failed.swap(true, Ordering::SeqCst)
        {
            (self.0.log_stopped)(&error);
        }
    }
}

/// One operation's line of the log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct DryRunRecord {
    /// The record's number in the run.
    pub seq: u64,
    /// The operation.
    pub operation: OperationKind,
    /// Its would-be acts.
    pub acts: Vec<ActRecord>,
}

/// What an operation or an act is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OperationKind {
    /// Make a folder.
    MakeFolder,
    /// Copy.
    Copy,
    /// Move.
    Move,
    /// Move to the Trash.
    Trash,
    /// Delete for good.
    DeletePermanently,
}

/// One would-be act and whether the reach would let it through.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct ActRecord {
    /// The act.
    pub act: OperationKind,
    /// The item it reads or removes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The path it makes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The result of the check.
    pub check: Check,
    /// The refusal's code (`ReachError::code`) when refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// The result of an act's check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Check {
    /// The reach would let it through.
    Ok,
    /// The reach would stop it.
    Refused,
}

/// An act an operation would make: `from` is checked as an existing item, `to` as a path to be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WouldBe {
    /// The act.
    pub act: OperationKind,
    /// The item it reads or removes.
    pub from: Option<PathBuf>,
    /// The path it makes; none when the item has no file name.
    pub to: Option<PathBuf>,
}

/// The acts `operation` would make, in order.
pub fn would_be_acts(operation: &Operation) -> Vec<WouldBe> {
    match operation {
        Operation::MakeFolder { parent, name } => {
            vec![WouldBe { act: OperationKind::MakeFolder, from: None, to: Some(parent.path.join(name)) }]
        }
        Operation::Copy { items, to } => into_folder(OperationKind::Copy, items, to),
        Operation::Move { items, to } => into_folder(OperationKind::Move, items, to),
        Operation::Delete { items, .. } => {
            let act = operation_kind(operation);
            items.iter().map(|item| WouldBe { act, from: Some(item.path.clone()), to: None }).collect()
        }
    }
}

/// What `operation` is, a delete by its mode.
pub(crate) fn operation_kind(operation: &Operation) -> OperationKind {
    match operation {
        Operation::MakeFolder { .. } => OperationKind::MakeFolder,
        Operation::Copy { .. } => OperationKind::Copy,
        Operation::Move { .. } => OperationKind::Move,
        Operation::Delete { mode: DeleteMode::Trash, .. } => OperationKind::Trash,
        Operation::Delete { mode: DeleteMode::Permanent, .. } => OperationKind::DeletePermanently,
    }
}

fn into_folder(act: OperationKind, items: &[Location], to: &Location) -> Vec<WouldBe> {
    items
        .iter()
        .map(|item| WouldBe {
            act,
            from: Some(item.path.clone()),
            to: item.path.file_name().map(|name| to.path.join(name)),
        })
        .collect()
}

#[cfg(test)]
mod tests;
