//! Adapters the shell supplies itself.

use commander_core::{CancelToken, Operation, OperationError, OperationReport, Operations, ProgressSink};

/// The operations port until the file operations exist: every operation is answered `Unavailable`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct NoOperations;

impl Operations for NoOperations {
    fn run(
        &self,
        _operation: &Operation,
        _cancel: &CancelToken,
        _progress: &mut dyn ProgressSink,
    ) -> Result<OperationReport, OperationError> {
        Err(OperationError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use commander_core::{CancelToken, DeleteMode, Operation, OperationError, OperationProgress, Operations};

        use crate::adapters::NoOperations;

        #[test]
        fn no_operations_answers_unavailable() {
            let operation = Operation::Delete { items: Vec::new(), mode: DeleteMode::Trash };
            let mut progress: Vec<OperationProgress> = Vec::new();

            let result = NoOperations.run(&operation, &CancelToken::new(), &mut progress);

            assert_eq!(result, Err(OperationError::Unavailable));
            assert_eq!(progress.len(), 0);
        }
    }
}
