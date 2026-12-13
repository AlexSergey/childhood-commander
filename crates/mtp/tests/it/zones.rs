mod negative {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    use commander_core::{
        CancelToken, SourceError, UsbBus, UsbError, UsbEvents, UsbId, UsbLink, UsbPhone, ZoneKey, ZoneState, Zones,
    };
    use commander_mtp::{HostRules, PhoneZones};
    use commander_testing::{FakePhone, FakeUsbBus, Fault, PhoneOperation as Op};

    use crate::support::{GUARD, Watched, names, open, operations, phone, rules, states};

    /// The list of one zone, of the phone `One`, in `state`.
    fn one_zone_in(state: ZoneState, phone: &FakePhone, hold: bool) -> Watched {
        let bus = FakeUsbBus::new();
        if hold {
            bus.hold(phone);
        }
        let mut watched = Watched::new(&bus);
        bus.plug(phone);
        let zones = watched.until(|zones| !zones.is_empty());
        assert_eq!((names(&zones), states(&zones)), (vec!["One"], vec![state]));
        assert_eq!(zones[0].space, None);
        watched
    }

    #[test]
    fn a_locked_phone_is_one_zone_that_says_so() {
        let phone = phone("One").locked();
        one_zone_in(ZoneState::Locked, &phone, false).end(&[&phone]);
    }

    #[test]
    fn a_charging_phone_is_not_opened() {
        let phone = phone("One").charging();
        let watched = one_zone_in(ZoneState::Charging, &phone, false);

        assert_eq!(watched.bus.opened(&phone), 0);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_busy_phone_says_so() {
        let phone = phone("One");
        let watched = one_zone_in(ZoneState::Busy, &phone, true);

        assert_eq!(watched.bus.opened(&phone), 1, "another program's phone is not asked for twice");
        watched.end(&[&phone]);
    }

    #[test]
    fn a_silent_phone_says_so() {
        for operation in [Op::GetDeviceInfo, Op::OpenSession, Op::GetStorageIds, Op::GetStorageInfo] {
            let phone = phone("One");
            phone.fail(Fault::Silent { operation });
            one_zone_in(ZoneState::Silent, &phone, false).end(&[&phone]);
        }
    }

    #[test]
    fn a_phone_whose_storages_say_nothing_of_themselves_is_one_locked_zone() {
        let phone = phone("One").with_storage("Card", 1, 2, &[]);
        phone.fail_at(1, Fault::Refuse { operation: Op::GetStorageInfo, code: 0x2008 });
        phone.fail_at(2, Fault::Refuse { operation: Op::GetStorageInfo, code: 0x2008 });

        one_zone_in(ZoneState::Locked, &phone, false).end(&[&phone]);
    }

    #[test]
    fn a_phone_that_refuses_to_list_its_storages_is_one_locked_zone() {
        let phone = phone("One");
        phone.fail(Fault::Refuse { operation: Op::GetStorageIds, code: 0x2002 });

        one_zone_in(ZoneState::Locked, &phone, false).end(&[&phone]);
    }

    #[test]
    fn a_phone_unplugged_while_it_opens_is_never_listed() {
        for operation in [Op::GetDeviceInfo, Op::OpenSession, Op::GetStorageIds, Op::GetStorageInfo] {
            for phone in [phone("One"), phone("One").leaving_as_failed()] {
                let (bus, other) = (FakeUsbBus::new(), crate::support::phone("Other"));
                phone.fail(Fault::UnplugAfter { operation, bytes: 0 });
                let mut watched = Watched::new(&bus);

                bus.plug(&phone);
                bus.plug(&other);

                watched.until_named(&["Other — Internal"]);
                assert_eq!(watched.seen.len(), 1, "{operation:?}");
                watched.end(&[&phone, &other]);
            }
        }
    }

    #[test]
    fn nothing_is_tried_again_by_itself() {
        let (phone, other) = (phone("One"), phone("Other"));
        let mut watched = one_zone_in(ZoneState::Busy, &phone, true);

        watched.bus.let_go(&phone);
        watched.bus.plug(&other);

        watched.until_named(&["One", "Other — Internal"]);
        assert_eq!(watched.bus.opened(&phone), 1);
        watched.end(&[&phone, &other]);
    }

    #[test]
    fn no_folder_and_no_file_is_asked_at_a_plug() {
        let phone = phone("One");
        let mut watched = Watched::new(&FakeUsbBus::new());

        watched.bus.plug(&phone);

        watched.until_named(&["One — Internal"]);
        assert_eq!(operations(&phone), [Op::GetDeviceInfo, Op::OpenSession, Op::GetStorageIds, Op::GetStorageInfo]);
        watched.end(&[&phone]);
    }

    #[test]
    fn no_zone_and_no_debug_text_holds_the_serial_number() {
        let serial = Some("canary-7f3a");
        let ready = phone("One").with_serial(serial);
        let others = [phone("Two").locked(), phone("Three").charging(), phone("Four")].map(|it| it.with_serial(serial));
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.hold(&others[2]);
        for phone in [&ready, &others[0], &others[1], &others[2]] {
            watched.bus.plug(phone);
        }

        watched.until(|zones| zones.len() == 4);

        let said = format!("{:?} {:#?} {:?}", watched.zones(), watched.zones(), watched.seen);
        assert!(!said.contains("canary") && !said.contains("7f3a"), "the serial number is in a text");
        // The addresses of its functions are any hexadecimal digits, the number's last ones too, once in a while.
        assert!(!format!("{:?}", rules()).contains("canary"), "the serial number is in the rules' text");
        assert_eq!(format!("{:?}", watched.zones()), "PhoneZones { phones: 4, .. }");
        watched.end(&[&ready, &others[0], &others[1], &others[2]]);
    }

    #[test]
    fn a_key_not_listed_has_no_source() {
        let phone = phone("One");
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until_named(&["One — Internal"]);

        assert!(watched.zones().source(&ZoneKey::new("phone:0123456789abcdef:00010001")).is_none());
        watched.end(&[&phone]);
    }

    /// The phone leaves idle, then in the middle of a question; the lists say only that it is gone.
    fn leaves_in_silence(phone: &FakePhone) {
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(phone);
        watched.until_named(&["One — Internal"]);

        watched.bus.unplug(phone);
        watched.until_empty();
        watched.bus.plug(phone);
        watched.until_named(&["One — Internal"]);
        phone.fail(Fault::UnplugAfter { operation: Op::GetStorageInfo, bytes: 4 });
        phone.put_card_in("Card", 1, 2);
        watched.until_empty();

        assert!(watched.never(ZoneState::Silent) && watched.never(ZoneState::Locked), "{:?}", watched.seen);
        watched.end(&[phone]);
    }

    #[test]
    fn a_phone_that_leaves_as_failed_is_gone_and_never_silent() {
        leaves_in_silence(&phone("One").leaving_as_failed());
    }

    #[test]
    fn a_phone_that_leaves_as_gone_is_gone_the_same_way() {
        leaves_in_silence(&phone("One"));
    }

    #[test]
    fn late_storages_are_never_shown_as_locked() {
        let phone = phone("One").showing_storages_late();
        let mut watched = Watched::new(&FakeUsbBus::new());

        watched.bus.plug(&phone);

        watched.until_named(&["One — Internal"]);
        assert!(watched.never(ZoneState::Locked), "{:?}", watched.seen);
        watched.end(&[&phone]);
    }

    #[test]
    fn the_grace_is_two_waits_and_no_more() {
        // Static, as the waits are on a thread of the zones' own; no other test uses them.
        static WAITS: AtomicUsize = AtomicUsize::new(0);
        static MILLISECONDS: AtomicU64 = AtomicU64::new(0);
        let counted = HostRules {
            wait_event: |events, limit| {
                WAITS.fetch_add(1, Ordering::SeqCst);
                MILLISECONDS.fetch_add(u64::try_from(limit.as_millis()).unwrap(), Ordering::SeqCst);
                events.next(Duration::ZERO)
            },
            ..rules()
        };
        let phone = phone("One").locked();
        let mut watched = Watched::with_rules(&FakeUsbBus::new(), counted);

        watched.bus.plug(&phone);

        watched.until(|zones| states(zones) == [ZoneState::Locked]);
        assert_eq!((WAITS.load(Ordering::SeqCst), MILLISECONDS.load(Ordering::SeqCst)), (2, 500));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_session_that_goes_silent_turns_its_zones_into_one() {
        let phone = phone("One").with_storage("Card", 1, 2, &[]);
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until_named(&["One — Internal", "One — Card"]);

        phone.fail(Fault::Silent { operation: Op::GetStorageIds });
        phone.take_card_out("Card");

        let zones = watched.until_named(&["One"]);
        assert_eq!(states(&zones), [ZoneState::Silent]);
        assert_eq!(watched.bus.opened(&phone), 1, "nothing tries again by itself");
        watched.end(&[&phone]);
    }

    #[test]
    fn a_silent_phone_does_not_stop_the_next_one() {
        let (phone, other) = (phone("One"), phone("Other"));
        phone.fail(Fault::Silent { operation: Op::GetDeviceInfo });
        let bus = FakeUsbBus::new().with(&phone).with(&other);
        let mut watched = Watched::new(&bus);

        let zones = watched.until_named(&["One", "Other — Internal"]);

        assert_eq!(states(&zones), [ZoneState::Silent, ZoneState::Ready]);
        watched.end(&[&phone, &other]);
    }

    #[test]
    fn dropping_the_zones_closes_the_sessions() {
        let (phone, other) = (phone("One"), phone("Other").locked());
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.bus.plug(&other);
        watched.until_named(&["One — Internal", "Other"]);

        watched.end(&[&phone, &other]);

        for phone in [&phone, &other] {
            assert_eq!(operations(phone).last(), Some(&Op::CloseSession));
        }
    }

    #[test]
    fn opening_a_locked_phone_asks_once_and_says_locked() {
        let phone = phone("One").locked();
        let watched = one_zone_in(ZoneState::Locked, &phone, false);
        phone.forget_calls();

        assert_eq!(open(&watched, "One"), Err(SourceError::Locked));

        assert_eq!(operations(&phone), [Op::GetStorageIds]);
        assert_eq!(watched.bus.opened(&phone), 1, "in the session it has");
        watched.end(&[&phone]);
    }

    #[test]
    fn opening_a_locked_phone_that_leaves_to_come_back_still_says_locked() {
        for phone in [phone("One").locked(), phone("One").locked().leaving_as_failed()] {
            let mut watched = one_zone_in(ZoneState::Locked, &phone, false);
            let bus = watched.bus.clone();
            phone.when(Op::GetStorageIds, 1, move |phone| bus.allow_access(phone));

            assert_eq!(open(&watched, "One"), Err(SourceError::Locked));

            watched.until_named(&["One — Internal"]);
            assert!(watched.never(ZoneState::Silent), "{:?}", watched.seen);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn opening_a_busy_phone_says_busy_and_takes_nothing() {
        let phone = phone("One");
        let watched = one_zone_in(ZoneState::Busy, &phone, true);

        assert_eq!(open(&watched, "One"), Err(SourceError::Busy));

        assert_eq!((watched.bus.opened(&phone), operations(&phone)), (2, vec![]));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_charging_phone_says_charging() {
        let phone = phone("One").charging();
        let watched = one_zone_in(ZoneState::Charging, &phone, false);

        assert_eq!(open(&watched, "One"), Err(SourceError::Charging));

        assert_eq!(watched.bus.opened(&phone), 0);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_silent_phone_says_silent() {
        let phone = phone("One");
        phone.fail(Fault::Silent { operation: Op::GetDeviceInfo });
        let watched = one_zone_in(ZoneState::Silent, &phone, false);

        assert_eq!(open(&watched, "One"), Err(SourceError::Silent));

        assert_eq!(watched.bus.opened(&phone), 2, "opened anew, once");
        watched.end(&[&phone]);
    }

    #[test]
    fn a_cancelled_open_does_not_wait_for_the_phone() {
        let phone = phone("One").locked();
        let watched = one_zone_in(ZoneState::Locked, &phone, false);
        let (gate, token) = (phone.hold_at(Op::GetStorageIds), CancelToken::new());
        let source = watched.zones().source(&watched.list()[0].key).unwrap();
        let theirs = token.clone();
        let opening = std::thread::spawn(move || source.list("/".as_ref(), &theirs, &mut Vec::new()));
        assert!(gate.wait_until_reached());

        token.cancel();

        assert_eq!(opening.join().unwrap(), Err(SourceError::Cancelled));
        gate.open();
        watched.end(&[&phone]);
    }

    #[test]
    fn a_phone_unplugged_has_no_source() {
        for phone in [phone("One"), phone("One").charging()] {
            let mut watched = Watched::new(&FakeUsbBus::new());
            watched.bus.plug(&phone);
            let key = watched.until(|zones| !zones.is_empty())[0].key.clone();
            let before = watched.zones().source(&key).unwrap();

            watched.bus.unplug(&phone);
            watched.until_empty();

            assert!(watched.zones().source(&key).is_none());
            let answer = before.list("/".as_ref(), &CancelToken::new(), &mut Vec::new());
            assert_eq!(answer, Err(SourceError::Gone), "one asked for before");
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_locked_phone_that_left_before_the_open_still_says_locked() {
        let phone = phone("One").locked();
        let mut watched = one_zone_in(ZoneState::Locked, &phone, false);
        let source = watched.zones().source(&watched.list()[0].key).unwrap();

        watched.bus.unplug(&phone);
        watched.until_empty();

        let answer = source.list("/".as_ref(), &CancelToken::new(), &mut Vec::new());
        assert_eq!(answer, Err(SourceError::Locked), "it is being given its access");
        watched.end(&[&phone]);
    }

    #[test]
    fn nothing_asks_again_by_itself() {
        let (phone, other) = (phone("One").locked(), phone("Other"));
        let mut watched = one_zone_in(ZoneState::Locked, &phone, false);
        assert_eq!(open(&watched, "One"), Err(SourceError::Locked));
        let calls = phone.calls().len();

        watched.bus.plug(&other);

        watched.until_named(&["One", "Other — Internal"]);
        assert_eq!((phone.calls().len(), watched.bus.opened(&phone)), (calls, 1));
        watched.end(&[&phone, &other]);
    }

    #[test]
    fn a_seen_phone_has_no_folder_read_until_it_is_opened() {
        let phone = phone("One");
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until_named(&["One — Internal"]);

        assert!(!operations(&phone).contains(&Op::GetObjectHandles));

        assert_eq!(open(&watched, "One — Internal"), Ok(()));
        assert_eq!(operations(&phone).iter().filter(|operation| **operation == Op::GetObjectHandles).count(), 1);
        watched.end(&[&phone]);
    }

    #[test]
    fn an_open_after_the_end_says_gone() {
        let phone = phone("One").charging();
        let watched = one_zone_in(ZoneState::Charging, &phone, false);
        let source = watched.zones().source(&watched.list()[0].key).unwrap();

        watched.end(&[&phone]);

        assert_eq!(source.list("/".as_ref(), &CancelToken::new(), &mut Vec::new()), Err(SourceError::Gone));
    }

    #[test]
    fn a_phone_that_hangs_holds_the_end_for_no_longer_than_its_limit() {
        let (phone, bus) = (phone("One"), FakeUsbBus::new());
        let (end, ended) = mpsc::channel();
        let gate = phone.hold_at(Op::GetDeviceInfo);
        let zones = PhoneZones::new(Arc::new(Used(bus.clone(), Dropped(end))), rules());
        bus.plug(&phone);
        assert!(gate.wait_until_reached());

        // Each returns though the phone never answers; the drop does not wait once more.
        zones.close(Duration::ZERO);
        drop(zones);

        assert!(ended.try_recv().is_err(), "the thread is still there");
        gate.open();
        ended.recv_timeout(GUARD).unwrap();
        phone.assert_kept();
    }

    /// Says when it is dropped.
    struct Dropped(mpsc::Sender<()>);

    impl Drop for Dropped {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }

    #[test]
    fn dropping_them_in_the_middle_of_an_opening_ends() {
        let (phone, bus) = (phone("One"), FakeUsbBus::new());
        let (reached, opening) = mpsc::channel();
        let (dropped, going) = mpsc::channel();
        phone.when(Op::GetDeviceInfo, 1, move |_| {
            reached.send(()).unwrap();
            // The zones let go of their watcher as their drop begins.
            going.recv_timeout(GUARD).unwrap();
        });
        let zones = PhoneZones::new(Arc::new(bus.clone()), rules());
        let held = Dropped(dropped);
        zones.watch(Box::new(move || {
            let _ = &held;
        }));
        bus.plug(&phone);
        opening.recv_timeout(GUARD).unwrap();

        drop(zones);

        assert_eq!(operations(&phone), [Op::GetDeviceInfo], "the opening went on");
        phone.assert_kept();
    }

    #[test]
    fn dropping_them_ends_a_reading_of_the_storages_under_way() {
        let (phone, bus) = (phone("One"), FakeUsbBus::new());
        let (dropped, going) = mpsc::channel();
        let (reached, reading) = mpsc::channel();
        let (listed, ready) = mpsc::channel();
        let zones = PhoneZones::new(Arc::new(bus.clone()), rules());
        let held = Dropped(dropped);
        zones.watch(Box::new(move || {
            let _ = &held;
            let _ = listed.send(());
        }));
        bus.plug(&phone);
        ready.recv_timeout(GUARD).unwrap();
        phone.when(Op::GetStorageIds, 1, move |_| {
            reached.send(()).unwrap();
            // The zones let go of their watcher as their drop begins.
            going.recv_timeout(GUARD).unwrap();
        });
        phone.put_card_in("Card", 1, 2);
        reading.recv_timeout(GUARD).unwrap();

        drop(zones);

        assert_eq!(operations(&phone).last(), Some(&Op::GetStorageIds), "the reading went on");
        phone.assert_kept();
    }

    /// A bus that says when its last user is gone.
    struct Used(FakeUsbBus, #[expect(dead_code, reason = "only its drop counts")] Dropped);

    impl UsbBus for Used {
        fn phones(&self) -> Vec<UsbPhone> {
            self.0.phones()
        }

        fn watch(&self, changed: Box<dyn Fn() + Send + Sync>) {
            self.0.watch(changed);
        }

        fn look_again(&self) {
            self.0.look_again();
        }

        fn open(&self, phone: UsbId) -> Result<(Box<dyn UsbLink>, Box<dyn UsbEvents>), UsbError> {
            self.0.open(phone)
        }
    }

    #[test]
    fn dropping_them_from_the_watcher_ends() {
        let (phone, bus) = (phone("One"), FakeUsbBus::new());
        let (end, ended) = mpsc::channel();
        let zones = Arc::new(PhoneZones::new(Arc::new(Used(bus.clone(), Dropped(end))), rules()));
        let (weak, last) = (Arc::downgrade(&zones), Mutex::new(Some(Arc::clone(&zones))));
        let (count, dropped) = mpsc::channel();
        zones.watch(Box::new(move || {
            drop(last.lock().unwrap().take());
            count.send(weak.strong_count()).unwrap();
        }));
        drop(zones);

        bus.plug(&phone);

        assert_eq!(dropped.recv_timeout(GUARD), Ok(0), "the watcher had the last of them");
        ended.recv_timeout(GUARD).unwrap();
        assert_eq!(operations(&phone).last(), Some(&Op::CloseSession));
        phone.assert_kept();
    }

    #[test]
    fn the_watcher_is_not_called_after_the_drop() {
        let (phone, bus) = (phone("One"), FakeUsbBus::new());
        let zones = PhoneZones::new(Arc::new(bus.clone()), rules());
        let (call, calls) = mpsc::channel();
        zones.watch(Box::new(move || call.send(()).unwrap()));

        drop(zones);
        bus.plug(&phone);

        assert_eq!(calls.recv_timeout(GUARD), Err(mpsc::RecvTimeoutError::Disconnected));
        assert_eq!(bus.opened(&phone), 0);
        phone.assert_kept();
    }
}

mod positive {
    use std::sync::Arc;

    use std::time::Duration;

    use commander_core::{ByteSize, SourceError, Space, ZoneKind, ZoneState};
    use commander_testing::{FakeUsbBus, PhoneOperation as Op};

    use crate::support::{GUARD, Watched, keys, names, open, operations, phone, states};

    #[test]
    fn opening_an_unlocked_phone_answers_and_lists_its_storages() {
        let phone = phone("One").with_storage("Card", 1, 2, &[]).locked();
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until(|zones| states(zones) == [ZoneState::Locked]);
        phone.without_events();
        watched.bus.unlock(&phone);

        assert_eq!(open(&watched, "One"), Err(SourceError::Answered));

        assert_eq!(names(&watched.list()), ["One — Internal", "One — Card"], "they are listed before the answer");
        assert_eq!(watched.bus.opened(&phone), 1);
        watched.end(&[&phone]);
    }

    #[test]
    fn opening_a_phone_that_is_free_again_answers() {
        let phone = phone("One");
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.hold(&phone);
        watched.bus.plug(&phone);
        watched.until(|zones| states(zones) == [ZoneState::Busy]);
        watched.bus.let_go(&phone);

        assert_eq!(open(&watched, "One"), Err(SourceError::Answered));

        assert_eq!(names(&watched.list()), ["One — Internal"]);
        watched.end(&[&phone]);
    }

    #[test]
    fn closing_them_says_goodbye_to_the_phone() {
        let phone = phone("One");
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until_named(&["One — Internal"]);

        watched.zones().close(GUARD);

        assert_eq!(operations(&phone).last(), Some(&Op::CloseSession), "before it returned");
        watched.zones().close(Duration::ZERO);
        watched.end(&[&phone]);
    }

    #[test]
    fn each_storage_is_a_zone_with_its_name_and_space() {
        let phone = phone("One").with_storage("Card", 1, 2, &[]);
        let mut watched = Watched::new(&FakeUsbBus::new());

        watched.bus.plug(&phone);

        let zones = watched.until_named(&["One — Internal", "One — Card"]);
        for (zone, free, total) in [(&zones[0], 100, 200), (&zones[1], 1, 2)] {
            assert_eq!((zone.kind, zone.state, zone.root.to_str()), (ZoneKind::Phone, ZoneState::Ready, Some("/")));
            assert_eq!(zone.space, Some(Space { free: ByteSize::new(free), total: ByteSize::new(total) }));
        }
        assert!(zones[0].key.as_str().ends_with(":00010001") && zones[1].key.as_str().ends_with(":00020001"));
        watched.end(&[&phone]);
    }

    #[test]
    fn two_phones_are_there_at_once() {
        let (one, two) = (phone("One").like_the_first(), phone("Two"));
        let mut watched = Watched::new(&FakeUsbBus::new());

        watched.bus.plug(&one);
        watched.bus.plug(&two);

        watched.until_named(&["One — Internal", "Two — Internal"]);
        watched.bus.unplug(&one);
        watched.until_named(&["Two — Internal"]);
        watched.end(&[&one, &two]);
    }

    #[test]
    fn two_phones_of_one_name_are_told_apart() {
        let (one, two) = (phone("One").with_serial(Some("S1")), phone("One").with_serial(Some("S2")));
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&one);
        watched.bus.plug(&two);

        let zones = watched.until_named(&["One — Internal", "One (2) — Internal"]);

        assert_ne!(zones[0].key, zones[1].key);
        assert!(!zones[1].key.as_str().contains('#'), "two serial numbers are two keys by themselves");
        watched.bus.unplug(&one);
        watched.until_named(&["One (2) — Internal"]);
        watched.end(&[&one, &two]);
    }

    #[test]
    fn a_phone_without_a_serial_number_has_another_key_at_each_plug() {
        let (one, two) = (phone("One").with_serial(None), phone("One").with_serial(None));
        let mut watched = Watched::new(&FakeUsbBus::new());
        let mut seen = Vec::new();
        for phone in [&one, &two, &one] {
            watched.bus.plug(phone);
            seen.push(keys(&watched.until_named(&["One — Internal"])).join(""));
            watched.bus.unplug(phone);
            watched.until_empty();
        }

        assert!(seen[0] != seen[1] && seen[1] != seen[2] && seen[0] != seen[2], "{seen:?}");
        watched.end(&[&one, &two]);
    }

    #[test]
    fn two_phones_of_one_serial_number_have_two_keys() {
        let (one, two) = (phone("One").with_serial(Some("S1")), phone("Two").with_serial(Some("S1")));
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&one);
        watched.bus.plug(&two);

        let zones = watched.until_named(&["One — Internal", "Two — Internal"]);

        let first = zones[0].key.as_str().strip_suffix(":00010001").unwrap();
        assert_eq!(zones[1].key.as_str(), format!("{first}#2:00010001"));
        watched.end(&[&one, &two]);
    }

    #[test]
    fn unlocking_brings_the_storages() {
        let phone = phone("One").locked();
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until(|zones| states(zones) == [ZoneState::Locked]);

        watched.bus.unlock(&phone);

        watched.until_named(&["One — Internal"]);
        assert_eq!(watched.bus.opened(&phone), 1, "in the same session");
        watched.end(&[&phone]);
    }

    #[test]
    fn allowing_access_puts_the_storages_in_the_locked_zones_place() {
        let phone = phone("One").like_the_first().locked();
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until(|zones| states(zones) == [ZoneState::Locked]);

        // `allow_access`, each half waited for.
        watched.bus.unplug(&phone);
        watched.until_empty();
        watched.bus.unlock(&phone);
        watched.bus.plug(&phone);
        watched.until_named(&["One — Internal"]);

        let seen: Vec<Vec<&str>> = watched.seen.iter().map(|zones| names(zones)).collect();
        assert_eq!(seen, [vec!["One"], vec![], vec!["One — Internal"]]);
        watched.end(&[&phone]);
    }

    #[test]
    fn allowing_access_in_one_go_shows_nothing_wrong_on_the_way() {
        let phone = phone("One").like_the_first().locked();
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        let locked = watched.until(|zones| states(zones) == [ZoneState::Locked]);

        watched.bus.allow_access(&phone);

        let ready = watched.until_named(&["One — Internal"]);
        // Both changes may be heard as one, so the empty list between them may not be seen.
        assert!(watched.seen.iter().all(|zones| zones.is_empty() || *zones == locked || *zones == ready));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_storage_that_comes_and_goes_changes_the_list() {
        let phone = phone("One");
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until_named(&["One — Internal"]);

        phone.put_card_in("Card", 1, 2);
        watched.until_named(&["One — Internal", "One — Card"]);
        phone.take_card_out("Card");
        watched.until_named(&["One — Internal"]);
        phone.take_card_out("Internal");
        let zones = watched.until_named(&["One"]);

        assert_eq!(states(&zones), [ZoneState::Locked]);
        watched.end(&[&phone]);
    }

    #[test]
    fn unplugging_takes_the_zones_away() {
        let phone = phone("One").with_storage("Card", 1, 2, &[]);
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        watched.until_named(&["One — Internal", "One — Card"]);

        watched.bus.unplug(&phone);

        watched.until_empty();
        assert_eq!(watched.seen.len(), 2);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_replugged_phone_has_its_keys_again() {
        let phone = phone("One");
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        let before = watched.until_named(&["One — Internal"]);

        watched.bus.unplug(&phone);
        watched.until_empty();
        watched.bus.plug(&phone);

        let after = watched.until_named(&["One — Internal"]);
        assert_eq!(keys(&after), keys(&before));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_phone_there_at_the_start_is_seen() {
        let phone = phone("One");
        let mut watched = Watched::new(&FakeUsbBus::new().with(&phone));

        watched.until_named(&["One — Internal"]);
        watched.end(&[&phone]);
    }

    #[test]
    fn the_watcher_may_read_the_list_it_was_called_about() {
        let phone = phone("One");
        let bus = FakeUsbBus::new();
        let mut watched = Watched::on(&bus, Arc::new(bus.clone()), crate::support::rules());

        bus.plug(&phone);

        // `Watched` reads it inside the call.
        let read = watched.until(|zones| !zones.is_empty());
        assert_eq!(read, watched.list());
        watched.end(&[&phone]);
    }
}
