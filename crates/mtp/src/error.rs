//! What can go wrong in a conversation with a phone.

use commander_core::UsbError;

/// Why a phone's answer could not be used.
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MtpError {
    /// Bytes that are not what the protocol says: cut short, a count past the end, an unknown kind.
    #[error("the phone's answer is malformed")]
    Malformed,
    /// The phone's answer is not OK.
    #[error("the phone refused with the code {code:#06x}")]
    Refused {
        /// The answer's code.
        code: u16,
    },
    /// Stopped by the one who asked.
    #[error("stopped")]
    Cancelled,
    /// What was to be sent failed to be read, or had fewer bytes than its size said.
    #[error("the source ended before its size")]
    SourceEnded,
    /// The link to the phone failed.
    #[error(transparent)]
    Link(#[from] UsbError),
}
