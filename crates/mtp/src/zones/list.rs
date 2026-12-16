//! The phones plugged in, their states, and the zones made of them.

use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{ByteSize, Space, UsbId, UsbPhone, ZoneInfo, ZoneKey, ZoneKind, ZoneParts, ZoneState};

use super::Open;
use super::keys::{Fingerprint, clean_name, numbered, phone_key, storage_key};
use crate::datasets::StorageInfo;
use crate::session::Epoch;

/// A number all of ones: the phone does not know it.
const UNKNOWN: u64 = u64::MAX;

/// What of a phone its zones are made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PhoneState {
    /// Its storages, at least one, by id.
    Ready(Vec<Storage>),
    /// It is one zone that says why.
    NotReady(ZoneState),
}

impl PhoneState {
    /// What a phone that answered shows: `Locked` when it names no storage to show.
    ///
    /// A storage that is there and says nothing of itself is what it was `before`; one nobody knew is left out.
    pub(super) fn of(mut storages: Vec<(u32, Option<StorageInfo>)>, before: &[Storage]) -> Self {
        // Stable: of one id said twice the first stays.
        storages.sort_by_key(|(id, _)| *id);
        storages.dedup_by_key(|(id, _)| *id);
        let mut named: Vec<Storage> = Vec::new();
        for (id, info) in storages {
            let known = || before.iter().find(|known| known.id == id);
            let Some(Said { called, space }) =
                info.map(|info| Said::by(id, &info)).or_else(|| Some(known()?.said.clone()))
            else {
                continue;
            };
            let name = numbered(&called, |name| named.iter().any(|other| other.name == name));
            named.push(Storage { id, name, said: Said { called, space } });
        }
        if named.is_empty() { Self::NotReady(ZoneState::Locked) } else { Self::Ready(named) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Storage {
    id: u32,
    /// What is shown.
    name: String,
    said: Said,
}

/// What a storage said of itself last.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Said {
    /// Its name, before a number is given to one of two.
    called: String,
    space: Option<Space>,
}

impl Said {
    fn by(id: u32, info: &StorageInfo) -> Self {
        Self { called: clean_name(&info.name).unwrap_or_else(|| format!("{id:08x}")), space: space_of(info) }
    }
}

fn space_of(info: &StorageInfo) -> Option<Space> {
    let known = info.free != UNKNOWN && info.total != UNKNOWN;
    known.then(|| Space { free: ByteSize::new(info.free), total: ByteSize::new(info.total) })
}

/// A phone in the list.
#[derive(Clone, Debug)]
struct Listing {
    id: UsbId,
    /// Its own among the phones plugged in, kept until it is unplugged.
    key: String,
    /// What it is called, before a number is given to one of two.
    called: String,
    /// What is shown; kept as the key is.
    name: String,
    state: PhoneState,
    /// Its session and what was seen in it; a new one takes its place though the zones stay the same.
    open: Option<Arc<Open>>,
}

/// The space of a storage as a listing read it.
#[derive(Clone, Debug)]
struct Reading {
    phone: UsbId,
    epoch: Epoch,
    storage: u32,
    space: Option<Space>,
}

impl Listing {
    fn zones(&self) -> Vec<ZoneInfo> {
        let (kind, root) = (ZoneKind::Phone, PathBuf::from("/"));
        match &self.state {
            PhoneState::Ready(storages) => storages
                .iter()
                .map(|storage| ZoneInfo {
                    key: storage_key(&self.key, storage.id),
                    kind,
                    name: format!("{} — {}", self.name, storage.name),
                    root: root.clone(),
                    space: storage.said.space,
                    state: ZoneState::Ready,
                    parts: Some(ZoneParts { device: self.name.clone(), storage: storage.name.clone() }),
                    epoch: 0,
                    volume: None,
                })
                .collect(),
            PhoneState::NotReady(state) => vec![ZoneInfo {
                key: ZoneKey::new(&self.key),
                kind,
                name: self.name.clone(),
                root,
                space: None,
                state: *state,
                parts: None,
                epoch: 0,
                volume: None,
            }],
        }
    }
}

/// The phones as they were plugged in.
#[derive(Clone, Debug, Default)]
pub(super) struct Listed {
    phones: Vec<Listing>,
    /// What listings read since `commander-phones` last took it into its own list.
    readings: Vec<Reading>,
    /// This run of the app, for the key of a phone without a serial number.
    run: u64,
}

impl Listed {
    pub(super) fn new(run: u64) -> Self {
        Self { run, ..Self::default() }
    }

    /// The storages of a phone that is ready.
    pub(super) fn storages(&self, id: UsbId) -> &[Storage] {
        match self.phones.iter().find(|known| known.id == id).map(|known| &known.state) {
            Some(PhoneState::Ready(storages)) => storages,
            _ => &[],
        }
    }

    /// Whether the phone can be used; `None` when it is not listed.
    pub(super) fn state(&self, id: UsbId) -> Option<ZoneState> {
        let known = self.phones.iter().find(|known| known.id == id)?;
        Some(match known.state {
            PhoneState::Ready(_) => ZoneState::Ready,
            PhoneState::NotReady(state) => state,
        })
    }

    /// The phone that has this zone, and whether it can be used; `None` when the zone is not listed.
    pub(super) fn find(&self, zone: &ZoneKey) -> Option<(UsbId, ZoneState)> {
        let held = self.phones.iter().flat_map(|phone| phone.zones().into_iter().map(|listed| (phone.id, listed)));
        held.into_iter().find(|(_, listed)| listed.key == *zone).map(|(phone, listed)| (phone, listed.state))
    }

    /// The open session of the phone that has this zone, and which of its storages the zone is.
    pub(super) fn storage(&self, zone: &ZoneKey) -> Option<(Arc<Open>, u32)> {
        self.phones.iter().find_map(|phone| {
            let PhoneState::Ready(storages) = &phone.state else { return None };
            let storage = storages.iter().find(|storage| storage_key(&phone.key, storage.id) == *zone)?;
            Some((Arc::clone(phone.open.as_ref()?), storage.id))
        })
    }

    /// The phone's own key, without a storage: one for all its zones.
    pub(super) fn device(&self, id: UsbId) -> Option<&str> {
        self.phones.iter().find(|known| known.id == id).map(|known| known.key.as_str())
    }

    /// The number of the phone's open session.
    pub(super) fn epoch(&self, id: UsbId) -> Option<Epoch> {
        let known = self.phones.iter().find(|known| known.id == id)?;
        known.open.as_ref().map(|open| open.session.epoch())
    }

    /// The phone was opened, or its session was let go of.
    pub(super) fn set_open(&mut self, id: UsbId, open: Option<Arc<Open>>) {
        if let Some(known) = self.phones.iter_mut().find(|known| known.id == id) {
            known.open = open;
        }
    }

    /// A listing read the space of a storage, in the session `epoch`. Kept apart too, until `commander-phones` has it:
    /// its own list takes this one's place at the next change.
    pub(super) fn read_space(&mut self, phone: UsbId, epoch: Epoch, storage: u32, info: &StorageInfo) {
        let reading = Reading { phone, epoch, storage, space: space_of(info) };
        self.forget_reading(phone, storage);
        self.apply(&reading);
        self.readings.push(reading);
    }

    /// `commander-phones` read this storage itself, later than any listing up to now.
    pub(super) fn forget_reading(&mut self, phone: UsbId, storage: u32) {
        self.readings.retain(|reading| (reading.phone, reading.storage) != (phone, storage));
    }

    /// Takes over what listings read into the list `published`.
    pub(super) fn take_readings(&mut self, published: &mut Self) {
        for reading in std::mem::take(&mut published.readings) {
            self.apply(&reading);
        }
    }

    /// Only in the session it was read in.
    fn apply(&mut self, reading: &Reading) {
        let Some(known) = self.phones.iter_mut().find(|known| known.id == reading.phone) else { return };
        if known.open.as_ref().is_none_or(|open| open.session.epoch() != reading.epoch) {
            return;
        }
        if let PhoneState::Ready(storages) = &mut known.state
            && let Some(storage) = storages.iter_mut().find(|storage| storage.id == reading.storage)
        {
            storage.said.space = reading.space;
        }
    }

    pub(super) fn len(&self) -> usize {
        self.phones.len()
    }

    pub(super) fn holds(&self, id: UsbId) -> bool {
        self.phones.iter().any(|known| known.id == id)
    }

    /// The phone was looked at: it is added, or is changed in its place.
    pub(super) fn put(&mut self, phone: &UsbPhone, called: &str, state: PhoneState) {
        let name = numbered(called, |name| self.phones.iter().any(|other| other.id != phone.id && other.name == name));
        if let Some(known) = self.phones.iter_mut().find(|known| known.id == phone.id) {
            // One that is called as before keeps its number, also when a smaller one is free by now.
            if known.called != called {
                (known.called, known.name) = (called.to_owned(), name);
            }
            known.state = state;
            return;
        }
        let fingerprint = Fingerprint::of(phone, self.run);
        let mut copy = 1;
        while self.phones.iter().any(|other| other.key == phone_key(&fingerprint, copy)) {
            copy += 1;
        }
        let key = phone_key(&fingerprint, copy);
        self.phones.push(Listing { id: phone.id, key, called: called.to_owned(), name, state, open: None });
    }

    /// Only its state changed; its key and its name stay.
    pub(super) fn change(&mut self, id: UsbId, state: PhoneState) {
        if let Some(known) = self.phones.iter_mut().find(|known| known.id == id) {
            known.state = state;
        }
    }

    pub(super) fn remove(&mut self, id: UsbId) {
        self.phones.retain(|known| known.id != id);
    }

    /// A zone for each storage of a phone that is ready, one for any other.
    pub(super) fn zones(&self) -> Vec<ZoneInfo> {
        self.phones.iter().flat_map(Listing::zones).collect()
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{PhoneInterface, UsbId, UsbPhone, ZoneState};

    use super::{Listed, PhoneState};
    use crate::datasets::{Access, StorageInfo};

    fn phone(id: u64, serial: &str) -> UsbPhone {
        UsbPhone {
            id: UsbId::new(id),
            vendor: 0x1234,
            product: 0x5678,
            serial: Some(serial.to_owned()),
            maker: None,
            model: None,
            shows: PhoneInterface::Files { number: 0 },
        }
    }

    fn storage(id: u32, name: &str) -> (u32, Option<StorageInfo>) {
        (id, Some(StorageInfo { access: Access::ReadWrite, total: 200, free: 100, name: name.to_owned() }))
    }

    fn one_storage() -> PhoneState {
        PhoneState::of(vec![storage(0x0001_0001, "Internal")], &[])
    }

    fn names(listed: &Listed) -> Vec<String> {
        listed.zones().into_iter().map(|zone| zone.name).collect()
    }

    /// The keys without the digits of the fingerprint.
    fn ends_of_keys(listed: &Listed) -> Vec<String> {
        listed
            .zones()
            .iter()
            .map(|zone| zone.key.as_str().chars().skip("phone:0123456789abcdef".len()).collect())
            .collect()
    }

    mod negative {
        use super::{Listed, PhoneState, StorageInfo, UsbId, ZoneState, names, one_storage, phone, storage};

        #[test]
        fn a_phone_that_is_not_ready_is_one_zone_without_a_space() {
            for state in [ZoneState::Locked, ZoneState::Charging, ZoneState::Busy, ZoneState::Silent] {
                let mut listed = Listed::default();
                listed.put(&phone(1, "S1"), "One", one_storage());
                listed.change(UsbId::new(1), PhoneState::NotReady(state));

                let [zone] = listed.zones().try_into().unwrap();
                assert_eq!((zone.name.as_str(), zone.space, zone.state), ("One", None, state));
                assert_eq!(zone.key.as_str().len(), "phone:0123456789abcdef".len(), "the phone's key alone");
            }
        }

        #[test]
        fn a_phone_without_a_storage_is_locked() {
            assert_eq!(PhoneState::of(Vec::new(), &[]), PhoneState::NotReady(ZoneState::Locked));
        }

        #[test]
        fn a_storage_that_says_nothing_of_itself_is_what_it_was() {
            let mut listed = Listed::default();
            let known = vec![storage(65537, "Card"), storage(0x0002_0001, "Card"), storage(0x0003_0001, "Old")];
            listed.put(&phone(1, "S1"), "One", PhoneState::of(known, &[]));
            let before = listed.zones();

            // The first is refused, the second says itself, the third left; one that is refused is new.
            let answered = vec![(65537, None), storage(0x0002_0001, "Card"), (0x0004_0001, None)];
            let state = PhoneState::of(answered, listed.storages(UsbId::new(1)));
            listed.change(UsbId::new(1), state);

            assert_eq!(listed.zones(), before[..2]);
        }

        #[test]
        fn a_phone_that_names_no_known_storage_is_locked() {
            let mut listed = Listed::default();
            listed.put(&phone(1, "S1"), "One", one_storage());
            let known = listed.storages(UsbId::new(1));

            for answered in [vec![], vec![(0x0002_0001, None)]] {
                assert_eq!(PhoneState::of(answered, known), PhoneState::NotReady(ZoneState::Locked));
            }
        }

        #[test]
        fn a_storage_said_twice_is_one_zone() {
            let mut listed = Listed::default();
            listed.put(&phone(1, "S1"), "One", PhoneState::of(vec![storage(65537, "A"), storage(65537, "B")], &[]));

            assert_eq!(names(&listed), ["One — A"]);
        }

        #[test]
        fn a_space_the_phone_does_not_know_is_none() {
            let mut listed = Listed::default();
            let info = StorageInfo { free: u64::MAX, ..storage(65537, "A").1.unwrap() };
            listed.put(&phone(1, "S1"), "One", PhoneState::of(vec![(65537, Some(info))], &[]));

            assert_eq!(listed.zones()[0].space, None);
        }

        #[test]
        fn a_name_that_looks_numbered_is_no_second_one_of_that_name() {
            let mut listed = Listed::default();
            for (id, called) in [(1, "One"), (2, "One"), (3, "One (2)")] {
                listed.put(&phone(id, &format!("S{id}")), called, PhoneState::NotReady(ZoneState::Locked));
            }

            assert_eq!(names(&listed), ["One", "One (2)", "One (2) (2)"]);
        }
    }

    mod positive {
        use commander_core::{ByteSize, Space, ZoneKind, ZoneParts};

        use super::{Listed, PhoneState, UsbId, ZoneState, ends_of_keys, names, one_storage, phone, storage};

        #[test]
        fn a_ready_phone_is_a_zone_for_each_storage_by_id() {
            let mut listed = Listed::default();
            let storages = vec![storage(0x0002_0001, "Card"), storage(0x0001_0001, "\n")];
            listed.put(&phone(1, "S1"), "One", PhoneState::of(storages, &[]));

            assert_eq!(names(&listed), ["One — 00010001", "One — Card"]);
            let parts: Vec<_> = listed.zones().into_iter().filter_map(|zone| zone.parts).collect();
            let part = |storage: &str| ZoneParts { device: "One".to_owned(), storage: storage.to_owned() };
            assert_eq!(parts, [part("00010001"), part("Card")]);
            assert_eq!(ends_of_keys(&listed), [":00010001", ":00020001"]);
            let zone = &listed.zones()[1];
            assert_eq!((zone.kind, zone.state, zone.root.to_str()), (ZoneKind::Phone, ZoneState::Ready, Some("/")));
            assert_eq!(zone.space, Some(Space { free: ByteSize::new(100), total: ByteSize::new(200) }));
        }

        #[test]
        fn twins_get_a_number_and_keep_it() {
            let mut listed = Listed::default();
            for id in 1..=3 {
                listed.put(&phone(id, "S1"), "One", one_storage());
            }
            let expected = ["One — Internal", "One (2) — Internal", "One (3) — Internal"];
            assert_eq!(names(&listed), expected);
            assert_eq!(ends_of_keys(&listed), [":00010001", "#2:00010001", "#3:00010001"]);

            listed.put(&phone(2, "S1"), "One", one_storage());
            listed.change(UsbId::new(3), PhoneState::NotReady(ZoneState::Silent));

            assert_eq!(names(&listed), [expected[0], expected[1], "One (3)"]);
            let devices: Vec<_> = listed.zones().into_iter().map(|zone| zone.parts.map(|parts| parts.device)).collect();
            assert_eq!(devices, [Some("One".to_owned()), Some("One (2)".to_owned()), None], "with its number");
            assert_eq!(ends_of_keys(&listed), [":00010001", "#2:00010001", "#3"]);
        }

        #[test]
        fn a_removed_twin_leaves_the_others_name() {
            let mut listed = Listed::default();
            listed.put(&phone(1, "S1"), "One", one_storage());
            listed.put(&phone(2, "S1"), "One", one_storage());

            listed.remove(UsbId::new(1));

            assert_eq!(names(&listed), ["One (2) — Internal"]);
            assert_eq!(ends_of_keys(&listed), ["#2:00010001"]);
            listed.put(&phone(3, "S1"), "One", one_storage());
            assert_eq!(names(&listed), ["One (2) — Internal", "One — Internal"], "the number is free again");
        }

        #[test]
        fn two_storages_of_one_name_are_numbered() {
            let mut listed = Listed::default();
            let storages = vec![storage(0x0002_0001, "Card"), storage(0x0001_0001, "Card")];
            listed.put(&phone(1, "S1"), "One", PhoneState::of(storages, &[]));

            assert_eq!(names(&listed), ["One — Card", "One — Card (2)"]);
            assert_eq!(ends_of_keys(&listed), [":00010001", ":00020001"]);
        }

        #[test]
        fn a_phone_that_says_its_name_at_last_is_called_by_it() {
            let mut listed = Listed::default();
            listed.put(&phone(1, "S1"), "1234:5678", PhoneState::NotReady(ZoneState::Busy));
            listed.put(&phone(1, "S1"), "One", one_storage());

            assert_eq!(names(&listed), ["One — Internal"]);
        }
    }
}
