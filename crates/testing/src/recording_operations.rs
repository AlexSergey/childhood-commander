//! An operations port that records what it is asked and answers by script.

use std::fmt;
use std::sync::{Arc, Mutex};

use commander_core::{
    CancelToken, Operation, OperationError, OperationProgress, OperationReport, Operations, ProgressSink, Question,
    Questions, Reply, ZoneOperations, ZonePlaces,
};

use crate::gate::Gate;
use crate::lock::locked;

/// Records every operation; answers by script. Implements `Operations` and `ZoneOperations`.
pub struct RecordingOperations {
    recorded: Mutex<Vec<Operation>>,
    places: Mutex<Vec<ZonePlaces>>,
    result: Result<OperationReport, OperationError>,
    /// The report of a cancelled run; none: the items of the last progress step alone.
    cancelled: Option<OperationReport>,
    steps: Vec<OperationProgress>,
    questions: Vec<Question>,
    replies: Mutex<Vec<Reply>>,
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
            places: Mutex::new(Vec::new()),
            result: Ok(OperationReport::default()),
            cancelled: None,
            steps: Vec::new(),
            questions: Vec::new(),
            replies: Mutex::new(Vec::new()),
            gate: None,
        }
    }

    /// Answers every run with `result`.
    #[must_use]
    pub fn answering(mut self, result: Result<OperationReport, OperationError>) -> Self {
        self.result = result;
        self
    }

    /// A cancelled run ends with `report`, not with the items of the last progress step.
    #[must_use]
    pub fn cancelled_with(mut self, report: OperationReport) -> Self {
        self.cancelled = Some(report);
        self
    }

    /// Sends `steps` to the progress sink, in order, before answering.
    #[must_use]
    pub fn with_progress(mut self, steps: Vec<OperationProgress>) -> Self {
        self.steps = steps;
        self
    }

    /// Asks `questions` in order through the port after the progress steps and before the gate; the first
    /// `Unanswered` ends the run `Cancelled` with the report of the last step.
    #[must_use]
    pub fn asking(mut self, questions: Vec<Question>) -> Self {
        self.questions = questions;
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

    /// The zones of every run it got as `ZoneOperations`, in order.
    pub fn places(&self) -> Vec<ZonePlaces> {
        locked(&self.places).clone()
    }

    /// The replies the asked questions got, in order.
    pub fn replies(&self) -> Vec<Reply> {
        locked(&self.replies).clone()
    }

    /// `Cancelled` with the report so far: `cancelled_with`'s, else the items of the last progress step.
    fn cancelled(&self) -> OperationError {
        let items_done = self.steps.last().map_or(0, |step| step.items_done);
        let so_far = || OperationReport { items_done, ..OperationReport::default() };
        OperationError::Cancelled { report: Box::new(self.cancelled.clone().unwrap_or_else(so_far)) }
    }

    fn answer(
        &self,
        operation: &Operation,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        locked(&self.recorded).push(operation.clone());
        for step in &self.steps {
            progress.progress(step.clone());
        }
        for question in &self.questions {
            let reply = questions.ask(question.clone()).map_err(|_| self.cancelled())?;
            locked(&self.replies).push(reply);
        }
        if let Some(gate) = &self.gate
            && !gate.wait_or_cancel(cancel)
        {
            return Err(self.cancelled());
        }
        self.result.clone()
    }
}

impl Operations for RecordingOperations {
    fn run(
        &self,
        operation: &Operation,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        self.answer(operation, cancel, progress, questions)
    }
}

impl ZoneOperations for RecordingOperations {
    fn run(
        &self,
        operation: &Operation,
        places: &ZonePlaces,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        locked(&self.places).push(places.clone());
        self.answer(operation, cancel, progress, questions)
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{
        ByteSize, ConflictPair, DeleteMode, EntryKind, ItemFacts, Location, Operation, OperationProgress, Phase,
        Prefix, Question, ZoneId, conflict_question, delete_question,
    };

    use crate::ScriptedQuestions;

    fn make_folder() -> Operation {
        Operation::MakeFolder { parent: Location { zone: ZoneId::new(1), path: "/p".into() }, name: "x".to_owned() }
    }

    fn step(items_done: u64) -> OperationProgress {
        OperationProgress {
            phase: Phase::Acting,
            items_done,
            items_total: Some(3),
            bytes_done: ByteSize::new(0),
            bytes_total: None,
            current: None,
            seconds_left: None,
            written_to: None,
        }
    }

    /// A script that answers nothing.
    fn unanswering() -> ScriptedQuestions {
        ScriptedQuestions::new(Vec::new())
    }

    fn trash(count: u64) -> Question {
        delete_question(DeleteMode::Trash, count, None, vec!["a".to_owned()])
    }

    /// Two folders named `a`: `KeepBoth`, `RenameExisting` and `Skip` are offered.
    fn conflict() -> Question {
        let folder = ItemFacts { name: "a".to_owned(), kind: EntryKind::Folder, size: None, modified: None };
        conflict_question(
            &ConflictPair { existing: folder.clone(), incoming: folder, prefix: Prefix::NotChecked },
            false,
        )
    }

    mod negative {
        use commander_core::{CancelToken, OperationError, OperationReport, Operations};

        use super::{make_folder, step, trash, unanswering};
        use crate::RecordingOperations;

        #[test]
        fn an_unanswered_question_ends_the_run_cancelled() {
            let operations = RecordingOperations::new().with_progress(vec![step(2)]).asking(vec![trash(1)]);

            let result = operations.run(&make_folder(), &CancelToken::new(), &mut Vec::new(), &unanswering());

            let expected = OperationReport { items_done: 2, ..OperationReport::default() };
            assert_eq!(result, Err(OperationError::Cancelled { report: Box::new(expected) }));
            assert_eq!(operations.replies(), []);
        }

        #[test]
        fn a_held_operation_ends_cancelled_when_cancelled() {
            let (operations, _gate) = RecordingOperations::new().with_progress(vec![step(2)]).held();
            let cancel = CancelToken::new();
            cancel.cancel();

            let result = operations.run(&make_folder(), &cancel, &mut Vec::new(), &unanswering());

            let expected = OperationReport { items_done: 2, ..OperationReport::default() };
            assert_eq!(result, Err(OperationError::Cancelled { report: Box::new(expected) }));
        }

        #[test]
        fn a_scripted_failure_is_answered_every_time() {
            let operations = RecordingOperations::new().answering(Err(OperationError::Unavailable));

            for _ in 0..2 {
                let result = operations.run(&make_folder(), &CancelToken::new(), &mut Vec::new(), &unanswering());
                assert_eq!(result, Err(OperationError::Unavailable));
            }
            assert_eq!(operations.recorded().len(), 2);
        }
    }

    mod positive {
        use commander_core::{
            AnswerKey, CancelToken, OperationReport, Operations, ZoneId, ZoneKey, ZoneKind, ZonePlace, ZonePlaces,
        };

        use super::{conflict, make_folder, step, trash, unanswering};
        use crate::{RecordingOperations, ScriptedQuestions, ScriptedReply};

        #[test]
        fn asking_records_each_reply_in_order() {
            let operations = RecordingOperations::new().asking(vec![conflict(), trash(1)]);
            let script = ScriptedQuestions::new(vec![
                ScriptedReply::key(AnswerKey::KeepBoth),
                ScriptedReply::key(AnswerKey::Confirm),
            ]);

            let result = operations.run(&make_folder(), &CancelToken::new(), &mut Vec::new(), &script);

            assert_eq!(result, Ok(OperationReport::default()));
            assert_eq!(script.questions(), [conflict(), trash(1)]);
            let answers: Vec<_> = operations.replies().iter().map(|reply| reply.answer).collect();
            assert_eq!(answers, [AnswerKey::KeepBoth, AnswerKey::Confirm]);
        }

        #[test]
        fn records_operations_and_sends_scripted_progress() {
            let report = OperationReport { items_done: 3, ..OperationReport::default() };
            let operations =
                RecordingOperations::new().answering(Ok(report.clone())).with_progress(vec![step(1), step(2)]);
            let mut progress = Vec::new();

            let result = operations.run(&make_folder(), &CancelToken::new(), &mut progress, &unanswering());

            assert_eq!(result, Ok(report));
            assert_eq!(progress, [step(1), step(2)]);
            assert_eq!(operations.recorded(), [make_folder()]);
        }

        #[test]
        fn a_run_on_zones_is_recorded_with_its_places() {
            let place = ZonePlace { key: ZoneKey::new("phone:1"), kind: ZoneKind::Phone, name: "My phone".to_owned() };
            let places = ZonePlaces::new([(ZoneId::new(1), place)].into());
            let operations = RecordingOperations::new();

            let on_zones: &dyn commander_core::ZoneOperations = &operations;
            let result = on_zones.run(&make_folder(), &places, &CancelToken::new(), &mut Vec::new(), &unanswering());

            assert_eq!(result, Ok(OperationReport::default()));
            assert_eq!(operations.recorded(), [make_folder()]);
            assert_eq!(operations.places(), [places]);
        }

        #[test]
        fn a_held_operation_answers_when_the_gate_opens() {
            let (operations, gate) = RecordingOperations::new().held();
            gate.open();

            let result = operations.run(&make_folder(), &CancelToken::new(), &mut Vec::new(), &unanswering());

            assert_eq!(result, Ok(OperationReport::default()));
        }
    }
}
