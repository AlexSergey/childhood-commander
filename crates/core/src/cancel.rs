//! A token that cancels a long piece of work.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Cancels a long piece of work; cheap to clone, every clone sees the cancel.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A token that is not cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Cancels the token and every clone of it.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether the token or any clone of it was cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;

        #[test]
        fn a_fresh_token_is_not_cancelled() {
            assert!(!CancelToken::new().is_cancelled());
        }
    }

    mod positive {
        use super::super::*;

        #[test]
        fn a_cancel_is_seen_by_every_clone() {
            let token = CancelToken::new();
            let clone = token.clone();
            clone.cancel();
            assert!(token.is_cancelled());
            assert!(clone.is_cancelled());
        }
    }
}
