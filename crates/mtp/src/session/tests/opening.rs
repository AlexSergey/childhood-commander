//! How a session begins.

mod negative {
    use commander_core::{CancelToken, UsbBus, UsbError};
    use commander_testing::{FakeUsbBus, Fault, PhoneOperation};

    use crate::codes::{OK, Op};
    use crate::container::ContainerKind;
    use crate::error::MtpError;
    use crate::session::scripted_link::{ScriptedLink, SharedLink, Transfer, answered, container};
    use crate::session::testing::{Kept, Told, opened_on, phone};
    use crate::session::{Epochs, Session};

    #[test]
    fn opening_stops_when_asked() {
        for operation in [PhoneOperation::GetDeviceInfo, PhoneOperation::OpenSession] {
            let phone = Kept(phone());
            let (bus, stop) = (FakeUsbBus::new().with(&phone.0), CancelToken::new());
            phone.0.cancel_at(operation, 0, &stop);

            let (session, told) = opened_on(&bus, &stop);

            assert_eq!(session.err(), Some(MtpError::Cancelled), "{operation:?}");
            assert_eq!(phone.0.calls().last().unwrap().operation, operation);
            assert_eq!(told.all(), []);
            assert!(bus.open(bus.phones()[0].id).is_ok(), "the link is still held");
        }
    }

    #[test]
    fn opening_stops_when_asked_while_the_phone_is_brought_back() {
        // Bytes of another program, then nothing: the phone stays busy.
        let mut link = ScriptedLink::new(64, vec![Transfer::Bytes(vec![0xFF; 12])]);
        let stop = CancelToken::new();
        let stops = stop.clone();
        link.statuses = vec![Ok(crate::codes::DEVICE_BUSY); 100].into();
        link.at_status = Some(Box::new(move || stops.cancel()));
        let link = SharedLink::new(link);

        let session = Session::open(Box::new(link.clone()), Epochs::default().next(), &stop, Told::default().notify());

        assert_eq!(session.err(), Some(MtpError::Cancelled));
        assert!(link.is_let_go());
        let link = link.lock();
        assert_eq!((link.statuses_asked, link.received.len()), (1, 2));
    }

    #[test]
    fn an_opening_stopped_before_it_began_sends_nothing() {
        let (link, stop) = (SharedLink::new(ScriptedLink::new(64, Vec::new())), CancelToken::new());
        stop.cancel();

        let session = Session::open(Box::new(link.clone()), Epochs::default().next(), &stop, Told::default().notify());

        assert_eq!(session.err(), Some(MtpError::Cancelled));
        assert!(link.is_let_go() && link.lock().sent.is_empty() && link.lock().cancelled.is_empty());
    }

    #[test]
    fn a_silent_phone_cannot_be_opened() {
        for operation in [PhoneOperation::GetDeviceInfo, PhoneOperation::OpenSession] {
            let phone = Kept(phone());
            let bus = FakeUsbBus::new().with(&phone.0);
            phone.0.fail(Fault::Silent { operation });

            let (session, _) = opened_on(&bus, &CancelToken::new());

            assert_eq!(session.err(), Some(MtpError::Link(UsbError::TimedOut)), "{operation:?}");
            assert_eq!(phone.0.calls().last().unwrap().operation, operation);
        }
    }

    #[test]
    fn a_phone_that_takes_nothing_is_brought_back_once_and_no_more() {
        let link = SharedLink::new(ScriptedLink::new(64, Vec::new()));
        let (epoch, stop) = (Epochs::default().next(), CancelToken::new());

        let session = Session::open(Box::new(link.clone()), epoch, &stop, Told::default().notify());

        assert_eq!(session.err(), Some(MtpError::Link(UsbError::TimedOut)));
        assert!(link.is_let_go());
        let link = link.lock();
        // Asked, brought back, asked again; and cancelled once more before the link goes.
        let sent: Vec<u16> = link.commands().into_iter().map(|(op, _, _)| op).collect();
        assert_eq!((sent, link.cancelled.clone()), (vec![Op::GetDeviceInfo.code(); 2], vec![0, 0]));
        // 5 s each, and the slices of the recovery until nothing more comes.
        assert_eq!((link.received.len(), link.statuses_asked), (42, 1));
    }

    #[test]
    fn a_phone_that_does_not_come_back_is_said_as_silent() {
        let mut link = ScriptedLink::new(64, Vec::new());
        link.cancels = [Err(UsbError::Failed)].into();
        let link = SharedLink::new(link);
        let (epoch, stop) = (Epochs::default().next(), CancelToken::new());

        let session = Session::open(Box::new(link.clone()), epoch, &stop, Told::default().notify());

        assert_eq!(session.err(), Some(MtpError::Link(UsbError::TimedOut)));
        let link = link.lock();
        assert_eq!((link.sent.len(), link.cancelled.clone()), (1, vec![0]));
    }

    #[test]
    fn a_second_malformed_opening_fails() {
        let phone = Kept(phone());
        let bus = FakeUsbBus::new().with(&phone.0);
        for _ in 0..2 {
            phone.0.fail(Fault::Malformed { operation: PhoneOperation::GetDeviceInfo });
        }

        assert_eq!(opened_on(&bus, &CancelToken::new()).0.err(), Some(MtpError::Malformed));
        assert_eq!(phone.0.calls().len(), 2);
    }

    #[test]
    fn a_phone_that_never_lets_the_old_session_go_is_refused() {
        let link = ScriptedLink::answering(64, |op, transaction, _| {
            if op == Op::GetDeviceInfo.code() {
                let info = commander_testing::hex_fixture("data-device-info").unwrap();
                let info = container(ContainerKind::Data, op, transaction, &info);
                return vec![Transfer::Bytes(info), answered(OK, transaction, &[])];
            }
            vec![answered(if op == Op::OpenSession.code() { 0x201E } else { OK }, transaction, &[])]
        });
        let link = SharedLink::new(link);
        let (epoch, stop) = (Epochs::default().next(), CancelToken::new());

        let session = Session::open(Box::new(link.clone()), epoch, &stop, Told::default().notify());

        assert_eq!(session.err(), Some(MtpError::Refused { code: 0x201E }));
        assert_eq!(link.lock().sent.len(), 4);
    }
}

mod positive {
    use std::time::Duration;

    use commander_core::{CancelToken, UsbBus};
    use commander_testing::{Ability, FakeUsbBus, Fault, PhoneOperation, hex_fixture};

    use crate::codes::{OK, Op};
    use crate::container::{Container, ContainerKind};
    use crate::session::scripted_link::{ScriptedLink, SharedLink, Transfer, answered, container};
    use crate::session::testing::{Kept, Opened, STORAGE, Told, opened_on, phone};
    use crate::session::{Epoch, Epochs, Session};

    #[test]
    fn a_session_left_open_is_closed_and_opened() {
        let phone = Kept(phone());
        let bus = FakeUsbBus::new().with(&phone.0);
        // A program that died: the link went without a word to the phone.
        drop(opened_on(&bus, &CancelToken::new()).0.unwrap());
        phone.0.forget_calls();

        let session = opened_on(&bus, &CancelToken::new()).0.unwrap();

        let calls: Vec<_> = phone.0.calls().into_iter().map(|call| (call.operation, call.transaction)).collect();
        let open = (PhoneOperation::OpenSession, 0);
        assert_eq!(calls, [(PhoneOperation::GetDeviceInfo, 0), open, (PhoneOperation::CloseSession, 1), open]);
        // The numbers start anew with the session.
        session.turn(&CancelToken::new(), |turn| turn.handles(STORAGE, None)).unwrap();
        assert_eq!(phone.0.calls()[4].transaction, 1);
    }

    #[test]
    fn bytes_left_from_another_program_are_drained() {
        let mut left = Some(vec![Transfer::Bytes(container(ContainerKind::Data, 0x1009, 7, &[5; 2_000_000]))]);
        let link = ScriptedLink::answering(512, move |op, transaction, _| {
            let mut transfers = left.take().unwrap_or_default();
            if op == Op::GetDeviceInfo.code() {
                let info = hex_fixture("data-device-info").unwrap();
                transfers.push(Transfer::Bytes(container(ContainerKind::Data, op, transaction, &info)));
            }
            transfers.push(answered(OK, transaction, &[]));
            transfers
        });
        let (link, stop) = (SharedLink::new(link), CancelToken::new());

        let session = Session::open(Box::new(link.clone()), Epochs::default().next(), &stop, Told::default().notify());

        assert_eq!(session.unwrap().info().model, "My phone");
        let sent: Vec<u16> = link.lock().commands().into_iter().map(|(op, _, _)| op).collect();
        assert_eq!(sent, [Op::GetDeviceInfo, Op::GetDeviceInfo, Op::OpenSession].map(Op::code));
        assert_eq!(link.lock().cancelled, [0]);
    }

    #[test]
    fn a_phone_left_in_the_middle_by_a_program_that_died_is_brought_back() {
        // It still hands over a file, so it takes no command until it is cancelled.
        let phone = Kept(phone().staying_in_the_middle());
        let bus = FakeUsbBus::new().with(&phone.0);
        let (mut link, events) = bus.open(bus.phones()[0].id).unwrap();
        for (op, transaction, params) in [(Op::OpenSession, 0, &[1][..]), (Op::GetObject, 1, &[3])] {
            link.send(&Container::command(op, transaction, params), Duration::from_secs(1)).unwrap();
            link.receive(&mut [0; 512], Duration::from_secs(1)).unwrap();
        }
        drop((link, events));

        let session = opened_on(&bus, &CancelToken::new()).0.unwrap();

        assert_eq!(session.end(), None);
        session.turn(&CancelToken::new(), |turn| turn.handles(STORAGE, None)).unwrap();
    }

    #[test]
    fn one_malformed_opening_is_tried_again() {
        let phone = Kept(phone());
        let bus = FakeUsbBus::new().with(&phone.0);
        phone.0.fail(Fault::Malformed { operation: PhoneOperation::OpenSession });

        // The phone has opened it all the same: it is closed and opened anew.
        assert_eq!(opened_on(&bus, &CancelToken::new()).0.unwrap().end(), None);
    }

    #[test]
    fn each_session_has_its_own_epoch() {
        let epochs = Epochs::default();
        let numbers = [epochs.next(), epochs.next(), epochs.next()];

        assert_eq!(numbers.map(Epoch::get), [1, 2, 3]);
        assert_eq!(numbers.map(|epoch| epoch.to_string()), ["1", "2", "3"]);

        let opened = Opened::new(phone());
        assert_eq!(opened.session.epoch(), Epochs::default().next());
        assert_eq!(format!("{:?}", opened.session), "Session { epoch: Epoch(1), end: None, .. }");
    }

    #[test]
    fn the_abilities_are_those_of_the_device_info() {
        let all = Opened::new(phone()).session.abilities();
        assert!(all.renames && all.moves && all.partial_reads && all.edits);
        assert!(all.property_values && all.property_list && all.sends && all.deletes);

        let opened = Opened::new(phone().without(Ability::Edits).without(Ability::Delete));
        let mut left = all;
        (left.edits, left.deletes) = (false, false);
        assert_eq!(opened.session.abilities(), left);
        assert_eq!((opened.session.info().maker.as_str(), opened.session.info().model.as_str()), ("Fake", "One"));
    }
}
