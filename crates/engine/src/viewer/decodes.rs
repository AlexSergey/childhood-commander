//! How many pictures macOS decodes and makes at once, over every viewer: nothing stops the wait for one, so those of
//! files that were left must not add up.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use commander_core::CancelToken;

use super::session::HUNG_VIEWERS;

/// The most pictures decoded at the same time: the one shown, and one that was left while its decoder ran. A picture is
/// read before its turn, so a disk that hangs holds none of them.
const DECODES: usize = 2;

/// The most thumbnails of files waited for at the same time. With the decoders they hold fewer threads than
/// `HUNG_VIEWERS`, so a cursor that walks over files whose thumbnails are slow is never told that disks do not answer.
const THUMBNAILS: usize = 1;

const _: () = assert!(DECODES + THUMBNAILS < HUNG_VIEWERS);

/// The permits of every viewer. A clone gives the same ones.
#[derive(Clone, Debug)]
pub(super) struct Turns {
    pub(super) decodes: Permits,
    pub(super) thumbnails: Permits,
}

impl Default for Turns {
    fn default() -> Self {
        Self { decodes: Permits::of(DECODES), thumbnails: Permits::of(THUMBNAILS) }
    }
}

impl Turns {
    /// Has everyone who waits for a permit look at its token again: called after a cancel.
    pub(super) fn wake(&self) {
        self.decodes.wake();
        self.thumbnails.wake();
    }
}

/// Permits for one kind of work. A clone gives the same ones. Its lock is held for a moment, never with another taken
/// under it, so it may be taken under the state's.
#[derive(Clone, Debug)]
pub(super) struct Permits(Arc<Slots>);

#[derive(Debug)]
struct Slots {
    /// How many there are.
    most: usize,
    taken: Mutex<usize>,
    changed: Condvar,
    /// How many times one who asked had to wait.
    #[cfg(test)]
    waits: std::sync::atomic::AtomicUsize,
}

/// One of the permits; it comes back when it is dropped, by a panic too.
#[derive(Debug)]
pub(super) struct Permit(Permits);

impl Permits {
    fn of(most: usize) -> Self {
        Self(Arc::new(Slots {
            most,
            taken: Mutex::default(),
            changed: Condvar::new(),
            #[cfg(test)]
            waits: std::sync::atomic::AtomicUsize::default(),
        }))
    }

    /// Whether one who asked waited, or waits.
    #[cfg(test)]
    pub(super) fn has_kept_waiting(&self) -> bool {
        // Counted under the lock, which a wait gives back: who is counted once it is free waits by then.
        let _taken = self.taken();
        self.0.waits.load(std::sync::atomic::Ordering::Relaxed) > 0
    }

    /// A permit once one is free; `None` at once when `cancel` is cancelled, which `wake` has to tell. Nothing else is
    /// held while it waits: no lock and no reader of a zone.
    pub(super) fn permit(&self, cancel: &CancelToken) -> Option<Permit> {
        let waited = self.0.changed.wait_while(self.taken(), |taken| {
            let waits = must_wait(*taken, self.0.most, cancel);
            #[cfg(test)]
            self.0.waits.fetch_add(usize::from(waits), std::sync::atomic::Ordering::Relaxed);
            waits
        });
        let mut taken = waited.unwrap_or_else(PoisonError::into_inner);
        if cancel.is_cancelled() {
            return None;
        }
        *taken += 1;
        Some(Permit(self.clone()))
    }

    /// Has everyone who waits look at its token again: called after a cancel.
    fn wake(&self) {
        // Under the lock: who has just looked at its token waits by now, and is woken.
        let taken = self.taken();
        self.0.changed.notify_all();
        drop(taken);
    }

    fn taken(&self) -> MutexGuard<'_, usize> {
        self.0.taken.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether who asks with `cancel` waits while `taken` of the `most` permits are out: a wake alone gives none.
fn must_wait(taken: usize, most: usize, cancel: &CancelToken) -> bool {
    !cancel.is_cancelled() && taken >= most
}

impl Drop for Permit {
    fn drop(&mut self) {
        *self.0.taken() -= 1;
        self.0.0.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;

    fn all_taken() -> (Permits, Vec<Permit>) {
        let decodes = Permits::of(DECODES);
        let permits = (0..DECODES).map(|_| decodes.permit(&CancelToken::new()).unwrap()).collect();
        (decodes, permits)
    }

    mod negative {
        use super::*;

        #[test]
        fn a_cancelled_token_gets_no_permit_also_when_one_is_free() {
            let decodes = Permits::of(DECODES);
            let cancel = CancelToken::new();
            cancel.cancel();

            assert!(decodes.permit(&cancel).is_none());

            assert_eq!(*decodes.taken(), 0);
        }

        #[test]
        fn a_wait_ends_with_its_token_and_takes_nothing() {
            let (decodes, permits) = all_taken();
            let cancel = CancelToken::new();
            std::thread::scope(|scope| {
                let waits = scope.spawn(|| decodes.permit(&cancel).is_none());

                cancel.cancel();
                decodes.wake();

                assert!(waits.join().unwrap());
            });
            assert_eq!(*decodes.taken(), DECODES);
            drop(permits);
        }

        #[test]
        fn a_wait_goes_on_while_all_are_taken_and_its_token_lives() {
            let cancel = CancelToken::new();
            assert!(must_wait(DECODES, DECODES, &cancel));

            cancel.cancel();

            assert!(!must_wait(DECODES, DECODES, &cancel));
            assert!(!must_wait(DECODES - 1, DECODES, &CancelToken::new()));
        }

        #[test]
        fn a_panic_gives_the_permit_back() {
            let decodes = Permits::of(DECODES);

            let ended = catch_unwind(AssertUnwindSafe(|| {
                let _permit = decodes.permit(&CancelToken::new());
                std::panic::resume_unwind(Box::new("the decoder breaks"));
            }));

            assert!(ended.is_err());
            assert_eq!(*decodes.taken(), 0);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn who_waits_gets_the_permit_that_comes_back() {
            let (decodes, mut permits) = all_taken();
            std::thread::scope(|scope| {
                let waits = scope.spawn(|| decodes.permit(&CancelToken::new()).is_some());

                permits.pop();

                assert!(waits.join().unwrap());
            });
            assert_eq!(*decodes.taken(), DECODES - 1);
        }
    }
}
