//! Where a phone is harder than the protocol says: what a client can not see here it would lose files by.

use commander_core::{UsbBus, UsbError};

use super::super::hand::{Hand, NOW, OK, REFUSED, ROOT, STORAGE, container, made, object_info, phone, u32_at, with};
use super::one_broken_rule;
use crate::{FakePhone, FakeUsbBus, Fault, Leftover, Node, PhoneOperation as Op};

/// A way for a phone to leave and to come back.
type Back<'a> = &'a dyn Fn(&FakeUsbBus, &FakePhone);

#[test]
fn a_send_of_another_size_than_the_announced_one_leaves_nothing() {
    for (announced, sent) in [(1000, 400), (1000, 4000), (1, 0), (0, 1)] {
        let mut hand = Hand::opened(&phone());
        assert_eq!(hand.announce(ROOT, "new.bin", announced, "").0, OK);

        assert_eq!(hand.write(Op::SendObject, &[], &vec![7; sent]).0, 0x2007, "{announced}, {sent}");
        assert_eq!(hand.phone.objects("Internal").len(), 2);
        one_broken_rule(&hand.phone, "announced");
    }
}

#[test]
fn an_old_handle_means_another_file_however_the_phone_came_back() {
    let back: [Back<'_>; 4] = [
        &|bus, phone| {
            bus.unplug(phone);
            bus.plug(phone);
        },
        &|bus, phone| bus.allow_access(phone),
        &|bus, phone| bus.replug(phone),
        &|bus, phone| {
            phone.fail(Fault::UnplugAfter { operation: Op::GetDeviceInfo, bytes: 0 });
            let mut hand = Hand::claiming_on(bus.clone(), phone);
            assert_eq!(hand.command_as(0, Op::GetDeviceInfo, &[]), Err(UsbError::Gone));
            bus.plug(phone);
        },
    ];
    for (way, comes_back) in back.into_iter().enumerate() {
        let phone = with(&[Node::File("a", 1), Node::File("b", 2)]);
        let bus = FakeUsbBus::new().with(&phone);
        comes_back(&bus, &phone);

        let handles: Vec<u32> = phone.objects("Internal").iter().map(|object| object.handle).collect();
        assert_eq!(handles, [2, 3], "way {way}");
        assert_eq!(phone.content("Internal/a").unwrap(), made(1, 1), "the bytes are those of the file, not the handle");
        assert_eq!(phone.content("Internal/b").unwrap(), made(2, 2));
        phone.assert_kept();
        assert_eq!(bus.phones().len(), 1);
    }
}

#[test]
fn another_form_of_a_name_is_replaced_too() {
    for (there, sent) in [
        ("r\u{E9}.txt", "re\u{301}.txt"),
        ("re\u{301}.txt", "R\u{C9}.TXT"),
        ("stra\u{DF}e", "STRASSE"),
        ("stra\u{DF}e", "STRA\u{1E9E}E"),
        ("\u{3C2}", "\u{3C3}"),
        ("a.txt", "a\u{200B}.txt"),
        ("\u{17F}a", "SA"),
    ] {
        let mut hand = Hand::opened(&with(&[Node::File(there, 5)]).ignoring_case());
        assert_eq!(hand.send_file(ROOT, sent, b"new").0, OK);
        assert_eq!(hand.phone.content(&format!("Internal/{there}")).unwrap(), b"new", "{there:?} {sent:?}");
    }
}

#[test]
fn an_announcement_alone_leaves_an_entry_that_has_its_name() {
    let leave: [&dyn Fn(&mut Hand); 4] = [
        &|hand| drop(hand.read(Op::GetStorageInfo, &[STORAGE])),
        &|hand| assert_eq!(hand.link.cancel(hand.transaction, NOW), Ok(())),
        &|hand| {
            assert_eq!(hand.ask(Op::CloseSession, &[]).0, OK);
            assert_eq!(hand.open_session().0, OK);
        },
        &|hand| {
            hand.phone.fail(Fault::Refuse { operation: Op::SendObject, code: REFUSED });
            assert_eq!(hand.write(Op::SendObject, &[], &[5; 9]).0, REFUSED);
        },
    ];
    for leaves in leave {
        let mut hand = Hand::opened(&phone());
        assert_eq!(hand.announce(ROOT, "new.bin", 9, "").1, [STORAGE, 0, 3]);
        leaves(&mut hand);

        assert_eq!(hand.handles(ROOT), [1, 3]);
        assert_eq!(u32_at(&hand.read(Op::GetObjectInfo, &[3]).0, 8), 0, "0 bytes");
        assert_eq!(hand.ask(Op::GetObject, &[3]).0, REFUSED);
        assert_eq!(hand.phone.content("Internal/new.bin"), None);
        assert_eq!(hand.announce(ROOT, "new.bin", 9, "").0, REFUSED, "its name is taken");
        assert_eq!(hand.ask(Op::DeleteObject, &[3]).0, OK);
        assert_eq!(hand.handles(ROOT), [1, 3], "as any entry without its file");
    }
}

#[test]
fn an_announced_entry_goes_as_the_leftovers_do() {
    let mut hand = Hand::opened(&phone().with_leftover(Leftover::Unknown));
    assert_eq!(hand.announce(ROOT, "new.bin", 9, "").0, OK);
    assert_eq!(hand.ask(Op::GetObjectInfo, &[3]).0, 0x2009);
    assert_eq!(hand.ask(Op::DeleteObject, &[3]).0, 0x2009);
    assert_eq!(hand.handles(ROOT), [1, 3]);
}

#[test]
fn a_delete_of_an_entry_announced_onto_another_case_takes_the_file_there() {
    let mut hand = Hand::opened(&with(&[Node::File("photo.jpg", 5)]).ignoring_case());
    assert_eq!(hand.announce(ROOT, "PHOTO.JPG", 9, "").0, OK);
    assert_eq!(hand.phone.content("Internal/photo.jpg").unwrap().len(), 5, "no byte was sent yet");

    assert_eq!(hand.ask(Op::DeleteObject, &[2]).0, OK);

    assert_eq!(hand.phone.content("Internal/photo.jpg"), None);
}

#[test]
fn a_data_header_shorter_than_itself_is_a_broken_rule() {
    for length in [0, 11] {
        let mut hand = Hand::opened(&phone());
        assert_eq!(hand.announce(ROOT, "new.bin", 0, "").0, OK);
        hand.command(Op::SendObject, &[]).unwrap();
        let mut empty = container(2, Op::SendObject.code(), hand.transaction, &[]);
        empty[0] = length;
        hand.link.send(&empty, NOW).unwrap();

        assert_eq!(hand.answer().0, 0x2007);
        one_broken_rule(&hand.phone, "length");
        assert_eq!(hand.phone.objects("Internal").len(), 2);
    }
}

#[test]
fn a_read_from_past_the_end_gives_bytes_that_are_not_the_files() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.read(Op::GetPartialObject64, &[2, 3, 0, 5]), (vec![], (OK, vec![0])), "at the end");
    assert_eq!(hand.read(Op::GetPartialObject64, &[2, 4, 0, 5]), (vec![0; 5], (OK, vec![5])));
}

#[test]
fn an_edit_is_answered_without_the_bytes_that_came_with_the_header() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.ask(Op::BeginEditObject, &[2]).0, OK);
    for (length, counted) in [(4, 0), (500, 0), (700, 200)] {
        let bytes = vec![1; length as usize];
        assert_eq!(hand.write(Op::SendPartialObject, &[2, 0, 0, length], &bytes), (OK, vec![counted]));
        assert_eq!(hand.phone.content("Internal/DCIM/a.jpg").unwrap(), bytes);
    }
}

#[test]
fn an_object_open_for_editing_is_said_with_the_size_it_had() {
    let mut hand = Hand::opened(&phone());
    let size = |hand: &mut Hand| u32_at(&hand.read(Op::GetObjectInfo, &[2]).0, 8);
    assert_eq!(hand.ask(Op::BeginEditObject, &[2]).0, OK);
    assert_eq!(hand.write(Op::SendPartialObject, &[2, 3, 0, 4], b"wxyz").0, OK);

    assert_eq!((size(&mut hand), hand.whole(2).len()), (3, 7), "until the edit ends");

    assert_eq!(hand.ask(Op::EndEditObject, &[2]).0, OK);
    assert_eq!(size(&mut hand), 7);
}

#[test]
fn an_edit_left_open_is_a_broken_rule() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.ask(Op::BeginEditObject, &[2]).0, OK);
    assert_eq!(hand.ask(Op::CloseSession, &[]).0, OK);
    one_broken_rule(&hand.phone, "open for editing");

    // Not when the phone itself would not end it.
    assert_eq!(hand.open_session().0, OK);
    assert_eq!(hand.ask(Op::BeginEditObject, &[2]).0, OK);
    hand.phone.fail(Fault::Refuse { operation: Op::EndEditObject, code: REFUSED });
    assert_eq!(hand.ask(Op::EndEditObject, &[2]).0, REFUSED);
    assert_eq!(hand.ask(Op::CloseSession, &[]).0, OK);
    hand.kept_the_rules();
}

#[test]
fn a_name_that_is_no_name_is_refused_and_a_long_one_is_cut() {
    let mut hand = Hand::opened(&phone());
    for name in ["", ".", "..", "a/b", "/"] {
        assert_eq!(hand.announce(ROOT, name, 0, "").0, REFUSED, "{name:?}");
        assert_eq!(hand.write(Op::SendObjectInfo, &[STORAGE, ROOT], &object_info(0x3001, 0, name, "")).0, REFUSED);
        assert_eq!(hand.rename(2, name), REFUSED, "{name:?}");
    }
    assert_eq!(hand.rename(2, &"\u{E9}".repeat(128)), OK);
    assert_eq!(hand.phone.objects("Internal")[1].path, format!("DCIM/{}", "\u{E9}".repeat(127)));

    let mut first = Hand::opened(&phone().like_the_first());
    first.read(Op::GetStorageIds, &[]);
    for name in ["a\u{1}b", "a\u{7F}"] {
        assert_eq!(first.rename(2, name), REFUSED, "{name:?}");
    }
}

#[test]
fn a_send_too_long_for_the_announcement_and_the_storage_breaks_the_rule_too() {
    let mut hand = Hand::opened(&FakePhone::new("x").with_storage("Internal", 5, 5, &[]));
    assert_eq!(hand.announce(ROOT, "new.bin", 4, "").0, OK);
    assert_eq!(hand.write(Op::SendObject, &[], &[7; 9]).0, 0x200C);
    one_broken_rule(&hand.phone, "announced");
    assert_eq!(hand.phone.objects("Internal").len(), 0);
}

#[test]
fn a_folder_that_cannot_be_made_leaves_its_entry() {
    // By Android's source it is listed first; then its folder is not made, and nothing takes it out of the list again.
    let phone = with(&[Node::Folder("Photos"), Node::File("Photos/a.jpg", 3), Node::File("Notes", 2)]).ignoring_case();
    let mut hand = Hand::opened(&phone);
    let make = |hand: &mut Hand, name: &str| {
        hand.write(Op::SendObjectInfo, &[STORAGE, ROOT], &object_info(0x3001, 0, name, "")).0
    };

    assert_eq!([make(&mut hand, "photos"), make(&mut hand, "NOTES")], [REFUSED; 2]);

    assert_eq!(hand.handles(ROOT), [1, 3, 4, 5]);
    let (info, _) = hand.read(Op::GetObjectInfo, &[4]);
    assert_eq!(info[4..6], [0x01, 0x30], "it says that it is a folder");
    assert_eq!(hand.handles(4), [] as [u32; 0], "and that it is empty");
    assert_eq!(make(&mut hand, "photos"), REFUSED, "its name is taken");
    // Nothing goes into it, and it cannot be renamed.
    assert_eq!(hand.announce(4, "b.jpg", 1, "").0, 0x201A);
    assert_eq!(hand.rename(4, "other"), REFUSED);
    // It stands for what has the name: a delete takes the old folder with all in it, and the old file.
    assert_eq!([4, 5].map(|entry| hand.ask(Op::DeleteObject, &[entry]).0), [OK; 2]);
    assert_eq!(phone.objects("Internal"), []);
}

#[test]
fn a_folder_of_a_name_the_storage_refuses_leaves_its_entry() {
    let phone = with(&[]).like_the_first();
    let mut hand = Hand::opened(&phone);
    // The first answer is that there is none yet.
    for _ in 0..2 {
        hand.read(Op::GetStorageIds, &[]);
    }

    let made = hand.write(Op::SendObjectInfo, &[STORAGE, ROOT], &object_info(0x3001, 0, "a:b", ""));

    assert_eq!((made.0, hand.handles(ROOT)), (REFUSED, vec![1]));
    assert_eq!(hand.ask(Op::DeleteObject, &[1]).0, OK);
    assert_eq!(hand.handles(ROOT), [] as [u32; 0]);
}

#[test]
fn a_read_only_storage_refuses_every_change() {
    let mut hand = Hand::opened(&phone().with_read_only("Internal"));
    let (info, _) = hand.read(Op::GetStorageInfo, &[STORAGE]);
    assert_eq!(info[4..6], [1, 0], "its access");

    assert_eq!(hand.announce(ROOT, "new.bin", 1, "").0, 0x200E);
    assert_eq!(hand.rename(2, "b.jpg"), 0x200E);
    for (operation, parameters) in
        [(Op::DeleteObject, vec![2, 0]), (Op::MoveObject, vec![2, STORAGE, 0]), (Op::BeginEditObject, vec![2])]
    {
        assert_eq!(hand.ask(operation, &parameters).0, 0x200E, "{operation:?}");
    }
    assert_eq!((hand.handles(ROOT), hand.whole(2)), (vec![1], made(2, 3)));
}

#[test]
fn a_file_an_app_writes_under_an_announced_name_is_behind_its_handle() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.announce(ROOT, "new.bin", 9, "").1, [STORAGE, 0, 3]);

    hand.phone.rewrite_on_phone("Internal/new.bin", 5);

    assert_eq!(hand.event(), Some((0x4007, 3)));
    assert_eq!(hand.whole(3), made(3, 5));
    assert_eq!(hand.ask(Op::DeleteObject, &[3]).0, OK);
    assert_eq!(hand.phone.content("Internal/new.bin"), None, "a delete by our handle takes the app's file");
}
