//! The thread `commander-phones`: what the bus, the phones and the sessions say, turned into the list of the zones.

mod opening;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use commander_core::{SourceError, UsbError, UsbEvents, UsbId, UsbPhone, ZoneState};

use super::hearing::Hearing;
use super::keys::phone_name;
use super::list::{Listed, PhoneState};
use super::{Open, Shared};
use crate::host::HostRules;
use crate::session::{Epoch, Epochs, Session, SessionEnd};
use opening::{Opened, storages};

/// The longest wait at once; between two the stop is looked at.
const SLICE: Duration = Duration::from_millis(250);
/// The looks of the bus after it was asked to look again: at once, and past each of its three pauses.
const LOOKS: u8 = 4;
/// The most that is done for a phone by itself at one plug, looks asked for and openings after its events failed: a
/// phone that answers and leaves again and again would keep the thread busy for ever.
const ALONE: u8 = 16;

/// Who waits for what came of an attempt. Dropped without a word when there will be none.
#[derive(Debug)]
pub(crate) struct Asker(pub(crate) Sender<SourceError>);

impl PartialEq for Asker {
    /// Everybody who asks is answered, so no two are one.
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Wake {
    /// The bus changed; also the first one, sent by the thread itself.
    Bus,
    /// The storages of this phone may have changed: a storage event, or somebody wrote (`Shared::refresh_storages`).
    Storages(UsbId, Epoch),
    /// This session is over.
    Ended(UsbId, Epoch, SessionEnd),
    /// The first event of this session came.
    Heard(UsbId, Epoch),
    /// The events of this session failed: nobody hears the phone any more.
    Unheard(UsbId, Epoch),
    /// The user opened the zone of a phone that is not ready: one new attempt.
    Try(UsbId, Asker),
    /// The session of a listing or a run is over, or will be: answered once the phone has another one, or is not ready.
    Renewal(UsbId, Epoch, Asker),
    Stop,
}

/// Alone adds, removes and changes phones. It works on a list of its own, so nobody waits for a phone to read one.
pub(super) struct Keeper {
    shared: Arc<Shared>,
    /// Nothing is sent on it: it ends with `PhoneZones`, and cuts a pause short.
    stopping: Receiver<()>,
    epochs: Epochs,
    phones: Vec<Phone>,
    listed: Listed,
    past: BTreeMap<UsbId, Past>,
    /// The listings and the runs that wait for another session than this one.
    renewals: Vec<(UsbId, Epoch, Asker)>,
}

/// What was done for a phone since it was plugged in.
#[derive(Default)]
struct Past {
    /// We held its interface: `Busy` may still be our own claim.
    held: bool,
    /// The bus was asked to look again since the phone last had a session: how many of those looks may still open one
    /// whose opening failed.
    looks: Option<u8>,
    /// Its events failed and it was opened anew; nothing was heard of it since.
    opened_unheard: bool,
    /// What was done by itself.
    alone: u8,
}

impl Past {
    /// Whether one more thing may be done by itself; counts it.
    fn may_do_more(&mut self) -> bool {
        let may = self.alone < ALONE;
        self.alone = self.alone.saturating_add(1);
        may
    }

    /// Whether the look under way may open the phone again; counts it.
    fn takes_a_look(&mut self) -> bool {
        let Some(left @ 1..) = self.looks else { return false };
        self.looks = Some(left - 1);
        true
    }
}

/// A phone in the list.
struct Phone {
    usb: UsbPhone,
    live: Option<Live>,
}

/// An open phone.
struct Live {
    open: Arc<Open>,
    hearing: Hearing,
    /// Its events failed. It is opened anew once nobody has its turn.
    unheard: bool,
}

impl Live {
    /// Lets go of the interface, both halves, without a word to the phone; the phone is gone or its session is over.
    fn let_go(self) {
        self.open.session.unplugged();
        drop(self.hearing);
    }
}

impl Keeper {
    pub(super) fn new(shared: Arc<Shared>, stopping: Receiver<()>, run: u64) -> Self {
        let (epochs, listed) = (Epochs::default(), Listed::new(run));
        Self { shared, stopping, epochs, phones: Vec::new(), listed, past: BTreeMap::new(), renewals: Vec::new() }
    }

    /// The whole life of the thread.
    pub(super) fn run(mut self, wakes: &Receiver<Wake>) {
        let heard = catch_unwind(AssertUnwindSafe(|| {
            let shared = Arc::downgrade(&self.shared);
            // Before the first look at the bus, so nothing is missed between the two.
            let changed = move || {
                if let Some(shared) = shared.upgrade() {
                    shared.wake(Wake::Bus);
                }
            };
            // A bus that cannot be watched still lists the phones that are there now.
            let _ = catch_unwind(AssertUnwindSafe(|| self.shared.bus.watch(Box::new(changed))));
            self.shared.wake(Wake::Bus);
            while let Ok(first) = wakes.recv() {
                let taken = taken(first, wakes);
                if taken.contains(&Wake::Stop) {
                    break;
                }
                self.hear(taken);
            }
        }));
        drop(heard);
        self.end();
    }

    /// Closes every session, one after another, then joins the threads that hear them.
    fn end(self) {
        let live: Vec<Live> = self.phones.into_iter().filter_map(|phone| phone.live).collect();
        for live in &live {
            live.hearing.tell_the_end();
        }
        for live in &live {
            let _ = catch_unwind(AssertUnwindSafe(|| live.open.session.close()));
        }
    }

    /// Makes the changes of all these wakes, then tells of them once; then the attempts, one for each phone.
    fn hear(&mut self, wakes: Vec<Wake>) {
        let mut askers: Vec<(UsbId, Vec<Asker>)> = Vec::new();
        for wake in wakes {
            if self.shared.stop.is_cancelled() {
                return;
            }
            match wake {
                Wake::Bus => self.hear_the_bus(),
                Wake::Storages(phone, epoch) => self.with(phone, epoch, Self::read_storages),
                Wake::Ended(phone, epoch, end) => {
                    self.with(phone, epoch, |keeper, usb| keeper.session_ended(usb, end));
                }
                Wake::Heard(phone, epoch) => self.with(phone, epoch, |keeper, usb| {
                    keeper.past.entry(usb.id).or_default().opened_unheard = false;
                }),
                Wake::Unheard(phone, epoch) => self.with(phone, epoch, Self::events_failed),
                Wake::Try(phone, asker) => match askers.iter_mut().find(|(asked, _)| *asked == phone) {
                    Some((_, others)) => others.push(asker),
                    None => askers.push((phone, vec![asker])),
                },
                Wake::Renewal(phone, epoch, asker) => self.renewals.push((phone, epoch, asker)),
                Wake::Stop => {}
            }
        }
        self.shared.publish(&mut self.listed);
        for (phone, askers) in askers {
            if self.shared.stop.is_cancelled() {
                return;
            }
            self.try_once(phone);
            // The list is told before the answer speaks of it.
            self.shared.publish(&mut self.listed);
            let answer = self.answer_about(phone);
            for Asker(asker) in askers {
                // One that was cancelled does not wait any more.
                let _ = asker.send(answer);
            }
        }
        self.answer_renewals();
    }

    /// What the list, told already, says of a phone to who waits for it; `Answered` when it is ready.
    fn answer_about(&self, phone: UsbId) -> SourceError {
        match self.listed.state(phone) {
            Some(state) => state.refusal().unwrap_or(SourceError::Answered),
            None => SourceError::Gone,
        }
    }

    /// The end of a session, or our own closing of it, comes as a wake: whoever waits is answered after that one, and
    /// not while one of the bus's looks may still bring the phone back.
    fn answer_renewals(&mut self) {
        for (phone, epoch, Asker(asker)) in std::mem::take(&mut self.renewals) {
            let state = self.listed.state(phone);
            let goes_on = state == Some(ZoneState::Ready) && self.listed.epoch(phone) == Some(epoch);
            let looked_for = self.past.get(&phone).is_some_and(|past| matches!(past.looks, Some(1..)));
            if goes_on || looked_for && matches!(state, None | Some(ZoneState::Silent)) {
                self.renewals.push((phone, epoch, Asker(asker)));
            } else {
                let _ = asker.send(self.answer_about(phone));
            }
        }
    }

    fn hear_the_bus(&mut self) {
        // No phone is at fault when the bus itself panics; what it said before stays.
        let _ = catch_unwind(AssertUnwindSafe(|| self.look_at_the_bus()));
    }

    /// One attempt to make a phone that is not ready ready; what came of it is in the list. The user asked for it, so
    /// what was done for the phone by itself is forgotten.
    fn try_once(&mut self, phone: UsbId) {
        let Some(usb) = self.phones.iter().find(|known| known.usb.id == phone).map(|known| known.usb.clone()) else {
            return;
        };
        if let Some(past) = self.past.get_mut(&phone) {
            *past = Past { held: past.held, ..Past::default() };
        }
        match self.listed.state(phone) {
            Some(ZoneState::Charging) => self.hear_the_bus(),
            Some(ZoneState::Locked) => self.guarded(&usb, |keeper| keeper.ask_again(&usb)),
            Some(ZoneState::Busy | ZoneState::Silent) => self.guarded(&usb, |keeper| {
                keeper.let_go(phone);
                keeper.open_and_list(&usb);
            }),
            // A phone is never `NotAnswering` nor `NotMounted`: those are a volume's.
            Some(ZoneState::Ready | ZoneState::NotAnswering | ZoneState::NotMounted) | None => {}
        }
    }

    /// Reads the storages of a phone that had none, in the session it has.
    fn ask_again(&mut self, usb: &UsbPhone) {
        let Some(session) = self.session(usb.id) else { return self.open_and_list(usb) };
        self.read_storages(usb);
        // Told by itself too, but later than the answer; by then it is the end of an old session.
        if let Some(end) = session.end() {
            self.session_ended(usb, end);
        }
    }

    /// Does `work` for a phone whose session is the one the wake tells of; any other wake is old and changes nothing.
    fn with(&mut self, phone: UsbId, epoch: Epoch, work: impl FnOnce(&mut Self, &UsbPhone)) {
        let known = self.phones.iter().find(|known| known.usb.id == phone);
        let current = known.filter(|known| known.live.as_ref().is_some_and(|live| live.open.session.epoch() == epoch));
        if let Some(usb) = current.map(|known| known.usb.clone()) {
            self.guarded(&usb, |keeper| work(keeper, &usb));
        }
    }

    /// `work` about one phone; when it panics this phone is `Silent`, without a session, and nothing else changes.
    fn guarded(&mut self, usb: &UsbPhone, work: impl FnOnce(&mut Self)) {
        if catch_unwind(AssertUnwindSafe(|| work(self))).is_err() {
            self.let_go(usb.id);
            self.take_in(usb, None, PhoneState::NotReady(ZoneState::Silent), None);
        }
    }

    fn look_at_the_bus(&mut self) {
        let there = self.shared.bus.phones();
        let stays = |known: &Phone| there.iter().any(|usb| usb.id == known.usb.id && usb.shows == known.usb.shows);
        let (stay, left): (Vec<Phone>, Vec<Phone>) = std::mem::take(&mut self.phones).into_iter().partition(stays);
        self.phones = stay;
        for phone in &left {
            self.listed.remove(phone.usb.id);
            if let Some(live) = &phone.live {
                live.hearing.tell_the_end();
            }
        }
        left.into_iter().filter_map(|phone| phone.live).for_each(Live::let_go);
        self.past.retain(|id, _| there.iter().any(|usb| usb.id == *id));
        for usb in &there {
            if self.shared.stop.is_cancelled() {
                return;
            }
            if self.phones.iter().all(|known| known.usb.id != usb.id) || self.failed_too_early(usb.id) {
                self.guarded(usb, |keeper| keeper.open_and_list(usb));
            }
        }
    }

    /// Whether the opening of this phone failed and one of the looks asked for then may try it again: a phone just
    /// plugged in may be listed some moments before it can be opened.
    fn failed_too_early(&mut self, phone: UsbId) -> bool {
        self.listed.state(phone) == Some(ZoneState::Silent) && self.past.get_mut(&phone).is_some_and(Past::takes_a_look)
    }

    /// Opens a phone and puts it into the list by what it showed; one that is gone is taken out of it.
    fn open_and_list(&mut self, usb: &UsbPhone) {
        match self.open(usb) {
            Opened::Shows { model, state, live } => self.take_in(usb, model.as_deref(), state, live),
            Opened::Gone => self.gone(usb.id),
        }
    }

    fn take_in(&mut self, usb: &UsbPhone, model: Option<&str>, state: PhoneState, live: Option<Live>) {
        let open = live.as_ref().map(|live| Arc::clone(&live.open));
        self.phones.retain(|known| known.usb.id != usb.id);
        self.phones.push(Phone { usb: usb.clone(), live });
        if model.is_none() && self.listed.holds(usb.id) {
            // It did not say its name this time: it keeps the one it has.
            self.listed.change(usb.id, state);
        } else {
            self.listed.put(usb, &phone_name(model, usb), state);
        }
        self.listed.set_open(usb.id, open);
    }

    /// It said that it is gone, or no longer answers and is not listed. A bus that lists it all the same is read again
    /// some moments later: it may be leaving, or on its way back.
    fn gone(&mut self, phone: UsbId) {
        self.forget(phone);
        self.look_again(phone);
    }

    /// Asks the bus for its looks, once until the phone has a session again: an opening that fails in one of them asks
    /// for no more, or it would never come to an end.
    fn look_again(&mut self, phone: UsbId) {
        let past = self.past.entry(phone).or_default();
        if past.looks.is_none() && past.may_do_more() {
            past.looks = Some(LOOKS);
            self.shared.bus.look_again();
        }
    }

    fn forget(&mut self, phone: UsbId) {
        self.let_go(phone);
        self.phones.retain(|known| known.usb.id != phone);
        self.listed.remove(phone);
    }

    fn let_go(&mut self, phone: UsbId) {
        let known = self.phones.iter_mut().find(|known| known.usb.id == phone);
        if let Some(live) = known.and_then(|known| known.live.take()) {
            live.let_go();
        }
        self.listed.set_open(phone, None);
    }

    /// Never waits for the turn: when it is taken, `Notice::Idle` sends the same wake again.
    fn read_storages(&mut self, usb: &UsbPhone) {
        let known = self.phones.iter().find(|known| known.usb.id == usb.id);
        if known.and_then(|known| known.live.as_ref()).is_some_and(|live| live.unheard) {
            return self.open_unheard(usb);
        }
        let Some(session) = self.session(usb.id) else { return };
        // An error is no news of the storages: a refusal leaves them, an end of the session is told by itself.
        let asked = session.turn_if_free(&self.shared.stop, |turn| storages(&self.shared, usb.id, turn));
        if let Some(Ok(storages)) = asked {
            self.listed.change(usb.id, PhoneState::of(storages, self.listed.storages(usb.id)));
        }
    }

    fn session_ended(&mut self, usb: &UsbPhone, end: SessionEnd) {
        match end {
            // We closed it.
            SessionEnd::Closed => {}
            SessionEnd::Gone => self.gone(usb.id),
            SessionEnd::Silent => {
                self.let_go(usb.id);
                if self.stays_there(usb.id) {
                    self.listed.change(usb.id, PhoneState::NotReady(ZoneState::Silent));
                } else {
                    self.gone(usb.id);
                }
            }
            // Its zones stay in the list meanwhile, with their keys.
            SessionEnd::Stuck => {
                self.let_go(usb.id);
                self.open_and_list(usb);
            }
        }
    }

    /// The phone may have left, or only its events are lost. One that was opened anew for that already and was not heard
    /// since goes on unheard as long as it answers: it is worth more than its events.
    fn events_failed(&mut self, usb: &UsbPhone) {
        if !self.stays_there(usb.id) {
            return self.gone(usb.id);
        }
        let past = self.past.entry(usb.id).or_default();
        if past.opened_unheard || !past.may_do_more() {
            return self.read_storages(usb);
        }
        let known = self.phones.iter_mut().find(|known| known.usb.id == usb.id);
        if let Some(live) = known.and_then(|known| known.live.as_mut()) {
            live.unheard = true;
        }
        self.open_unheard(usb);
    }

    /// Opens a phone that nobody hears anew. No question, no listing and no run under way is cut: while there is one
    /// nothing happens, and `Notice::Idle` or the end of that work comes back here. A listing gives way after `PUT_OFF`
    /// questions, a run never.
    fn open_unheard(&mut self, usb: &UsbPhone) {
        let known = self.phones.iter().find(|known| known.usb.id == usb.id);
        let Some(open) = known.and_then(|known| known.live.as_ref()).map(|live| Arc::clone(&live.open)) else { return };
        if !open.holds.want_the_end() {
            return;
        }
        let session = &open.session;
        // Closed within its own turn, so nobody gets one between the look and the end.
        let closed = session.turn_if_free(&self.shared.stop, |_| {
            let begun = open.holds.begin_the_end();
            if begun {
                session.close();
            }
            Ok(begun)
        });
        // The end of a session that is over already is told by itself, and a run that came in between wakes at its own.
        let Some(Ok(true)) = closed else { return };
        self.let_go(usb.id);
        self.past.entry(usb.id).or_default().opened_unheard = true;
        self.open_and_list(usb);
    }

    fn stays_there(&mut self, phone: UsbId) -> bool {
        self.shared.stays_there(phone, &mut self.stopping)
    }

    fn pause(&mut self) {
        pause(&self.shared.host, &mut self.stopping);
    }

    /// The open session of a phone.
    fn session(&self, phone: UsbId) -> Option<Arc<Session>> {
        let known = self.phones.iter().find(|known| known.usb.id == phone)?;
        known.live.as_ref().map(|live| Arc::clone(&live.open.session))
    }
}

/// One slice, cut short by the end of `stopping`. By the injected wait, so no test waits it out.
pub(super) fn pause(host: &HostRules, stopping: &mut Receiver<()>) {
    let _ = (host.wait_event)(&mut NoEvents(stopping), SLICE);
}

/// Events that never come: waiting for one is a pause.
struct NoEvents<'a>(&'a mut Receiver<()>);

impl UsbEvents for NoEvents<'_> {
    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, UsbError> {
        let _ = self.0.recv_timeout(limit);
        Ok(None)
    }
}

/// `first` and every wake already there, equal ones once.
fn taken(first: Wake, wakes: &Receiver<Wake>) -> Vec<Wake> {
    let mut taken = vec![first];
    for wake in wakes.try_iter() {
        if !taken.contains(&wake) {
            taken.push(wake);
        }
    }
    taken
}
