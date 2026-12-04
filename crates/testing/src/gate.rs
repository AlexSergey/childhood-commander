//! A gate a fake waits on, so a test decides when a slow thing proceeds.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use commander_core::CancelToken;

use crate::lock::locked;

/// How often a waiting fake looks at its cancel token.
const CANCEL_CHECK: Duration = Duration::from_millis(10);

/// Closed when made; `open` lets every waiter through, for good.
#[derive(Debug, Default)]
pub struct Gate {
    open: Mutex<bool>,
    changed: Condvar,
}

impl Gate {
    /// A closed gate.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the gate and wakes every waiter.
    pub fn open(&self) {
        *locked(&self.open) = true;
        self.changed.notify_all();
    }

    /// Waits until the gate opens (`true`) or `cancel` is cancelled (`false`); an open gate answers `true` at once.
    pub fn wait_or_cancel(&self, cancel: &CancelToken) -> bool {
        let mut open = locked(&self.open);
        while !*open {
            if cancel.is_cancelled() {
                return false;
            }
            open = self.changed.wait_timeout(open, CANCEL_CHECK).unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::thread;

    use commander_core::CancelToken;

    use super::Gate;

    /// Runs `wait_or_cancel` on a worker; returns once the worker is about to wait, with the worker's handle.
    fn start_waiter(gate: &Arc<Gate>, cancel: &CancelToken) -> thread::JoinHandle<bool> {
        let (about_to_wait, ready) = mpsc::channel();
        let (gate, cancel) = (Arc::clone(gate), cancel.clone());
        let handle = thread::spawn(move || {
            let _ = about_to_wait.send(());
            gate.wait_or_cancel(&cancel)
        });
        let _ = ready.recv();
        handle
    }

    mod negative {
        use super::*;

        #[test]
        fn a_blocked_waiter_returns_false_when_cancelled() {
            let gate = Arc::new(Gate::new());
            let cancel = CancelToken::new();
            let handle = start_waiter(&gate, &cancel);

            cancel.cancel();

            assert!(!handle.join().unwrap());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_blocked_waiter_returns_true_when_the_gate_opens() {
            let gate = Arc::new(Gate::new());
            let handle = start_waiter(&gate, &CancelToken::new());

            gate.open();

            assert!(handle.join().unwrap());
        }

        #[test]
        fn an_open_gate_lets_a_cancelled_waiter_through() {
            let gate = Gate::new();
            let cancel = CancelToken::new();
            cancel.cancel();
            gate.open();

            assert!(gate.wait_or_cancel(&cancel));
        }
    }
}
