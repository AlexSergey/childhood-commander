//! What brings a phone back after a transaction was stopped in the middle.

use std::time::Duration;

use commander_core::UsbError;

use super::wire::{SLICE, Watch, Wire};
use crate::codes::DEVICE_BUSY;

/// The limit of the cancel request and of each status request.
const REQUEST: Duration = Duration::from_secs(1);
/// What a phone gets to be ready again; counted as every wait is, so no clock is read.
const TIME: Duration = Duration::from_secs(5);
/// The most bytes it may still send meanwhile.
const BYTES: usize = 16 * 1024 * 1024;

/// What is left of the recovery's time and bytes.
struct Left {
    time: Duration,
    bytes: usize,
}

impl Left {
    fn spend(&mut self, time: Duration) {
        self.time = self.time.saturating_sub(time);
    }
}

impl Wire {
    /// Cancels the last transaction sent and waits for the phone to be ready, for at most 5 s and 16 MiB. Any error is
    /// a phone that is not back: the next question would meet what is left of the old one.
    ///
    /// The halts are cleared whatever went wrong, unless the phone is gone: that also drops a `receive` still under
    /// way.
    pub(super) fn recover(&mut self, watch: Watch<'_>) -> Result<(), UsbError> {
        let back = self.is_back(watch);
        if back == Err(UsbError::Gone) {
            return Err(UsbError::Gone);
        }
        let cleared = self.clear_halts();
        back.and(cleared)?;
        self.running = false;
        self.cancelled = Some(self.last_sent);
        Ok(())
    }

    /// It is ready when it says so and nothing more comes: bytes left in the pipe would be taken for the next answer.
    fn is_back(&mut self, watch: Watch<'_>) -> Result<(), UsbError> {
        self.is_asked_to_stop = true;
        self.link.cancel(self.last_sent, REQUEST)?;
        let mut left = Left { time: TIME, bytes: BYTES };
        loop {
            self.drop_bytes(&mut left, watch)?;
            match self.link.status(REQUEST) {
                Ok(DEVICE_BUSY) => {}
                Ok(_) => break,
                Err(UsbError::TimedOut) => left.spend(REQUEST),
                Err(UsbError::Stalled) => self.clear_halts()?,
                Err(error) => return Err(error),
            }
        }
        while self.drop_bytes(&mut left, watch)? {}
        Ok(())
    }

    /// One slice whose bytes nobody wants; whether any transfer came. It takes up the `receive` still under way, if
    /// any.
    ///
    /// A full buffer spends bytes, anything less a slice: so also a phone that sends a little for ever comes to an end.
    fn drop_bytes(&mut self, left: &mut Left, watch: Watch<'_>) -> Result<bool, UsbError> {
        if watch.is_over() {
            return Err(UsbError::Gone);
        }
        // Whoever opens the session says that it was stopped.
        if watch.opening && watch.cancel.is_cancelled() {
            return Err(UsbError::TimedOut);
        }
        if left.time.is_zero() || left.bytes == 0 {
            return Err(UsbError::TimedOut);
        }
        let length = self.pending.unwrap_or_else(|| self.next_block(None));
        let came = match self.slice(length) {
            Ok(came) => Some(came),
            Err(UsbError::TimedOut | UsbError::Stalled) => None,
            Err(error) => return Err(error),
        };
        if came != Some(length) {
            left.spend(SLICE);
        }
        left.bytes = left.bytes.saturating_sub(came.unwrap_or(0));
        Ok(came.is_some())
    }
}

#[cfg(test)]
mod tests {
    use crate::error::MtpError;
    use crate::session::Turn;

    /// As a function: a closure that only calls the method is a lint, and the method alone is not general enough.
    fn recover(turn: &mut Turn<'_>) -> Result<(), MtpError> {
        turn.recover()
    }

    mod negative {
        use std::collections::VecDeque;

        use commander_core::UsbError;

        use super::recover;
        use crate::codes::{DEVICE_BUSY, OK};
        use crate::error::MtpError;
        use crate::session::Session;
        use crate::session::scripted_link::{ScriptedLink, Transfer, lent};

        const MIB: usize = 1024 * 1024;

        fn recovered(link: &mut ScriptedLink) -> Result<(), MtpError> {
            lent(link, |link| Session::alone(link, recover))
        }

        const NOT_BACK: Result<(), MtpError> = Err(MtpError::Link(UsbError::TimedOut));

        #[test]
        fn a_phone_that_stays_busy_ends_the_recovery() {
            let mut link = ScriptedLink::new(16, Vec::new());
            link.statuses = vec![Ok(DEVICE_BUSY); 100].into();

            assert_eq!(recovered(&mut link), NOT_BACK);
            assert_eq!((link.cancelled, link.statuses_asked, link.received.len()), (vec![0], 20, 20));
            assert_eq!(link.halts_cleared, 1);
        }

        #[test]
        fn a_status_without_an_answer_counts_as_its_second() {
            let mut link = ScriptedLink::new(16, Vec::new());
            link.statuses = vec![Err(UsbError::TimedOut); 100].into();

            assert_eq!(recovered(&mut link), NOT_BACK);
            assert_eq!((link.statuses_asked, link.received.len()), (4, 4));
        }

        #[test]
        fn a_phone_that_never_stops_sending_ends_the_recovery() {
            let script = (0..100).map(|_| Transfer::Bytes(vec![1; 16])).collect();
            let mut link = ScriptedLink::new(16, script);

            assert_eq!(recovered(&mut link), NOT_BACK);
            assert_eq!(link.received.len(), 20);
        }

        #[test]
        fn an_endless_phase_after_a_cancel_ends_stuck() {
            for statuses in [VecDeque::new(), vec![Ok(DEVICE_BUSY); 100].into()] {
                let mut link = ScriptedLink::new(512, vec![Transfer::Bytes(vec![1; 20 * MIB])]);
                link.statuses = statuses;

                assert_eq!(recovered(&mut link), NOT_BACK);
                // 16 MiB, half a one at a time.
                assert_eq!((link.received.len(), link.longest_buffer()), (32, MIB / 2));
            }
        }

        #[test]
        fn a_cancel_that_fails_still_clears_the_halts() {
            let mut link = ScriptedLink::new(16, Vec::new());
            link.cancels = [Err(UsbError::Stalled), Err(UsbError::Gone)].into();

            assert_eq!(recovered(&mut link), Err(MtpError::Link(UsbError::Stalled)));
            assert_eq!((link.halts_cleared, link.statuses_asked), (1, 0));
            assert_eq!(recovered(&mut link), Err(MtpError::Link(UsbError::Gone)));
            assert_eq!(link.halts_cleared, 1);
        }

        #[test]
        fn an_unplug_ends_the_recovery_at_once() {
            let mut link = ScriptedLink::new(16, Vec::new());
            link.statuses = [Err(UsbError::Gone), Ok(OK)].into();

            assert_eq!(recovered(&mut link), Err(MtpError::Link(UsbError::Gone)));
            assert_eq!(link.statuses_asked, 1);
        }

        #[test]
        fn a_session_that_is_closed_ends_the_recovery_at_once() {
            let mut link = ScriptedLink::new(16, Vec::new());

            lent(&mut link, |link| {
                let session = Session::unopened(link);
                let recovered = session.turn(&commander_core::CancelToken::new(), |turn| {
                    session.unplugged();
                    turn.recover()
                });
                assert_eq!(recovered, Err(MtpError::Link(UsbError::Gone)));
            });
            assert_eq!((link.received.len(), link.statuses_asked), (0, 0));
        }
    }

    mod positive {
        use commander_core::UsbError;

        use super::recover;
        use crate::codes::{DEVICE_BUSY, OK, Op};
        use crate::error::MtpError;
        use crate::session::Session;
        use crate::session::scripted_link::{ScriptedLink, Transfer, answered, lent};

        #[test]
        fn a_phone_gets_the_time_to_be_ready() {
            let mut link = ScriptedLink::new(16, vec![Transfer::Bytes(vec![1; 40])]);
            link.statuses = [Err(UsbError::Stalled), Ok(DEVICE_BUSY), Ok(OK)].into();

            assert_eq!(lent(&mut link, |link| Session::alone(link, recover)), Ok(()));
            // The halt it said, and whatever is left at the end.
            assert_eq!((link.statuses_asked, link.halts_cleared), (3, 2));
        }

        #[test]
        fn a_receive_that_timed_out_is_taken_up_and_dropped() {
            let mut link = ScriptedLink::new(16, Vec::new());

            lent(&mut link, |link| {
                Session::alone(link, |turn| {
                    assert_eq!(turn.ask(Op::GetObjectInfo, &[]), Err(MtpError::Link(UsbError::TimedOut)));
                    turn.recover()
                })
            })
            .unwrap();

            // 10 s of slices, then the two of the recovery.
            assert_eq!(link.received.len(), 42);
            assert!(link.received.iter().all(|(length, _)| *length == 16));
        }

        #[test]
        fn the_next_question_after_a_recovery_is_answered() {
            let mut link = ScriptedLink::answering(16, |_, transaction, _| vec![answered(OK, transaction, &[])]);

            let next = lent(&mut link, |link| {
                Session::alone(link, |turn| {
                    turn.recover()?;
                    turn.ask(Op::GetObjectInfo, &[])
                })
            });

            assert_eq!(next, Ok([0; 5]));
        }
    }
}
