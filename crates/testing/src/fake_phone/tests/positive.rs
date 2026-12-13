use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use commander_core::{CancelToken, PhoneInterface, UsbBus, UsbError};

use super::hand::{
    Hand, NAME, NOW, OK, REFUSED, ROOT, SIZE, STORAGE, container, made, object_info, phone, string, u32_at, with,
};
use crate::{
    FakePhone, FakeUsbBus, Fault, LeftoverActs, Node, PhoneCall, PhoneOperation as Op, hex_fixture, phone_byte,
};

const GIB: u64 = 1 << 30;
/// 2026-01-02 03:04:05 UTC, the date of every node.
const NODE_DATE: u64 = 1_767_323_045;
/// 2026-06-01 00:00:00 UTC, the phone's own.
const PHONE_DATE: u64 = 1_780_272_000;

fn fixture(name: &str) -> Vec<u8> {
    hex_fixture(name).unwrap()
}

/// The paths of the first storage and their dates.
fn dates(phone: &FakePhone) -> Vec<(String, u64)> {
    phone.objects("Internal").into_iter().map(|object| (object.path, object.modified.secs())).collect()
}

#[test]
fn the_device_info_is_the_fixture() {
    let mut hand = Hand::claiming(&phone());
    hand.command_as(0, Op::GetDeviceInfo, &[]).unwrap();
    assert_eq!(hand.phase().0, fixture("data-device-info"));
    assert_eq!(hand.answer(), (OK, vec![]));
    hand.kept_the_rules();

    let shown = hand.bus.phones().remove(0);
    assert_eq!((shown.maker.as_deref(), shown.model.as_deref()), (Some("Fake"), Some("My phone")));
    assert_eq!((shown.serial.as_deref(), shown.shows), (Some("FAKE-My phone"), PhoneInterface::Files { number: 0 }));
    assert_eq!(format!("{:?}", hand.phone.clone()), "FakePhone(\"My phone\")");
}

#[test]
fn the_session_is_opened_by_the_fixture() {
    let mut hand = Hand::claiming(&phone());
    hand.link.send(&fixture("command-open-session"), NOW).unwrap();
    assert_eq!(hand.answer(), (OK, vec![]));
}

#[test]
fn the_storage_is_the_fixture() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.read(Op::GetStorageIds, &[]).0, fixture("data-storage-ids"));

    let mut expected = fixture("data-storage-info");
    expected.truncate(expected.len() - string("FAKE-VOLUME").len());
    expected.push(0);
    assert_eq!(hand.read(Op::GetStorageInfo, &[STORAGE]).0, expected);

    let first = FakePhone::new("x").like_the_first().with_storage(&"x".repeat(20), 32_000_000_000, 64_000_000_000, &[]);
    let mut hand = Hand::opened(&first);
    hand.read(Op::GetStorageIds, &[]);
    assert_eq!(hand.read(Op::GetStorageInfo, &[STORAGE]).0, fixture("recorded-storage-info"));
}

#[test]
fn the_handles_and_the_info_are_the_fixtures() {
    let mut hand = Hand::opened(&with(&[Node::Folder("a"), Node::Folder("b")]));
    assert_eq!(hand.read(Op::GetObjectHandles, &[STORAGE, 0, ROOT]).0, fixture("data-object-handles"));

    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.read(Op::GetObjectInfo, &[1]).0, fixture("data-object-info-folder"));
    assert_eq!(hand.read(Op::GetObjectInfo, &[2]).0, fixture("data-object-info"));

    let mut hand = Hand::opened(&with(&[Node::Folder("DCIM"), Node::File("DCIM/film.bin", 5 * GIB)]));
    assert_eq!(hand.read(Op::GetObjectInfo, &[2]).0, fixture("data-object-info-over-4-gib"));
    assert_eq!(hand.read(Op::GetPropertyValue, &[2, SIZE]).0, fixture("data-size"));
}

#[test]
fn a_size_is_said_by_the_info_below_4_gib_alone() {
    let limit = u64::from(u32::MAX);
    let mut hand = Hand::opened(&with(&[Node::File("a", limit - 1), Node::File("b", limit)]));
    for (handle, size, said) in [(1, limit - 1, u32::MAX - 1), (2, limit, u32::MAX)] {
        assert_eq!(u32_at(&hand.read(Op::GetObjectInfo, &[handle]).0, 8), said);
        assert_eq!(hand.read(Op::GetPropertyValue, &[handle, SIZE]).0, size.to_le_bytes());
    }
}

#[test]
fn the_property_list_is_the_fixture() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.read(Op::GetPropertyList, &[1, 0, NAME, 0, 1]).0, fixture("data-property-list"));
    let (own, _) = hand.read(Op::GetPropertyList, &[1, 0, NAME, 0, 0]);
    assert_eq!((u32_at(&own, 0), &own[4..]), (1, &fixture("data-property-list")[4..][..19]));
    let (named, _) = hand.read(Op::GetPropertiesSupported, &[0x3000]);
    assert!(named.windows(2).any(|pair| pair == [0x04, 0xDC]));
}

/// The folder the writing probe made on the first phone: the same handles, names and sizes.
fn recorded_phone() -> FakePhone {
    let fillers: Vec<String> = (1..=21).map(|number| format!("filler {number}")).collect();
    let mut nodes: Vec<Node<'_>> = fillers.iter().map(|path| Node::Folder(path)).collect();
    nodes.insert(0x11, Node::Folder("probe"));
    nodes.push(Node::Folder("probe/recorded"));
    nodes.push(Node::File("probe/recorded/one.bin", 16));
    nodes.push(Node::File("probe/recorded/two.bin", 17));
    nodes.push(Node::File("probe/recorded/three.bin", 18));
    with(&nodes).like_the_first()
}

#[test]
fn a_phone_like_the_first_lists_a_folder_as_the_first_did() {
    let mut hand = Hand::opened(&recorded_phone());
    hand.read(Op::GetStorageIds, &[]);

    assert_eq!(hand.read(Op::GetObjectHandles, &[STORAGE, 0, 0x17]).0, fixture("recorded-handles"));
    assert_eq!(hand.read(Op::GetObjectInfo, &[0x17]).0, fixture("recorded-object-info-folder"));
    assert_eq!(hand.read(Op::GetObjectInfo, &[0x18]).0, fixture("recorded-object-info"));
    for (property, name) in [(0xDC02, "format"), (SIZE, "size"), (NAME, "name"), (0xDC09, "date")] {
        let (list, _) = hand.read(Op::GetPropertyList, &[0x17, 0, property, 0, 1]);
        assert_eq!(list, fixture(&format!("recorded-prop-list-{name}")), "{name}");
    }
    hand.kept_the_rules();
}

#[test]
fn a_big_file_is_read_at_an_offset_without_its_bytes() {
    let mut hand = Hand::opened(&with(&[Node::File("film.bin", 5 * GIB)]));
    for (offset, most, came) in [(0, 10, 10), (4 * GIB + 7, 1000, 1000), (5 * GIB - 3, 500, 3), (5 * GIB, 9, 0)] {
        let (low, high) = (u32::try_from(offset % (1 << 32)).unwrap(), u32::try_from(offset >> 32).unwrap());
        let (bytes, answer) = hand.read(Op::GetPartialObject64, &[1, low, high, most]);
        assert_eq!(answer, (OK, vec![came]));
        let expected: Vec<u8> = (offset..offset + u64::from(came)).map(|at| phone_byte("My phone", 1, at)).collect();
        assert_eq!(bytes, expected, "at {offset}");
    }
    hand.command(Op::GetObject, &[1]).unwrap();
    assert_eq!(hand.receive(512).unwrap()[..8], fixture("data-header-long")[..8]);
}

#[test]
fn a_file_is_whole_across_the_seams_of_its_blocks() {
    const SENT: usize = 512 * 1024;
    const READ: u32 = 4 * 1024 * 1024;
    let length = READ + 1000;
    let phone = with(&[]).with_storage("Card", 1 << 30, 1 << 30, &[Node::File("film", length.into())]);
    let mut hand = Hand::opened(&phone);
    let bytes = made(1, length.into());
    assert_eq!(hand.write(Op::SendObjectInfo, &[0x0002_0001, ROOT], &object_info(0x3000, length, "new", "")).0, OK);
    hand.command(Op::SendObject, &[]).unwrap();
    for block in container(2, Op::SendObject.code(), hand.transaction, &bytes).chunks(SENT) {
        hand.link.send(block, NOW).unwrap();
    }
    assert_eq!(hand.answer().0, OK);
    assert_eq!(phone.content("Card/new").unwrap(), bytes);
    assert!(phone.holds("Card/new", length.into(), |offset| phone_byte("My phone", 1, offset)));

    for handle in [1, 2] {
        let mut read = Vec::new();
        while read.len() < bytes.len() {
            let at = u32::try_from(read.len()).unwrap();
            read.extend(hand.read(Op::GetPartialObject64, &[handle, at, 0, READ]).0);
        }
        assert!(read == bytes, "the file {handle}");
    }
    hand.kept_the_rules();
}

#[test]
fn a_phone_can_stay_busy_after_a_cancel() {
    let mut hand = Hand::opened(&phone().busy_after_a_cancel(3));
    hand.command(Op::GetObject, &[2]).unwrap();
    hand.link.cancel(hand.transaction, NOW).unwrap();
    let answers: Vec<u16> = (0..5).map(|_| hand.link.status(NOW).unwrap()).collect();
    assert_eq!(answers, [0x2019, 0x2019, 0x2019, OK, OK]);
}

#[test]
fn a_sent_file_is_there_with_its_date() {
    for (date, secs) in [
        ("20200102T030405Z", 1_577_934_245),
        ("20200102T030405", 1_577_934_245),
        ("20200102T030405.0+0130", 1_577_934_245),
        ("", PHONE_DATE),
        ("no date", PHONE_DATE),
    ] {
        let mut hand = Hand::opened(&phone());
        assert_eq!(hand.announce(1, "new.bin", 5, date), (OK, vec![STORAGE, 1, 3]));
        assert_eq!(hand.write(Op::SendObject, &[], b"hello"), (OK, vec![]));

        assert_eq!(hand.whole(3), b"hello");
        assert_eq!(hand.phone.content("Internal/DCIM/new.bin").unwrap(), b"hello");
        assert_eq!(dates(&hand.phone)[2], ("DCIM/new.bin".to_owned(), secs), "{date}");
        assert_eq!(hand.event(), None, "the client's own acts queue none");
        hand.kept_the_rules();
    }
}

#[test]
fn a_file_at_the_root_says_0_for_its_parent_and_a_folder_is_made_at_once() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.announce(ROOT, "new.bin", 0, ""), (OK, vec![STORAGE, 0, 3]));
    assert_eq!(hand.write(Op::SendObject, &[], &[]).0, OK);
    let folder = object_info(0x3001, 0, "new", "");
    assert_eq!(hand.write(Op::SendObjectInfo, &[STORAGE, ROOT], &folder), (OK, vec![STORAGE, 0, 4]));
    assert_eq!(hand.phone.objects("Internal").iter().filter(|object| object.size.is_none()).count(), 2);
    assert_eq!(hand.handles(4), [] as [u32; 0]);
}

#[test]
fn a_dropped_date_is_the_phones() {
    let mut hand = Hand::opened(&phone().dropping_dates());
    assert_eq!(hand.announce(ROOT, "new.bin", 0, "20200102T030405Z").0, OK);
    assert_eq!(hand.write(Op::SendObject, &[], &[]).0, OK);
    assert_eq!(
        dates(&hand.phone),
        [("DCIM".into(), NODE_DATE), ("DCIM/a.jpg".into(), NODE_DATE), ("new.bin".into(), PHONE_DATE)]
    );
}

#[test]
fn a_date_is_said_in_the_phones_time_zone() {
    for (minutes, said) in [(330, "20260102T083405"), (-300, "20260101T220405")] {
        let mut hand = Hand::opened(&phone().in_time_zone(minutes));
        assert_eq!(hand.read(Op::GetPropertyValue, &[2, 0xDC09]).0, string(said));
    }
}

#[test]
fn a_deleted_folder_takes_everything_in_it() {
    let nodes = [Node::File("a/b/c.bin", 7), Node::File("a/d.bin", 8), Node::File("e.bin", 9)];
    let mut hand = Hand::opened(&with(&nodes));
    assert_eq!(hand.ask(Op::DeleteObject, &[1]), (OK, vec![]));
    assert_eq!(hand.handles(ROOT), [5]);
    assert_eq!(hand.phone.objects("Internal").len(), 1);
    let (info, _) = hand.read(Op::GetStorageInfo, &[STORAGE]);
    assert_eq!(u32_at(&info, 14), 999_997 + 15, "their space is free");
}

#[test]
fn a_rename_and_a_move_keep_the_handle() {
    let phone = with(&[Node::File("a/one", 5), Node::Folder("b")]).with_storage("Card", 100, 100, &[]);
    let mut hand = Hand::opened(&phone);
    assert_eq!(hand.rename(2, "two"), OK);
    assert_eq!(hand.ask(Op::MoveObject, &[1, STORAGE, 3]).0, OK);
    assert_eq!(hand.phone.content("Internal/b/a/two").unwrap().len(), 5);
    assert_eq!((hand.handles(3), hand.handles(1)), (vec![1], vec![2]));

    assert_eq!(hand.ask(Op::MoveObject, &[1, 0x0002_0001, 0]).0, OK);
    assert_eq!(hand.phone.content("Card/a/two").unwrap().len(), 5);
    assert_eq!(hand.whole(2).len(), 5);
}

#[test]
fn an_edit_writes_at_its_offset() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.ask(Op::BeginEditObject, &[2]).0, OK);
    assert_eq!(hand.write(Op::SendPartialObject, &[2, 2, 0, 4], b"wxyz").0, OK);
    assert_eq!(hand.write(Op::SendPartialObject, &[2, 1, 0, 1], b"-").0, OK);
    assert_eq!(hand.write(Op::SendPartialObject, &[2, 7, 0, 1], b"-").0, REFUSED, "a hole");
    assert_eq!(hand.whole(2), [made(2, 1)[0], b'-', b'w', b'x', b'y', b'z']);
    assert_eq!(hand.ask(Op::TruncateObject, &[2, 4, 0]).0, OK);
    assert_eq!(hand.ask(Op::EndEditObject, &[2]).0, OK);
    assert_eq!(hand.whole(2), [made(2, 1)[0], b'-', b'w', b'x']);
    assert_eq!(dates(&hand.phone)[1].1, PHONE_DATE);
    assert_eq!(hand.write(Op::SendPartialObject, &[2, 0, 0, 1], b"-").0, REFUSED, "it ended");
    hand.kept_the_rules();
}

#[test]
fn a_file_of_zeros_past_4_gib_costs_nothing() {
    let nodes = [Node::File("a.bin", 3)];
    let phone = FakePhone::new("x").with_storage("Internal", 1 << 33, 1 << 34, &nodes);
    let mut hand = Hand::opened(&phone.with_zeros("Internal/a.bin", (1 << 32) + 5));

    assert_eq!(hand.read(Op::GetPartialObject64, &[1, 3, 1, 9]), (vec![0; 2], (OK, vec![2])));
    hand.kept_the_rules();
}

#[test]
fn a_split_header_comes_alone() {
    let mut hand = Hand::opened(&phone().splitting_headers());
    hand.command(Op::GetObject, &[2]).unwrap();
    assert_eq!(hand.receive(1024).unwrap(), container(2, 0x1009, 1, &made(2, 3))[..12]);
    assert_eq!(hand.receive(1024).unwrap(), made(2, 3));
    assert_eq!(hand.answer().0, OK);
}

#[test]
fn an_empty_packet_waits_for_its_own_receive() {
    let nodes = [Node::File("b.bin", 1024 - 12)];
    let mut hand = Hand::opened(&with(&nodes));
    hand.command(Op::GetObject, &[1]).unwrap();
    assert_eq!(hand.receive(1024).unwrap().len(), 1024);
    assert_eq!(hand.receive(512).unwrap().len(), 0);
    assert_eq!(hand.answer().0, OK);

    let mut hand = Hand::opened(&with(&nodes).without_empty_packets());
    hand.command(Op::GetObject, &[1]).unwrap();
    assert_eq!(hand.receive(1024).unwrap().len(), 1024);
    assert_eq!(hand.answer().0, OK);

    // Asked for more than the phase, the answer is swallowed with the data.
    hand.command(Op::GetObject, &[1]).unwrap();
    assert_eq!(hand.receive(2048).unwrap().len(), 1024 + 12);
}

#[test]
fn a_cancel_brings_the_phone_back() {
    let mut hand = Hand::opened(&with(&[Node::File("b.bin", 5000)]));
    hand.command(Op::GetObject, &[1]).unwrap();
    hand.receive(512).unwrap();
    hand.link.cancel(hand.transaction, NOW).unwrap();
    assert_eq!(hand.receive(512), Err(UsbError::TimedOut), "no response");
    assert_eq!((hand.link.status(NOW), hand.link.status(NOW)), (Ok(0x2019), Ok(OK)));

    assert_eq!(hand.announce(ROOT, "new.bin", 1000, "").0, OK);
    hand.command(Op::SendObject, &[]).unwrap();
    let start = container(2, 0x100D, hand.transaction, &[7; 1000]);
    hand.link.send(&start[..512], NOW).unwrap();
    hand.link.cancel(hand.transaction, NOW).unwrap();
    assert_eq!((hand.link.status(NOW), hand.link.status(NOW)), (Ok(0x2019), Ok(OK)));
    assert_eq!(hand.handles(ROOT), [1], "the same session, and nothing of the send");
    hand.kept_the_rules();
}

#[test]
fn unlocking_sends_an_event_for_each_storage() {
    let phone = phone().with_storage("Card", 1, 1, &[]).locked();
    let mut hand = Hand::opened(&phone);
    let id = hand.bus.phones()[0].id;
    hand.bus.unlock(&phone);

    let bytes = hand.events.next(NOW).unwrap().unwrap();
    assert_eq!(bytes, fixture("event-storage-added"));
    assert_eq!((hand.event(), hand.event()), (Some((0x4004, 0x0002_0001)), None));
    assert_eq!(hand.read(Op::GetStorageIds, &[]).0.len(), 12);
    assert_eq!(hand.bus.phones()[0].id, id);
}

#[test]
fn late_storages_come_with_their_event() {
    let mut hand = Hand::opened(&phone().showing_storages_late());
    for _ in 0..2 {
        assert_eq!(hand.event(), None);
        assert_eq!(hand.ask(Op::GetStorageInfo, &[STORAGE]).0, 0x2008);
        assert_eq!(hand.read(Op::GetStorageIds, &[]).0, [0; 4]);
        assert_eq!(hand.event(), Some((0x4004, STORAGE)));
        assert_eq!(hand.read(Op::GetStorageIds, &[]).0, fixture("data-storage-ids"));
        assert_eq!(hand.ask(Op::CloseSession, &[]).0, OK);
        assert_eq!(hand.open_session().0, OK);
    }
}

#[test]
fn allowing_access_plugs_it_in_anew_with_its_storages() {
    let phone = phone().locked();
    let mut hand = Hand::opened(&phone);
    let id = hand.bus.phones()[0].id;
    let changes = watched(&hand.bus);
    hand.bus.allow_access(&phone);

    assert_eq!(*changes.lock().unwrap(), [0, 1], "it leaves, then it is there");
    assert_ne!(hand.bus.phones()[0].id, id);
    assert_eq!(hand.receive(512), Err(UsbError::Gone));
    let mut hand = hand.claimed_again();
    assert_eq!(hand.open_session().0, OK);
    assert_eq!(hand.read(Op::GetStorageIds, &[]).0, fixture("data-storage-ids"));
}

#[test]
fn events_fail_once_and_the_phone_stays() {
    let phone = phone();
    let mut hand = Hand::opened(&phone);

    phone.fail_events();

    assert_eq!(phone.unused_cues().len(), 1);
    assert_eq!(hand.events.next(Duration::ZERO), Err(UsbError::Stalled));
    assert_eq!(hand.events.next(Duration::ZERO), Ok(None));
    assert_eq!(hand.bus.phones().len(), 1);
    assert_eq!(hand.ask(Op::CloseSession, &[]).0, OK);
}

#[test]
fn a_card_comes_and_goes_with_its_events() {
    let phone = phone();
    let mut hand = Hand::opened(&phone);
    let ids = |hand: &mut Hand| hand.read(Op::GetStorageIds, &[]).0;
    let before = ids(&mut hand);

    phone.put_card_in("Travel", 5, 9);
    let (code, card) = hand.event().unwrap();
    assert_eq!(code, 0x4004);
    assert_eq!(ids(&mut hand)[0], before[0] + 1);
    phone.add_on_phone("Travel", Node::File("a.jpg", 3));
    phone.take_card_out("Travel");
    assert_eq!(hand.event().map(|event| event.0), Some(0x4002));
    assert_eq!(hand.event(), Some((0x4005, card)));
    assert_eq!(ids(&mut hand), before);
    phone.put_card_in("Travel", 5, 9);
    assert_eq!(hand.event(), Some((0x4004, card)), "the slot is free again");
    assert_eq!(phone.objects("Travel"), []);
}

/// How many phones the watcher saw at each change.
fn watched(bus: &FakeUsbBus) -> Arc<Mutex<Vec<usize>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (theirs, inner) = (Arc::clone(&seen), bus.clone());
    bus.watch(Box::new(move || theirs.lock().unwrap().push(inner.phones().len())));
    seen
}

#[test]
fn plugging_and_unplugging_call_the_watcher() {
    let (phone, other) = (phone(), FakePhone::new("Other"));
    let bus = FakeUsbBus::new().with(&phone);
    let changes = watched(&bus);

    bus.plug(&phone);
    bus.hold(&phone);
    bus.unlock(&phone);
    assert_eq!(*changes.lock().unwrap(), [] as [usize; 0]);
    bus.plug(&other);
    bus.replug(&phone);
    bus.unplug(&other);
    bus.unplug(&other);
    assert_eq!(*changes.lock().unwrap(), [2, 1, 2, 1]);

    bus.let_go(&phone);
    let mut hand = Hand::claiming_on(bus.clone(), &phone);
    phone.fail(Fault::UnplugAfter { operation: Op::GetStorageIds, bytes: 0 });
    assert_eq!(hand.command(Op::GetStorageIds, &[]), Err(UsbError::Gone));
    assert_eq!(*changes.lock().unwrap(), [2, 1, 2, 1, 0], "a fault that unplugs says so");
}

#[test]
fn dropping_the_link_wakes_the_events() {
    let Hand { link, mut events, .. } = Hand::opened(&phone());
    let (about_to_wait, ready) = mpsc::channel();
    let waiting = thread::spawn(move || {
        about_to_wait.send(()).unwrap();
        events.next(Duration::MAX)
    });
    ready.recv().unwrap();

    drop(link);

    assert_eq!(waiting.join().unwrap(), Err(UsbError::Gone));
}

#[test]
fn an_event_and_an_unplug_wake_the_events() {
    /// Only for a fake that never wakes them.
    const GUARD: Duration = Duration::from_secs(10);
    let Hand { bus, phone, link, mut events, .. } = Hand::opened(&phone());
    let (heard, told) = mpsc::channel();
    let waiting = thread::spawn(move || {
        for _ in 0..2 {
            heard.send(events.next(Duration::MAX)).unwrap();
        }
    });

    phone.add_on_phone("Internal", Node::File("c.jpg", 4));
    assert_eq!(told.recv_timeout(GUARD).unwrap().unwrap().unwrap()[12..], [3, 0, 0, 0]);
    bus.unplug(&phone);
    assert_eq!(told.recv_timeout(GUARD), Ok(Err(UsbError::Gone)));

    waiting.join().unwrap();
    drop(link);
}

#[test]
fn the_calls_are_kept_in_order() {
    let mut hand = Hand::opened(&phone());
    hand.phone.forget_calls();
    assert_eq!(hand.ask(Op::GetObjectInfo, &[99]).0, 0x2009);
    assert_eq!(hand.rename(2, "b"), OK);

    let call = |operation, parameters: &[u32], transaction| PhoneCall {
        operation,
        parameters: parameters.to_vec(),
        transaction,
    };
    assert_eq!(hand.phone.calls(), [call(Op::GetObjectInfo, &[99], 1), call(Op::SetPropertyValue, &[2, NAME], 2)]);
}

#[test]
fn a_held_answer_waits_for_its_gate() {
    let mut hand = Hand::opened(&phone());
    let phone = hand.phone.clone();
    let gate = phone.hold_at(Op::DeleteObject);
    let acting = thread::spawn(move || hand.ask(Op::DeleteObject, &[2]).0);
    assert!(gate.wait_until_reached());
    assert_eq!(phone.calls().last().unwrap().operation, Op::DeleteObject);
    assert!(!acting.is_finished());

    gate.open();

    assert_eq!(acting.join().unwrap(), OK);
}

#[test]
fn an_act_of_the_test_comes_before_the_phones() {
    let mut hand = Hand::opened(&phone());
    let seen = Arc::new(AtomicUsize::new(0));
    let theirs = Arc::clone(&seen);
    hand.phone.when(Op::DeleteObject, 2, move |phone| {
        theirs.store(phone.objects("Internal").len(), Ordering::SeqCst);
        phone.add_on_phone("Internal", Node::File("DCIM/late.jpg", 1));
    });
    assert_eq!(hand.ask(Op::DeleteObject, &[99]).0, 0x2009);
    assert_eq!(seen.load(Ordering::SeqCst), 0);
    assert_eq!(hand.ask(Op::DeleteObject, &[1]).0, OK);

    assert_eq!(seen.load(Ordering::SeqCst), 2);
    assert!(hand.phone.objects("Internal").is_empty(), "the late one went with its folder");

    hand.phone.when(Op::GetStorageIds, 1, |phone| phone.bus().unwrap().unplug(phone));
    assert_eq!(hand.command(Op::GetStorageIds, &[]), Err(UsbError::Gone));
}

#[test]
fn a_slow_answer_comes_after_its_polls() {
    let mut hand = Hand::opened(&phone());
    hand.phone.slow_at(Op::GetObject, 3);
    hand.command(Op::GetObject, &[2]).unwrap();
    for _ in 0..3 {
        assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    }
    assert_eq!(hand.phase().0, made(2, 3));
}

#[test]
fn a_token_is_cancelled_in_the_middle_of_a_send() {
    let mut hand = Hand::opened(&phone());
    let token = CancelToken::new();
    hand.phone.cancel_at(Op::SendObject, 600, &token);
    assert_eq!(hand.announce(ROOT, "new.bin", 1000, "").0, OK);
    hand.command(Op::SendObject, &[]).unwrap();
    let whole = container(2, 0x100D, hand.transaction, &[7; 1000]);
    hand.link.send(&whole[..512], NOW).unwrap();
    assert!(!token.is_cancelled());
    hand.link.send(&whole[512..], NOW).unwrap();
    assert!(token.is_cancelled());
    assert_eq!(hand.answer().0, OK);
}

#[test]
fn a_phone_like_the_first_does_what_the_runs_showed() {
    let nodes = [Node::File("f/photo.jpg", 5), Node::File("f/c.bin", 1)];
    let mut hand = Hand::opened(&with(&nodes).like_the_first());
    assert_eq!(hand.read(Op::GetStorageIds, &[]).0, [0; 4], "no storage for a moment");
    assert_eq!(hand.event(), Some((0x4004, STORAGE)));
    assert_eq!(hand.read(Op::GetStorageIds, &[]).0, fixture("data-storage-ids"));

    for character in ['"', '*', ':', '<', '>', '?', '\\', '|'] {
        assert_eq!(hand.announce(1, &format!("a{character}b"), 0, "").0, REFUSED, "{character}");
        assert_eq!(hand.rename(3, &format!("a{character}b")), REFUSED, "{character}");
    }
    assert_eq!(hand.announce(1, "PHOTO.JPG", 3, "20200102T030405Z").0, OK);
    assert_eq!(hand.write(Op::SendObject, &[], b"new").0, OK);
    assert_eq!((hand.whole(2), hand.whole(4)), (b"new".to_vec(), b"new".to_vec()));
    assert_eq!(hand.send_file(1, "photo.jpg", b"more").0, REFUSED, "the very same name");
    assert_eq!(dates(&hand.phone)[1], ("f/PHOTO.JPG".into(), PHONE_DATE));

    assert_eq!(hand.ask(Op::DeleteObject, &[4]).0, OK);
    assert_eq!(hand.ask(Op::DeleteObject, &[2]).0, OK, "answered as done");
    assert_eq!(hand.handles(1), [2, 3], "and listed still");
    hand.kept_the_rules();

    hand.bus.unplug(&hand.phone);
    assert_eq!((hand.receive(512), hand.receive(512)), (Err(UsbError::Failed), Err(UsbError::Gone)));
}

#[test]
fn a_rename_on_the_phone_keeps_the_handle_and_its_event_can_be_held() {
    let mut hand = Hand::opened(&phone());
    hand.phone.hold_events(true);
    hand.phone.rename_on_phone("Internal/DCIM/a.jpg", "b.jpg");
    hand.phone.remove_on_phone("Internal/DCIM/b.jpg");
    assert_eq!(hand.event(), None);
    assert_eq!(hand.handles(1), [] as [u32; 0]);

    hand.phone.hold_events(false);
    assert_eq!((hand.event(), hand.event(), hand.event()), (Some((0x4007, 2)), Some((0x4003, 2)), None));

    hand.phone.without_events();
    hand.phone.add_on_phone("Internal", Node::Folder("new"));
    assert_eq!((hand.event(), hand.handles(ROOT)), (None, vec![1, 3]));
}

#[test]
fn a_folder_can_list_a_number_that_is_no_handle() {
    let mut hand = Hand::opened(&phone());
    hand.phone.list_a_number("Internal/DCIM", 0);

    assert_eq!((hand.handles(1), hand.handles(ROOT)), (vec![2, 0], vec![1]));
}

#[test]
fn a_move_on_the_phone_keeps_the_handle() {
    let mut hand = Hand::opened(&with(&[Node::File("f/a.jpg", 3)]).with_storage("Card", 9, 9, &[Node::Folder("g")]));
    for (from, to, place) in [
        ("Internal/f/a.jpg", "Internal", "Internal/a.jpg"),
        ("Internal/a.jpg", "Card/g", "Card/g/a.jpg"),
        ("Card/g/a.jpg", "Card", "Card/a.jpg"),
    ] {
        hand.phone.move_on_phone(from, to);
        assert_eq!(hand.phone.content(place).map(|bytes| bytes.len()), Some(3), "{place}");
        assert_eq!((hand.event(), hand.event()), (Some((0x4007, 2)), None));
    }
    hand.kept_the_rules();
}

#[test]
fn a_phone_without_the_event_of_a_change_neither_offers_nor_sends_it() {
    let mut hand = Hand::opened(&phone().without_change_events());
    hand.phone.rename_on_phone("Internal/DCIM/a.jpg", "b.jpg");
    hand.phone.remove_on_phone("Internal/DCIM/b.jpg");

    assert_eq!((hand.event(), hand.event()), (Some((0x4003, 2)), None));
    let info = hand.read(Op::GetDeviceInfo, &[]).0;
    assert!(!info.windows(2).any(|code| code == [0x07, 0x40]));
}

#[test]
fn an_entry_without_its_file_answers_a_read_a_rename_and_a_move_both_ways() {
    for (acts, code, place) in [(LeftoverActs::Refused, REFUSED, "f/A.JPG"), (LeftoverActs::Done, OK, "b.jpg")] {
        let phone = with(&[Node::File("f/a.jpg", 3)]).with_second_entry("Internal/f/a.jpg", "A.JPG");
        let mut hand = Hand::opened(&phone.with_leftover_acts(acts));
        assert_eq!(hand.ask(Op::DeleteObject, &[2]).0, OK);

        match acts {
            LeftoverActs::Refused => assert_eq!(hand.ask(Op::GetObject, &[3]).0, code),
            LeftoverActs::Done => assert_eq!(hand.read(Op::GetObject, &[3]), (vec![], (code, vec![]))),
        }
        assert_eq!(hand.rename(3, "b.jpg"), code);
        assert_eq!(hand.ask(Op::MoveObject, &[3, STORAGE, 0]).0, code);

        let objects = hand.phone.objects("Internal");
        let entry = objects.iter().find(|object| object.handle == 3).unwrap();
        assert_eq!((entry.path.as_str(), entry.size), (place, Some(3)));
        assert_eq!(hand.phone.content(&format!("Internal/{place}")), None);
        assert_eq!(u32_at(&hand.read(Op::GetObjectInfo, &[3]).0, 8), 3, "its info as before");
        hand.kept_the_rules();
    }
}

#[test]
fn a_replug_can_keep_the_handles() {
    let mut hand = Hand::opened(&phone());
    hand.phone.keeping_handles();
    for expected in [[1], [2]] {
        hand.bus.replug(&hand.phone);
        hand = hand.claimed_again();
        assert_eq!(hand.open_session().0, OK);
        assert_eq!(hand.handles(ROOT), expected);
    }
}

#[test]
fn names_no_mac_could_have_are_said_as_they_are() {
    let phone = phone().with_twin("Internal/DCIM/a.jpg").with_raw_name("Internal/DCIM", &[0xD800, 0x2F]);
    let mut hand = Hand::opened(&phone);
    assert_eq!(hand.handles(1), [2, 3]);
    assert_eq!(hand.whole(3), made(3, 7));
    assert_eq!(hand.read(Op::GetPropertyValue, &[1, NAME]).0, [3, 0x00, 0xD8, 0x2F, 0, 0, 0]);
    assert_eq!(hand.read(Op::GetPropertyValue, &[3, NAME]).0, string("a.jpg"));

    hand.phone.add_second_entry("Internal/\u{FFFD}//a.jpg", "unused");
    assert_eq!(hand.phone.broken_rules().len(), 1);
    hand.phone.forget_broken_rules();
}

#[test]
fn another_packet_and_another_serial_number_are_what_the_test_says() {
    let phone = with(&[Node::File("b.bin", 100)]).with_packet(64).with_serial(None);
    let mut hand = Hand::opened(&phone);
    assert_eq!((hand.link.packet(), hand.receive(64)), (64, Err(UsbError::TimedOut)));
    assert_eq!(hand.whole(1).len(), 100);
    assert_eq!(hand.bus.phones()[0].serial, None);
    let other = FakeUsbBus::new().with(&FakePhone::new("x").with_serial(Some("X1")));
    assert_eq!(other.phones()[0].serial.as_deref(), Some("X1"));
}

#[test]
fn a_file_holds_the_bytes_a_test_gives_it() {
    let nodes = [Node::File("a.txt", 40), Node::File("b.txt", 2)];
    let phone =
        FakePhone::new("x").with_storage("Internal", 100, 200, &nodes).with_content("Internal/a.txt", b"one\ntwo");

    assert_eq!(phone.content("Internal/a.txt").as_deref(), Some(&b"one\ntwo"[..]));
    assert_eq!(phone.objects("Internal")[0].size, Some(7));
    assert_eq!(phone.content("Internal/b.txt"), Some(vec![phone_byte("x", 2, 0), phone_byte("x", 2, 1)]));
    phone.assert_kept();
}
