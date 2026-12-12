//! A gate a fake waits on, so a test decides when a slow thing proceeds.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use commander_core::CancelToken;

use crate::lock::locked;

/// How often a waiting fake looks at its cancel token.
const CANCEL_CHECK: Duration = Duration::from_millis(10);

/// How long `wait_until_reached` waits before it gives up: a guard, never a timing assumption.
const REACHED_GUARD: Duration = Duration::from_secs(10);

/// Closed when made; `open` lets every waiter through, for good.
#[derive(Debug, Default)]
pub struct Gate {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    open: bool,
    reached: bool,
}

impl Gate {
    /// A closed gate.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the gate and wakes every waiter.
    pub fn open(&self) {
        locked(&self.state).open = true;
        self.changed.notify_all();
    }

    /// Waits until the gate opens (`true`) or `cancel` is cancelled (`false`); an open gate answers `true` at once.
    pub fn wait_or_cancel(&self, cancel: &CancelToken) -> bool {
        let mut state = locked(&self.state);
        state.reached = true;
        self.changed.notify_all();
        while !state.open {
            if cancel.is_cancelled() {
                return false;
            }
            state = self.changed.wait_timeout(state, CANCEL_CHECK).unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }

    /// Waits until a fake has come to the gate, so all it did before is done; `false` when none came within the guard.
    pub fn wait_until_reached(&self) -> bool {
        let state = locked(&self.state);
        let waited = self.changed.wait_timeout_while(state, REACHED_GUARD, |state| !state.reached);
        waited.unwrap_or_else(PoisonError::into_inner).0.reached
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
        fn a_gate_is_reached_once_a_waiter_came() {
            let gate = Arc::new(Gate::new());
            let handle = start_waiter(&gate, &CancelToken::new());

            assert!(gate.wait_until_reached());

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
