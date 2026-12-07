//! The port a running operation or a module asks the user through.

use crate::form::Reply;
use crate::question::Question;

/// Asks the user and waits for the answer; implemented by the engine, scripted in tests.
pub trait Questions: Send + Sync {
    /// Shows `question` and waits. The reply is already checked against the question.
    fn ask(&self, question: Question) -> Result<Reply, Unanswered>;
}

/// Why no answer came.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unanswered {
    /// Cancel, Escape, the run cancelled or its zone gone.
    #[error("the question was cancelled")]
    Cancelled,
    /// The app is closing.
    #[error("the app is shutting down")]
    ShutDown,
    /// A module's question that breaks the module contract.
    #[error("the question was refused")]
    Refused,
}
