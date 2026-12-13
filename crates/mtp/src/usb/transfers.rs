//! The pure rules of a transfer: what a finished one means, and the bytes of the class's two requests.

use commander_core::UsbError;
use nusb::transfer::{Completion, TransferError};

use crate::events::LONGEST_EVENT;
use crate::usb::finding::transfer_error;

/// The code of a cancel request's data.
const CANCELLATION: u16 = 0x4001;

/// The bytes of a finished transfer from the phone. `TimedOut` promises that no byte was lost, so a transfer the system
/// stopped (an unplug does it too) after some came is `Failed`.
pub(super) fn arrived(done: &Completion) -> Result<&[u8], UsbError> {
    match done.status {
        Ok(()) => Ok(&done.buffer),
        Err(TransferError::Cancelled) if done.actual_len > 0 => Err(UsbError::Failed),
        Err(error) => Err(transfer_error(error)),
    }
}

/// How many of them in a row are no failure yet.
const ABORTED: u32 = 3;

/// How many waits for an event ended at once, stopped by the system, one after another.
#[derive(Debug, Default)]
pub(super) struct Aborted(u32);

impl Aborted {
    /// One more; `Failed` once there were too many: a pipe that gives nothing else would be asked without a pause.
    pub(super) fn once_more(&mut self) -> Result<(), UsbError> {
        self.0 += 1;
        if self.0 > ABORTED { Err(UsbError::Failed) } else { Ok(()) }
    }
}

/// Whether a finished transfer of `length` bytes to the phone took them all.
pub(super) fn sent(done: &Completion, length: usize) -> Result<(), UsbError> {
    done.status.map_err(transfer_error)?;
    if done.actual_len == length { Ok(()) } else { Err(UsbError::Failed) }
}

/// The six bytes of the class's cancel request.
pub(super) fn cancel_data(transaction: u32) -> [u8; 6] {
    let [code_low, code_high] = CANCELLATION.to_le_bytes();
    let [first, second, third, fourth] = transaction.to_le_bytes();
    [code_low, code_high, first, second, third, fourth]
}

/// The code in the answer to the class's status request: a `u16` length, then the `u16` code.
pub(super) fn status_code(answer: &[u8]) -> Result<u16, UsbError> {
    match answer {
        [_, _, low, high, ..] => Ok(u16::from_le_bytes([*low, *high])),
        _ => Err(UsbError::Failed),
    }
}

/// How many bytes to ask for an event: whole packets, as few as hold the longest one. A transfer ends by a short packet
/// or when it is full, so a longer one could keep an event back until the next. With packets of 8 or 16 bytes it still
/// can: an event that fills its packets and has no empty one after it waits for the next, and comes joined with it (`EventReader`).
pub(super) fn event_room(packet: usize) -> usize {
    LONGEST_EVENT.next_multiple_of(packet)
}

#[cfg(test)]
mod tests {
    use nusb::transfer::{Buffer, Completion, TransferError};

    fn done(bytes: &[u8], status: Result<(), TransferError>) -> Completion {
        Completion { buffer: Buffer::from(bytes), actual_len: bytes.len(), status }
    }

    mod negative {
        use commander_core::UsbError;

        #[test]
        fn waits_that_end_at_once_again_and_again_are_a_failure() {
            let mut aborted = super::super::Aborted::default();

            let said: Vec<_> = (0..4).map(|_| aborted.once_more()).collect();

            assert_eq!(said, [Ok(()), Ok(()), Ok(()), Err(UsbError::Failed)]);
        }
        use nusb::transfer::TransferError;

        use super::done;
        use crate::usb::transfers::{arrived, sent, status_code};

        #[test]
        fn a_stopped_transfer_that_held_bytes_is_failed_not_timed_out() {
            assert_eq!(arrived(&done(&[1, 2], Err(TransferError::Cancelled))), Err(UsbError::Failed));
        }

        #[test]
        fn a_stopped_transfer_without_bytes_lost_nothing() {
            assert_eq!(arrived(&done(&[], Err(TransferError::Cancelled))), Err(UsbError::TimedOut));
        }

        #[test]
        fn another_error_keeps_its_word() {
            assert_eq!(arrived(&done(&[1], Err(TransferError::Stall))), Err(UsbError::Stalled));
            assert_eq!(sent(&done(&[1], Err(TransferError::Disconnected)), 1), Err(UsbError::Gone));
            assert_eq!(sent(&done(&[1], Err(TransferError::Cancelled)), 1), Err(UsbError::TimedOut));
        }

        #[test]
        fn a_transfer_sent_in_part_is_failed() {
            assert_eq!(sent(&done(&[1, 2], Ok(())), 3), Err(UsbError::Failed));
        }

        #[test]
        fn a_status_under_four_bytes_is_failed() {
            assert_eq!(status_code(&[4, 0, 1]), Err(UsbError::Failed));
        }
    }

    mod positive {
        use super::done;
        use crate::usb::transfers::{arrived, cancel_data, event_room, sent, status_code};

        #[test]
        fn what_came_and_what_went_is_given() {
            assert_eq!(arrived(&done(&[1, 2], Ok(()))), Ok(&[1, 2][..]));
            assert_eq!(sent(&done(&[1, 2], Ok(())), 2), Ok(()));
            assert_eq!(sent(&done(&[], Ok(())), 0), Ok(()));
        }

        #[test]
        fn the_cancel_names_its_transaction() {
            assert_eq!(cancel_data(0x0102_0304), [0x01, 0x40, 0x04, 0x03, 0x02, 0x01]);
        }

        #[test]
        fn the_status_is_the_second_number() {
            assert_eq!(status_code(&[4, 0, 0x01, 0x20]), Ok(0x2001));
            assert_eq!(status_code(&[8, 0, 0x19, 0x20, 1, 0, 0, 0]), Ok(0x2019));
        }

        #[test]
        fn an_event_has_room_in_whole_packets() {
            assert_eq!([8, 16, 24, 28, 64].map(event_room), [24, 32, 24, 28, 64]);
        }
    }
}
