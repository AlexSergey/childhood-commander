//! The engine's threads that read a zone now: an act on a disk waits until none of them is left there.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use commander_core::{CancelToken, ZoneKey};

/// How long a wait goes before it looks at its cancel again.
const SLICE: Duration = Duration::from_millis(50);

/// The engine's threads that read a zone now. Its lock is held for a moment and never with another taken under it.
#[derive(Debug, Default)]
pub(crate) struct Readers {
    shared: Arc<Shared>,
}

/// How many threads read each zone, and a signal each time one leaves.
#[derive(Debug, Default)]
struct Shared {
    zones: Mutex<BTreeMap<ZoneKey, usize>>,
    left: Condvar,
}

impl Readers {
    /// Counts the calling thread as a reader of `zone` until the `Reading` is dropped.
    pub(crate) fn enter(&self, zone: &ZoneKey) -> Reading {
        *locked(&self.shared.zones).entry(zone.clone()).or_default() += 1;
        Reading { shared: Arc::clone(&self.shared), zone: zone.clone() }
    }

    /// Waits until nobody reads `zones`, at most `limit`, and not past `cancel`, which is looked at every `SLICE`;
    /// whether nobody does.
    pub(crate) fn wait(&self, zones: &[ZoneKey], limit: Duration, cancel: &CancelToken) -> bool {
        // A limit past what the clock can hold waits not at all: no wait is ever without an end.
        let deadline = Instant::now().checked_add(limit).unwrap_or_else(Instant::now);
        let is_read = |counts: &BTreeMap<ZoneKey, usize>| zones.iter().any(|zone| counts.contains_key(zone));
        let mut counts = locked(&self.shared.zones);
        while is_read(&counts) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || cancel.is_cancelled() {
                return false;
            }
            counts = self.shared.left.wait_timeout(counts, left.min(SLICE)).unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }
}

/// One thread's reading of a zone; dropping it, also by a panic, leaves.
#[derive(Debug)]
pub(crate) struct Reading {
    shared: Arc<Shared>,
    zone: ZoneKey,
}

impl Drop for Reading {
    fn drop(&mut self) {
        let mut counts = locked(&self.shared.zones);
        if let Some(count) = counts.get_mut(&self.zone) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                counts.remove(&self.zone);
            }
        }
        drop(counts);
        self.shared.left.notify_all();
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A count stays valid whatever thread panicked holding it.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    use commander_core::{CancelToken, ZoneKey};

    use super::Readers;

    /// The guard of a wait that must end by itself: never a timing assumption.
    const GUARD: Duration = Duration::from_secs(10);

    fn stick() -> ZoneKey {
        ZoneKey::new("/Volumes/STICK")
    }

    fn card() -> ZoneKey {
        ZoneKey::new("/Volumes/CARD")
    }

    mod negative {
        use super::*;

        #[test]
        fn a_reader_that_stays_ends_the_wait_at_its_limit() {
            let readers = Readers::default();
            let _reading = readers.enter(&stick());

            assert!(!readers.wait(&[stick()], Duration::ZERO, &CancelToken::new()));
        }

        #[test]
        fn a_cancelled_act_ends_the_wait_for_a_reader_that_stays() {
            let readers = Arc::new(Readers::default());
            let _reading = readers.enter(&stick());
            let cancel = CancelToken::new();
            let (told, ended) = std::sync::mpsc::channel();
            let waiter = Arc::clone(&readers);
            let waits = cancel.clone();
            thread::spawn(move || told.send(waiter.wait(&[stick()], Duration::MAX, &waits)));
            cancel.cancel();

            assert_eq!(ended.recv_timeout(GUARD), Ok(false));
        }

        #[test]
        fn a_limit_past_the_clock_never_waits_without_an_end() {
            let readers = Arc::new(Readers::default());
            let _reading = readers.enter(&stick());
            let (told, ended) = std::sync::mpsc::channel();
            let waiter = Arc::clone(&readers);
            thread::spawn(move || told.send(waiter.wait(&[stick()], Duration::MAX, &CancelToken::new())));

            assert_eq!(ended.recv_timeout(GUARD), Ok(false));
        }

        #[test]
        fn a_reading_that_panics_leaves() {
            let readers = Arc::new(Readers::default());
            let inside = Arc::clone(&readers);

            let panicked = catch_unwind(AssertUnwindSafe(|| {
                let _reading = inside.enter(&stick());
                std::panic::resume_unwind(Box::new("a source that breaks"));
            }));

            assert!(panicked.is_err());
            assert!(readers.wait(&[stick()], Duration::ZERO, &CancelToken::new()));
        }

        #[test]
        fn a_reader_of_another_zone_is_not_waited_for() {
            let readers = Readers::default();
            let _reading = readers.enter(&card());

            assert!(readers.wait(&[stick()], Duration::ZERO, &CancelToken::new()));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_wait_ends_when_the_last_reader_leaves() {
            let readers = Arc::new(Readers::default());
            let (first, second) = (readers.enter(&stick()), readers.enter(&stick()));
            let waiter = {
                let readers = Arc::clone(&readers);
                thread::spawn(move || readers.wait(&[card(), stick()], GUARD, &CancelToken::new()))
            };

            drop(first);
            assert!(!readers.wait(&[stick()], Duration::ZERO, &CancelToken::new()), "one is still there");
            drop(second);

            assert!(waiter.join().unwrap());
            assert!(readers.wait(&[stick()], Duration::ZERO, &CancelToken::new()));
        }
    }
}
