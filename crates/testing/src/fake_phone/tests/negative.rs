use std::sync::Arc;

use commander_core::{CancelToken, PhoneInterface, UsbBus, UsbError};

use super::hand::{
    Hand, NAME, NOW, OK, REFUSED, ROOT, STORAGE, container, made, object_info, phone, u16_at, u32_at, with,
};
use crate::{Ability, FakePhone, FakeUsbBus, Fault, Leftover, LeftoverActs, Node, PhoneOperation as Op, phone_byte};

mod harder;

mod cues;

const LEFTOVERS: [Leftover; 3] = [Leftover::StillListed, Leftover::Unknown, Leftover::Refused];

/// What a client does, and the code it is answered.
type Act<'a> = &'a dyn Fn(&mut Hand) -> u16;

/// The only broken rule, by a part of its text; then it is forgotten.
fn one_broken_rule(phone: &FakePhone, part: &str) {
    let rules = phone.broken_rules();
    assert!(rules.len() == 1 && rules[0].contains(part), "{part}: {rules:?}");
    phone.forget_broken_rules();
}

#[test]
fn a_buffer_that_is_no_multiple_of_the_packet_is_a_broken_rule() {
    for length in [0, 1, 511, 513] {
        let mut hand = Hand::claiming(&phone());
        assert_eq!(hand.receive(length), Err(UsbError::Failed), "{length}");
        one_broken_rule(&hand.phone, "buffer");
    }
}

#[test]
fn another_length_than_the_one_that_timed_out_is_a_broken_rule() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    assert_eq!(hand.receive(1024), Err(UsbError::Failed));
    one_broken_rule(&hand.phone, "buffer");

    hand.link.clear_halts().unwrap();
    assert_eq!(hand.receive(1024), Err(UsbError::TimedOut));
    hand.kept_the_rules();
}

#[test]
fn an_operation_without_a_session_is_refused() {
    let mut hand = Hand::claiming(&phone());

    assert_eq!(hand.ask(Op::GetStorageIds, &[]), (0x2003, vec![]));
    assert_eq!(hand.write(Op::SendObjectInfo, &[STORAGE, ROOT], &object_info(0x3000, 0, "x", "")).0, 0x2003);
    hand.kept_the_rules();
}

#[test]
fn an_operation_taken_away_is_refused() {
    let table = [
        (Ability::Rename, vec![Op::SetPropertyValue]),
        (Ability::Move, vec![Op::MoveObject]),
        (Ability::PartialReads, vec![Op::GetPartialObject64]),
        (Ability::Edits, vec![Op::BeginEditObject, Op::SendPartialObject, Op::TruncateObject, Op::EndEditObject]),
        (Ability::PropertyValues, vec![Op::GetPropertyValue]),
        (Ability::PropertyList, vec![Op::GetPropertyList]),
        (Ability::Send, vec![Op::SendObjectInfo, Op::SendObject]),
        (Ability::Delete, vec![Op::DeleteObject]),
    ];
    for (ability, operations) in table {
        let mut hand = Hand::opened(&phone().without(ability));
        let (info, _) = hand.read(Op::GetDeviceInfo, &[]);
        for op in operations {
            assert!(!info.windows(2).any(|pair| pair == op.code().to_le_bytes()), "{op:?} is offered");
            hand.command(op, &[2, NAME, 0, 0]).unwrap();
            if matches!(op, Op::SetPropertyValue | Op::SendPartialObject | Op::SendObjectInfo | Op::SendObject) {
                assert_eq!(hand.receive(512), Err(UsbError::TimedOut), "{op:?}: its data comes first");
                hand.data(op, &[0]).unwrap();
            }
            assert_eq!(hand.answer(), (0x2005, vec![]), "{op:?}");
        }
        assert_eq!(hand.phone.content("Internal/DCIM/a.jpg").unwrap(), made(2, 3));
        hand.kept_the_rules();
    }
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.ask(Op::Other(0x9999), &[]), (0x2005, vec![]));
}

#[test]
fn a_transaction_number_that_is_not_larger_is_refused() {
    for number in [0, 0xFFFF_FFFF, 4, 5] {
        let mut hand = Hand::opened(&phone());
        hand.transaction = 4;
        assert_eq!(hand.ask(Op::GetStorageInfo, &[STORAGE + 9]).0, 0x2008);

        hand.command_as(number, Op::GetStorageIds, &[]).unwrap();
        hand.transaction = number;
        assert_eq!(hand.answer().0, 0x2004, "{number}");
        one_broken_rule(&hand.phone, "transaction");
    }
}

#[test]
fn a_held_phone_is_busy() {
    let phone = phone();
    let bus = FakeUsbBus::new().with(&phone);
    let id = bus.phones()[0].id;

    bus.hold(&phone);
    assert_eq!(bus.open(id).err(), Some(UsbError::Busy));
    bus.let_go(&phone);
    assert!(bus.open(id).is_ok());
    assert_eq!(bus.opened(&phone), 2);
    phone.assert_kept();
}

#[test]
fn a_phone_with_a_living_link_is_busy() {
    let phone = phone();
    let bus = FakeUsbBus::new().with(&phone);
    let id = bus.phones()[0].id;
    let (link, events) = bus.open(id).unwrap();

    assert_eq!(bus.open(id).err(), Some(UsbError::Busy));
    drop(link);
    assert_eq!(bus.open(id).err(), Some(UsbError::Busy), "the events hold the interface too");
    drop(events);
    assert!(bus.open(id).is_ok());
    phone.assert_kept();
}

#[test]
fn a_charging_phone_cannot_be_opened() {
    let phone = phone().charging();
    let bus = FakeUsbBus::new().with(&phone);
    let shown = bus.phones().remove(0);

    assert_eq!(shown.shows, PhoneInterface::Debugging);
    assert_eq!(bus.open(shown.id).err(), Some(UsbError::Failed));
    phone.assert_kept();
}

#[test]
fn an_unplugged_phone_answers_gone() {
    let mut hand = Hand::opened(&phone());
    let id = hand.bus.phones()[0].id;
    hand.bus.unplug(&hand.phone);

    assert_eq!(hand.bus.phones().len(), 0);
    assert_eq!(hand.command(Op::GetStorageIds, &[]), Err(UsbError::Gone));
    assert_eq!(hand.receive(512), Err(UsbError::Gone));
    assert_eq!(hand.link.cancel(1, NOW), Err(UsbError::Gone));
    assert_eq!(hand.link.status(NOW), Err(UsbError::Gone));
    assert_eq!(hand.link.clear_halts(), Err(UsbError::Gone));
    assert_eq!(hand.events.next(NOW), Err(UsbError::Gone));
    assert_eq!(hand.bus.open(id).err(), Some(UsbError::Gone));

    hand.bus.plug(&hand.phone);
    assert_eq!(hand.bus.open(id).err(), Some(UsbError::Gone), "another plug has another id");
    assert_eq!(hand.receive(512), Err(UsbError::Gone), "an old link never reaches the new plug");
    assert!(hand.bus.open(hand.bus.phones()[0].id).is_ok());
}

#[test]
fn an_unplugged_phone_that_leaves_as_failed_is_not_listed_any_more() {
    let mut hand = Hand::opened(&phone().leaving_as_failed());
    hand.bus.unplug(&hand.phone);

    assert_eq!(hand.bus.phones().len(), 0);
    assert_eq!(hand.receive(512), Err(UsbError::Failed));
    assert_eq!(hand.receive(512), Err(UsbError::Gone));
    assert_eq!(hand.events.next(NOW), Err(UsbError::Failed));
    assert_eq!(hand.events.next(NOW), Err(UsbError::Gone));
}

/// A send of `name`, 1000 bytes, up to its 500th.
fn half_sent(hand: &mut Hand, name: &str) {
    assert_eq!(hand.announce(ROOT, name, 1000, "").0, OK);
    hand.command(Op::SendObject, &[]).unwrap();
    let whole = container(2, Op::SendObject.code(), hand.transaction, &[7; 1000]);
    hand.link.send(&whole[..512], NOW).unwrap();
}

#[test]
fn unplugging_in_the_middle_of_a_send_leaves_nothing() {
    let mut hand = Hand::opened(&phone());
    half_sent(&mut hand, "new.bin");
    assert_eq!(hand.phone.content("Internal/new.bin").unwrap(), [7; 500]);

    hand.bus.unplug(&hand.phone);

    assert_eq!(hand.phone.content("Internal/new.bin"), None);
    assert_eq!(hand.phone.objects("Internal").len(), 2);
}

#[test]
fn an_unplug_after_some_bytes_is_where_the_test_says() {
    for (bytes, sent) in [(0, 0), (499, 0), (500, 1), (501, 1), (1000, 2), (5000, 2)] {
        let mut hand = Hand::opened(&phone());
        hand.phone.fail(Fault::UnplugAfter { operation: Op::SendObject, bytes });
        assert_eq!(hand.announce(ROOT, "new.bin", 1000, "").0, OK);
        let whole = container(2, Op::SendObject.code(), hand.transaction + 1, &[7; 1000]);

        let command = hand.command(Op::SendObject, &[]);
        assert_eq!(command.is_err(), bytes == 0);
        let taken = whole.chunks(512).take_while(|block| hand.link.send(block, NOW).is_ok()).count();
        assert_eq!(taken, sent, "{bytes} bytes");
        assert_eq!(hand.receive(512), Err(UsbError::Gone));
        // Before its send began, the announced entry is there; one that began and was cut is gone.
        let left = if bytes == 0 { 3 } else { 2 };
        assert_eq!((hand.phone.objects("Internal").len(), hand.bus.phones().len()), (left, 0), "{bytes} bytes");
    }
    let mut hand = Hand::opened(&phone());
    hand.phone.fail(Fault::UnplugAfter { operation: Op::DeleteObject, bytes: 9 });
    assert_eq!(hand.command(Op::DeleteObject, &[2]), Err(UsbError::Gone));
    assert_eq!(hand.phone.objects("Internal").len(), 2, "the act is not done");

    let mut hand = Hand::opened(&with(&[Node::File("empty", 0)]));
    hand.phone.fail(Fault::UnplugAfter { operation: Op::GetObject, bytes: 9 });
    assert_eq!(hand.command(Op::GetObject, &[1]), Err(UsbError::Gone), "no byte to wait for");

    let mut hand = Hand::opened(&with(&[Node::File("b.bin", 2000)]));
    hand.phone.fail_at(2, Fault::UnplugAfter { operation: Op::GetObject, bytes: 1012 });
    assert_eq!(hand.whole(1).len(), 2000);
    hand.command(Op::GetObject, &[1]).unwrap();
    assert_eq!((hand.receive(512).unwrap().len(), hand.receive(512).unwrap().len()), (512, 512));
    assert_eq!(hand.receive(512), Err(UsbError::Gone));
    hand.kept_the_rules();
}

#[test]
fn a_phone_that_keeps_partials_leaves_the_bytes_that_came() {
    let mut hand = Hand::opened(&phone());
    hand.phone.fail(Fault::KeepsPartial);
    half_sent(&mut hand, "new.bin");
    hand.link.cancel(hand.transaction, NOW).unwrap();

    assert_eq!(hand.phone.content("Internal/new.bin").unwrap(), [7; 500]);
    assert_eq!(hand.handles(ROOT), [1, 3]);
}

#[test]
fn a_silent_phone_did_the_act_and_answers_nothing() {
    let mut hand = Hand::opened(&phone());
    hand.phone.fail(Fault::Silent { operation: Op::DeleteObject });
    hand.command(Op::DeleteObject, &[2]).unwrap();

    assert_eq!(hand.phone.objects("Internal").len(), 1);
    assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    assert_eq!(hand.command(Op::GetStorageIds, &[]), Err(UsbError::TimedOut));
    assert_eq!(hand.link.cancel(hand.transaction, NOW), Err(UsbError::TimedOut));
    assert_eq!(hand.link.status(NOW), Err(UsbError::TimedOut));

    hand.bus.replug(&hand.phone);
    let mut hand = hand.claimed_again();
    assert_eq!(hand.open_session().0, OK);

    hand.phone.fail(Fault::Silent { operation: Op::SendObject });
    assert_eq!(hand.announce(ROOT, "new.bin", 3, "").0, OK);
    hand.command(Op::SendObject, &[]).unwrap();
    hand.data(Op::SendObject, b"abc").unwrap();
    assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    assert_eq!(hand.phone.content("Internal/new.bin").unwrap(), b"abc");
    hand.kept_the_rules();
}

#[test]
fn a_refused_act_is_not_done() {
    let mut hand = Hand::opened(&phone());
    for op in [Op::DeleteObject, Op::SetPropertyValue, Op::MoveObject, Op::SendObjectInfo, Op::SendObject] {
        hand.phone.fail(Fault::Refuse { operation: op, code: 0x200F });
    }
    assert_eq!(hand.ask(Op::DeleteObject, &[2]), (0x200F, vec![]));
    assert_eq!(hand.rename(2, "b.jpg"), 0x200F);
    assert_eq!(hand.ask(Op::MoveObject, &[2, STORAGE, 0]).0, 0x200F);
    assert_eq!(hand.announce(ROOT, "new", 3, "").0, 0x200F);
    assert_eq!(hand.write(Op::SendObject, &[], b"abc").0, 0x200F);
    let paths: Vec<String> = hand.phone.objects("Internal").into_iter().map(|object| object.path).collect();
    assert_eq!(paths, ["DCIM", "DCIM/a.jpg"]);

    assert_eq!(hand.ask(Op::DeleteObject, &[2]).0, OK, "the fault happens once");
    hand.kept_the_rules();
}

#[test]
fn a_malformed_answer_says_more_than_it_gives() {
    let mut hand = Hand::opened(&phone());
    hand.phone.fail(Fault::Malformed { operation: Op::GetObjectHandles });
    let (bytes, _) = hand.read(Op::GetObjectHandles, &[STORAGE, 0, ROOT]);
    assert_eq!((u32_at(&bytes, 0), bytes.len()), (5, 8));

    hand.phone.fail(Fault::Malformed { operation: Op::GetObject });
    hand.command(Op::GetObject, &[2]).unwrap();
    assert_eq!(hand.phase(), (made(2, 3), 12 + 3 + 4));
    assert_eq!(hand.answer().0, OK);

    hand.phone.fail(Fault::Malformed { operation: Op::DeleteObject });
    hand.command(Op::DeleteObject, &[2]).unwrap();
    assert_eq!(u32_at(&hand.receive(512).unwrap(), 8), hand.transaction + 1);
    assert_eq!(hand.phone.objects("Internal").len(), 1, "the act is done");
}

#[test]
fn a_list_with_more_bytes_than_its_count_keeps_the_length_of_its_container() {
    let mut hand = Hand::opened(&with(&[]));
    hand.phone.fail(Fault::TrailingBytes { operation: Op::GetObjectHandles });

    let (bytes, _) = hand.read(Op::GetObjectHandles, &[STORAGE, 0, ROOT]);

    assert_eq!((u32_at(&bytes, 0), bytes.len()), (0, 8));
    assert_ne!(u32_at(&bytes, 4), 0);
}

#[test]
fn an_answer_that_names_another_place_hides_the_true_one() {
    let mut hand = Hand::opened(&phone());
    hand.phone.fail(Fault::PutsElsewhere { storage: Some(9), parent: None, handle: Some(2) });

    assert_eq!(hand.announce(1, "new", 1, ""), (OK, vec![9, 1, 2]));
    assert_eq!(hand.write(Op::SendObject, &[], &[5]).0, OK);
    assert_eq!(hand.phone.content("Internal/DCIM/new").unwrap(), [5]);
    assert_eq!(hand.phone.content("Internal/DCIM/a.jpg").unwrap(), made(2, 3));
}

#[test]
fn a_send_that_ends_early_halts_the_pipe() {
    let mut hand = Hand::opened(&phone());
    hand.phone.fail(Fault::Ends { operation: Op::SendObject, bytes: 600 });
    half_sent(&mut hand, "new.bin");

    assert_eq!(hand.link.send(&[7; 512], NOW), Err(UsbError::Stalled));
    assert_eq!(hand.link.send(&[7; 512], NOW), Err(UsbError::Stalled));
    assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    hand.link.clear_halts().unwrap();
    assert_eq!(hand.answer().0, 0x2007);
    assert_eq!(hand.phone.objects("Internal").len(), 2);
    hand.kept_the_rules();
}

#[test]
fn data_that_ends_early_ends_with_a_short_packet() {
    for (bytes, came) in [(0, 0), (100, 100), (500, 500), (999, 999)] {
        let mut hand = Hand::opened(&with(&[Node::File("b.bin", 1000)]));
        hand.phone.fail(Fault::Ends { operation: Op::GetObject, bytes });
        hand.command(Op::GetObject, &[1]).unwrap();

        let (payload, length) = hand.phase();
        assert_eq!((payload.len(), length), (came, 1012));
        assert_eq!(hand.answer().0, OK);
        hand.kept_the_rules();
    }
}

#[test]
fn a_fault_that_can_not_happen_is_said() {
    for fault in
        [Fault::Ends { operation: Op::DeleteObject, bytes: 1 }, Fault::TrailingBytes { operation: Op::SendObject }]
    {
        let phone = phone();
        phone.fail(fault);
        one_broken_rule(&phone, "the test");
    }
    let phone = phone();
    phone.remove_on_phone("Internal/none");
    one_broken_rule(&phone, "the test");
}

#[test]
fn a_phone_that_ignores_a_cancel_stays_busy() {
    let mut hand = Hand::opened(&phone());
    hand.phone.fail(Fault::NoCancel);
    half_sent(&mut hand, "new.bin");
    hand.link.cancel(hand.transaction, NOW).unwrap();

    for _ in 0..30 {
        assert_eq!(hand.link.status(NOW), Ok(0x2019));
        assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    }
    assert!(hand.phone.content("Internal/new.bin").is_some(), "the send is still under way");

    let mut hand = hand.claimed_again();
    assert_eq!(hand.link.status(NOW), Ok(OK), "with the link the phase ends");
    assert_eq!(hand.phone.content("Internal/new.bin"), None);
    assert_eq!(hand.open_session().0, 0x201E);
}

#[test]
fn a_phone_left_in_the_middle_takes_no_command_until_a_cancel_or_an_unplug() {
    for is_unplugged in [false, true] {
        let mut hand = Hand::opened(&phone().staying_in_the_middle());
        hand.command(Op::GetObject, &[2]).unwrap();

        let mut hand = hand.claimed_again();
        assert_eq!(hand.command_as(0, Op::GetDeviceInfo, &[]), Err(UsbError::TimedOut));
        if is_unplugged {
            hand.bus.unplug(&hand.phone);
            hand.bus.plug(&hand.phone);
            hand = hand.claimed_again();
        } else {
            // Nobody knows the number of what runs.
            hand.link.cancel(0, NOW).unwrap();
        }
        hand.command_as(0, Op::GetDeviceInfo, &[]).unwrap();
        hand.phase();
        assert_eq!(hand.answer(), (OK, vec![]));
    }
}

#[test]
fn a_cancel_of_another_transaction_changes_nothing() {
    let mut hand = Hand::opened(&phone());
    hand.link.cancel(0, NOW).unwrap();
    assert_eq!(hand.link.status(NOW), Ok(OK));

    hand.command(Op::GetObject, &[2]).unwrap();
    hand.link.cancel(hand.transaction + 1, NOW).unwrap();
    assert_eq!(hand.link.status(NOW), Ok(OK));
    assert_eq!(hand.phase().0, made(2, 3));
    assert_eq!(hand.answer().0, OK);
}

#[test]
fn a_command_in_the_middle_of_a_phase_is_a_broken_rule() {
    let mut hand = Hand::opened(&phone());
    hand.command(Op::GetObject, &[2]).unwrap();
    hand.command(Op::DeleteObject, &[2]).unwrap();
    one_broken_rule(&hand.phone, "command");
    assert_eq!(hand.phone.objects("Internal").len(), 2, "it is not taken");
    assert_eq!(hand.phone.calls().len(), 2, "OpenSession and GetObject");

    let mut hand = Hand::opened(&phone());
    half_sent(&mut hand, "new.bin");
    let sending = hand.transaction;
    hand.command(Op::DeleteObject, &[2]).unwrap();
    one_broken_rule(&hand.phone, "command");
    hand.transaction = sending;
    assert_eq!(hand.answer().0, 0x2007, "it is taken for the data's end");
    assert_eq!(hand.phone.objects("Internal").len(), 2);
}

#[test]
fn a_missing_empty_packet_leaves_the_phone_waiting() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.announce(ROOT, "new.bin", 500, "").0, OK);
    hand.command(Op::SendObject, &[]).unwrap();
    let whole = container(2, Op::SendObject.code(), hand.transaction, &[7; 500]);
    hand.link.send(&whole, NOW).unwrap();
    hand.kept_the_rules();

    assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    one_broken_rule(&hand.phone, "empty packet");

    hand.link.send(&[], NOW).unwrap();
    assert_eq!(hand.answer().0, OK);
}

#[test]
fn a_container_of_a_wrong_length_is_a_broken_rule() {
    let mut hand = Hand::opened(&phone());
    let mut command = container(1, Op::GetStorageIds.code(), 1, &[]);
    command[0] = 16;
    hand.link.send(&command, NOW).unwrap();
    one_broken_rule(&hand.phone, "length");
    assert_eq!(hand.receive(512), Err(UsbError::TimedOut));

    for wrong in [-1_i32, 1] {
        let mut hand = Hand::opened(&phone());
        assert_eq!(hand.announce(ROOT, "new.bin", 9, "").0, OK);
        hand.command(Op::SendObject, &[]).unwrap();
        let mut whole = container(2, Op::SendObject.code(), hand.transaction, &[7; 9]);
        whole[0] = whole[0].checked_add_signed(i8::try_from(wrong).unwrap()).unwrap();
        hand.link.send(&whole, NOW).unwrap();
        assert_eq!(hand.answer().0, 0x2007);
        one_broken_rule(&hand.phone, "length");
        assert_eq!(hand.phone.objects("Internal").len(), 2);
    }
}

#[test]
fn deleting_everything_is_refused_and_a_broken_rule() {
    for handle in [0, 0xFFFF_FFFF] {
        let mut hand = Hand::opened(&phone());
        assert_eq!(hand.ask(Op::DeleteObject, &[handle]), (0x2009, vec![]));
        assert_eq!(hand.phone.objects("Internal").len(), 2);
        one_broken_rule(&hand.phone, "delete");
    }
}

#[test]
fn asking_for_every_object_is_a_broken_rule() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.handles(0), [1, 2]);
    one_broken_rule(&hand.phone, "parent 0");
}

#[test]
fn a_wrong_place_is_refused() {
    let mut hand = Hand::opened(&phone());
    for (parameters, code) in
        [([STORAGE + 1, 0, ROOT], 0x2008), ([STORAGE, 0x3001, ROOT], 0x2014), ([STORAGE, 0, 2], 0x201A)]
    {
        assert_eq!(hand.ask(Op::GetObjectHandles, &parameters).0, code);
    }
    assert_eq!(hand.ask(Op::GetObjectInfo, &[9]).0, 0x2009);
    assert_eq!(hand.ask(Op::GetObject, &[1]).0, REFUSED, "a folder has no bytes");
    assert_eq!(hand.announce(2, "x", 0, "").0, 0x201A);
    assert_eq!(hand.ask(Op::MoveObject, &[1, STORAGE, 1]).0, 0x201A, "a folder into itself");
    assert_eq!(hand.ask(Op::MoveObject, &[2, STORAGE + 1, 0]).0, 0x2008);
    hand.kept_the_rules();
}

#[test]
fn a_question_the_phone_has_no_answer_to_is_refused() {
    let mut hand = Hand::opened(&phone());
    for (parameters, code) in [
        ([1, 0x3000, NAME, 0, 1], 0x2014),
        ([1, 0, NAME, 1, 1], 0xA807),
        ([1, 0, NAME, 0, 2], 0xA808),
        ([1, 0, 0xDC99, 0, 1], 0xA801),
        ([9, 0, NAME, 0, 1], 0x2009),
    ] {
        assert_eq!(hand.ask(Op::GetPropertyList, &parameters).0, code);
    }
    assert_eq!(hand.ask(Op::GetPropertyValue, &[1, 0xDC99]).0, 0xA801);
    assert_eq!(hand.write(Op::SetPropertyValue, &[2, 0xDC04], &[0; 8]).0, 0x200F);
    assert_eq!(hand.write(Op::SetPropertyValue, &[2, 0xDC99], &[0; 8]).0, 0xA801);
    assert_eq!(hand.write(Op::SetPropertyValue, &[2, NAME], &[2, 0x61]).0, 0x2007);
    assert_eq!(hand.rename(2, ""), REFUSED);
    assert_eq!(hand.announce(0, "x", 0, "").0, 0x201A, "0 is no root for a send");
    assert_eq!(hand.ask(Op::BeginEditObject, &[1]).0, REFUSED, "a folder");
    hand.kept_the_rules();
}

#[test]
fn a_full_storage_takes_no_more_by_any_way() {
    let nodes = [Node::File("f/a", 10)];
    let phone = FakePhone::new("x").with_storage("Internal", 2, 12, &nodes).with_storage("Card", 9, 9, &[]);
    let mut hand = Hand::opened(&phone);
    assert_eq!(hand.ask(Op::MoveObject, &[1, 0x0002_0001, 0]).0, 0x200C);
    assert_eq!(hand.ask(Op::BeginEditObject, &[2]).0, OK);
    assert_eq!(hand.write(Op::SendPartialObject, &[2, 10, 0, 3], &[1; 3]).0, 0x200C);
    assert_eq!(hand.ask(Op::TruncateObject, &[2, 13, 0]).0, 0x200C);
    assert_eq!(hand.write(Op::SendPartialObject, &[2, 10, 0, 2], &[1; 1]).0, 0x2007, "less than it said");
    assert_eq!(phone.content("Internal/f/a").unwrap().len(), 11, "and that byte is written");
    hand.kept_the_rules();
}

#[test]
fn data_of_another_transaction_is_a_broken_rule() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.announce(ROOT, "new.bin", 3, "").0, OK);
    hand.command(Op::SendObject, &[]).unwrap();
    hand.link.send(&container(2, Op::SendObject.code(), hand.transaction + 1, b"abc"), NOW).unwrap();

    assert_eq!(hand.answer().0, 0x2007);
    one_broken_rule(&hand.phone, "data");
    assert_eq!(hand.phone.objects("Internal").len(), 2);
}

#[test]
fn a_file_larger_than_the_free_space_is_refused() {
    let mut hand = Hand::opened(&FakePhone::new("x").with_storage("Internal", 5, 100, &[]));
    assert_eq!(hand.announce(ROOT, "new.bin", 6, "").0, 0x200C);
    assert_eq!(hand.write(Op::SendObject, &[], &[1]).0, 0x2015, "nothing was announced");

    assert_eq!(hand.announce(ROOT, "new.bin", 0xFFFF_FFFF, "").0, OK);
    assert_eq!(hand.write(Op::SendObject, &[], &[1; 6]).0, 0x200C);
    assert_eq!(hand.phone.objects("Internal").len(), 0);

    assert_eq!(hand.send_file(ROOT, "new.bin", &[1; 5]).0, OK);
    assert_eq!(hand.announce(ROOT, "more.bin", 1, "").0, 0x200C, "what is free goes down");
    hand.kept_the_rules();
}

#[test]
fn an_announcement_holds_for_the_next_operation_alone() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.announce(ROOT, "new.bin", 1, "").0, OK);
    assert_eq!(hand.phone.content("Internal/new.bin"), None, "no file before its bytes");
    hand.read(Op::GetStorageInfo, &[STORAGE]);

    assert_eq!(hand.write(Op::SendObject, &[], &[1]).0, 0x2015);
    assert_eq!(hand.phone.content("Internal/new.bin"), None);
}

#[test]
fn a_name_that_is_there_is_refused() {
    let mut hand = Hand::opened(&with(&[Node::File("a", 1), Node::File("b", 2), Node::File("f/a", 3)]));
    for phone_ignores_case in [false, true] {
        if phone_ignores_case {
            hand = Hand::opened(&hand.phone.clone().ignoring_case());
        }
        assert_eq!(hand.announce(ROOT, "a", 9, "").0, REFUSED);
        assert_eq!(hand.rename(2, "a"), REFUSED);
        assert_eq!(hand.ask(Op::MoveObject, &[4, STORAGE, 0]).0, REFUSED);
        assert_eq!(hand.phone.content("Internal/a").unwrap(), made(1, 1));
        assert_eq!(hand.phone.objects("Internal").len(), 4);
        hand.bus.unplug(&hand.phone);
    }
}

#[test]
fn another_case_is_another_file_on_a_phone_that_tells_them_apart() {
    let mut hand = Hand::opened(&with(&[Node::File("a.jpg", 3)]));
    assert_eq!(hand.send_file(ROOT, "A.JPG", b"new").0, OK);
    assert_eq!(hand.phone.content("Internal/a.jpg").unwrap(), made(1, 3));
}

#[test]
fn another_case_is_replaced_and_its_old_handle_gives_the_new_bytes() {
    let nodes = [Node::File("photo.jpg", 5), Node::File("c.bin", 2), Node::File("f/PHOTO.JPG", 4)];
    let send = |hand: &mut Hand| hand.send_file(ROOT, "PHOTO.JPG", b"new").0;
    let rename = |hand: &mut Hand| hand.rename(2, "PHOTO.JPG");
    let move_there = |hand: &mut Hand| hand.ask(Op::MoveObject, &[4, STORAGE, 0]).0;
    let table: [(Act<'_>, u32, &[u8]); 3] =
        [(&send, 5, b"new"), (&rename, 2, &made(2, 2)), (&move_there, 4, &made(4, 4))];
    for (act, new, bytes) in table {
        let mut hand = Hand::opened(&with(&nodes).ignoring_case());
        assert_eq!(act(&mut hand), OK);

        assert_eq!((hand.whole(new), hand.whole(1)), (bytes.to_vec(), bytes.to_vec()));
        let handles = hand.handles(ROOT);
        assert!(handles.contains(&1) && handles.contains(&new), "{handles:?}");
        let (info, _) = hand.read(Op::GetObjectInfo, &[1]);
        assert_eq!(u32_at(&info, 8) as usize, bytes.len());
        hand.kept_the_rules();
    }
}

#[test]
fn a_cut_send_onto_another_case_costs_the_file_that_was_there() {
    let mut hand = Hand::opened(&with(&[Node::File("photo.jpg", 5)]).ignoring_case());
    half_sent(&mut hand, "PHOTO.JPG");
    hand.link.cancel(hand.transaction, NOW).unwrap();

    assert_eq!(hand.handles(ROOT), [1]);
    assert_eq!(hand.phone.content("Internal/photo.jpg"), None);
}

#[test]
fn a_folder_is_never_one_with_another_case_of_its_name() {
    let mut hand = Hand::opened(&with(&[Node::File("dcim/a", 5), Node::File("b", 1)]).ignoring_case());
    assert_eq!(hand.send_file(ROOT, "DCIM", b"x").0, REFUSED);
    assert_eq!(hand.rename(3, "Dcim"), REFUSED);
    assert_eq!(hand.rename(1, "B"), REFUSED);
    assert_eq!(hand.rename(1, "DCIM"), OK, "its own name in another case");
    assert_eq!(hand.write(Op::SendObjectInfo, &[STORAGE, ROOT], &object_info(0x3001, 0, "dCIM", "")).0, REFUSED);
    assert_eq!(hand.phone.content("Internal/DCIM/a").unwrap().len(), 5);
}

#[test]
fn a_delete_of_one_of_two_handles_takes_the_file_of_both() {
    for leftover in LEFTOVERS {
        let phone = with(&[Node::File("a.jpg", 3)]).ignoring_case().with_second_entry("Internal/a.jpg", "A.JPG");
        let mut hand = Hand::opened(&phone.with_leftover(leftover));
        assert_eq!(hand.ask(Op::DeleteObject, &[1]).0, OK);
        assert_eq!(hand.phone.content("Internal/A.JPG"), None);
        assert_eq!(hand.handles(ROOT), [2], "{leftover:?}");

        let expected = match leftover {
            Leftover::StillListed => (Some(3), REFUSED, REFUSED, REFUSED, OK),
            Leftover::Unknown => (None, 0x2009, 0x2009, 0x2009, 0x2009),
            Leftover::Refused => (Some(0), REFUSED, REFUSED, REFUSED, 0x2012),
        };
        hand.command(Op::GetObjectInfo, &[2]).unwrap();
        let info = hand.receive(512).unwrap();
        let size = (u16_at(&info, 4) == 2).then(|| u32_at(&info, 20));
        if size.is_some() {
            assert_eq!(hand.answer().0, OK);
        }
        let read = hand.ask(Op::GetObject, &[2]).0;
        let renamed = hand.rename(2, "b.jpg");
        let moved = hand.ask(Op::MoveObject, &[2, STORAGE, 0]).0;
        let deleted = hand.ask(Op::DeleteObject, &[2]).0;
        assert_eq!((size, read, renamed, moved, deleted), expected, "{leftover:?}");
        assert_eq!(hand.handles(ROOT), [2], "{leftover:?}");
        hand.kept_the_rules();
    }
}

#[test]
fn an_entry_left_behind_goes_with_its_folder() {
    let phone = with(&[Node::File("f/a.jpg", 3)]).with_second_entry("Internal/f/a.jpg", "A.JPG");
    let mut hand = Hand::opened(&phone);
    assert_eq!(hand.ask(Op::DeleteObject, &[2]).0, OK);
    assert_eq!(hand.ask(Op::DeleteObject, &[1]).0, OK);
    assert_eq!(hand.phone.objects("Internal").len(), 0);
}

#[test]
fn a_rename_or_a_move_of_one_of_two_entries_takes_the_file_with_it() {
    let acts: [Act<'_>; 2] = [&|hand| hand.rename(2, "b.jpg"), &|hand| hand.ask(Op::MoveObject, &[2, STORAGE, 0]).0];
    for act in acts {
        let phone = with(&[Node::File("f/a.jpg", 3)]).with_second_entry("Internal/f/a.jpg", "A.JPG");
        let mut hand = Hand::opened(&phone.with_leftover_acts(LeftoverActs::Refused));
        assert_eq!(act(&mut hand), OK);
        assert_eq!(hand.whole(2).len(), 3);
        assert!(hand.handles(1).contains(&3));
        assert_eq!(hand.ask(Op::GetObject, &[3]).0, REFUSED);
    }
}

#[test]
fn a_locked_phone_shows_no_storage() {
    let mut hand = Hand::opened(&phone().locked());
    assert_eq!(hand.read(Op::GetStorageIds, &[]).0, [0; 4]);
    assert_eq!(hand.read(Op::GetStorageIds, &[]).0, [0; 4]);
    assert_eq!(hand.ask(Op::GetStorageInfo, &[STORAGE]).0, 0x2008);
    assert_eq!(hand.ask(Op::GetObjectInfo, &[2]).0, 0x2009);
    assert_eq!(hand.ask(Op::DeleteObject, &[2]).0, 0x2009);
    assert_eq!(hand.event(), None);
}

#[test]
fn an_old_handle_means_another_file_after_a_replug() {
    let phone = with(&[Node::File("a", 1), Node::File("b", 2)]);
    let mut hand = Hand::opened(&phone);
    assert_eq!(hand.whole(2).len(), 2);

    hand.bus.replug(&phone);
    let mut hand = hand.claimed_again();
    assert_eq!(hand.open_session().0, OK);
    assert_eq!(hand.handles(ROOT), [2, 3]);
    assert_eq!(hand.whole(2).len(), 1, "the other file");
    assert_eq!(hand.ask(Op::GetObjectInfo, &[1]).0, 0x2009);
}

#[test]
fn a_session_left_open_is_found_open() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.open_session().0, 0x201E);

    let mut hand = hand.claimed_again();
    assert_eq!(hand.open_session().0, 0x201E);
    assert_eq!(hand.ask(Op::CloseSession, &[]).0, OK);
    assert_eq!(hand.open_session().0, OK);
    assert_eq!(hand.handles(ROOT), [1]);

    hand.bus.replug(&hand.phone);
    let mut hand = hand.claimed_again();
    assert_eq!(hand.open_session().0, OK, "an unplug ends it");
    hand.kept_the_rules();
}

#[test]
fn an_edit_without_its_beginning_is_refused() {
    let mut hand = Hand::opened(&phone());
    assert_eq!(hand.write(Op::SendPartialObject, &[2, 0, 0, 1], &[9]).0, REFUSED);
    assert_eq!(hand.ask(Op::TruncateObject, &[2, 0, 0]).0, REFUSED);
    assert_eq!(hand.ask(Op::EndEditObject, &[2]).0, REFUSED);
    assert_eq!(hand.phone.content("Internal/DCIM/a.jpg").unwrap(), made(2, 3));
}

#[test]
fn a_mistaken_kind_is_said_by_the_info_and_the_format_alone() {
    let mut hand = Hand::opened(&phone());
    hand.phone.mistake_kind("Internal/DCIM");
    hand.phone.mistake_kind("Internal/DCIM/a.jpg");

    for (handle, format) in [(1, 0x3000), (2, 0x3001)] {
        assert_eq!(u16_at(&hand.read(Op::GetObjectInfo, &[handle]).0, 4), format);
        assert_eq!(hand.read(Op::GetPropertyValue, &[handle, 0xDC02]).0, format.to_le_bytes());
    }
    assert_eq!(hand.ask(Op::DeleteObject, &[1]).0, OK);
    assert!(hand.phone.objects("Internal").is_empty(), "it is deleted with all that is in it");
}

#[test]
fn a_gate_that_nobody_can_open_any_more_lets_the_answer_through() {
    let mut hand = Hand::opened(&phone());
    let gate = hand.phone.hold_at(Op::GetObject);
    hand.command(Op::GetObject, &[2]).unwrap();
    let waiting = std::thread::spawn(move || hand.receive(512).unwrap().len());
    assert!(gate.wait_until_reached());

    drop(gate);

    assert_eq!(waiting.join().unwrap(), 15);
}

#[test]
fn an_unplug_ends_the_wait_at_a_gate() {
    let mut hand = Hand::opened(&phone());
    let gate = hand.phone.hold_at(Op::GetObject);
    let (bus, phone) = (hand.bus.clone(), hand.phone.clone());
    hand.command(Op::GetObject, &[2]).unwrap();
    let waiting = std::thread::spawn(move || hand.receive(512));
    assert!(gate.wait_until_reached());

    bus.unplug(&phone);

    assert_eq!(waiting.join().unwrap(), Err(UsbError::Gone));
    assert_eq!(Arc::strong_count(&gate), 1);
}

#[test]
fn a_token_is_cancelled_where_the_test_says() {
    for (bytes, blocks) in [(0, 0), (500, 1), (501, 2), (600, 2)] {
        let mut hand = Hand::opened(&with(&[Node::File("b.bin", 600)]));
        let token = CancelToken::new();
        hand.phone.cancel_at(Op::GetObject, bytes, &token);
        let mut came = 0;
        hand.command(Op::GetObject, &[1]).unwrap();
        while !token.is_cancelled() {
            assert_ne!(hand.receive(512).unwrap().len(), 0);
            came += 1;
        }
        assert_eq!(came, blocks, "{bytes} bytes");
    }
}

#[test]
fn a_block_twice_swapped_or_shifted_is_seen_past_the_first_64_kib() {
    const BLOCK: usize = 512 * 1024;
    let right = made(1, 3 * BLOCK as u64);
    let blocks: Vec<&[u8]> = right.chunks(BLOCK).collect();
    let wrong = [
        blocks[0..2].concat().into_iter().chain(blocks[1].iter().copied()).collect(),
        [blocks[0], blocks[2], blocks[1]].concat(),
        [blocks[0], &right[BLOCK + 1..], &[0]].concat(),
        made(2, right.len() as u64),
    ];
    for bytes in wrong {
        let mut hand = Hand::opened(&with(&[]).with_storage("Card", 1 << 30, 1 << 30, &[]));
        let info = object_info(0x3000, u32::try_from(bytes.len()).unwrap(), "new", "");
        assert_eq!(hand.write(Op::SendObjectInfo, &[0x0002_0001, ROOT], &info).0, OK);
        assert_eq!(hand.write(Op::SendObject, &[], &bytes).0, OK);

        assert_ne!(hand.phone.content("Card/new").unwrap(), right);
        assert!(!hand.phone.holds("Card/new", right.len() as u64, |offset| phone_byte("My phone", 1, offset)));
    }
}

#[test]
fn a_length_that_is_not_the_files_is_not_held() {
    let phone = phone();
    let byte = |offset| phone_byte("My phone", 2, offset);
    assert!(phone.holds("Internal/DCIM/a.jpg", 3, byte));
    assert!(!phone.holds("Internal/DCIM/a.jpg", 2, byte));
    assert!(!phone.holds("Internal/DCIM/a.jpg", 4, byte));
    assert!(!phone.holds("Internal/DCIM", 0, byte));
    phone.assert_kept();
}

#[test]
fn a_file_too_large_to_show_whole_is_said() {
    let phone = with(&[Node::File("film.bin", (64 << 20) + 1)]);
    assert_eq!(phone.content("Internal/film.bin"), None);
    one_broken_rule(&phone, "the test");
}
