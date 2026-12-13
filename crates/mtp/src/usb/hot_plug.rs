//! The bus's thread: it sleeps until the system has news of a plug or an unplug.

use std::pin::Pin;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use futures_core::Stream;

/// What the bus's thread sleeps by. The system rings it as the stream's waker, and so does who wants another look.
#[derive(Debug, Default)]
pub(crate) struct Bell {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    rung: bool,
    stopped: bool,
}

/// Why a sleep is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slept {
    Stopped,
    Rung,
    /// The pause passed.
    Through,
}

impl Bell {
    pub(crate) fn ring(&self) {
        self.lock().rung = true;
        self.changed.notify_all();
    }

    /// Ends the watch.
    pub(crate) fn stop(&self) {
        self.lock().stopped = true;
        self.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sleeps for `pause`, or without a limit; a ring since the last sleep ends it at once.
    fn sleep(&self, pause: Option<Duration>) -> Slept {
        let is_quiet = |state: &mut State| !state.rung && !state.stopped;
        let state = self.lock();
        let mut state = match pause {
            Some(pause) => {
                self.changed.wait_timeout_while(state, pause, is_quiet).unwrap_or_else(PoisonError::into_inner).0
            }
            None => self.changed.wait_while(state, is_quiet).unwrap_or_else(PoisonError::into_inner),
        };
        if state.stopped {
            return Slept::Stopped;
        }
        if std::mem::take(&mut state.rung) { Slept::Rung } else { Slept::Through }
    }
}

impl Wake for Bell {
    fn wake(self: Arc<Self>) {
        self.ring();
    }
}

/// Polls `events` until it ends or `bell` is stopped, asleep while there is nothing. Calls `changed` after each item and
/// after each ring of the bell, with an item or without one: the library says nothing of a device it could not read.
///
/// After the start and after each ring it is called again past each pause of `looks`, one after another; then
/// it sleeps without a limit. So nothing is polled, and what comes a moment late is still seen.
///
/// An item is never looked at: what it says of a device holds the serial number.
pub(crate) fn drain(mut events: impl Stream + Unpin, bell: &Arc<Bell>, looks: &[Duration], changed: &dyn Fn()) {
    let waker = Waker::from(Arc::clone(bell));
    let mut context = Context::from_waker(&waker);
    let mut left = looks;
    loop {
        match Pin::new(&mut events).poll_next(&mut context) {
            Poll::Ready(Some(_)) => {
                changed();
                continue;
            }
            Poll::Ready(None) => return,
            Poll::Pending => {}
        }
        // A ring since the poll is kept: then it does not sleep at all.
        left = match bell.sleep(left.first().copied()) {
            Slept::Stopped => return,
            Slept::Rung => looks,
            Slept::Through => left.get(1..).unwrap_or_default(),
        };
        changed();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::pin::Pin;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Arc, Mutex};
    use std::task::{Context, Poll, Waker};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    use futures_core::Stream;

    use super::{Bell, drain};

    /// A guard against a hang, never a timing assumption.
    const GUARD: Duration = Duration::from_secs(10);
    /// A pause that is over at once, and one that no test sits out.
    const NOW: Duration = Duration::ZERO;
    const NEVER: Duration = Duration::from_secs(100_000);

    /// Gives what is there; when nothing is, says to the test who is to be woken.
    struct Events {
        there: Arc<Mutex<VecDeque<Option<()>>>>,
        looks: Sender<Waker>,
    }

    impl Stream for Events {
        type Item = ();

        fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<()>> {
            if let Some(item) = self.there.lock().unwrap().pop_front() {
                return Poll::Ready(item);
            }
            self.looks.send(context.waker().clone()).unwrap();
            Poll::Pending
        }
    }

    /// `drain` on a thread of its own.
    struct Draining {
        there: Arc<Mutex<VecDeque<Option<()>>>>,
        looks: Receiver<Waker>,
        changes: Receiver<()>,
        bell: Arc<Bell>,
        thread: JoinHandle<()>,
    }

    impl Draining {
        fn start(items: &[Option<()>], row: &'static [Duration]) -> Self {
            let there = Arc::new(Mutex::new(items.iter().copied().collect()));
            let (looks, looked) = mpsc::channel();
            let (change, changes) = mpsc::channel();
            let bell = Arc::new(Bell::default());
            let (events, theirs) = (Events { there: Arc::clone(&there), looks }, Arc::clone(&bell));
            let thread = thread::spawn(move || drain(events, &theirs, row, &|| change.send(()).unwrap()));
            Self { there, looks: looked, changes, bell, thread }
        }

        /// Returns when the thread found nothing for the `count`th time from here and is about to sleep.
        fn after_looks(&self, count: usize) -> Waker {
            for _ in 1..count {
                self.looks.recv_timeout(GUARD).unwrap();
            }
            self.looks.recv_timeout(GUARD).unwrap()
        }

        /// Stops it; how many changes it told in all that were not taken.
        fn told(self) -> usize {
            self.bell.stop();
            self.thread.join().unwrap();
            self.changes.try_iter().count()
        }
    }

    mod negative {
        use super::{Draining, NEVER, NOW};

        #[test]
        fn a_stopped_watch_ends() {
            for row in [&[][..], &[NEVER]] {
                let draining = Draining::start(&[], row);
                draining.after_looks(1);

                assert_eq!(draining.told(), 0);
            }
        }

        #[test]
        fn a_stream_that_ends_ends_the_watch() {
            let draining = Draining::start(&[Some(()), None, Some(())], &[]);

            assert_eq!(draining.told(), 1);
        }

        #[test]
        fn the_looks_after_the_start_come_to_an_end() {
            let draining = Draining::start(&[], &[NOW, NOW, NOW]);

            // One before each pause, and the last one before the sleep without a limit.
            draining.after_looks(4);

            assert_eq!(draining.told(), 3);
        }
    }

    mod positive {
        use super::{Draining, GUARD, NEVER, NOW};

        #[test]
        fn every_event_calls_the_watcher() {
            let draining = Draining::start(&[Some(()), Some(()), Some(())], &[]);
            draining.after_looks(1);

            assert_eq!(draining.told(), 3);
        }

        #[test]
        fn a_wake_without_an_event_calls_the_watcher_too() {
            let draining = Draining::start(&[], &[]);

            draining.after_looks(1).wake();

            assert_eq!(draining.changes.recv_timeout(GUARD), Ok(()));
            draining.after_looks(1);
            assert_eq!(draining.told(), 0);
        }

        #[test]
        fn a_wake_from_another_thread_is_heard() {
            let draining = Draining::start(&[], &[]);
            let waker = draining.after_looks(1);

            draining.there.lock().unwrap().push_back(Some(()));
            waker.wake();
            draining.after_looks(1);

            assert_eq!(draining.told(), 2, "for the wake and for the event");
        }

        #[test]
        fn a_wake_starts_the_looks_anew() {
            let draining = Draining::start(&[], &[NOW, NEVER]);
            let waker = draining.after_looks(2);

            waker.wake();
            draining.after_looks(2);

            assert_eq!(draining.told(), 3, "the first pause; the wake and the first pause again");
        }

        #[test]
        fn whoever_rings_is_given_the_same_looks() {
            let draining = Draining::start(&[], &[NOW]);
            draining.after_looks(2);

            draining.bell.ring();
            draining.after_looks(2);

            assert_eq!(draining.told(), 3);
        }
    }
}
