//! An operations port that records what it is asked and answers by script.

use std::fmt;
use std::sync::{Arc, Mutex};

use commander_core::{
    CancelToken, Operation, OperationError, OperationProgress, OperationReport, Operations, ProgressSink,
};

use crate::gate::Gate;
use crate::lock::locked;

/// Records every operation; answers by script. Implements `Operations`.
pub struct RecordingOperations {
    recorded: Mutex<Vec<Operation>>,
    result: Result<OperationReport, OperationError>,
    steps: Vec<OperationProgress>,
    gate: Option<Arc<Gate>>,
}

impl fmt::Debug for RecordingOperations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordingOperations").finish_non_exhaustive()
    }
}

impl Default for RecordingOperations {
    fn default() -> Self {
        Self::new()
    }
}

impl RecordingOperations {
    /// Answers `Ok` with an empty report.
    pub fn new() -> Self {
        Self {
            recorded: Mutex::new(Vec::new()),
            result: Ok(OperationReport { items_done: 0, failures: Vec::new(), dry_run: false }),
            steps: Vec::new(),
            gate: None,
        }
    }

    /// Answers every run with `result`.
    #[must_use]
    pub fn answering(mut self, result: Result<OperationReport, OperationError>) -> Self {
        self.result = result;
        self
    }

    /// Sends `steps` to the progress sink, in order, before answering.
    #[must_use]
    pub fn with_progress(mut self, steps: Vec<OperationProgress>) -> Self {
        self.steps = steps;
        self
    }

    /// Waits on the gate (or a cancel) before answering; a cancel answers `Cancelled` with the items of the last
    /// progress step as the report so far.
    pub fn held(mut self) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.gate = Some(Arc::clone(&gate));
        (self, gate)
    }

    /// Every operation run so far, in order.
    pub fn recorded(&self) -> Vec<Operation> {
        locked(&self.recorded).clone()
    }
}

impl Operations for RecordingOperations {
    fn run(
        &self,
        operation: &Operation,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
    ) -> Result<OperationReport, OperationError> {
        locked(&self.recorded).push(operation.clone());
        for step in &self.steps {
            progress.progress(*step);
        }
        if let Some(gate) = &self.gate
            && !gate.wait_or_cancel(cancel)
        {
            let items_done = self.steps.last().map_or(0, |step| step.items_done);
            return Err(OperationError::Cancelled {
                report: OperationReport { items_done, failures: Vec::new(), dry_run: false },
            });
        }
        self.result.clone()
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{ByteSize, Location, Operation, OperationProgress, ZoneId};

    fn make_folder() -> Operation {
        Operation::MakeFolder { parent: Location { zone: ZoneId::new(1), path: "/p".into() }, name: "x".to_owned() }
    }

    fn step(items_done: u64) -> OperationProgress {
        OperationProgress { items_done, items_total: Some(3), bytes_done: ByteSize::new(0), bytes_total: None }
    }

    mod negative {
        use commander_core::{CancelToken, OperationError, OperationReport, Operations};

        use super::{make_folder, step};
        use crate::RecordingOperations;

        #[test]
        fn a_held_operation_ends_cancelled_when_cancelled() {
            let (operations, _gate) = RecordingOperations::new().with_progress(vec![step(2)]).held();
            let cancel = CancelToken::new();
            cancel.cancel();

            let result = operations.run(&make_folder(), &cancel, &mut Vec::new());

            let expected = OperationReport { items_done: 2, failures: Vec::new(), dry_run: false };
            assert_eq!(result, Err(OperationError::Cancelled { report: expected }));
        }

        #[test]
        fn a_scripted_failure_is_answered_every_time() {
            let operations = RecordingOperations::new().answering(Err(OperationError::Unavailable));

            for _ in 0..2 {
                let result = operations.run(&make_folder(), &CancelToken::new(), &mut Vec::new());
                assert_eq!(result, Err(OperationError::Unavailable));
            }
            assert_eq!(operations.recorded().len(), 2);
        }
    }

    mod positive {
        use commander_core::{CancelToken, OperationReport, Operations};

        use super::{make_folder, step};
        use crate::RecordingOperations;

        #[test]
        fn records_operations_and_sends_scripted_progress() {
            let report = OperationReport { items_done: 3, failures: Vec::new(), dry_run: false };
            let operations =
                RecordingOperations::new().answering(Ok(report.clone())).with_progress(vec![step(1), step(2)]);
            let mut progress = Vec::new();

            let result = operations.run(&make_folder(), &CancelToken::new(), &mut progress);

            assert_eq!(result, Ok(report));
            assert_eq!(progress, [step(1), step(2)]);
            assert_eq!(operations.recorded(), [make_folder()]);
        }

        #[test]
        fn a_held_operation_answers_when_the_gate_opens() {
            let (operations, gate) = RecordingOperations::new().held();
            gate.open();

            let result = operations.run(&make_folder(), &CancelToken::new(), &mut Vec::new());

            assert_eq!(result, Ok(OperationReport { items_done: 0, failures: Vec::new(), dry_run: false }));
        }
    }
}
