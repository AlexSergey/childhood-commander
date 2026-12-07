//! Adapters the shell supplies itself.

use commander_core::{CancelToken, Operation, OperationError, OperationReport, Operations, ProgressSink, Questions};

/// The operations port until the file operations exist: every operation is answered `Unavailable`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct NoOperations;

impl Operations for NoOperations {
    fn run(
        &self,
        _operation: &Operation,
        _cancel: &CancelToken,
        _progress: &mut dyn ProgressSink,
        _questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        Err(OperationError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use commander_core::{CancelToken, DeleteMode, Operation, OperationError, OperationProgress, Operations};
        use commander_testing::ScriptedQuestions;

        use crate::adapters::NoOperations;

        #[test]
        fn no_operations_answers_unavailable() {
            let operation = Operation::Delete { items: Vec::new(), mode: DeleteMode::Trash };
            let mut progress: Vec<OperationProgress> = Vec::new();

            let questions = ScriptedQuestions::new(Vec::new());

            let result = NoOperations.run(&operation, &CancelToken::new(), &mut progress, &questions);

            assert_eq!(result, Err(OperationError::Unavailable));
            assert_eq!(progress.len(), 0);
            assert_eq!(questions.questions(), []);
        }
    }
}
