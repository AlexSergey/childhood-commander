use super::Turn;
use crate::codes::{OK, Op};
use crate::container::ContainerKind;
use crate::error::MtpError;
use crate::session::Session;
use crate::session::scripted_link::{ScriptedLink, Transfer, answered, container, lent};
use crate::session::wire::BLOCK;

/// One turn on `link`, which nothing was asked on before.
fn on<T>(link: &mut ScriptedLink, work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>) -> Result<T, MtpError> {
    lent(link, |link| Session::alone(link, work))
}

/// As a function: a closure that only calls the method is a lint, and the method alone is not general enough.
fn open_session(turn: &mut Turn<'_>) -> Result<(), MtpError> {
    turn.open_session()
}

/// The data container of the first transaction, as the phone sends it.
fn data(op: Op, payload: &[u8]) -> Vec<u8> {
    container(ContainerKind::Data, op.code(), 1, payload)
}

/// The transfers of a phone that answers the first transaction with `payload`, the data sent as it is cut here.
fn phase(transfers: &[&[u8]]) -> ScriptedLink {
    let mut script: Vec<Transfer> = transfers.iter().map(|bytes| Transfer::Bytes(bytes.to_vec())).collect();
    script.push(answered(OK, 1, &[]));
    ScriptedLink::new(16, script)
}

mod negative {
    use std::io::Read;

    use commander_core::UsbError;

    use super::{BLOCK, data, on, open_session, phase};
    use crate::codes::{OK, Op, SESSION_ALREADY_OPEN};
    use crate::container::{ContainerKind, HEADER};
    use crate::error::MtpError;
    use crate::session::scripted_link::{ScriptedLink, Transfer, answered, container};
    use crate::session::{Flow, SessionEnd};

    fn read(link: &mut ScriptedLink) -> Result<Vec<u8>, MtpError> {
        on(link, |turn| turn.read_all(Op::GetObject, &[7], 1000))
    }

    #[test]
    fn an_answer_of_another_transaction_is_malformed() {
        let mut link = ScriptedLink::new(64, vec![answered(OK, 2, &[])]);
        assert_eq!(on(&mut link, |turn| turn.ask(Op::GetObjectInfo, &[])), Err(MtpError::Malformed));

        let other = container(ContainerKind::Data, Op::GetObject.code(), 2, &[1]);
        assert_eq!(read(&mut phase(&[&other])), Err(MtpError::Malformed));
    }

    #[test]
    fn the_data_of_another_operation_is_malformed() {
        assert_eq!(read(&mut phase(&[&data(Op::GetObjectInfo, &[1])])), Err(MtpError::Malformed));
    }

    #[test]
    fn a_data_phase_that_ends_early_is_malformed() {
        let whole = data(Op::GetObject, &[5; 40]);

        for cut in [13, 16, 20, 32, 51] {
            let first = &whole[..cut.min(16)];
            let rest = &whole[cut.min(16)..cut];
            assert_eq!(read(&mut phase(&[first, rest])), Err(MtpError::Malformed), "{cut} bytes");
        }
    }

    #[test]
    fn a_data_phase_longer_than_it_says_is_malformed() {
        let mut whole = data(Op::GetObject, &[5; 2]);
        whole.push(5);

        assert_eq!(read(&mut phase(&[&whole])), Err(MtpError::Malformed));
    }

    #[test]
    fn two_empty_packets_are_malformed() {
        assert_eq!(read(&mut phase(&[&data(Op::GetObject, &[5; 4]), &[], &[]])), Err(MtpError::Malformed));
    }

    #[test]
    fn an_answer_of_a_wrong_length_is_malformed() {
        for (parameters, sent) in [(4, 14), (3, 15), (24, 36)] {
            let mut bytes = container(ContainerKind::Response, OK, 1, &vec![0; parameters]);
            bytes.truncate(sent);
            let mut link = ScriptedLink::new(64, vec![Transfer::Bytes(bytes)]);

            let answer = on(&mut link, |turn| turn.ask(Op::GetObjectInfo, &[]));
            assert_eq!(answer, Err(MtpError::Malformed), "{parameters} bytes of parameters, {sent} sent");
        }
    }

    #[test]
    fn a_refusal_in_place_of_the_data_is_its_code() {
        let mut link = ScriptedLink::new(16, vec![answered(0x2009, 1, &[])]);

        assert_eq!(read(&mut link), Err(MtpError::Refused { code: 0x2009 }));
        assert_eq!(link.cancelled, [] as [u32; 0]);
    }

    #[test]
    fn a_transfer_that_times_out_is_the_links_error() {
        let mut silent = ScriptedLink::new(16, Vec::new());
        assert_eq!(read(&mut silent), Err(MtpError::Link(UsbError::TimedOut)));

        let first = data(Op::GetObject, &[5; 40])[..16].to_vec();
        for error in [UsbError::TimedOut, UsbError::Stalled, UsbError::Gone] {
            let mut link = ScriptedLink::new(16, vec![Transfer::Bytes(first.clone()), Transfer::Fails(error)]);
            assert_eq!(read(&mut link), Err(MtpError::Link(error)));
        }
    }

    #[test]
    fn more_than_the_most_is_malformed_and_not_kept() {
        let mut link = phase(&[&data(Op::GetObject, &[5; 40])]);

        assert_eq!(on(&mut link, |turn| turn.read_all(Op::GetObject, &[], 39)), Err(MtpError::Malformed));
        // The session is over at once: nothing more is sent, but that the phone is to stop.
        assert_eq!((link.cancelled, link.sent.len()), (vec![1], 1));
    }

    /// The bytes `taken` by the phone when `source` is to give `size`.
    fn write(link: &mut ScriptedLink, size: u64, source: &mut dyn Read) -> (Result<[u32; 5], MtpError>, Vec<u64>) {
        let mut taken = Vec::new();
        let sent = on(link, |turn| turn.write(Op::SendObject, &[], size, source, &mut |bytes| taken.push(bytes)));
        (sent, taken)
    }

    #[test]
    fn a_source_that_ends_early_is_cancelled_with_its_transaction_and_said() {
        for length in [0, 1, 3, 99, BLOCK + 5] {
            let mut link = ScriptedLink::new(16, Vec::new());
            let (sent, taken) = write(&mut link, length as u64 + 1, &mut &vec![5; length][..]);

            assert_eq!(sent, Err(MtpError::SourceEnded), "{length} bytes");
            assert_eq!((link.cancelled, link.halts_cleared), (vec![1], 1), "{length} bytes");
            // Never a short transfer, which the phone would take for the end.
            assert!(link.sent[1..].iter().all(|bytes| bytes.len() == BLOCK), "{length} bytes");
            assert_eq!(taken.iter().sum::<u64>(), (link.sent[1..].len() * (BLOCK - HEADER)) as u64);
        }
    }

    #[test]
    fn a_source_that_fails_is_cancelled_and_said() {
        struct Fails;
        impl Read for Fails {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("on purpose"))
            }
        }
        let mut link = ScriptedLink::new(16, Vec::new());
        let start = vec![5; BLOCK];
        let (sent, taken) = write(&mut link, 2 * BLOCK as u64, &mut start.chain(Fails));

        assert_eq!((sent, taken), (Err(MtpError::SourceEnded), vec![(BLOCK - HEADER) as u64]));
        assert_eq!(link.cancelled, [1]);
    }

    #[test]
    fn a_phone_that_does_not_come_back_from_a_stopped_send_is_stuck() {
        let mut link = ScriptedLink::new(16, Vec::new());
        link.cancels = [Err(UsbError::Stalled)].into();

        let end = on(&mut link, |turn| {
            let sent = turn.write(Op::SendObject, &[], 1, &mut std::io::empty(), &mut |_| {});
            assert_eq!(sent, Err(MtpError::SourceEnded));
            Ok(turn.end_now())
        });

        assert_eq!(end, Ok(Some(SessionEnd::Stuck)));
    }

    #[test]
    fn a_phone_that_leaves_as_it_is_brought_back_is_said_to_have_left() {
        for (error, ends) in [(UsbError::Gone, SessionEnd::Gone), (UsbError::Failed, SessionEnd::Silent)] {
            let mut link = ScriptedLink::new(16, Vec::new());
            link.statuses = [Err(error)].into();

            let end = on(&mut link, |turn| {
                let sent = turn.write(Op::SendObject, &[], 1, &mut std::io::empty(), &mut |_| {});
                assert_eq!(sent, Err(error.into()));
                Ok(turn.end_now())
            });

            assert_eq!(end, Ok(Some(ends)));
        }
    }

    #[test]
    fn a_halt_answered_by_done_is_still_a_halt() {
        let script = vec![Transfer::Fails(UsbError::Stalled), answered(OK, 1, &[]), answered(OK, 2, &[7])];
        let mut link = ScriptedLink::new(16, script);

        let next = on(&mut link, |turn| {
            assert_eq!(turn.ask(Op::GetObjectInfo, &[]), Err(MtpError::Link(UsbError::Stalled)));
            turn.ask(Op::GetObjectInfo, &[])
        });

        assert_eq!((next, link.halts_cleared), (Ok([7, 0, 0, 0, 0]), 1));
    }

    #[test]
    fn a_halt_without_a_word_after_it_ends_the_session() {
        let mut link = ScriptedLink::new(16, vec![Transfer::Fails(UsbError::Stalled)]);

        let end = on(&mut link, |turn| {
            assert_eq!(turn.ask(Op::GetObjectInfo, &[]), Err(MtpError::Link(UsbError::Stalled)));
            Ok(turn.end_now())
        });

        // One slice gave the halt, then 5 s of them.
        assert_eq!((end, link.received.len()), (Ok(Some(SessionEnd::Silent)), 21));
    }

    #[test]
    fn a_phase_without_an_end_that_nobody_wants_is_cut() {
        let mut endless = data(Op::GetPartialObject64, &vec![5; 40 * 1024 * 1024]);
        endless[..4].fill(0xFF);
        let mut link = ScriptedLink::new(512, vec![Transfer::Bytes(endless)]);

        let read = on(&mut link, |turn| turn.read(Op::GetPartialObject64, &[], &mut |_| Flow::Break(())));

        assert_eq!((read, link.cancelled), (Err(MtpError::Cancelled), vec![1]));
        assert!(link.received.len() < 80, "{}", link.received.len());
    }

    #[test]
    fn a_refused_send_is_its_code() {
        let mut link = ScriptedLink::new(16, vec![answered(0x2002, 1, &[])]);

        assert_eq!(write(&mut link, 1, &mut &[5][..]).0, Err(MtpError::Refused { code: 0x2002 }));
        assert_eq!(link.cancelled, [] as [u32; 0]);
    }

    #[test]
    fn a_session_that_cannot_be_freed_is_refused_after_one_try() {
        let mut link = ScriptedLink::answering(64, |op, transaction, _| {
            let code = if op == Op::OpenSession.code() { SESSION_ALREADY_OPEN } else { OK };
            vec![answered(code, transaction, &[])]
        });

        assert_eq!(on(&mut link, open_session), Err(MtpError::Refused { code: SESSION_ALREADY_OPEN }));
        assert_eq!(link.sent.len(), 3);
    }
}

mod positive {
    use std::ops::ControlFlow;

    use super::{BLOCK, data, on, open_session, phase};
    use crate::codes::{MORE, OK, Op, SESSION_ALREADY_OPEN};
    use crate::container::{Container, ContainerKind, HEADER, Payload};
    use crate::error::MtpError;
    use crate::session::scripted_link::{ScriptedLink, Transfer, answered, container};

    const NEXT: u32 = 2;

    #[test]
    fn a_question_gives_its_five_parameters() {
        let mut link = ScriptedLink::new(64, vec![answered(OK, 1, &[1, 2, 3, 4, 5]), answered(OK, NEXT, &[6])]);

        on(&mut link, |turn| {
            assert_eq!(turn.ask(Op::GetObjectInfo, &[8, 9]), Ok([1, 2, 3, 4, 5]));
            assert_eq!(turn.ask(Op::GetObjectInfo, &[]), Ok([6, 0, 0, 0, 0]));
            Ok(())
        })
        .unwrap();

        let info = Op::GetObjectInfo.code();
        assert_eq!(link.commands(), [(info, 1, vec![8, 9]), (info, NEXT, vec![])]);
    }

    #[test]
    fn the_numbers_start_after_the_opening_and_skip_the_last() {
        let mut link = ScriptedLink::answering(64, |_, transaction, _| vec![answered(OK, transaction, &[])]);
        on(&mut link, |turn| {
            turn.ask(Op::GetDeviceInfo, &[])?;
            turn.open_session()?;
            turn.ask(Op::GetStorageIds, &[])?;
            turn.wire.transaction = u32::MAX - 1;
            turn.ask(Op::GetStorageIds, &[])
        })
        .unwrap();

        let numbers: Vec<u32> = link.commands().into_iter().map(|(_, transaction, _)| transaction).collect();
        assert_eq!(numbers, [0, 0, 1, 1]);
    }

    #[test]
    fn the_last_number_is_the_one_really_sent() {
        let mut opened = false;
        let mut link = ScriptedLink::answering(64, move |op, transaction, _| {
            // Open already, closed, and then silent.
            let first = !std::mem::replace(&mut opened, true);
            match op == Op::OpenSession.code() {
                true if first => vec![answered(SESSION_ALREADY_OPEN, transaction, &[])],
                true => Vec::new(),
                false => vec![answered(OK, transaction, &[])],
            }
        });

        on(&mut link, |turn| {
            assert!(turn.open_session().is_err());
            assert_eq!(turn.wire.last_sent, 0);
            turn.recover()?;
            turn.close_session()?;
            assert_eq!(turn.wire.last_sent, 1);
            Ok(())
        })
        .unwrap();
        assert_eq!(link.cancelled, [0]);
    }

    #[test]
    fn a_header_alone_is_accepted() {
        let whole = data(Op::GetObject, &[5; 40]);
        let mut link = phase(&[&whole[..12], &whole[12..]]);

        assert_eq!(on(&mut link, |turn| turn.read_all(Op::GetObject, &[], 40)), Ok(vec![5; 40]));
    }

    #[test]
    fn a_phase_that_fills_its_packets_reads_past_the_empty_one() {
        for payload in [4, 20, 52] {
            let whole = data(Op::GetObject, &vec![5; payload]);

            for mut link in [phase(&[&whole, &[]]), phase(&[&whole])] {
                let read = on(&mut link, |turn| turn.read_all(Op::GetObject, &[], 100));
                assert_eq!(read, Ok(vec![5; payload]), "{payload} bytes");
            }
        }
    }

    #[test]
    fn an_empty_phase_is_the_header_alone() {
        assert_eq!(
            on(&mut phase(&[&data(Op::GetObject, &[])]), |turn| turn.read_all(Op::GetObject, &[], 0)),
            Ok(Vec::new())
        );
    }

    #[test]
    fn a_phase_longer_than_a_u32_ends_with_a_short_packet() {
        for (payload, end) in [(50, None), (52, Some(Vec::new()))] {
            let mut whole = data(Op::GetObject, &vec![5; payload]);
            whole[..4].copy_from_slice(&MORE.to_le_bytes());
            let mut script = vec![Transfer::Bytes(whole)];
            script.extend(end.map(Transfer::Bytes));
            script.push(answered(OK, 1, &[]));
            let mut link = ScriptedLink::new(16, script);

            let read = on(&mut link, |turn| turn.read_all(Op::GetObject, &[], 100));
            assert_eq!(read, Ok(vec![5; payload]), "{payload} bytes");
        }
    }

    #[test]
    fn a_receive_never_asks_past_the_phase() {
        let mut link = phase(&[&data(Op::GetObject, &vec![5; BLOCK + 100])]);

        on(&mut link, |turn| turn.read_all(Op::GetObject, &[], 2 * BLOCK)).unwrap();

        let asked: Vec<usize> = link.received.iter().map(|(length, _)| *length).collect();
        // The first packet holds 4 bytes of the data, the second transfer a block: 96 are left, six packets.
        assert_eq!(asked, [16, BLOCK, 96, 16]);
    }

    #[test]
    fn a_session_left_open_is_closed_and_opened_again() {
        let mut left_open = true;
        let mut link = ScriptedLink::answering(64, move |op, transaction, _| {
            let refused = op == Op::OpenSession.code() && left_open;
            left_open &= op != Op::CloseSession.code();
            vec![answered(if refused { SESSION_ALREADY_OPEN } else { OK }, transaction, &[])]
        });

        assert_eq!(on(&mut link, open_session), Ok(()));
        let sent: Vec<u16> = link.commands().into_iter().map(|(op, _, _)| op).collect();
        assert_eq!(sent, [Op::OpenSession, Op::CloseSession, Op::OpenSession].map(Op::code));
    }

    #[test]
    fn a_stopped_read_sends_the_cancel_with_its_transaction_and_the_next_question_is_answered() {
        let mut link = ScriptedLink::answering(16, |op, transaction, _| {
            if op == Op::GetObject.code() {
                // The phone goes on for a while: none of it may be taken for the next answer.
                vec![Transfer::Bytes(container(ContainerKind::Data, op, transaction, &vec![5; 2 * 1024 * 1024]))]
            } else {
                vec![answered(OK, transaction, &[3])]
            }
        });
        let mut blocks = 0;

        let next = on(&mut link, |turn| {
            turn.ask(Op::GetObjectInfo, &[])?;
            let stopped = turn.read(Op::GetObject, &[], &mut |_| {
                blocks += 1;
                if blocks == 2 { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
            });
            assert_eq!(stopped, Err(MtpError::Cancelled));
            turn.ask(Op::GetObjectInfo, &[])
        });

        assert_eq!((next, blocks), (Ok([3, 0, 0, 0, 0]), 2));
        assert_eq!((link.cancelled, link.halts_cleared), (vec![2], 1));
    }

    /// The transfers sent after the command for `size` bytes, each 5, and the bytes said to be taken.
    fn written(size: usize) -> (Vec<Vec<u8>>, Vec<u64>) {
        let mut link = ScriptedLink::new(16, vec![answered(OK, 1, &[9])]);
        let (source, mut taken) = (vec![5; size], Vec::new());
        let sent = on(&mut link, |turn| {
            turn.write(Op::SendObject, &[], size as u64, &mut source.as_slice(), &mut |bytes| taken.push(bytes))
        })
        .unwrap();

        assert_eq!(sent, [9, 0, 0, 0, 0]);
        assert_eq!(link.sent.remove(0), Container::command(Op::SendObject, 1, &[]));
        assert_eq!(link.sent.concat(), data(Op::SendObject, &source));
        (link.sent, taken)
    }

    #[test]
    fn only_the_last_transfer_is_short() {
        let (sent, taken) = written(2 * BLOCK);

        let lengths: Vec<usize> = sent.iter().map(Vec::len).collect();
        assert_eq!(lengths, [BLOCK, BLOCK, HEADER]);
        assert_eq!(taken, [(BLOCK - HEADER) as u64, BLOCK as u64, HEADER as u64]);
    }

    #[test]
    fn a_phase_that_fills_its_packets_ends_with_an_empty_transfer() {
        for size in [4, 20, BLOCK - HEADER, 2 * BLOCK - HEADER] {
            let (sent, taken) = written(size);

            assert_eq!(sent.last().unwrap(), &[] as &[u8], "{size} bytes");
            assert!(sent[..sent.len() - 1].iter().all(|bytes| !bytes.is_empty()), "{size} bytes");
            assert!(!taken.contains(&0), "{size} bytes");
        }
        assert_eq!(written(5).0.len(), 1);
    }

    #[test]
    fn an_empty_file_is_the_header_alone() {
        assert_eq!(written(0), (vec![data(Op::SendObject, &[])], Vec::new()));
    }

    #[test]
    fn more_than_4_gib_is_sent_with_the_length_of_all_ones() {
        let size = (4 << 30) + 10;
        let (mut link, mut taken) = (ScriptedLink::counting(512, vec![answered(OK, 1, &[])]), 0);

        let sent = on(&mut link, |turn| {
            let mut source = std::io::repeat(5);
            turn.write(Op::SendObject, &[], size, &mut source, &mut |bytes| taken += bytes)
        });

        assert_eq!((sent, taken), (Ok([0; 5]), size));
        let counted = link.counted.unwrap();
        let data = Container { kind: ContainerKind::Data, code: Op::SendObject.code(), transaction: 1 };
        assert_eq!(counted.header, Some((data, Payload::UntilShort)));
        assert_eq!((counted.bytes, counted.last), (size + HEADER as u64, HEADER + 10));
    }

    #[test]
    fn a_late_response_of_a_cancelled_transaction_is_dropped() {
        let late = || answered(0x201F, 1, &[]);
        let data = || Transfer::Bytes(container(ContainerKind::Data, Op::GetObjectInfo.code(), NEXT, &[5; 3]));
        // Before the data of the next question, before its answer, and before a refusal in place of the data.
        for (script, expected) in [
            (vec![late(), data(), answered(OK, NEXT, &[])], Ok(vec![5; 3])),
            (vec![data(), late(), answered(OK, NEXT, &[])], Ok(vec![5; 3])),
            (vec![late(), answered(0x2009, NEXT, &[])], Err(MtpError::Refused { code: 0x2009 })),
            // Once, and only of the one just before.
            (vec![late(), late(), data()], Err(MtpError::Malformed)),
            (vec![answered(OK, 7, &[]), data()], Err(MtpError::Malformed)),
        ] {
            let (mut script, mut asked) = (Some(script), 0);
            let mut link = ScriptedLink::answering(64, move |_, _, _| {
                asked += 1;
                if asked == 2 { script.take().unwrap() } else { Vec::new() }
            });

            let next = on(&mut link, |turn| {
                let sent = turn.write(Op::SendObject, &[], 100, &mut &[5; 10][..], &mut |_| {});
                assert_eq!(sent, Err(MtpError::SourceEnded));
                turn.read_all(Op::GetObjectInfo, &[], 100)
            });

            assert_eq!(next, expected);
        }
    }

    #[test]
    fn the_next_question_after_a_stopped_send_is_answered() {
        // What the phone says to the send it was told to stop comes as it is brought back: never the next answer.
        let mut sends = 0;
        let mut link = ScriptedLink::answering(16, move |op, transaction, _| {
            sends += 1;
            if op == Op::SendObject.code() && sends == 1 {
                return vec![answered(0x201F, transaction, &[])];
            }
            vec![answered(OK, transaction, &[3])]
        });

        let next = on(&mut link, |turn| {
            turn.write(Op::SendObject, &[], 100, &mut &[5; 10][..], &mut |_| {}).unwrap_err();
            turn.ask(Op::GetObjectInfo, &[])
        });

        assert_eq!((next, link.cancelled), (Ok([3, 0, 0, 0, 0]), vec![1]));
    }
}
