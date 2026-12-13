//! Phones plugged into a bus in memory, and every list of zones their watcher saw.

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use commander_core::{
    CancelToken, FolderSource, LocalTime, SourceError, UsbBus, UsbEvents, ZoneFiles, ZoneInfo, ZoneState, Zones,
};
use commander_mtp::{HostRules, PhoneZones};
use commander_testing::{FakePhone, FakeUsbBus, Node, PhoneOperation};

/// A guard against a hang, never a timing assumption.
pub(crate) const GUARD: Duration = Duration::from_secs(10);

/// Rules that never wait: an event that is there is taken, else there is none.
pub(crate) fn rules() -> HostRules {
    HostRules {
        composed: str::to_owned,
        utc_of: LocalTime::as_utc,
        wait_event: |events: &mut dyn UsbEvents, _limit| events.next(Duration::ZERO),
    }
}

/// A phone with one storage, `Internal`, 100 of 200 bytes free.
pub(crate) fn phone(name: &str) -> FakePhone {
    FakePhone::new(name).with_storage("Internal", 100, 200, &[Node::File("a.jpg", 3)])
}

pub(crate) fn names(zones: &[ZoneInfo]) -> Vec<&str> {
    zones.iter().map(|zone| zone.name.as_str()).collect()
}

pub(crate) fn keys(zones: &[ZoneInfo]) -> Vec<&str> {
    zones.iter().map(|zone| zone.key.as_str()).collect()
}

pub(crate) fn states(zones: &[ZoneInfo]) -> Vec<ZoneState> {
    zones.iter().map(|zone| zone.state).collect()
}

pub(crate) fn operations(phone: &FakePhone) -> Vec<PhoneOperation> {
    phone.calls().into_iter().map(|call| call.operation).collect()
}

/// Opens the zone called `name`, as a panel does.
pub(crate) fn open(watched: &Watched, name: &str) -> Result<(), SourceError> {
    watched.source(name).list("/".as_ref(), &CancelToken::new(), &mut Vec::new())
}

/// The only storage of `One`, as its zone is called.
pub(crate) const ONE: &str = "One — Internal";

/// `phone` plugged in and listed, nothing asked of it since.
pub(crate) fn plugged(phone: &FakePhone) -> Watched {
    let mut watched = Watched::new(&FakeUsbBus::new());
    watched.bus.plug(phone);
    watched.until(|zones| zones.iter().any(|zone| zone.space.is_some()));
    phone.forget_calls();
    watched
}

/// Waits until every event that was queued up to now was heard: they come in order, and a card's changes the zones.
pub(crate) fn hear_all_events(watched: &mut Watched, phone: &FakePhone) {
    phone.put_card_in("Barrier", 1, 2);
    watched.until(|zones| zones.iter().any(|zone| zone.name.ends_with("Barrier")));
}

/// The zones of the phones on `bus`.
pub(crate) struct Watched {
    pub(crate) bus: FakeUsbBus,
    zones: Arc<PhoneZones>,
    /// What the watcher reads the list through. It holds the lock while it does, so the last reference is the test's.
    read_through: Arc<Mutex<Weak<PhoneZones>>>,
    lists: Receiver<Vec<ZoneInfo>>,
    /// Every list the watcher saw, in order.
    pub(crate) seen: Vec<Vec<ZoneInfo>>,
}

impl Watched {
    pub(crate) fn new(bus: &FakeUsbBus) -> Self {
        Self::with_rules(bus, rules())
    }

    pub(crate) fn with_rules(bus: &FakeUsbBus, rules: HostRules) -> Self {
        Self::on(bus, Arc::new(bus.clone()), rules)
    }

    /// `bus` as the zones see it: `seen_as`.
    pub(crate) fn on(bus: &FakeUsbBus, seen_as: Arc<dyn UsbBus>, rules: HostRules) -> Self {
        let zones = Arc::new(PhoneZones::new(seen_as, rules));
        let read_through = Arc::new(Mutex::new(Arc::downgrade(&zones)));
        let (send, lists) = mpsc::channel();
        let theirs = Arc::clone(&read_through);
        zones.watch(Box::new(move || {
            let reading = theirs.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(zones) = reading.upgrade() {
                let _ = send.send(zones.list());
            }
        }));
        let mut watched = Self { bus: bus.clone(), zones, read_through, lists, seen: Vec::new() };
        // A phone there at the start may have been listed before the watcher was set.
        let first = watched.zones.list();
        if !first.is_empty() {
            watched.seen.push(first);
        }
        watched
    }

    pub(crate) fn zones(&self) -> &PhoneZones {
        &self.zones
    }

    pub(crate) fn list(&self) -> Vec<ZoneInfo> {
        self.zones.list()
    }

    /// What the zone called `name` is listed through.
    #[track_caller]
    pub(crate) fn source(&self, name: &str) -> Arc<dyn FolderSource> {
        let zones = self.list();
        let key = &zones.iter().find(|zone| zone.name == name).unwrap().key;
        self.zones.source(key).unwrap()
    }

    /// The files of the zone called `name`, for a run of its own.
    #[track_caller]
    pub(crate) fn files(&self, name: &str) -> Arc<dyn ZoneFiles> {
        let zones = self.list();
        let key = &zones.iter().find(|zone| zone.name == name).unwrap().key;
        self.zones.files(key).unwrap()
    }

    /// The first list from now on, the last one seen too, that is as `wanted` says.
    #[track_caller]
    pub(crate) fn until(&mut self, wanted: impl Fn(&[ZoneInfo]) -> bool) -> Vec<ZoneInfo> {
        if let Some(last) = self.seen.last().filter(|last| wanted(last)) {
            return last.clone();
        }
        loop {
            let list = self.lists.recv_timeout(GUARD);
            assert!(list.is_ok(), "no such list came; seen: {:?}", self.seen);
            let list = list.unwrap_or_default();
            self.seen.push(list.clone());
            if wanted(&list) {
                return list;
            }
        }
    }

    #[track_caller]
    pub(crate) fn until_named(&mut self, wanted: &[&str]) -> Vec<ZoneInfo> {
        self.until(|zones| names(zones) == wanted)
    }

    #[track_caller]
    pub(crate) fn until_empty(&mut self) {
        self.until(<[ZoneInfo]>::is_empty);
    }

    /// Whether no list the watcher saw holds `state`.
    pub(crate) fn never(&self, state: ZoneState) -> bool {
        self.seen.iter().flatten().all(|zone| zone.state != state)
    }

    /// Drops the zones; their threads are gone when this returns. Then asks each phone whether all was kept.
    #[track_caller]
    pub(crate) fn end(self, phones: &[&FakePhone]) {
        *self.read_through.lock().unwrap_or_else(PoisonError::into_inner) = Weak::new();
        assert_eq!(Arc::strong_count(&self.zones), 1);
        drop(self.zones);
        for phone in phones {
            phone.assert_kept();
        }
    }
}
