//! The link of one session, for whoever has the turn: one transfer after another, each wait in slices.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use commander_core::{CancelToken, UsbError, UsbLink};

use super::SessionEnd;
use super::limits::{Cut, FLOOR, Limits};
use crate::codes::Op;
use crate::container::{Container, ContainerKind};
use crate::error::MtpError;

/// Between two of them the token and the session's end are looked at. Nobody reads a clock: a slice in which nothing
/// came counts as its whole length.
pub(super) const SLICE: Duration = Duration::from_millis(250);
/// A command among several that are one question.
const COUNTED_SEND: Duration = Duration::from_secs(1);
/// The send of the goodbye. With the second the real link may take to get a late send back, and the slice for the
/// answer, it takes 1.5 s.
const GOODBYE: Duration = Duration::from_millis(250);
/// The cancel request of a link that is dropped in the middle of a transaction. With the second the real link may take
/// to get it back it takes 1.25 s at most, in the thread that had the turn: who closes the session does not wait for it.
const PARTING: Duration = Duration::from_millis(250);
/// The most bytes one transfer asks for or sends.
pub(super) const BLOCK: usize = 512 * 1024;

/// Why a transaction did not come to its end.
#[derive(Debug)]
pub(super) enum Stop {
    /// By us, the phone in the middle of it: it must be brought back.
    Cut(MtpError),
    /// By the phone or the link.
    Failed(MtpError),
}

impl From<MtpError> for Stop {
    fn from(error: MtpError) -> Self {
        Self::Failed(error)
    }
}

impl From<UsbError> for Stop {
    fn from(error: UsbError) -> Self {
        Self::Failed(error.into())
    }
}

/// Who may stop a wait.
#[derive(Clone, Copy)]
pub(super) struct Watch<'a> {
    pub(super) cancel: &'a CancelToken,
    /// The session was closed, or the bus missed the phone, while this turn runs.
    pub(super) over: &'a AtomicBool,
    /// Nobody will speak to the phone any more: as `over`.
    pub(super) stop: Option<&'a CancelToken>,
    /// The session is being opened: the token cuts everything, the recovery too.
    pub(super) opening: bool,
}

impl Watch<'_> {
    pub(super) fn is_over(self) -> bool {
        self.over.load(Ordering::Acquire) || self.stop.is_some_and(CancelToken::is_cancelled)
    }

    /// `cuts`: whether the token may stop what runs.
    pub(super) fn look(self, cuts: bool) -> Result<(), Stop> {
        if self.is_over() {
            return Err(UsbError::Gone.into());
        }
        if cuts && self.cancel.is_cancelled() { Err(Stop::Cut(MtpError::Cancelled)) } else { Ok(()) }
    }
}

/// The link, the one buffer used both ways, and where the conversation stands. The session owns it; a turn borrows it.
#[expect(clippy::struct_excessive_bools, reason = "each is one thing known of the transaction, apart from the others")]
pub(super) struct Wire {
    pub(super) link: Box<dyn UsbLink>,
    pub(super) packet: usize,
    pub(super) buffer: Vec<u8>,
    /// The length of a `receive` that timed out and is still under way: only that length takes it up again.
    pub(super) pending: Option<usize>,
    /// The last number used in the session.
    pub(super) transaction: u32,
    /// The number of the last command sent.
    pub(super) last_sent: u32,
    /// How many commands were handed to the link.
    pub(super) commands: u64,
    /// A command was sent and its transaction is neither answered nor brought back: nobody else may use the link.
    pub(super) running: bool,
    /// The phone was asked to cancel it, whatever came of that.
    pub(super) is_asked_to_stop: bool,
    /// Bytes of its data were handed to the link.
    pub(super) handed_data: bool,
    /// What the waits of this question took, and what they may take together. Never set back by bytes: a phone that
    /// gives a little now and then would be waited for without an end.
    waited: Duration,
    allowed: Duration,
    /// Several transactions are one question, counted as one.
    together: bool,
    /// The transaction cancelled just before: its response may still come, once.
    pub(super) cancelled: Option<u32>,
    /// What the session ends with when the turn is given back; nothing more is sent.
    pub(super) end: Option<SessionEnd>,
}

impl Wire {
    pub(super) fn new(link: Box<dyn UsbLink>) -> Self {
        Self {
            packet: link.packet().max(1),
            link,
            buffer: Vec::new(),
            pending: None,
            transaction: 0,
            last_sent: 0,
            commands: 0,
            running: false,
            is_asked_to_stop: false,
            handed_data: false,
            waited: Duration::ZERO,
            allowed: Duration::ZERO,
            together: false,
            cancelled: None,
            end: None,
        }
    }

    /// Whether another turn may use it.
    pub(super) fn is_fit(&self) -> bool {
        self.end.is_none() && !self.running
    }

    /// The transaction came to its end, or was brought to it.
    pub(super) fn finished(&mut self) {
        self.running = false;
        self.cancelled = None;
    }

    /// Starts to count the waits of a question anew.
    pub(super) fn count_from_here(&mut self, allowed: Duration) {
        (self.waited, self.allowed) = (Duration::ZERO, allowed);
    }

    /// The answer after a halt has a time of its own, but within several transactions counted as one.
    pub(super) fn count_a_halt(&mut self, allowed: Duration) {
        if !self.together {
            self.count_from_here(allowed);
        }
    }

    /// From here on all transactions are counted as one question, until `count_apart`.
    pub(super) fn count_together(&mut self, allowed: Duration) {
        self.count_from_here(allowed);
        self.together = true;
    }

    pub(super) fn count_apart(&mut self) {
        self.together = false;
    }

    /// The limit of a send within a question of several. It is counted whole: how long a send took is not known.
    fn counted_send(&mut self, limit: Duration) -> Result<Duration, UsbError> {
        let limit = limit.min(COUNTED_SEND).min(self.allowed.saturating_sub(self.waited));
        if limit.is_zero() {
            return Err(UsbError::TimedOut);
        }
        self.waited += limit;
        Ok(limit)
    }

    /// Sends the command and gives its transaction's number: 0 for `GetDeviceInfo` and `OpenSession`, else from 1, `0`
    /// and `0xFFFF_FFFF` skipped.
    pub(super) fn command(&mut self, op: Op, params: &[u32], limits: Limits) -> Result<u32, UsbError> {
        let transaction = match op {
            Op::GetDeviceInfo | Op::OpenSession => 0,
            _ => {
                self.transaction = if self.transaction >= u32::MAX - 1 { 1 } else { self.transaction + 1 };
                self.transaction
            }
        };
        let limit = if self.together { self.counted_send(limits.send)? } else { limits.send };
        self.last_sent = transaction;
        self.commands += 1;
        self.running = true;
        self.is_asked_to_stop = false;
        self.handed_data = false;
        if !self.together {
            self.count_from_here(limits.start());
        }
        self.link.send(&Container::command(op, transaction, params), limit)?;
        Ok(transaction)
    }

    /// How much to ask for next: never past the phase, as the answer would be swallowed with the data.
    pub(super) fn next_block(&self, left: Option<u64>) -> usize {
        let most = (BLOCK - BLOCK % self.packet).max(self.packet);
        match left.and_then(|left| usize::try_from(left).ok()) {
            Some(left) if left < most => left.next_multiple_of(self.packet),
            _ => most,
        }
    }

    /// One transfer into the buffer; `TimedOut` after `limit` without one, or when the question has used up the time of
    /// all its waits, to which this transfer adds its own. `cut`: when the token may end the wait.
    pub(super) fn receive(
        &mut self,
        length: usize,
        limit: Duration,
        watch: Watch<'_>,
        cut: Cut,
    ) -> Result<usize, Stop> {
        self.allowed += Duration::from_millis(length as u64 * 1000 / FLOOR);
        let mut waited = Duration::ZERO;
        loop {
            watch.look(cut == Cut::Always)?;
            match self.slice(length) {
                Err(UsbError::TimedOut) => waited += SLICE,
                came => return Ok(came?),
            }
            self.waited += SLICE;
            if cut == Cut::Unwanted {
                return Err(Stop::Cut(MtpError::Cancelled));
            }
            watch.look(cut == Cut::WhenSilent)?;
            if waited >= limit || self.waited >= self.allowed {
                return Err(UsbError::TimedOut.into());
            }
        }
    }

    /// One slice of a wait.
    pub(super) fn slice(&mut self, length: usize) -> Result<usize, UsbError> {
        self.make_room(length);
        let came = self.link.receive(&mut self.buffer[..length], SLICE);
        self.pending = (came == Err(UsbError::TimedOut)).then_some(length);
        came
    }

    pub(super) fn make_room(&mut self, length: usize) {
        if self.buffer.len() < length {
            self.buffer.resize(length, 0);
        }
    }

    pub(super) fn came(&self, length: usize) -> &[u8] {
        &self.buffer[..length]
    }

    /// Whether the buffer holds the response of the transaction cancelled just before; said once.
    pub(super) fn is_late(&mut self, came: usize) -> bool {
        let cancelled = self.cancelled.filter(|cancelled| *cancelled != self.last_sent);
        let late = Container::read(self.came(came)).is_ok_and(|(container, _)| {
            container.kind == ContainerKind::Response && Some(container.transaction) == cancelled
        });
        if late {
            self.cancelled = None;
        }
        late
    }

    /// Tells the phone that the session is over. A phone that does not answer is let go all the same.
    pub(super) fn say_goodbye(&mut self) {
        let limits = Limits { send: GOODBYE, ..Limits::of(Op::CloseSession) };
        if self.command(Op::CloseSession, &[], limits).is_ok() {
            let _ = self.slice(self.packet);
        }
    }

    /// The link goes. A phone that is in the middle of a transaction does not know that nobody is there any more, and
    /// would take no command of the next link: it is told, once, whatever it answers.
    pub(super) fn part(mut self) {
        if self.running && !self.is_asked_to_stop {
            let _ = self.link.cancel(self.last_sent, PARTING);
        }
    }

    /// Clears the halts of both pipes, and with them a `receive` still under way.
    pub(super) fn clear_halts(&mut self) -> Result<(), UsbError> {
        self.pending = None;
        self.link.clear_halts()
    }
}
