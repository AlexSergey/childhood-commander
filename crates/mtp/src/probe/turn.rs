//! A session's turn for a probe. Where the app's session is over, a probe goes on and measures what the phone does
//! next.

#[cfg(not(debug_assertions))]
use std::io::Read;

use commander_core::UsbError;

use crate::codes::Op;
use crate::error::MtpError;
#[cfg(not(debug_assertions))]
use crate::session::ActError;
use crate::session::{self, Flow, SessionEnd};

/// The session's own turn underneath: the same commands, data and limits.
///
/// After an error that is neither `Refused` nor `Cancelled` the phone may be in the middle of a transaction: `recover`
/// comes before the next question.
pub(crate) struct Turn<'a>(session::Turn<'a>);

impl<'a> Turn<'a> {
    pub(crate) fn new(turn: &'a mut session::Turn<'_>) -> Self {
        Self(turn.lent())
    }

    pub(crate) fn open(&mut self) -> Result<(), MtpError> {
        self.go_on().open_session()
    }

    pub(crate) fn close(&mut self) -> Result<(), MtpError> {
        self.go_on().close_session()
    }

    /// Brings the phone back from the last command sent.
    pub(crate) fn recover(&mut self) -> Result<(), MtpError> {
        self.go_on().recover()
    }

    pub(crate) fn ask(&mut self, op: Op, params: &[u32]) -> Result<[u32; 5], MtpError> {
        self.go_on().ask_plainly(op, params)
    }

    /// `Break` always cuts the phase.
    pub(crate) fn read(
        &mut self,
        op: Op,
        params: &[u32],
        data: &mut dyn FnMut(&[u8]) -> Flow,
    ) -> Result<[u32; 5], MtpError> {
        let read = self.go_on().read_or_cut(op, params, data);
        self.unless_stuck(read)
    }

    #[cfg(not(debug_assertions))]
    pub(crate) fn write(
        &mut self,
        op: Op,
        params: &[u32],
        size: u64,
        data: &mut dyn Read,
        written: &mut dyn FnMut(u64),
    ) -> Result<[u32; 5], MtpError> {
        let sent = self.go_on().write_plainly(op, params, size, data, written);
        self.unless_stuck(sent)
    }

    /// One of the three acts, with the plain error: what a refusal means is the probe's to find out.
    #[cfg(not(debug_assertions))]
    pub(crate) fn acted(
        &mut self,
        act: impl FnOnce(&mut session::Turn<'a>) -> Result<(), ActError>,
    ) -> Result<(), MtpError> {
        let done = act(self.go_on()).map_err(|error| match error {
            ActError::NotDone(error) | ActError::Unknown(error) => error,
        });
        self.unless_stuck(done)
    }

    fn go_on(&mut self) -> &mut session::Turn<'a> {
        self.0.forget_the_end();
        &mut self.0
    }

    /// A phone that did not come back from a stop is an error to a probe, not the stop it asked for.
    fn unless_stuck<T>(&self, done: Result<T, MtpError>) -> Result<T, MtpError> {
        match done {
            Err(MtpError::Cancelled | MtpError::SourceEnded) if self.0.end_now() == Some(SessionEnd::Stuck) => {
                Err(UsbError::TimedOut.into())
            }
            done => done,
        }
    }
}
