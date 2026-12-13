//! The first questions on a link just claimed, and the last one.

use commander_core::UsbError;

use super::turn::Turn;
use crate::codes::{Op, SESSION_ALREADY_OPEN};
use crate::datasets::DeviceInfo;
use crate::error::MtpError;
use crate::session::questions::DATASET;

/// The session's number; a phone has one session at a time.
const SESSION: u32 = 1;

/// Reads the device info and opens the session. A phone that another program, or this one before it died, left in the
/// middle of a transaction gives its old bytes for an answer, or takes no command at all: it is brought back, once, and
/// asked again. Each wait has its limit, so one that is silent is told within about 20 s.
pub(super) fn opened(turn: &mut Turn<'_>) -> Result<DeviceInfo, MtpError> {
    match info_and_session(turn) {
        Err(MtpError::Malformed) => turn.go_on_again()?,
        Err(MtpError::Link(UsbError::TimedOut)) => turn.go_on_again().map_err(|failed| match failed {
            MtpError::Cancelled | MtpError::Link(UsbError::Gone) => failed,
            // It does not come back: it is silent, whatever its control pipe says of that.
            _ => UsbError::TimedOut.into(),
        })?,
        opened => return opened,
    }
    info_and_session(turn)
}

fn info_and_session(turn: &mut Turn<'_>) -> Result<DeviceInfo, MtpError> {
    let info = turn.read_as(Op::GetDeviceInfo, &[], DATASET, DeviceInfo::read)?;
    open_session(turn)?;
    Ok(info)
}

/// Opens the session; one left open by a program that died is closed first, once.
pub(super) fn open_session(turn: &mut Turn<'_>) -> Result<(), MtpError> {
    let opened = match turn.ask(Op::OpenSession, &[SESSION]) {
        Err(MtpError::Refused { code: SESSION_ALREADY_OPEN }) => {
            close_session(turn)?;
            turn.ask(Op::OpenSession, &[SESSION])
        }
        answer => answer,
    };
    turn.wire.transaction = 0;
    opened.map(drop)
}

pub(super) fn close_session(turn: &mut Turn<'_>) -> Result<(), MtpError> {
    turn.ask(Op::CloseSession, &[]).map(drop)
}
