//! The worker that reads the zones: whoever knows that they may have changed only wakes it.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use crate::workers::{Running, Workers};

/// The name of the worker's thread.
const THREAD_NAME: &str = "commander-zones";

/// Asks for a look at the zones. Cheap to clone; holds nothing of the engine, so an adapter may keep it for good.
#[derive(Clone)]
pub(crate) struct ZoneWakes(Arc<Wakes>);

/// The look asked for, and a signal when there is one or none will come any more.
struct Wakes {
    /// Counts a look from its wake to its end.
    workers: Workers,
    asked: Mutex<Asked>,
    woken: Condvar,
}

#[derive(Default)]
struct Asked {
    /// The look that did not begin yet.
    look: Option<Running>,
    closed: bool,
}

impl ZoneWakes {
    pub(crate) fn new(workers: &Workers) -> Self {
        Self(Arc::new(Wakes { workers: workers.clone(), asked: Mutex::default(), woken: Condvar::new() }))
    }

    /// A look begins after this call, one for all the calls before it begins. Returns at once; nothing after `close`.
    pub(crate) fn wake(&self) {
        let mut asked = self.asked();
        if asked.closed || asked.look.is_some() {
            return;
        }
        asked.look = self.0.workers.hold();
        drop(asked);
        self.0.woken.notify_one();
    }

    /// No look begins from now on, and the worker ends; a look that was only asked for is dropped.
    pub(crate) fn close(&self) {
        let mut asked = self.asked();
        asked.closed = true;
        asked.look = None;
        self.0.woken.notify_one();
    }

    /// Waits for a look to be asked for and takes it, so a wake from now on is one more look; `None` once closed.
    fn next(&self) -> Option<Running> {
        let asked = self.asked();
        let mut asked = self
            .0
            .woken
            .wait_while(asked, |asked| asked.look.is_none() && !asked.closed)
            .unwrap_or_else(PoisonError::into_inner);
        asked.look.take()
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        // What is asked for stays valid whatever thread panicked holding it.
        self.0.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Starts `commander-zones`: waits for a wake, calls `look`, again. A look that panics ends alone. The thread is not one
/// of `Workers::spawn`, which `Workers::wait` would wait for: only its looks are counted.
pub(crate) fn start(wakes: ZoneWakes, look: impl Fn() + Send + 'static) -> io::Result<JoinHandle<()>> {
    thread::Builder::new().name(THREAD_NAME.to_owned()).spawn(move || {
        while let Some(running) = wakes.next() {
            // An adapter that panics loses this look alone: the next wake reads the zones again.
            let _ = catch_unwind(AssertUnwindSafe(&look));
            drop(running);
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use commander_core::CancelToken;
    use commander_testing::Gate;

    use super::*;

    const GUARD: Duration = Duration::from_secs(10);

    /// A worker whose looks are counted, then do what the test says with their number, from 1.
    struct Worker {
        workers: Workers,
        wakes: ZoneWakes,
        looks: Arc<AtomicUsize>,
    }

    impl Worker {
        fn new() -> Self {
            let workers = Workers::default();
            Self { wakes: ZoneWakes::new(&workers), workers, looks: Arc::default() }
        }

        fn start(&self, look: impl Fn(usize) + Send + 'static) -> JoinHandle<()> {
            let looks = Arc::clone(&self.looks);
            start(self.wakes.clone(), move || look(looks.fetch_add(1, Ordering::SeqCst) + 1)).unwrap()
        }

        fn looks(&self) -> usize {
            self.looks.load(Ordering::SeqCst)
        }
    }

    /// Closes the worker and waits for its thread.
    fn end(worker: &Worker, thread: JoinHandle<()>) {
        worker.wakes.close();
        thread.join().unwrap();
    }

    mod negative {
        use super::*;

        #[test]
        fn a_wake_after_close_starts_no_look() {
            let worker = Worker::new();
            worker.wakes.wake();
            assert_eq!(worker.workers.running(), 1);

            worker.wakes.close();
            assert_eq!(worker.workers.running(), 0, "the look that did not begin is dropped");
            worker.wakes.wake();
            assert_eq!(worker.workers.running(), 0);

            worker.start(|_| ()).join().unwrap();
            assert_eq!(worker.looks(), 0);
        }

        #[test]
        fn close_ends_a_worker_that_waits() {
            let worker = Worker::new();
            let thread = worker.start(|_| ());
            worker.wakes.wake();
            assert!(worker.workers.wait(GUARD));

            worker.wakes.close();

            thread.join().unwrap();
            assert_eq!(worker.looks(), 1);
        }

        #[test]
        fn a_wake_once_the_workers_are_closed_holds_nothing() {
            let worker = Worker::new();
            worker.workers.close();

            worker.wakes.wake();

            assert_eq!(worker.workers.running(), 0);
        }

        #[test]
        fn a_look_that_panics_is_not_the_last() {
            let worker = Worker::new();
            let thread = worker.start(|look| {
                if look == 1 {
                    std::panic::resume_unwind(Box::new("a look that breaks"));
                }
            });
            worker.wakes.wake();
            assert!(worker.workers.wait(GUARD), "the look that panicked is not counted any more");

            worker.wakes.wake();

            assert!(worker.workers.wait(GUARD));
            assert_eq!(worker.looks(), 2);
            end(&worker, thread);
        }
    }

    mod positive {
        use super::*;

        /// Starts `worker` with its first look held by the returned gate, and waits until it is in that look.
        fn started_in_a_look(worker: &Worker) -> (JoinHandle<()>, Arc<Gate>) {
            let gate = Arc::new(Gate::new());
            let held = Arc::clone(&gate);
            let thread = worker.start(move |_| {
                held.wait_or_cancel(&CancelToken::new());
            });
            worker.wakes.wake();
            assert!(gate.wait_until_reached());
            (thread, gate)
        }

        #[test]
        fn many_wakes_before_a_look_are_one_look() {
            let worker = Worker::new();
            for _ in 0..3 {
                worker.wakes.wake();
            }
            assert_eq!(worker.workers.running(), 1);

            let thread = worker.start(|_| ());

            assert!(worker.workers.wait(GUARD));
            assert_eq!(worker.looks(), 1);
            end(&worker, thread);
        }

        #[test]
        fn a_wake_during_a_look_is_one_more() {
            let worker = Worker::new();
            let (thread, gate) = started_in_a_look(&worker);

            for _ in 0..3 {
                worker.wakes.wake();
            }
            gate.open();

            assert!(worker.workers.wait(GUARD));
            assert_eq!(worker.looks(), 2);
            end(&worker, thread);
        }

        #[test]
        fn wait_waits_for_a_look_asked_for() {
            let worker = Worker::new();
            worker.wakes.wake();
            assert!(!worker.workers.wait(Duration::ZERO), "asked for");
            let (thread, gate) = started_in_a_look(&worker);
            assert!(!worker.workers.wait(Duration::ZERO), "under way");

            gate.open();

            assert!(worker.workers.wait(GUARD), "and not for the thread that sleeps");
            end(&worker, thread);
        }
    }
}
