//! The dry run: every act of an operation checked, none made, each operation's would-be acts logged as a line; a user
//! command's program checked the same way, never started, and logged as a line of its own.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use commander_core::{Operation, OperationKind};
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
        self.log(record);
    }

    /// Logs a program's line as `record` logs an operation's: the first failed append stops the log.
    pub fn record_program(&self, record: &ProgramRecord) {
        self.log(record);
    }

    fn log<T: Serialize>(&self, record: &T) {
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

/// A user command's line of the dry run's log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct ProgramRecord {
    /// The record's number in the run, shared with the operations' records.
    pub seq: u64,
    /// The program's path.
    pub program: String,
    /// Every argument as text, in order.
    pub args: Vec<String>,
    /// The folder it would run in.
    pub folder: String,
    /// Whether the reach would let the program, its folder and every path argument through.
    pub check: Check,
    /// The first refusal's code (`ReachError::code`) when refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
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
    let act = operation.kind();
    match operation {
        Operation::MakeFolder { parent, name }
        | Operation::MakeFile { parent, name }
        | Operation::WriteText { parent, name, .. } => {
            vec![WouldBe { act, from: None, to: Some(parent.path.join(name)) }]
        }
        Operation::Copy { items, to, .. } | Operation::Move { items, to, .. } => items
            .iter()
            .map(|item| WouldBe { act, from: Some(item.path.clone()), to: to.target_of(&item.path) })
            .collect(),
        Operation::Delete { items, .. } => {
            items.iter().map(|item| WouldBe { act, from: Some(item.path.clone()), to: None }).collect()
        }
        Operation::MoveToNewFolder { items, parent, name } => {
            let folder = parent.path.join(name);
            let moves = items.iter().map(|item| WouldBe {
                act,
                from: Some(item.path.clone()),
                to: item.path.file_name().map(|own| folder.join(own)),
            });
            std::iter::once(WouldBe { act, from: None, to: Some(folder.clone()) }).chain(moves).collect()
        }
    }
}

#[cfg(test)]
mod tests;
