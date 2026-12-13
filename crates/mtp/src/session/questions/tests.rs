use super::super::Turn;
use crate::datasets::StorageInfo;
use crate::error::MtpError;

/// As a function: a closure that only calls the method is a lint, and the method alone is not general enough.
fn storages(turn: &mut Turn<'_>) -> Result<Vec<(u32, Option<StorageInfo>)>, MtpError> {
    turn.storages()
}

mod negative {
    use std::time::Duration;

    use commander_core::UsbError;
    use commander_testing::{Ability, FakePhone, Fault, Node, PhoneOperation};

    use crate::codec::Encoder;
    use crate::codes::{OK, Op};
    use crate::container::ContainerKind;
    use crate::error::MtpError;
    use crate::session::questions::ObjectSize;
    use crate::session::scripted_link::{ScriptedLink, Transfer, answered, container, lent};
    use crate::session::testing::{BIG, Opened, STORAGE, handle, phone};
    use crate::session::{Flow, Session, SessionEnd};

    /// A phone that gives `bytes` to `op`, with its own datasets from the fixtures for the rest.
    fn giving(op: Op, bytes: Vec<u8>) -> ScriptedLink {
        ScriptedLink::answering(512, move |asked, transaction, _| {
            let fixture = |name| commander_testing::hex_fixture(name).unwrap();
            let data = if asked == op.code() {
                bytes.clone()
            } else if asked == Op::GetStorageInfo.code() {
                fixture("data-storage-info")
            } else {
                fixture("data-object-info-over-4-gib")
            };
            let data = container(ContainerKind::Data, asked, transaction, &data);
            vec![Transfer::Bytes(data), answered(OK, transaction, &[])]
        })
    }

    #[test]
    fn a_slot_without_a_card_is_no_storage() {
        let mut ids = Encoder::new();
        for number in [3, 0x0001_0001, 0x0002_0000, 0x0003_0001] {
            ids.u32(number);
        }
        let mut link = giving(Op::GetStorageIds, ids.finish());

        let storages = lent(&mut link, |link| Session::alone(link, super::storages)).unwrap();

        assert_eq!(storages.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [0x0001_0001, 0x0003_0001]);
    }

    /// As many ids as the list of storages can hold, or `count` of them.
    fn ids(count: u32) -> Vec<u8> {
        let mut ids = Encoder::new();
        for number in std::iter::once(count).chain((0..count).map(|index| (index << 16) | 1)) {
            ids.u32(number);
        }
        ids.finish()
    }

    #[test]
    fn no_more_than_eight_storages_are_asked_for() {
        let mut link = giving(Op::GetStorageIds, ids(1000));

        let storages = lent(&mut link, |link| Session::alone(link, super::storages)).unwrap();

        assert_eq!((storages.len(), link.commands().len()), (8, 9));
        // The sends are waits too: all of them together fit into the question's 10 s.
        assert!(link.send_limits.iter().sum::<Duration>() <= Duration::from_secs(10), "{:?}", link.send_limits);
    }

    #[test]
    fn a_storage_that_says_more_than_4_kib_is_malformed() {
        for op in [Op::GetStorageIds, Op::GetStorageInfo] {
            let mut bytes = match op {
                Op::GetStorageIds => ids(1),
                _ => commander_testing::hex_fixture("data-storage-info").unwrap(),
            };
            bytes.resize(4097, 0);
            let mut link = ScriptedLink::answering(512, move |asked, transaction, _| {
                let data = if asked == op.code() { bytes.clone() } else { ids(1) };
                let data = container(ContainerKind::Data, asked, transaction, &data);
                vec![Transfer::Bytes(data), answered(OK, transaction, &[])]
            });

            let storages = lent(&mut link, |link| Session::alone(link, super::storages));

            assert_eq!(storages.err(), Some(MtpError::Malformed), "{op:?}");
        }
    }

    #[test]
    fn all_storages_together_are_one_question_to_wait_for() {
        // Each answer within its limit, all of them not.
        let mut link = ScriptedLink::answering(512, move |op, transaction, _| {
            let data = if op == Op::GetStorageIds.code() {
                ids(16)
            } else {
                commander_testing::hex_fixture("data-storage-info").unwrap()
            };
            let mut transfers: Vec<Transfer> = (0..15).map(|_| Transfer::Fails(UsbError::TimedOut)).collect();
            transfers.push(Transfer::Bytes(container(ContainerKind::Data, op, transaction, &data)));
            transfers.push(answered(OK, transaction, &[]));
            transfers
        });

        let storages = lent(&mut link, |link| Session::alone(link, super::storages));

        assert_eq!(storages.err(), Some(MtpError::Link(UsbError::TimedOut)));
        assert_eq!(link.commands().len(), 3);
    }

    #[test]
    fn storages_that_halt_one_after_another_are_one_question_too() {
        // Each refuses 4 s after its halt, and each send counts as the second it may take.
        let mut link = ScriptedLink::answering(512, move |op, transaction, _| {
            if op == Op::GetStorageIds.code() {
                let data = container(ContainerKind::Data, op, transaction, &ids(16));
                return vec![Transfer::Bytes(data), answered(OK, transaction, &[])];
            }
            let silence = (0..16).map(|_| Transfer::Fails(UsbError::TimedOut));
            let halt = std::iter::once(Transfer::Fails(UsbError::Stalled));
            halt.chain(silence).chain([answered(0x2002, transaction, &[])]).collect()
        });

        let storages = lent(&mut link, |link| Session::alone(link, super::storages));

        assert_eq!(storages.err(), Some(MtpError::Link(UsbError::Stalled)));
        assert_eq!(link.commands().len(), 3);
    }

    #[test]
    fn a_block_of_another_length_than_the_phone_says_is_malformed() {
        for (came, said, read) in
            [(0, 5, Err(MtpError::Malformed)), (5, 6, Err(MtpError::Malformed)), (5, 5, Ok(5)), (5, 0, Ok(5))]
        {
            let data = container(ContainerKind::Data, Op::GetPartialObject64.code(), 1, &vec![5; came]);
            let mut script = vec![answered(OK, 1, &[said])];
            if came > 0 {
                script.insert(0, Transfer::Bytes(data));
            }
            let mut link = ScriptedLink::new(64, script);
            let block = lent(&mut link, |link| {
                Session::alone(link, |turn| turn.block(handle(1), 0, 10, &mut |_| Flow::Continue(())))
            });
            assert_eq!(block, read, "{came} came, {said} said");
        }
    }

    #[test]
    fn a_storage_the_phone_says_nothing_of_is_listed_all_the_same() {
        let opened = Opened::new(phone().with_storage("Card", 1, 2, &[]));
        opened.phone.0.fail(Fault::Refuse { operation: PhoneOperation::GetStorageInfo, code: 0x2002 });

        let storages = opened.turn(super::storages).unwrap();

        let said: Vec<_> =
            storages.iter().map(|(id, info)| (*id, info.as_ref().map(|info| info.name.as_str()))).collect();
        assert_eq!(said, [(0x0001_0001, None), (0x0002_0001, Some("Card"))]);
        opened.assert_goes_on();
    }

    #[test]
    fn a_big_size_without_the_property_is_unknown() {
        let nodes = [Node::File("film.mp4", 5 << 30)];
        let big = FakePhone::new("One").with_storage("Internal", 1 << 33, 1 << 34, &nodes);
        let opened = Opened::new(big.without(Ability::PropertyValues));

        assert_eq!(opened.turn(|turn| turn.object(handle(1))).unwrap().1, ObjectSize::TooLargeToSay);
        opened.assert_goes_on();
    }

    #[test]
    fn a_size_that_contradicts_the_info_is_unknown() {
        for size in [0, 3, u64::from(u32::MAX) - 1] {
            let mut link = giving(Op::GetObjectPropValue, size.to_le_bytes().to_vec());
            let object = lent(&mut link, |link| Session::alone(link, |turn| turn.object(handle(1)))).unwrap();
            assert_eq!(object.1, ObjectSize::TooLargeToSay, "{size}");
        }
    }

    #[test]
    fn a_phone_that_loses_its_session_at_the_size_says_no_size() {
        let nodes = [Node::File("film.mp4", 5 << 30)];
        let opened = Opened::new(FakePhone::new("One").with_storage("Internal", 1 << 33, 1 << 34, &nodes));
        opened.phone.0.fail(Fault::Refuse { operation: PhoneOperation::GetPropertyValue, code: 0x2003 });

        assert_eq!(opened.turn(|turn| turn.object(handle(1))).err(), Some(MtpError::Refused { code: 0x2003 }));
        opened.assert_over(SessionEnd::Silent);
    }

    #[test]
    fn the_whole_storage_is_never_asked_for_its_handles() {
        let opened = Opened::new(phone());

        assert_eq!(opened.turn(|turn| turn.handles(STORAGE, None)), Ok(vec![1]));
        assert_eq!(opened.turn(|turn| turn.handles(STORAGE, Some(handle(1)))), Ok(vec![2, 3]));

        let asked: Vec<Vec<u32>> = opened.phone.0.calls().into_iter().map(|call| call.parameters).collect();
        assert_eq!(asked, [[STORAGE, 0, u32::MAX], [STORAGE, 0, 1]]);
    }

    #[test]
    fn a_handle_list_with_more_or_fewer_bytes_than_its_count_is_malformed() {
        let operation = PhoneOperation::GetObjectHandles;
        for fault in [Fault::TrailingBytes { operation }, Fault::Malformed { operation }] {
            // Also of an empty folder: it is not said to be empty.
            for (storage, folder) in [(STORAGE, 1), (0x0002_0001, 4)] {
                let opened = Opened::new(phone().with_storage("Card", 1, 2, &[Node::Folder("empty")]));
                opened.phone.0.fail(fault.clone());

                let listed = opened.turn(|turn| turn.handles(storage, Some(handle(folder))));

                assert_eq!(listed, Err(MtpError::Malformed), "{fault:?}, folder {folder}");
                opened.assert_over(SessionEnd::Silent);
            }
        }
    }

    #[test]
    fn a_number_that_is_no_handle_is_still_listed() {
        let mut numbers = Encoder::new();
        for number in [3, 7, 0, u32::MAX] {
            numbers.u32(number);
        }
        let mut link = giving(Op::GetObjectHandles, numbers.finish());

        let listed = lent(&mut link, |link| Session::alone(link, |turn| turn.handles(STORAGE, None)));

        assert_eq!(listed, Ok(vec![7, 0, u32::MAX]));
    }

    #[test]
    fn a_block_longer_than_asked_is_malformed_and_not_handed_on() {
        let mut link = giving(Op::GetPartialObject64, vec![5; 2_000_000]);
        let mut came = 0;

        let read = lent(&mut link, |link| {
            Session::alone(link, |turn| {
                let read = turn.block(handle(1), 0, 1_000_000, &mut |block| {
                    came += block.len();
                    Flow::Continue(())
                });
                assert_eq!(turn.end_now(), Some(SessionEnd::Silent));
                read
            })
        });

        assert_eq!((read, came), (Err(MtpError::Malformed), 0));
        // Cancelled as the link goes, and nothing more is read.
        assert_eq!((link.cancelled.len(), link.received.len()), (1, 1));
    }

    #[test]
    fn a_block_at_the_end_is_empty() {
        let opened = Opened::new(phone());

        assert_eq!(opened.turn(|turn| turn.block(handle(3), BIG, 100, &mut |_| Flow::Continue(()))), Ok(0));
    }
}

mod positive {
    use commander_testing::{FakePhone, Node, phone_byte};

    use crate::session::Flow;
    use crate::session::questions::{ObjectSize, READ_BLOCK, halves};
    use crate::session::testing::{BIG, Opened, handle, phone};

    #[test]
    fn the_storages_have_their_space_and_names() {
        let opened = Opened::new(phone().with_storage("Card", 10, 20, &[]));

        let storages = opened.turn(super::storages).unwrap();

        let said: Vec<_> = storages
            .iter()
            .flat_map(|(id, info)| info.iter().map(|info| (*id, info.name.as_str(), info.free, info.total)))
            .collect();
        assert_eq!(said, [(0x0001_0001, "Internal", 1 << 33, 1 << 34), (0x0002_0001, "Card", 10, 20)]);
    }

    #[test]
    fn an_object_has_its_info_and_its_size() {
        let (info, size) = Opened::new(phone()).turn(|turn| turn.object(handle(3))).unwrap();

        assert_eq!((info.name.as_str(), info.parent, size), ("b.bin", 1, ObjectSize::Known(BIG)));
    }

    #[test]
    fn a_size_over_4_gib_is_read_by_the_property() {
        let most = u64::from(u32::MAX);
        let nodes = [Node::File("a", most - 1), Node::File("b", most), Node::File("c", 5 << 30)];
        let opened = Opened::new(FakePhone::new("One").with_storage("Internal", 1 << 34, 1 << 35, &nodes));

        for (raw, size) in [(1, most - 1), (2, most), (3, 5 << 30)] {
            assert_eq!(opened.turn(|turn| turn.object(handle(raw))).unwrap().1, ObjectSize::Known(size));
        }
    }

    #[test]
    fn a_block_is_read_past_4_gib() {
        let nodes = [Node::File("film.mp4", 5 << 30)];
        let opened = Opened::new(FakePhone::new("One").with_storage("Internal", 1 << 33, 1 << 34, &nodes));
        let offset = (4 << 30) + 123;
        let mut came = Vec::new();

        let read = opened.turn(|turn| {
            // Never more than a block.
            turn.block(handle(1), offset, u32::MAX, &mut |block| {
                came.extend_from_slice(block);
                Flow::Continue(())
            })
        });

        assert_eq!(read, Ok(READ_BLOCK.into()));
        assert_eq!(came.len() as u64, u64::from(READ_BLOCK));
        assert!((offset..).zip(&came).all(|(at, byte)| *byte == phone_byte("One", 1, at)));
        assert_eq!(opened.phone.0.calls()[0].parameters, [1, 123, 1, READ_BLOCK]);
        assert_eq!(halves(offset), [123, 1]);
    }
}
