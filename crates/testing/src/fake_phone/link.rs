//! The two halves of a claimed phone: the fake's `UsbLink` and `UsbEvents`.

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use commander_core::{UsbError, UsbEvents, UsbLink};

use super::state::State;
use super::{FakePhone, Shared};
use crate::lock::locked;

/// What both halves know of their claim.
struct Claim {
    phone: Arc<Shared>,
    /// The plug it was claimed at: at another one this claim is worth nothing.
    plug: u64,
    /// A phone that leaves as failed says so once to each half.
    failed: bool,
}

impl Claim {
    /// Runs `work` while the phone is still there.
    fn on_phone<T>(&mut self, work: impl FnOnce(&mut State) -> Result<T, UsbError>) -> Result<T, UsbError> {
        let plug = self.plug;
        let phone = Arc::clone(&self.phone);
        let done = phone.act(|state| if state.is_plugged_as(plug) { work(state) } else { Err(UsbError::Gone) });
        done.map_err(|error| if error == UsbError::Gone { self.gone() } else { error })
    }

    fn gone(&mut self) -> UsbError {
        let first = !std::mem::replace(&mut self.failed, true);
        let as_failed = first && locked(&self.phone.state).habits.leaves_as_failed;
        if as_failed { UsbError::Failed } else { UsbError::Gone }
    }

    fn is_there(&self) -> bool {
        locked(&self.phone.state).is_plugged_as(self.plug)
    }
}

pub(super) fn claim(phone: &Arc<Shared>, plug: u64) -> (Link, Events) {
    let half = || Claim { phone: Arc::clone(phone), plug, failed: false };
    let packet = locked(&phone.state).packet;
    (Link { claim: half(), packet }, Events { claim: half() })
}

pub(super) struct Link {
    claim: Claim,
    packet: usize,
}

impl UsbLink for Link {
    fn packet(&self) -> usize {
        self.packet
    }

    fn send(&mut self, bytes: &[u8], _: Duration) -> Result<(), UsbError> {
        // With no lock held: the test may do anything to the phone there.
        for act in self.claim.on_phone(|state| Ok(state.before(bytes)))? {
            act(&FakePhone { shared: Arc::clone(&self.claim.phone) });
        }
        self.claim.on_phone(|state| state.take(bytes))
    }

    fn receive(&mut self, into: &mut [u8], _: Duration) -> Result<usize, UsbError> {
        if let Some(gate) = self.claim.on_phone(|state| Ok(state.gate()))? {
            // Nobody but the test can open it: once the test has let go of it, or the phone is gone, the wait is over.
            gate.wait_while(|| Arc::strong_count(&gate) > 1 && self.claim.is_there());
        }
        self.claim.on_phone(|state| state.give(into))
    }

    fn cancel(&mut self, transaction: u32, _: Duration) -> Result<(), UsbError> {
        self.claim.on_phone(|state| state.cancel(transaction))
    }

    fn status(&mut self, _: Duration) -> Result<u16, UsbError> {
        self.claim.on_phone(State::status)
    }

    fn clear_halts(&mut self) -> Result<(), UsbError> {
        self.claim.on_phone(|state| {
            state.clear_halts();
            Ok(())
        })
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let plug = self.claim.plug;
        self.claim.phone.act(|state| {
            if let Some(mine) = state.plug.as_mut().filter(|mine| mine.id == plug) {
                mine.link = false;
                state.let_go_of_the_link();
            }
        });
    }
}

pub(super) struct Events {
    claim: Claim,
}

impl UsbEvents for Events {
    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, UsbError> {
        let plug = self.claim.plug;
        let heard = |state: &State| state.plug.as_ref().is_some_and(|mine| mine.id == plug && mine.link);
        let phone = Arc::clone(&self.claim.phone);
        let state = locked(&phone.state);
        let waited = phone
            .changed
            .wait_timeout_while(state, limit, |state| heard(state) && !state.has_an_event() && !state.events_fail);
        let mut state = waited.unwrap_or_else(PoisonError::into_inner).0;
        if heard(&state) {
            if std::mem::take(&mut state.events_fail) {
                return Err(UsbError::Stalled);
            }
            return Ok(state.next_event());
        }
        let dropped = state.is_plugged_as(plug);
        drop(state);
        Err(if dropped { UsbError::Gone } else { self.claim.gone() })
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        let plug = self.claim.plug;
        self.claim.phone.act(|state| {
            if let Some(mine) = state.plug.as_mut().filter(|mine| mine.id == plug) {
                mine.events = false;
            }
        });
    }
}
