//! A limit for the library's calls that block without one.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Runs `work` on a thread of its own and waits for its answer for at most `limit`; `None` when none came, also when
/// `work` panicked. An answer that comes later is dropped on that thread.
pub(super) fn limited<T: Send + 'static>(
    name: &str,
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (answer, answered) = mpsc::channel();
    let started = thread::Builder::new().name(name.to_owned()).spawn(move || {
        // Nobody waits any more: the answer comes back in the error and is dropped here.
        let _ = answer.send(work());
    });
    started.ok()?;
    answered.recv_timeout(limit).ok()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    /// Far more than a test needs; reached only when the code is wrong.
    const LONG: Duration = Duration::from_secs(60);

    mod negative {
        use super::{Duration, LONG, mpsc};
        use crate::usb::limited::limited;

        /// Says when it is dropped.
        struct Claim(mpsc::Sender<()>);

        impl Drop for Claim {
            fn drop(&mut self) {
                let _ = self.0.send(());
            }
        }

        #[test]
        fn a_late_answer_is_none_and_is_dropped_on_its_thread() {
            let (release, held) = mpsc::channel::<()>();
            let (dropped, was_dropped) = mpsc::channel();

            let answer = limited("late", Duration::ZERO, move || {
                let _ = held.recv();
                Claim(dropped)
            });

            assert!(answer.is_none());
            release.send(()).unwrap();
            assert_eq!(was_dropped.recv_timeout(LONG), Ok(()));
        }

        #[test]
        fn a_panic_is_none() {
            assert_eq!(limited::<()>("panics", LONG, || std::panic::resume_unwind(Box::new("on purpose"))), None);
        }
    }

    mod positive {
        use super::LONG;
        use crate::usb::limited::limited;

        #[test]
        fn an_answer_in_time_is_given() {
            assert_eq!(limited("in time", LONG, || 7), Some(7));
        }
    }
}
