//! A cue that never happened fails its test: such a test would prove nothing.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use commander_core::{CancelToken, UsbError};

use super::super::hand::{Hand, NOW, OK, REFUSED, ROOT, STORAGE, container, made, phone, with};
use crate::{FakePhone, Fault, Node, PhoneOperation as Op};

/// Asks something of a phone.
type Cue<'a> = &'a dyn Fn(&FakePhone);

/// The only cue that did nothing, by a part of its text; then it is forgotten.
fn one_unused(phone: &FakePhone, part: &str) {
    let unused = phone.unused_cues();
    assert!(unused.len() == 1 && unused[0].contains(part), "{part}: {unused:?}");
    phone.forget_cues();
    assert_eq!(phone.unused_cues(), [] as [String; 0]);
}

#[test]
fn a_cue_whose_operation_never_came_is_told() {
    let token = CancelToken::new();
    let cues: [(Cue<'_>, &str); 8] = [
        (&|phone| phone.fail(Fault::Silent { operation: Op::GetObject }), "Silent"),
        (&|phone| phone.fail_at(2, Fault::Silent { operation: Op::GetStorageIds }), "Silent"),
        (&|phone| phone.when(Op::GetObject, 1, |_| ()), "when"),
        (&|phone| phone.slow_at(Op::GetObject, 1), "slow_at"),
        (&|phone| phone.cancel_at(Op::GetObject, 0, &token), "cancel_at"),
        (&|phone| drop(phone.hold_at(Op::GetObject)), "hold_at"),
        (&|phone| phone.fail(Fault::NoCancel), "NoCancel"),
        (&|phone| phone.fail(Fault::KeepsPartial), "KeepsPartial"),
    ];
    for (cue, part) in cues {
        let mut hand = Hand::opened(&phone());
        cue(&hand.phone);
        hand.read(Op::GetStorageIds, &[]);
        one_unused(&hand.phone, part);
    }
    let phone = phone();
    phone.keeping_handles();
    one_unused(&phone, "keeping_handles");
}

#[test]
fn a_fault_that_changed_nothing_is_told() {
    let nothing = Fault::PutsElsewhere { storage: None, parent: Some(0), handle: None };
    let table = [
        (Fault::TrailingBytes { operation: Op::GetObject }, Op::GetObject, 9, 0x2009),
        (Fault::Ends { operation: Op::GetObject, bytes: 0 }, Op::GetObject, 9, 0x2009),
        (Fault::Refuse { operation: Op::Other(0x9999), code: REFUSED }, Op::Other(0x9999), 0, 0x2005),
    ];
    for (fault, op, handle, code) in table {
        let mut hand = Hand::opened(&phone());
        hand.phone.fail(fault);
        assert_eq!(hand.ask(op, &[handle]).0, code);
        one_unused(&hand.phone, "changed nothing");
    }
    for (name, code) in [("new", OK), ("", REFUSED)] {
        let mut hand = Hand::opened(&phone());
        hand.phone.fail(nothing.clone());
        assert_eq!(hand.announce(ROOT, name, 0, "").0, code);
        one_unused(&hand.phone, "PutsElsewhere");
    }
    let mut hand = Hand::opened(&phone());
    hand.phone.fail(Fault::Ends { operation: Op::GetObject, bytes: 3 });
    assert_eq!(hand.whole(2), made(2, 3));
    one_unused(&hand.phone, "Ends");
}

#[test]
fn a_cue_cut_off_before_it_happened_is_told() {
    let mut hand = Hand::opened(&with(&[Node::File("b.bin", 5000)]));
    let token = CancelToken::new();
    hand.phone.cancel_at(Op::GetObject, 4000, &token);
    hand.command(Op::GetObject, &[1]).unwrap();
    hand.receive(512).unwrap();
    hand.link.cancel(hand.transaction, NOW).unwrap();
    assert!(!token.is_cancelled());
    one_unused(&hand.phone, "cancel_at");

    hand.phone.fail(Fault::Malformed { operation: Op::SendObject });
    assert_eq!(hand.announce(ROOT, "new.bin", 1000, "").0, OK);
    hand.command(Op::SendObject, &[]).unwrap();
    let start = container(2, Op::SendObject.code(), hand.transaction, &[7; 1000]);
    hand.link.send(&start[..512], NOW).unwrap();
    hand.link.cancel(hand.transaction, NOW).unwrap();
    one_unused(&hand.phone, "Malformed");
}

#[test]
fn the_last_clone_fails_the_test_when_a_cue_waits() {
    let waiting = phone();
    waiting.fail(Fault::Silent { operation: Op::GetObject });
    let clone = waiting.clone();
    drop(waiting);

    let failed = catch_unwind(AssertUnwindSafe(|| drop(clone))).unwrap_err();

    let text = failed.downcast_ref::<String>().unwrap();
    assert!(text.contains("Silent") && text.contains("forget_cues"), "{text}");
}

#[test]
fn a_test_that_fails_already_says_its_own_failure() {
    let failed = catch_unwind(|| {
        let waiting = phone();
        waiting.fail(Fault::Silent { operation: Op::GetObject });
        assert_eq!(waiting.objects("none").len(), 1, "the first failure");
    });

    let text = failed.unwrap_err().downcast::<String>().unwrap();
    assert!(text.contains("the first failure"), "{text}");
}

#[test]
fn a_silent_phone_still_reaches_its_gate_and_cancels_its_token() {
    let mut hand = Hand::opened(&phone());
    let token = CancelToken::new();
    hand.phone.fail(Fault::Silent { operation: Op::DeleteObject });
    hand.phone.cancel_at(Op::DeleteObject, 0, &token);
    let gate = hand.phone.hold_at(Op::DeleteObject);
    hand.command(Op::DeleteObject, &[2]).unwrap();
    assert!(token.is_cancelled());

    gate.open();

    assert_eq!(hand.receive(512), Err(UsbError::TimedOut));
    assert!(gate.wait_until_reached());
    assert_eq!(hand.link.cancel(hand.transaction, NOW), Err(UsbError::TimedOut));
    hand.kept_the_rules();
}

#[test]
fn an_act_is_given_its_phone_and_the_bus_and_keeps_neither_alive() {
    let mut hand = Hand::opened(&phone());
    hand.phone.when(Op::GetStorageInfo, 1, |phone| phone.bus().unwrap().unplug(phone));
    assert_eq!(hand.command(Op::GetStorageInfo, &[STORAGE]), Err(UsbError::Gone));
    assert!(hand.phone.bus().is_none());

    let waiting = phone();
    waiting.when(Op::GetObject, 1, FakePhone::forget_calls);
    assert!(catch_unwind(AssertUnwindSafe(|| drop(waiting))).is_err(), "the act does not hide itself");
}

#[test]
fn one_call_names_the_cues_and_the_broken_rules() {
    let failure = |phone: &FakePhone| -> String {
        let failed = catch_unwind(AssertUnwindSafe(|| phone.assert_kept())).unwrap_err();
        *failed.downcast::<String>().unwrap()
    };
    let phone = phone();
    phone.assert_kept();

    phone.fail(Fault::Ends { operation: Op::DeleteObject, bytes: 1 });
    assert!(failure(&phone).contains("DeleteObject"), "a fault that can not happen");
    phone.slow_at(Op::GetObject, 1);
    let both = failure(&phone);
    assert!(both.contains("DeleteObject") && both.contains("slow_at"), "{both}");

    phone.forget_cues();
    phone.forget_broken_rules();
    phone.assert_kept();
}

#[test]
fn a_cancel_where_no_byte_came_did_not_happen() {
    let token = CancelToken::new();
    let mut hand = Hand::opened(&phone());
    for (bytes, handle, code) in [(4, 2, OK), (1, 9, 0x2009)] {
        hand.phone.cancel_at(Op::GetObject, bytes, &token);
        hand.command(Op::GetObject, &[handle]).unwrap();
        if code == OK {
            assert_eq!(hand.phase().0, made(2, 3));
        }
        assert_eq!(hand.answer().0, code);
        one_unused(&hand.phone, "cancel_at");
    }
    hand.phone.cancel_at(Op::SendObject, 1, &token);
    assert_eq!(hand.write(Op::SendObject, &[], &[7; 9]).0, 0x2015);
    one_unused(&hand.phone, "cancel_at");

    hand.phone.cancel_at(Op::SendObject, 10, &token);
    assert_eq!(hand.send_file(ROOT, "new.bin", &[7; 9]).0, OK);
    one_unused(&hand.phone, "cancel_at");
    assert!(!token.is_cancelled());
}

#[test]
fn a_forgotten_act_may_use_the_phone_as_it_goes() {
    /// Only for a fake that forgets it with its lock held: that would wait for ever.
    const GUARD: Duration = Duration::from_secs(10);
    struct AsksAtItsEnd(FakePhone, mpsc::Sender<usize>);
    impl Drop for AsksAtItsEnd {
        fn drop(&mut self) {
            self.1.send(self.0.calls().len()).unwrap();
        }
    }
    let (gone, told) = mpsc::channel();
    let forgetting = thread::spawn(move || {
        let phone = phone();
        let asks = AsksAtItsEnd(phone.clone(), gone);
        phone.when(Op::GetObject, 1, move |_| drop(asks));
        phone.forget_cues();
        phone.assert_kept();
    });

    assert_eq!(told.recv_timeout(GUARD), Ok(0));
    forgetting.join().unwrap();
}
