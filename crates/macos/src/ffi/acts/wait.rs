//! How long a mount's run loop is run: a pure rule on a clock and on what the loop came back with.

use std::io;
use std::time::Duration;

/// The answer waited for in slices of `slice`, each one a deadline on `clock` (the time since the wait began): a run of
/// the loop that comes back early, with a source of another's handled, runs on for what is left of its slice alone,
/// so the whole wait keeps its limit. `goes_on` is asked before each run: with `true` when a slice is over (a look),
/// with `false` on every other return (the token alone); `None` once it says no. An error of `run` ends the wait.
pub(super) fn waited<T>(
    slice: Duration,
    clock: &mut dyn FnMut() -> Duration,
    run: &mut dyn FnMut(Duration) -> io::Result<()>,
    answer: &mut dyn FnMut() -> Option<T>,
    goes_on: &mut dyn FnMut(bool) -> bool,
) -> io::Result<Option<T>> {
    let mut deadline = clock().saturating_add(slice);
    loop {
        if let Some(said) = answer() {
            return Ok(Some(said));
        }
        let now = clock();
        let slice_over = now >= deadline;
        if !goes_on(slice_over) {
            return Ok(None);
        }
        if slice_over {
            deadline = now.saturating_add(slice);
        }
        run(deadline.saturating_sub(now))?;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::io;
    use std::time::Duration;

    use super::waited;

    const SLICE: Duration = Duration::from_millis(250);

    /// A loop that takes `step` of the clock a run and comes back with a source handled; the answer after `runs` runs.
    struct Loop {
        now: Cell<Duration>,
        step: Duration,
        runs: Cell<u32>,
        answer_after: Option<u32>,
        asked: Cell<Vec<bool>>,
        longest: Cell<Duration>,
    }

    impl Loop {
        fn new(step: Duration, answer_after: Option<u32>) -> Self {
            Loop {
                now: Cell::new(Duration::ZERO),
                step,
                runs: Cell::new(0),
                answer_after,
                asked: Cell::new(Vec::new()),
                longest: Cell::new(Duration::ZERO),
            }
        }

        /// `goes_on` says yes `looks` times when a slice is over, and no when `cancelled` says so.
        fn wait(&self, looks: u32, cancelled: &dyn Fn(u32) -> bool) -> io::Result<Option<&'static str>> {
            let left = Cell::new(looks);
            waited(
                SLICE,
                &mut || self.now.get(),
                &mut |most| {
                    self.longest.set(self.longest.get().max(most));
                    self.now.set(self.now.get() + self.step.min(most));
                    self.runs.set(self.runs.get() + 1);
                    Ok(())
                },
                &mut || self.answer_after.filter(|after| self.runs.get() >= *after).map(|_| "mounted"),
                &mut |slice_over| {
                    let mut asked = self.asked.take();
                    asked.push(slice_over);
                    self.asked.set(asked);
                    if cancelled(self.runs.get()) {
                        return false;
                    }
                    if !slice_over {
                        return true;
                    }
                    let looks = left.get();
                    left.set(looks.saturating_sub(1));
                    looks > 0
                },
            )
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn sources_that_keep_firing_never_stretch_the_wait() {
            // Each run comes back after a millisecond with another source handled, never with the answer.
            let busy = Loop::new(Duration::from_millis(1), None);

            assert_eq!(busy.wait(3, &|_| false).unwrap(), None);

            // Four slices of 250 ms: the first and the three looks.
            assert_eq!(busy.now.get(), SLICE * 4);
            assert_eq!(busy.asked.take().iter().filter(|over| **over).count(), 4);
        }

        #[test]
        fn a_cancel_is_heard_on_every_return_of_the_loop() {
            let busy = Loop::new(Duration::from_millis(1), None);

            assert_eq!(busy.wait(u32::MAX, &|runs| runs >= 2).unwrap(), None);

            // Cancelled after the second return, long before a slice is over.
            assert_eq!(busy.runs.get(), 2);
            assert_eq!(busy.asked.take(), [false, false, false]);
        }

        #[test]
        fn a_loop_without_a_session_is_an_error() {
            let mut runs = 0;

            let said = waited::<()>(
                SLICE,
                &mut || Duration::ZERO,
                &mut |_| {
                    runs += 1;
                    Err(io::Error::other("the run loop has no session"))
                },
                &mut || None,
                &mut |_| true,
            );

            assert!(said.is_err());
            assert_eq!(runs, 1);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_run_never_goes_past_its_slice() {
            let busy = Loop::new(Duration::from_millis(100), None);

            assert_eq!(busy.wait(2, &|_| false).unwrap(), None);

            assert_eq!(busy.longest.get(), SLICE);
            assert_eq!(busy.now.get(), SLICE * 3);
        }

        #[test]
        fn an_answer_after_other_sources_is_taken() {
            let busy = Loop::new(Duration::from_millis(1), Some(5));

            assert_eq!(busy.wait(0, &|_| false).unwrap(), Some("mounted"));
            assert_eq!(busy.runs.get(), 5);
        }

        #[test]
        fn an_answer_there_before_the_first_run_is_taken() {
            let quick = Loop::new(SLICE, Some(0));

            assert_eq!(quick.wait(0, &|_| false).unwrap(), Some("mounted"));
            assert_eq!(quick.runs.get(), 0);
        }
    }
}
