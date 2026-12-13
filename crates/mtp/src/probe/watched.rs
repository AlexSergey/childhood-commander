//! A link that notes what the transactions hide: whether the class's requests work, whether a send is taken whole.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use commander_core::{UsbError, UsbLink};

/// What was seen on the link.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    pub(crate) sends: usize,
    pub(crate) failed_sends: usize,
    /// The bytes of the first transfer from the phone.
    pub(crate) first_transfer: Option<usize>,
    /// What the last cancel request gave.
    pub(crate) cancel: Option<Result<(), UsbError>>,
    /// The status requests since the last cancel, and what the last one gave.
    pub(crate) statuses: usize,
    pub(crate) status: Option<Result<u16, UsbError>>,
}

/// The notes of one run; every clone is the same notes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Notes(Arc<Mutex<Seen>>);

impl Notes {
    pub(crate) fn seen(&self) -> Seen {
        *self.lock()
    }

    fn lock(&self) -> MutexGuard<'_, Seen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The link, every call handed on as it is; the session has one clone, the probe another.
#[derive(Clone)]
pub(crate) struct Watched {
    link: Arc<Mutex<Box<dyn UsbLink>>>,
    notes: Notes,
}

impl Watched {
    pub(crate) fn new(link: Box<dyn UsbLink>, notes: &Notes) -> Self {
        Self { link: Arc::new(Mutex::new(link)), notes: notes.clone() }
    }

    fn link(&self) -> MutexGuard<'_, Box<dyn UsbLink>> {
        self.link.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl UsbLink for Watched {
    fn packet(&self) -> usize {
        self.link().packet()
    }

    fn send(&mut self, bytes: &[u8], limit: Duration) -> Result<(), UsbError> {
        let sent = self.link().send(bytes, limit);
        let mut seen = self.notes.lock();
        seen.sends += 1;
        seen.failed_sends += usize::from(sent.is_err());
        sent
    }

    fn receive(&mut self, into: &mut [u8], limit: Duration) -> Result<usize, UsbError> {
        let came = self.link().receive(into, limit);
        let mut seen = self.notes.lock();
        seen.first_transfer = seen.first_transfer.or(came.ok());
        came
    }

    fn cancel(&mut self, transaction: u32, limit: Duration) -> Result<(), UsbError> {
        let cancelled = self.link().cancel(transaction, limit);
        let mut seen = self.notes.lock();
        seen.cancel = Some(cancelled);
        seen.statuses = 0;
        seen.status = None;
        cancelled
    }

    fn status(&mut self, limit: Duration) -> Result<u16, UsbError> {
        let status = self.link().status(limit);
        let mut seen = self.notes.lock();
        seen.statuses += 1;
        seen.status = Some(status);
        status
    }

    fn clear_halts(&mut self) -> Result<(), UsbError> {
        self.link().clear_halts()
    }
}
