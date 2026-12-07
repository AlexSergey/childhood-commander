//! Operations as data and their port: a module describes what it wants, the engine hands it to `Operations`.

use serde::Serialize;
use ts_rs::TS;

use crate::cancel::CancelToken;
use crate::location::Location;
use crate::questions::Questions;
use crate::size::ByteSize;
use crate::text::Text;
use crate::texts;

/// What a module asks for; the engine checks every item is one it listed before it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Create a folder named `name` inside `parent`.
    MakeFolder {
        /// The folder to create it in.
        parent: Location,
        /// The name of the new folder.
        name: String,
    },
    /// Copy `items` into the folder `to`.
    Copy {
        /// What to copy.
        items: Vec<Location>,
        /// The destination folder.
        to: Location,
    },
    /// Move `items` into the folder `to`.
    Move {
        /// What to move.
        items: Vec<Location>,
        /// The destination folder.
        to: Location,
    },
    /// Delete `items` the way `mode` says.
    Delete {
        /// What to delete.
        items: Vec<Location>,
        /// Trash or permanent.
        mode: DeleteMode,
    },
}

impl Operation {
    /// Every location the operation reads or changes (sources, then the parent or destination), for the engine's
    /// check.
    pub fn locations(&self) -> Vec<&Location> {
        match self {
            Self::MakeFolder { parent, .. } => vec![parent],
            Self::Copy { items, to } | Self::Move { items, to } => items.iter().chain(std::iter::once(to)).collect(),
            Self::Delete { items, .. } => items.iter().collect(),
        }
    }
}

/// The Trash by default; a permanent delete is a separate, explicit choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum DeleteMode {
    /// Move to the Trash.
    #[default]
    Trash,
    /// Remove for good.
    Permanent,
}

/// Executes an operation item by item, checking `cancel` between items.
pub trait Operations: Send + Sync {
    /// Runs `operation`, reporting to `progress`, asking through `questions`; stops between items when `cancel` is
    /// cancelled.
    fn run(
        &self,
        operation: &Operation,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError>;
}

/// Receives the progress of a running operation.
pub trait ProgressSink {
    /// Called after each item.
    fn progress(&mut self, progress: OperationProgress);
}

impl ProgressSink for Vec<OperationProgress> {
    fn progress(&mut self, progress: OperationProgress) {
        self.push(progress);
    }
}

/// How far a running operation is; a total is `None` while it is not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OperationProgress {
    /// Items finished so far.
    #[ts(type = "number")]
    pub items_done: u64,
    /// Items to do, when known.
    #[ts(type = "number | null")]
    pub items_total: Option<u64>,
    /// Bytes handled so far.
    pub bytes_done: ByteSize,
    /// Bytes to handle, when known.
    pub bytes_total: Option<ByteSize>,
}

/// What was done; `failures` holds the core's text for each item that failed, in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OperationReport {
    /// Items finished without a failure.
    #[ts(type = "number")]
    pub items_done: u64,
    /// One text per failed item, in order.
    pub failures: Vec<Text>,
    /// Checked and logged, nothing done: a development build outside a sandbox.
    pub dry_run: bool,
}

/// Why a run did not finish.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OperationError {
    /// Stopped between items; the report says what was done.
    #[error("the operation was cancelled")]
    Cancelled {
        /// What was done before it stopped.
        report: OperationReport,
    },
    /// No adapter can run it.
    #[error("no adapter can run the operation")]
    Unavailable,
    /// Stopped by a failure that ended the run.
    #[error("the operation failed")]
    Failed {
        /// Why it stopped.
        reason: Text,
        /// What was done before it stopped.
        report: OperationReport,
    },
    /// Never started: a path was refused before anything was done.
    #[error("the operation was refused")]
    Refused {
        /// Why it did not start.
        reason: Text,
    },
}

/// How an operation ended, as the UI is told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum OperationOutcome {
    /// Finished; the report may still list failed items.
    Done {
        /// What was done.
        report: OperationReport,
    },
    /// Stopped by the user between items.
    Cancelled {
        /// What was done before it stopped.
        report: OperationReport,
    },
    /// Ended by a failure.
    Failed {
        /// Why it stopped.
        reason: Text,
        /// What was done before it stopped.
        report: OperationReport,
    },
    /// Never started: busy, not listed, unavailable.
    Refused {
        /// Why it did not start.
        reason: Text,
    },
}

impl From<Result<OperationReport, OperationError>> for OperationOutcome {
    fn from(result: Result<OperationReport, OperationError>) -> Self {
        match result {
            Ok(report) => Self::Done { report },
            Err(OperationError::Cancelled { report }) => Self::Cancelled { report },
            Err(OperationError::Failed { reason, report }) => Self::Failed { reason, report },
            Err(OperationError::Refused { reason }) => Self::Refused { reason },
            Err(OperationError::Unavailable) => {
                Self::Refused { reason: texts::core_text(texts::OPERATION_UNAVAILABLE) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ZoneId;
    use crate::text::TextKey;
    use crate::{Question, Reply, Unanswered};
    use std::path::PathBuf;

    fn at(path: &str) -> Location {
        Location { zone: ZoneId::new(1), path: PathBuf::from(path) }
    }

    fn report(items_done: u64) -> OperationReport {
        OperationReport { items_done, failures: Vec::new(), dry_run: false }
    }

    fn reason() -> Text {
        Text::new(TextKey::new("core.operation.disk-full").unwrap())
    }

    /// A questions port that is never answered.
    struct NoQuestions;

    impl Questions for NoQuestions {
        fn ask(&self, _: Question) -> Result<Reply, Unanswered> {
            Err(Unanswered::Cancelled)
        }
    }

    /// Proves the port is object safe.
    struct Fake(Result<OperationReport, OperationError>);

    impl Operations for Fake {
        fn run(
            &self,
            _: &Operation,
            _: &CancelToken,
            progress: &mut dyn ProgressSink,
            _: &dyn Questions,
        ) -> Result<OperationReport, OperationError> {
            progress.progress(OperationProgress {
                items_done: 1,
                items_total: Some(2),
                bytes_done: ByteSize::new(10),
                bytes_total: None,
            });
            self.0.clone()
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_unavailable_operation_is_refused_with_its_text() {
            let outcome = OperationOutcome::from(Err(OperationError::Unavailable));
            let expected = Text::new(TextKey::new("core.operation.unavailable").unwrap());
            assert_eq!(outcome, OperationOutcome::Refused { reason: expected });
        }

        #[test]
        fn a_refused_run_becomes_a_refused_outcome() {
            let outcome = OperationOutcome::from(Err(OperationError::Refused { reason: reason() }));
            assert_eq!(outcome, OperationOutcome::Refused { reason: reason() });
        }

        #[test]
        fn a_cancelled_run_keeps_its_report() {
            let outcome = OperationOutcome::from(Err(OperationError::Cancelled { report: report(3) }));
            assert_eq!(outcome, OperationOutcome::Cancelled { report: report(3) });
        }

        #[test]
        fn a_failed_run_keeps_its_reason_and_report() {
            let error = OperationError::Failed { reason: reason(), report: report(2) };
            assert_eq!(
                OperationOutcome::from(Err(error)),
                OperationOutcome::Failed { reason: reason(), report: report(2) }
            );
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_delete_mode_serializes_kebab_case() {
            assert_eq!(serde_json::to_string(&DeleteMode::Trash).unwrap(), "\"trash\"");
            assert_eq!(serde_json::to_string(&DeleteMode::Permanent).unwrap(), "\"permanent\"");
        }

        #[test]
        fn a_copy_lists_every_source_then_the_destination() {
            let copy = Operation::Copy { items: vec![at("/a"), at("/b")], to: at("/to") };
            assert_eq!(copy.locations(), vec![&at("/a"), &at("/b"), &at("/to")]);
        }

        #[test]
        fn a_move_lists_every_source_then_the_destination() {
            let relocate = Operation::Move { items: vec![at("/a"), at("/b")], to: at("/to") };
            assert_eq!(relocate.locations(), vec![&at("/a"), &at("/b"), &at("/to")]);
        }

        #[test]
        fn making_a_folder_lists_its_parent() {
            let make = Operation::MakeFolder { parent: at("/p"), name: "x".to_owned() };
            assert_eq!(make.locations(), vec![&at("/p")]);
        }

        #[test]
        fn a_delete_lists_its_items() {
            let delete = Operation::Delete { items: vec![at("/a")], mode: DeleteMode::Trash };
            assert_eq!(delete.locations(), vec![&at("/a")]);
        }

        #[test]
        fn delete_defaults_to_the_trash() {
            assert_eq!(DeleteMode::default(), DeleteMode::Trash);
        }

        #[test]
        fn a_finished_run_is_done() {
            assert_eq!(OperationOutcome::from(Ok(report(4))), OperationOutcome::Done { report: report(4) });
        }

        #[test]
        fn outcome_serializes_tagged_kebab() {
            let json = serde_json::to_value(OperationOutcome::Done { report: report(4) }).unwrap();
            assert_eq!(
                json,
                serde_json::json!({ "kind": "done", "report": { "itemsDone": 4, "failures": [], "dryRun": false } })
            );
            let refused = serde_json::to_value(OperationOutcome::Refused { reason: reason() }).unwrap();
            assert_eq!(refused["kind"], "refused");
        }

        #[test]
        fn a_report_serializes_dry_run_as_camel_case() {
            let report = OperationReport { items_done: 0, failures: Vec::new(), dry_run: true };
            let json = serde_json::to_value(report).unwrap();
            assert_eq!(json, serde_json::json!({ "itemsDone": 0, "failures": [], "dryRun": true }));
        }

        #[test]
        fn a_vec_sink_records_progress_in_order() {
            let fake: Box<dyn Operations> = Box::new(Fake(Ok(report(1))));
            let mut sink: Vec<OperationProgress> = Vec::new();
            let operation = Operation::MakeFolder { parent: at("/p"), name: "x".to_owned() };
            fake.run(&operation, &CancelToken::new(), &mut sink, &NoQuestions).unwrap();
            fake.run(&operation, &CancelToken::new(), &mut sink, &NoQuestions).unwrap();
            assert_eq!(sink.len(), 2);
            assert_eq!(sink[0].items_done, 1);
        }
    }
}
