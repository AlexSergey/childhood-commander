//! One session with one phone: who may speak now, and when it is over.

mod act;
#[cfg(test)]
mod fuzz;
mod limits;
mod opening;
pub(crate) mod questions;
mod queue;
mod recovery;
#[cfg(test)]
pub(crate) mod scripted_link;
#[cfg(test)]
mod testing;
pub(crate) mod turn;
mod wire;

use std::fmt;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use commander_core::{CancelToken, UsbError, UsbLink};

use crate::abilities::Abilities;
use crate::datasets::DeviceInfo;
use crate::error::MtpError;
use queue::Queue;
use wire::{SLICE, Watch, Wire};

pub(crate) use act::ActError;
pub(crate) use turn::Turn;

/// Whether a reader wants more.
pub(crate) type Flow = ControlFlow<()>;

/// How long `close` waits for the holder of the link. With the goodbye to the phone, at most 1.5 s, it takes 3 s in all.
const CLOSING: Duration = Duration::from_millis(1500);

/// The number of an opened session, never used again in the run; `Display` is the decimal number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Epoch(u64);

impl Epoch {
    #[cfg(test)]
    pub(crate) fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Epoch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

/// Counts them, from 1; one for the whole `PhoneZones`.
#[derive(Debug, Default)]
pub(crate) struct Epochs(AtomicU64);

impl Epochs {
    pub(crate) fn next(&self) -> Epoch {
        Epoch(self.0.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

/// Why a session is over. A session that is over never comes back; a new one has a new epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionEnd {
    /// The phone was unplugged.
    Gone,
    /// It stopped answering within a limit, or answered what cannot be read. Perhaps it left: a link says so as
    /// `Failed` first, and only the bus knows.
    Silent,
    /// It answers, but did not come back from a cancel: the phone can be opened again.
    Stuck,
    /// We closed it.
    Closed,
}

impl SessionEnd {
    /// What a turn of a session that is over gets.
    fn error(self) -> MtpError {
        match self {
            Self::Gone | Self::Closed => UsbError::Gone.into(),
            Self::Silent => UsbError::TimedOut.into(),
            Self::Stuck => UsbError::Failed.into(),
        }
    }
}

/// What a session says by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Notice {
    /// Asked for by `turn_if_free`: the last turn ended and nobody waits. Told after the queue's lock is let go, so it
    /// may come after `Ended`, and somebody may have the turn again: a hint to ask, no promise.
    Idle,
    /// Told once.
    Ended(SessionEnd),
}

pub(crate) type Notify = Box<dyn Fn(Notice) + Send + Sync>;

/// One phone, opened. Every transaction goes through a turn; the turn's lock is the first of the crate's four: the
/// turn, the tree, the list, the hold.
pub(crate) struct Session {
    epoch: Epoch,
    info: DeviceInfo,
    queue: Mutex<Queue>,
    changed: Condvar,
    /// Set with the end, for the holder of the link to see between two slices.
    over: AtomicBool,
    /// Called with neither the turn nor the queue's lock held.
    notify: Notify,
}

impl fmt::Debug for Session {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Session").field("epoch", &self.epoch).field("end", &self.end()).finish_non_exhaustive()
    }
}

impl Session {
    /// Reads the device info and opens the session on a link just claimed, until `stop`; what fails drops the link.
    /// `notify` is called with no lock held.
    pub(crate) fn open(
        link: Box<dyn UsbLink>,
        epoch: Epoch,
        stop: &CancelToken,
        notify: Notify,
    ) -> Result<Self, MtpError> {
        let mut wire = Wire::new(link);
        let over = AtomicBool::new(false);
        let watch = Watch { cancel: stop, over: &over, stop: None, opening: true };
        match opening::opened(&mut Turn::new(&mut wire, watch)) {
            Ok(info) => Ok(Self::of(wire, info, epoch, notify)),
            Err(error) => {
                if error != MtpError::Link(UsbError::Gone) {
                    wire.part();
                }
                Err(error)
            }
        }
    }

    fn of(wire: Wire, info: DeviceInfo, epoch: Epoch, notify: Notify) -> Self {
        let (queue, over) = (Mutex::new(Queue::new(wire)), AtomicBool::new(false));
        Self { epoch, info, queue, changed: Condvar::new(), over, notify }
    }

    pub(crate) fn epoch(&self) -> Epoch {
        self.epoch
    }

    pub(crate) fn info(&self) -> &DeviceInfo {
        &self.info
    }

    pub(crate) fn abilities(&self) -> Abilities {
        Abilities::of(&self.info)
    }

    pub(crate) fn end(&self) -> Option<SessionEnd> {
        self.lock().end
    }

    /// Whether this very thread has the turn: what asks the phone now would wait for itself.
    pub(crate) fn is_mine(&self) -> bool {
        self.lock().is_mine()
    }

    /// Waits for its turn, the token looked at every 250 ms: first come, first served. A turn within a turn of the same
    /// session would wait for itself: it is refused at once, as `Failed`.
    pub(crate) fn turn<T>(
        &self,
        cancel: &CancelToken,
        work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>,
    ) -> Result<T, MtpError> {
        let wire = self.wait_for_the_turn(cancel)?;
        self.run(wire, cancel, None, work)
    }

    /// `None` at once when somebody has the turn or waits for it; then `Notice::Idle` comes when it is free.
    ///
    /// `stop` is no cancel: nobody will speak to the phone any more, so the session is over within a slice, whatever is
    /// under way.
    pub(crate) fn turn_if_free<T>(
        &self,
        stop: &CancelToken,
        work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>,
    ) -> Option<Result<T, MtpError>> {
        let mut queue = self.lock();
        if let Some(end) = queue.end {
            return Some(Err(end.error()));
        }
        let wire = if queue.is_free() {
            let ticket = queue.take_ticket();
            queue.serve(ticket)
        } else {
            None
        };
        let Some(wire) = wire else {
            queue.ask_when_idle();
            return None;
        };
        drop(queue);
        Some(self.run(wire, &CancelToken::new(), Some(stop), work))
    }

    /// Ends it with `Closed`; returns once the link is dropped, and within 3 s whatever happens: 1.5 s for the holder
    /// to let go of the link, 1.5 s for the goodbye to the phone, a late send taken back included. A holder that comes
    /// later drops the link itself.
    ///
    /// Called within its own turn it returns at once and says no goodbye: the phone keeps its session open until the
    /// next opening closes it.
    pub(crate) fn close(&self) {
        self.close_within(CLOSING);
    }

    fn close_within(&self, limit: Duration) {
        let mut queue = self.lock();
        self.end_with(&mut queue, SessionEnd::Closed);
        if queue.is_mine() {
            // It drops the link when it gives the turn back.
            return;
        }
        queue.closing += 1;
        let waited = self.changed.wait_timeout_while(queue, limit, |queue| queue.is_held());
        let mut queue = waited.unwrap_or_else(PoisonError::into_inner).0;
        queue.closing -= 1;
        let wire = queue.take_wire();
        drop(queue);
        if let Some(mut wire) = wire {
            wire.say_goodbye();
            drop(wire);
            self.lock().let_go();
            self.changed.notify_all();
        }
        self.tell();
    }

    /// Ends it with `Gone`, as the bus said; never waits, sends nothing.
    pub(crate) fn unplugged(&self) {
        let mut queue = self.lock();
        self.end_with(&mut queue, SessionEnd::Gone);
        let wire = if queue.end == Some(SessionEnd::Gone) { queue.wire.take() } else { None };
        drop(queue);
        drop(wire);
        self.tell();
    }

    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The first end stays. Wakes everybody who waits.
    fn end_with(&self, queue: &mut Queue, end: SessionEnd) {
        queue.end.get_or_insert(end);
        self.over.store(true, Ordering::Release);
        self.changed.notify_all();
    }

    fn wait_for_the_turn(&self, cancel: &CancelToken) -> Result<Wire, MtpError> {
        let mut queue = self.lock();
        if let Some(end) = queue.end {
            return Err(end.error());
        }
        if queue.is_mine() {
            return Err(UsbError::Failed.into());
        }
        if cancel.is_cancelled() {
            return Err(MtpError::Cancelled);
        }
        let ticket = queue.take_ticket();
        // A test waits until somebody waits.
        #[cfg(test)]
        self.changed.notify_all();
        loop {
            if let Some(wire) = queue.serve(ticket) {
                return Ok(wire);
            }
            queue = self.changed.wait_timeout(queue, SLICE).unwrap_or_else(PoisonError::into_inner).0;
            if let Some(end) = queue.end {
                return Err(end.error());
            }
            if cancel.is_cancelled() {
                queue.give_up(ticket);
                drop(queue);
                self.changed.notify_all();
                self.tell();
                return Err(MtpError::Cancelled);
            }
        }
    }

    fn run<T>(
        &self,
        wire: Wire,
        cancel: &CancelToken,
        stop: Option<&CancelToken>,
        work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>,
    ) -> Result<T, MtpError> {
        let mut held = Held { session: self, wire: Some(wire), stop };
        // Always there until the drop.
        let Some(wire) = held.wire.as_mut() else { return Err(UsbError::Failed.into()) };
        work(&mut Turn::new(wire, Watch { cancel, over: &self.over, stop, opening: false }))
    }

    /// Takes the link back, or drops it when the session is over; then the next one is served. `is_stopped`: it ended as
    /// nobody speaks to the phone any more, so the phone is there, whatever the end says.
    fn give_back(&self, wire: Wire, is_stopped: bool) {
        let mut queue = self.lock();
        if queue.end.is_none() && !wire.is_fit() {
            // In the middle of a transaction without an end of its own: the work panicked there.
            self.end_with(&mut queue, wire.end.unwrap_or(SessionEnd::Silent));
        }
        // Who closes it says goodbye to the phone, where the link can still be spoken on.
        let wanted = queue.end.is_none() || queue.end == Some(SessionEnd::Closed) && queue.closing > 0;
        if wanted && wire.is_fit() {
            queue.wire = Some(wire);
        } else {
            let is_gone = queue.end == Some(SessionEnd::Gone) && !is_stopped;
            // Out of the lock, and before anybody is told that the link is free.
            drop(queue);
            if is_gone {
                drop(wire);
            } else {
                wire.part();
            }
            queue = self.lock();
        }
        queue.serve_the_next();
        drop(queue);
        self.changed.notify_all();
        self.tell();
    }

    /// Says what is to be said, with no lock held.
    fn tell(&self) {
        let mut queue = self.lock();
        let notice = match queue.tells_the_end() {
            Some(end) => Some(Notice::Ended(end)),
            None => queue.tells_idle().then_some(Notice::Idle),
        };
        drop(queue);
        if let Some(notice) = notice {
            (self.notify)(notice);
        }
    }
}

/// The turn while it lasts; its drop gives the link back, also when the work panics.
struct Held<'a> {
    session: &'a Session,
    wire: Option<Wire>,
    /// As `Watch::stop`.
    stop: Option<&'a CancelToken>,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        if let Some(wire) = self.wire.take() {
            self.session.give_back(wire, self.stop.is_some_and(CancelToken::is_cancelled));
        }
    }
}

#[cfg(test)]
mod tests;
