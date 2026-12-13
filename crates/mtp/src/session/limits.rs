//! How long each operation may take, and what a cancel may cut.

use std::time::Duration;

use crate::codes::Op;

/// Opening and closing a session, the device's and the storages' info; also each of their sends.
const OPENING: Duration = Duration::from_secs(5);
/// A small question, and the answer after its data.
const QUESTION: Duration = Duration::from_secs(10);
/// One block of data, and the first byte of a file.
const BLOCK: Duration = Duration::from_secs(15);
/// What the phone may have to walk a whole folder, or write a whole file, for.
const LONG: Duration = Duration::from_secs(60);

/// The slowest phone that is waited for, in bytes a second: what a question may take grows by its bytes at this speed,
/// so 4 MiB get 32 s. The slowest USB a phone speaks (12 Mb/s) carries about eight times as much, so a slow but honest
/// phone passes; the first phone gave 33 MB/s.
pub(super) const FLOOR: u64 = 128 * 1024;

/// When a cancel may stop a transaction that was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cut {
    /// It ends soon, or it changes the phone: it is waited for, and the next question looks at the token.
    Never,
    /// Once a slice passes without a transfer. A block that comes is done sooner than a phone is brought back.
    WhenSilent,
    /// Nobody wants the rest: as `WhenSilent`, whatever the token says.
    Unwanted,
    /// Until the last block of its data went to the phone.
    UntilSent,
    Always,
}

/// The design's "Time limits" for one operation: until the first byte of its data, for each transfer of it, for each
/// send, for its answer; and, for all its waits together, `start` and the time of its bytes at `FLOOR`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    pub(crate) first: Duration,
    pub(crate) block: Duration,
    pub(crate) send: Duration,
    pub(crate) answer: Duration,
    pub(crate) cut: Cut,
}

impl Limits {
    pub(crate) fn of(op: Op) -> Self {
        let (first, send, answer) = match op {
            // No data: the answer is all there is to wait for.
            Op::OpenSession | Op::CloseSession => (OPENING, OPENING, OPENING),
            Op::GetDeviceInfo | Op::GetStorageIds | Op::GetStorageInfo => (OPENING, OPENING, QUESTION),
            Op::GetObjectHandles | Op::GetObjectPropList => (LONG, BLOCK, QUESTION),
            Op::GetObjectInfo | Op::GetObjectPropsSupported | Op::GetObjectPropValue => (QUESTION, BLOCK, QUESTION),
            Op::GetObject | Op::GetPartialObject64 => (BLOCK, BLOCK, QUESTION),
            Op::DeleteObject
            | Op::SendObjectInfo
            | Op::SendObject
            | Op::MoveObject
            | Op::SetObjectPropValue
            | Op::SendPartialObject
            | Op::TruncateObject
            | Op::BeginEditObject
            | Op::EndEditObject => (QUESTION, BLOCK, LONG),
        };
        let cut = match op {
            Op::GetObjectHandles | Op::GetObjectPropList | Op::GetObject => Cut::Always,
            Op::GetPartialObject64 => Cut::WhenSilent,
            Op::SendObject => Cut::UntilSent,
            _ => Cut::Never,
        };
        Self { first, block: BLOCK, send, answer, cut }
    }

    /// What all the waits of the operation may take together, its bytes not counted.
    pub(crate) fn start(self) -> Duration {
        self.first.max(self.answer)
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use std::time::Duration;

        use crate::codes::Op;
        use crate::session::limits::{Cut, Limits};

        #[test]
        fn each_operation_has_its_limits() {
            for op in Op::ALL {
                let (first, send, answer) = match op {
                    Op::OpenSession | Op::CloseSession => (5, 5, 5),
                    Op::GetDeviceInfo | Op::GetStorageIds | Op::GetStorageInfo => (5, 5, 10),
                    Op::GetObjectHandles | Op::GetObjectPropList => (60, 15, 10),
                    Op::GetObjectInfo | Op::GetObjectPropsSupported | Op::GetObjectPropValue => (10, 15, 10),
                    Op::GetObject | Op::GetPartialObject64 => (15, 15, 10),
                    _ => (10, 15, 60),
                };
                let expected = [first, 15, send, answer].map(Duration::from_secs);
                let limits = Limits::of(op);

                assert_eq!([limits.first, limits.block, limits.send, limits.answer], expected, "{op:?}");
            }
        }

        #[test]
        fn a_cancel_cuts_the_long_readings_and_a_file_on_its_way() {
            let cut = |wanted| Op::ALL.into_iter().filter(|op| Limits::of(*op).cut == wanted).collect::<Vec<_>>();

            assert_eq!(cut(Cut::Always), [Op::GetObjectHandles, Op::GetObject, Op::GetObjectPropList]);
            assert_eq!(cut(Cut::UntilSent), [Op::SendObject]);
            assert_eq!(cut(Cut::WhenSilent), [Op::GetPartialObject64]);
        }
    }
}
