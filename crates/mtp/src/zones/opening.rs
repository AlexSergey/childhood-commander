//! Opening the zone of a phone.

use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use commander_core::{CancelToken, Capabilities, FolderSource, ListingSink, SourceError, UsbId, ZoneKey, ZoneState};

use super::hold::{Hold, Work};
use super::keeper::{Asker, Wake};
use super::{Open, Shared, locked};
use crate::datasets::StorageInfo;
use crate::host::HostRules;
use crate::session::{Epoch, Session};

/// How long an answer is waited for at once; between two the token is looked at.
const SLICE: Duration = Duration::from_millis(250);
/// How many slices the bus's looks are waited for, 5 s: the last of them comes 4.25 s after they were asked for. Two
/// that come at once are heard as one, so their count alone could be waited for without an end.
const LOOKS_LAST: usize = 20;

/// A storage that can be listed now, and is: its session is not closed for the events' sake while this is held.
pub(crate) struct ReadyStorage {
    pub(crate) open: Arc<Open>,
    pub(crate) id: u32,
    hold: Cell<Option<Hold>>,
}

impl ReadyStorage {
    /// The listing takes too long to be waited for any more; it may be cut from now on.
    pub(crate) fn give_way(&self) {
        drop(self.hold.take());
    }
}

/// A storage a run works in: its session is not closed for the events' sake until this is dropped, whatever the run
/// asks and however long it takes.
pub(crate) struct RunStorage {
    /// The zone as the phone is plugged in now: a replug gives it another number of the bus.
    pub(crate) source: PhoneSource,
    pub(crate) open: Arc<Open>,
    pub(crate) id: u32,
    _hold: Hold,
}

/// The zone `key` of a phone: by itself the source of one that is not ready, else what its folders ask. What it answers
/// follows the phone as it is now, not as it was at the click.
#[derive(Clone)]
pub(crate) struct PhoneSource {
    pub(super) shared: Arc<Shared>,
    pub(super) phone: UsbId,
    pub(super) key: ZoneKey,
    /// The phone as it was when the source was asked for.
    pub(super) state: ZoneState,
}

impl FolderSource for PhoneSource {
    fn capabilities(&self) -> Capabilities {
        Capabilities::none()
    }

    /// The zone of a phone that is not ready has no storage of its own, so there is always an error to say.
    fn list(&self, _folder: &Path, cancel: &CancelToken, _sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        Err(self.ready(cancel).err().unwrap_or(SourceError::Answered))
    }
}

impl PhoneSource {
    /// The storage of this zone as the phone is now, its session the newest; else why it cannot be listed.
    /// Waits for the next session while this one is about to be closed, or for a run that begins in it: beside one the
    /// listing goes on.
    pub(crate) fn ready(&self, cancel: &CancelToken) -> Result<ReadyStorage, SourceError> {
        loop {
            return Err(match self.now() {
                (Some(ZoneState::Ready), Some((open, id))) => {
                    let Some(hold) = Hold::of(&self.shared, self.phone, &open, Work::Listing) else {
                        let lets_in = || open.holds.lets_listings_in();
                        self.next_session(open.session.epoch(), cancel, lets_in)?;
                        continue;
                    };
                    return Ok(ReadyStorage { open, id, hold: Cell::new(Some(hold)) });
                }
                (None, _) => self.left(self.state),
                (Some(ZoneState::Ready), None) if self.state == ZoneState::Ready => SourceError::Gone,
                (Some(ZoneState::Ready), None) => SourceError::Answered,
                (Some(state), _) => self.tried(state, cancel),
            });
        }
    }

    /// The storage of this zone for a run, its session held from now on: the one of the zone's key, so after a replug
    /// that of the new plug, where every item looked at before is another connection's. A phone that is not ready is
    /// not tried: the user's next open of its zone does that.
    pub(crate) fn for_a_run(&self, cancel: &CancelToken) -> Result<RunStorage, SourceError> {
        loop {
            let listed = locked(&self.shared.listed);
            let ready = listed.find(&self.key).zip(listed.storage(&self.key));
            let state = listed.state(self.phone);
            drop(listed);
            let Some(((phone, ZoneState::Ready), (open, id))) = ready else {
                return Err(state.and_then(ZoneState::refusal).unwrap_or(SourceError::Gone));
            };
            let source = Self { phone, ..self.clone() };
            if let Some(hold) = Hold::of(&self.shared, phone, &open, Work::Run) {
                return Ok(RunStorage { source, open, id, _hold: hold });
            }
            source.another_session(open.session.epoch(), cancel)?;
        }
    }

    /// The phone as it is listed now, and the storage of this zone when it has an open session.
    fn now(&self) -> (Option<ZoneState>, Option<(Arc<Open>, u32)>) {
        let listed = locked(&self.shared.listed);
        (listed.state(self.phone), listed.storage(&self.key))
    }

    /// Returns once the phone has another session than `epoch`, which is over or will be; else why it has none.
    pub(crate) fn another_session(&self, epoch: Epoch, cancel: &CancelToken) -> Result<(), SourceError> {
        self.next_session(epoch, cancel, || false)
    }

    /// `another_session`, or `goes_on`, looked at after each slice, says that this one can be used after all.
    fn next_session(&self, epoch: Epoch, cancel: &CancelToken, goes_on: impl Fn() -> bool) -> Result<(), SourceError> {
        let (asker, answer) = mpsc::channel();
        self.shared.wake(Wake::Renewal(self.phone, epoch, Asker(asker)));
        let mut left = LOOKS_LAST;
        let is_enough = || {
            if goes_on() {
                return Some(SourceError::Answered);
            }
            let state = locked(&self.shared.listed).state(self.phone);
            if state != Some(ZoneState::Ready) {
                left -= 1;
            }
            (left == 0).then(|| state.and_then(ZoneState::refusal).unwrap_or(SourceError::Gone))
        };
        match Self::answered(&answer, cancel, is_enough)? {
            SourceError::Answered => Ok(()),
            SourceError::Gone => Err(self.left(self.state)),
            error => Err(error),
        }
    }

    /// The session of the phone, when it is ready now.
    pub(crate) fn session(&self) -> Option<Arc<Session>> {
        self.open().map(|(open, _)| Arc::clone(&open.session))
    }

    /// The session of the phone and what is known in it, with the storage, when it is ready now; holds nothing.
    pub(crate) fn open(&self) -> Option<(Arc<Open>, u32)> {
        self.now().1
    }

    pub(crate) fn host(&self) -> &HostRules {
        &self.shared.host
    }

    /// Whether the phone is still plugged in; what a failure of its link means.
    pub(crate) fn stays_there(&self) -> bool {
        // Nothing ends this pause early.
        let (_going_on, mut never) = mpsc::channel();
        self.shared.stays_there(self.phone, &mut never)
    }

    /// Has the storages read again, so that the tabs say what a listing met.
    pub(crate) fn refresh_storages(&self, epoch: Epoch) {
        self.shared.refresh_storages(self.phone, epoch);
    }

    /// Stores the space of `storage` for whoever reads the list next; nobody is called.
    pub(crate) fn keep_the_space(&self, storage: &ReadyStorage, info: &StorageInfo) {
        locked(&self.shared.listed).read_space(self.phone, storage.open.session.epoch(), storage.id, info);
    }

    /// A phone that gives no storage leaves USB to come back as its access is allowed: what the user is doing is still
    /// what is said.
    fn left(&self, state: ZoneState) -> SourceError {
        if [self.state, state].contains(&ZoneState::Locked) { SourceError::Locked } else { SourceError::Gone }
    }

    /// One attempt of `commander-phones` to make a phone that is not ready ready. A cancel leaves the attempt to
    /// itself.
    fn tried(&self, state: ZoneState, cancel: &CancelToken) -> SourceError {
        let (asker, answer) = mpsc::channel();
        self.shared.wake(Wake::Try(self.phone, Asker(asker)));
        match Self::answered(&answer, cancel, || None) {
            Ok(SourceError::Gone) => self.left(state),
            Ok(answer) | Err(answer) => answer,
        }
    }

    /// What `commander-phones` answers, or what `is_enough` says in its place, asked after each slice; an error when
    /// nobody waits for it any more, or nobody will answer.
    fn answered(
        answer: &Receiver<SourceError>,
        cancel: &CancelToken,
        mut is_enough: impl FnMut() -> Option<SourceError>,
    ) -> Result<SourceError, SourceError> {
        loop {
            if cancel.is_cancelled() {
                return Err(SourceError::Cancelled);
            }
            match answer.recv_timeout(SLICE) {
                Ok(answer) => return Ok(answer),
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(answer) = is_enough() {
                        return Ok(answer);
                    }
                }
                // The thread is over.
                Err(RecvTimeoutError::Disconnected) => return Err(SourceError::Gone),
            }
        }
    }
}
