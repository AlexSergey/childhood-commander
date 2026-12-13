//! A phone opened: what it shows, and its session when it gave one.

use std::sync::{Arc, Mutex};

use commander_core::{PhoneInterface, UsbError, UsbEvents, UsbId, UsbLink, UsbPhone, ZoneState};

use super::super::hearing::Hearing;
use super::super::hold::Holds;
use super::super::list::PhoneState;
use super::super::{Open, Shared, locked};
use super::{Keeper, Live, SLICE, Wake};
use crate::codes::OBJECT_CHANGED;
use crate::error::MtpError;
use crate::events::{EventReader, PhoneEvent};
use crate::session::{Epoch, Notice, Notify, Session, Turn};
use crate::tree::Trees;

/// How many slices a session just opened is given for its storages: 500 ms.
const GRACE: usize = 2;
/// How many slices our own claim of a phone, just dropped, is waited out: 2 s.
const OWN_CLAIM: usize = 8;

/// The storages as a phone named them, `None` for one that says nothing of itself.
type Named = Vec<(u32, Option<crate::datasets::StorageInfo>)>;

/// The two halves of a claimed phone.
type Halves = (Box<dyn UsbLink>, Box<dyn UsbEvents>);

/// What came of an opening.
pub(super) enum Opened {
    /// It goes into the list; `model` is the name it says itself.
    Shows { model: Option<String>, state: PhoneState, live: Option<Live> },
    /// It left, or is on its way back: the bus is asked to look again.
    Gone,
}

/// The one question this thread asks of an open session. What it says is later than what any listing read, as it has the
/// turn: that is forgotten within it.
pub(super) fn storages(shared: &Shared, phone: UsbId, turn: &mut Turn<'_>) -> Result<Named, MtpError> {
    let storages = turn.storages()?;
    let mut listed = locked(&shared.listed);
    for (id, _) in storages.iter().filter(|(_, info)| info.is_some()) {
        listed.forget_reading(phone, *id);
    }
    Ok(storages)
}

impl Opened {
    fn not_ready(state: ZoneState) -> Self {
        Self::Shows { model: None, state: PhoneState::NotReady(state), live: None }
    }
}

impl Keeper {
    /// Opens `usb` and reads its storages. Our own earlier claim of it, its events too, is let go by now.
    pub(super) fn open(&mut self, usb: &UsbPhone) -> Opened {
        if usb.shows == PhoneInterface::Debugging {
            return Opened::not_ready(ZoneState::Charging);
        }
        let (link, mut events) = match self.claim(usb.id) {
            Ok(halves) => halves,
            Err(UsbError::Busy) => return Opened::not_ready(ZoneState::Busy),
            Err(error) => return self.failed(usb.id, error.into()),
        };
        let epoch = self.epochs.next();
        let session = match Session::open(link, epoch, &self.shared.stop, self.notify(usb.id, epoch)) {
            Ok(session) => session,
            Err(error) => {
                drop(events);
                return self.failed(usb.id, error);
            }
        };
        let storages = match self.first_storages(usb.id, &session, events.as_mut()) {
            Ok(storages) => storages,
            Err(error) => {
                drop(session);
                drop(events);
                return self.failed(usb.id, error);
            }
        };
        let model = Some(session.info().model.clone());
        let mut trees = Trees::default();
        if !session.info().events.contains(&OBJECT_CHANGED) {
            trees.set_unheard();
        }
        let trees = Arc::new(Mutex::new(trees));
        let open = Arc::new(Open { session: Arc::new(session), trees, holds: Holds::default() });
        let hearing = Hearing::start(Arc::downgrade(&self.shared), usb.id, epoch, Arc::clone(&open.trees), events);
        let live = Some(Live { open, hearing, unheard: false });
        self.past.entry(usb.id).or_default().looks = None;
        let before = self.listed.storages(usb.id);
        let state = match storages {
            Some(storages) => PhoneState::of(storages, before),
            // No news of them: a phone that was ready stays as it was.
            None if !before.is_empty() => PhoneState::Ready(before.to_vec()),
            None => PhoneState::NotReady(ZoneState::Locked),
        };
        Opened::Shows { model, state, live }
    }

    /// Another program's claim is `Busy` at once. After one of our own the system may take a moment to let go.
    fn claim(&mut self, phone: UsbId) -> Result<Halves, UsbError> {
        let mut tries = if self.past.get(&phone).is_some_and(|past| past.held) { OWN_CLAIM } else { 0 };
        loop {
            if self.shared.stop.is_cancelled() {
                return Err(UsbError::Gone);
            }
            match self.shared.bus.open(phone) {
                Err(UsbError::Busy) if tries > 0 => {
                    tries -= 1;
                    self.pause();
                }
                Err(UsbError::Busy) => {
                    self.past.entry(phone).or_default().held = false;
                    return Err(UsbError::Busy);
                }
                opened => {
                    self.past.entry(phone).or_default().held = true;
                    return opened;
                }
            }
        }
    }

    /// `Failed` may mean that it left: only the bus knows. One that stays may have been opened too early, so the bus's
    /// looks try it again; not one that ran out of time, as each try would keep the other phones waiting as long.
    fn failed(&mut self, phone: UsbId, error: MtpError) -> Opened {
        let stopped = self.shared.stop.is_cancelled();
        if stopped || error == UsbError::Gone.into() || !self.stays_there(phone) {
            return Opened::Gone;
        }
        if error == UsbError::TimedOut.into() {
            self.past.entry(phone).or_default().looks = Some(0);
        } else {
            self.look_again(phone);
        }
        Opened::not_ready(ZoneState::Silent)
    }

    /// The session only sends to the channel: it may tell from any thread that had its turn.
    fn notify(&self, phone: UsbId, epoch: Epoch) -> Notify {
        let shared = Arc::downgrade(&self.shared);
        Box::new(move |notice| {
            let Some(shared) = shared.upgrade() else { return };
            match notice {
                Notice::Idle => shared.refresh_storages(phone, epoch),
                Notice::Ended(end) => shared.wake(Wake::Ended(phone, epoch, end)),
            }
        })
    }

    /// The storages of a session just opened, `None` when it refuses to say them. Without one it is given the grace: a
    /// phone may show them some milliseconds after its session opened, and until it is asked again it refuses every
    /// handle.
    fn first_storages(
        &mut self,
        phone: UsbId,
        session: &Session,
        events: &mut dyn UsbEvents,
    ) -> Result<Option<Named>, MtpError> {
        let (mut storages, mut reader) = (self.ask_for_storages(phone, session)?, EventReader::default());
        for _ in 0..GRACE {
            if storages.iter().flatten().any(|(_, info)| info.is_some()) || self.shared.stop.is_cancelled() {
                break;
            }
            match (self.shared.host.wait_event)(events, SLICE) {
                Ok(Some(transfer)) if reader.read(&transfer).contains(&PhoneEvent::Storages) => {
                    storages = self.ask_for_storages(phone, session)?;
                    break;
                }
                Ok(_) => {}
                Err(_) if !self.stays_there(phone) => return Err(UsbError::Gone.into()),
                // The thread that hears it meets the same error and wakes this one: `Wake::Unheard`.
                Err(_) => break,
            }
        }
        Ok(storages)
    }

    /// `None` when the phone refuses to say its storages. An error is the end of the session.
    fn ask_for_storages(&self, phone: UsbId, session: &Session) -> Result<Option<Named>, MtpError> {
        // Nobody else knows this session yet, so its turn is free.
        let storages = session
            .turn_if_free(&self.shared.stop, |turn| storages(&self.shared, phone, turn))
            .unwrap_or(Err(UsbError::Failed.into()));
        if storages.is_err() && session.end().is_none() { Ok(None) } else { storages.map(Some) }
    }
}
