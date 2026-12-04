//! The engine's threads: started by name, counted while they run, joined at shutdown.

use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// The threads the engine started; `wait` lets shutdown join them within a deadline.
#[derive(Debug, Default)]
pub(crate) struct Workers {
    count: Arc<Count>,
    handles: Mutex<Vec<JoinHandle<()>>>,
}

/// How many threads run, whether new ones may start, and a signal each time one stops.
#[derive(Debug, Default)]
struct Count {
    running: Mutex<Tally>,
    stopped: Condvar,
}

#[derive(Debug, Default)]
struct Tally {
    running: usize,
    closed: bool,
}

/// Counts its thread as running until it is dropped, whether the work returns or panics.
struct Running(Arc<Count>);

impl Drop for Running {
    fn drop(&mut self) {
        let mut tally = locked(&self.0.running);
        tally.running = tally.running.saturating_sub(1);
        drop(tally);
        self.0.stopped.notify_all();
    }
}

impl Workers {
    /// Starts `work` on a thread named `name`; refused once the workers are closed.
    pub(crate) fn spawn(&self, name: &str, work: impl FnOnce() + Send + 'static) -> io::Result<()> {
        let mut tally = locked(&self.count.running);
        if tally.closed {
            return Err(io::Error::other("the engine is shut down"));
        }
        tally.running += 1;
        drop(tally);
        let count = Arc::clone(&self.count);
        let spawned = thread::Builder::new().name(name.to_owned()).spawn(move || {
            let _running = Running(count);
            work();
        });
        match spawned {
            Ok(handle) => {
                let mut handles = locked(&self.handles);
                let (finished, live): (Vec<_>, Vec<_>) = handles.drain(..).partition(JoinHandle::is_finished);
                *handles = live;
                handles.push(handle);
                drop(handles);
                for handle in finished {
                    // A finished thread joins at once; a panic in it was already counted as its end.
                    let _ = handle.join();
                }
                Ok(())
            }
            Err(error) => {
                drop(Running(Arc::clone(&self.count)));
                Err(error)
            }
        }
    }

    /// How many threads are running.
    #[cfg(test)]
    pub(crate) fn running(&self) -> usize {
        locked(&self.count.running).running
    }

    /// No thread starts from now on.
    pub(crate) fn close(&self) {
        locked(&self.count.running).closed = true;
    }

    /// Waits until no thread runs, at most `limit`, then joins them; `false` when some still run and are left.
    pub(crate) fn wait(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        let mut tally = locked(&self.count.running);
        while tally.running > 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            tally = self.count.stopped.wait_timeout(tally, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        drop(tally);
        let handles = std::mem::take(&mut *locked(&self.handles));
        for handle in handles {
            let _ = handle.join();
        }
        true
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A counter and a list of handles stay valid whatever thread panicked holding them.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
