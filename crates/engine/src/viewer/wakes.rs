//! The waits of a thread of the viewer that anything may end: for the cursor to rest, and for a held thread to come
//! back. Both views wait for the latter in one way.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[cfg(test)]
use commander_core::CancelToken;
#[cfg(test)]
use commander_testing::Gate;

/// How long a file waits at `Opening` for one of the held threads before they are said to be too many. One that was
/// left on a disk that answers is back long before.
pub(crate) const VIEWER_PATIENCE: Duration = Duration::from_secs(1);

/// How long a wait is: the time, or in a test a gate the test opens.
#[derive(Clone, Debug)]
pub(crate) enum Rest {
    For(Duration),
    #[cfg(test)]
    Until(Arc<Gate>),
}

/// Wakes the one thread that waits by it. A clone wakes the same one.
#[derive(Clone, Debug)]
pub(crate) struct Wakes(Arc<Woken>);

#[derive(Debug, Default)]
struct Woken {
    asked: Mutex<Asked>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct Asked {
    /// Whether a wake came that nobody waited for yet.
    woken: bool,
    closed: bool,
    /// Of the wait at a gate, which nothing else ends.
    #[cfg(test)]
    wait: CancelToken,
}

impl Asked {
    fn is_quiet(&self) -> bool {
        !self.woken && !self.closed
    }
}

impl Wakes {
    pub(super) fn new() -> Self {
        Self(Arc::default())
    }

    /// What is waited for may be there: the wait begins again. Returns at once; may be called under the lock of the
    /// state.
    pub(super) fn wake(&self) {
        self.tell(|asked| asked.woken = true);
    }

    /// Ends every wait, at once and for good.
    pub(crate) fn close(&self) {
        self.tell(|asked| asked.closed = true);
    }

    fn tell(&self, what: impl FnOnce(&mut Asked)) {
        let mut asked = self.asked();
        what(&mut asked);
        #[cfg(test)]
        asked.wait.cancel();
        drop(asked);
        self.0.changed.notify_all();
    }

    /// Waits for a wake; `false` once closed.
    pub(super) fn woken(&self) -> bool {
        let quiet = |asked: &mut Asked| asked.is_quiet();
        let mut asked = self.0.changed.wait_while(self.asked(), quiet).unwrap_or_else(PoisonError::into_inner);
        asked.woken = false;
        !asked.closed
    }

    /// Waits for a wake, then until none came for the rest; `false` once closed.
    pub(super) fn rested(&self, rest: &Rest) -> bool {
        while self.woken() {
            if self.is_quiet_for(rest) {
                return true;
            }
        }
        false
    }

    /// Makes `attempt`, which says whether it must wait for a held thread; if so, and neither a wake nor the end came
    /// for as long as `patience` is, makes it once more and tells it so: it says that too many are held. After a wake
    /// the attempt is the caller's to make anew. No lock is held while it waits.
    pub(super) fn patiently(&self, patience: &Rest, mut attempt: impl FnMut(bool) -> bool) {
        if attempt(false) && self.is_quiet_for(patience) {
            attempt(true);
        }
    }

    /// Waits for `rest`; `false` as soon as a wake or the end comes.
    pub(super) fn is_quiet_for(&self, rest: &Rest) -> bool {
        match rest {
            Rest::For(time) => {
                let waited = self.0.changed.wait_timeout_while(self.asked(), *time, |asked| asked.is_quiet());
                waited.unwrap_or_else(PoisonError::into_inner).1.timed_out()
            }
            #[cfg(test)]
            Rest::Until(gate) => {
                let wait = {
                    let mut asked = self.asked();
                    asked.wait = CancelToken::new();
                    if !asked.is_quiet() {
                        return false;
                    }
                    asked.wait.clone()
                };
                gate.wait_or_cancel(&wait) && self.asked().is_quiet()
            }
        }
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        // What is asked for stays valid whatever thread panicked holding it.
        self.0.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a wake came that nobody waited for yet.
    #[cfg(test)]
    pub(super) fn is_woken(&self) -> bool {
        self.asked().woken
    }

    pub(super) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT_ONCE: Rest = Rest::For(Duration::ZERO);
    const HOUR: Rest = Rest::For(Duration::from_secs(3600));

    mod negative {
        use super::*;

        #[test]
        fn a_wake_and_the_end_cut_a_timed_rest_short() {
            let wakes = Wakes::new();
            wakes.wake();
            assert!(!wakes.is_quiet_for(&HOUR));
            assert!(wakes.rested(&AT_ONCE), "one wake is one rest");
            assert!(wakes.is_quiet_for(&AT_ONCE));

            let waiting = wakes.clone();
            let follower = std::thread::spawn(move || {
                waiting.wake();
                waiting.rested(&HOUR)
            });
            wakes.close();
            assert!(!follower.join().unwrap());
        }

        #[test]
        fn an_attempt_is_not_made_again_after_a_wake_or_the_end() {
            for ends in [false, true] {
                let wakes = Wakes::new();
                let mut attempts = Vec::new();

                wakes.patiently(&HOUR, |is_over| {
                    attempts.push(is_over);
                    if ends {
                        wakes.close();
                    } else {
                        wakes.wake();
                    }
                    true
                });

                assert_eq!((attempts, wakes.woken()), (vec![false], !ends));
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_file_waits_a_second_before_the_disks_are_said_to_be_busy() {
            assert!(matches!(crate::engine::LIMITS.patience, Rest::For(time) if time == Duration::from_secs(1)));
        }

        #[test]
        fn an_attempt_that_waits_is_made_again_once_the_patience_is_over() {
            for (waits, made) in [(true, vec![false, true]), (false, vec![false])] {
                let mut attempts = Vec::new();

                Wakes::new().patiently(&AT_ONCE, |is_over| {
                    attempts.push(is_over);
                    waits
                });

                assert_eq!(attempts, made);
            }
        }
    }
}
