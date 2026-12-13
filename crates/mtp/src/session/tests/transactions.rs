//! What each way a transaction can end makes of the session.

use commander_core::CancelToken;
use commander_testing::PhoneOperation;

use crate::codes::Op;
use crate::error::MtpError;
use crate::session::testing::{Opened, announce, sent_byte};

/// Sends `c.bin` of `size` bytes into `DCIM`; what was said to be taken, and the answer.
fn send(opened: &Opened, size: u64, cancel: &CancelToken) -> (Vec<u64>, Result<[u32; 5], MtpError>) {
    let (mut taken, bytes) = (Vec::new(), (0..size).map(sent_byte).collect::<Vec<u8>>());
    let sent = opened.session.turn(cancel, |turn| {
        announce(turn, "c.bin", size)?;
        turn.write(Op::SendObject, &[], size, &mut bytes.as_slice(), &mut |bytes| taken.push(bytes))
    });
    (taken, sent)
}

fn is_there(opened: &Opened, path: &str) -> bool {
    opened.phone.0.objects("Internal").iter().any(|object| object.path == path)
}

const INFO: PhoneOperation = PhoneOperation::GetObjectInfo;
const HANDLES: PhoneOperation = PhoneOperation::GetObjectHandles;
const SEND: PhoneOperation = PhoneOperation::SendObject;

mod negative {
    use std::io::Read;
    use std::time::Duration;

    use commander_core::{CancelToken, UsbBus, UsbError};
    use commander_testing::{Fault, PhoneOperation};

    use super::{HANDLES, INFO, SEND, is_there, send};
    use crate::codes::{OK, Op};
    use crate::container::{Container, ContainerKind};
    use crate::datasets::NewObject;
    use crate::error::MtpError;
    use crate::session::scripted_link::{ScriptedLink, Transfer, answered, container, lent};
    use crate::session::testing::{Opened, STORAGE, announce, handle, phone};
    use crate::session::{ActError, Flow, Session, SessionEnd};

    const SILENT: MtpError = MtpError::Link(UsbError::TimedOut);

    #[test]
    fn a_refusal_keeps_the_session() {
        let opened = Opened::new(phone());
        opened.phone.0.fail(Fault::Refuse { operation: INFO, code: 0x2002 });

        assert_eq!(opened.turn(|turn| turn.object(handle(2))), Err(MtpError::Refused { code: 0x2002 }));
        opened.assert_goes_on();
    }

    #[test]
    fn a_lost_session_ends_silent() {
        let opened = Opened::new(phone());
        opened.phone.0.fail(Fault::Refuse { operation: INFO, code: 0x2003 });

        assert_eq!(opened.turn(|turn| turn.object(handle(2))), Err(MtpError::Refused { code: 0x2003 }));
        opened.assert_over(SessionEnd::Silent);
    }

    #[test]
    fn a_malformed_answer_ends_the_session() {
        // A count of 4 more than there are, a length of 4 bytes more.
        for operation in [HANDLES, INFO] {
            let opened = Opened::new(phone());
            opened.phone.0.fail(Fault::Malformed { operation });

            let asked = opened.turn(|turn| {
                turn.handles(STORAGE, None)?;
                turn.object(handle(2))
            });

            assert_eq!(asked, Err(MtpError::Malformed), "{operation:?}");
            assert_eq!(opened.operations().last(), Some(&operation));
            opened.assert_over(SessionEnd::Silent);
        }
    }

    #[test]
    fn more_than_is_asked_for_ends_the_session() {
        let opened = Opened::new(phone());

        assert_eq!(opened.turn(|turn| turn.read_all(Op::GetObject, &[3], 1000)), Err(MtpError::Malformed));
        opened.assert_over(SessionEnd::Silent);
    }

    #[test]
    fn an_answer_to_another_transaction_ends_the_session() {
        let opened = Opened::new(phone());
        opened.phone.0.fail(Fault::Malformed { operation: PhoneOperation::BeginEditObject });

        assert_eq!(opened.turn(|turn| turn.ask(Op::BeginEditObject, &[2])), Err(MtpError::Malformed));
        opened.assert_over(SessionEnd::Silent);
    }

    #[test]
    fn a_data_phase_cut_short_is_malformed() {
        for bytes in [0, 2, 700_000] {
            let opened = Opened::new(phone());
            opened.phone.0.fail(Fault::Ends { operation: PhoneOperation::GetObject, bytes });

            let read = opened.turn(|turn| turn.read(Op::GetObject, &[3], &mut |_| Flow::Continue(())));

            assert_eq!(read, Err(MtpError::Malformed), "{bytes} bytes");
            opened.assert_over(SessionEnd::Silent);
        }
    }

    #[test]
    fn a_link_dropped_in_the_middle_leaves_a_phone_that_can_be_opened() {
        // A block that does not come within its time, and a session closed while a file is read.
        for is_closed in [false, true] {
            let opened = Opened::new(phone().staying_in_the_middle());
            if !is_closed {
                opened.phone.0.slow_at(PhoneOperation::GetObject, 1000);
            }

            let read = opened.turn(|turn| {
                turn.read(Op::GetObject, &[3], &mut |_| {
                    opened.session.close();
                    Flow::Continue(())
                })
            });

            assert_eq!(read, Err(if is_closed { MtpError::Link(UsbError::Gone) } else { SILENT }));
            // By a program that does not bring it back first.
            let (mut link, _events) = opened.bus.open(opened.bus.phones()[0].id).unwrap();
            let question = Container::command(Op::GetDeviceInfo, 0, &[]);
            assert_eq!(link.send(&question, Duration::ZERO), Ok(()), "closed: {is_closed}");
        }
    }

    #[test]
    fn a_link_is_dropped_with_one_cancel_and_none_when_the_phone_is_gone() {
        let asked = |transfers| {
            let mut link = ScriptedLink::new(512, transfers);
            let asked = lent(&mut link, |link| Session::alone(link, |turn| turn.ask(Op::GetObjectInfo, &[2])));
            (asked.is_ok(), link.cancelled)
        };
        assert_eq!(asked(Vec::new()), (false, vec![1]));
        assert_eq!(asked(vec![Transfer::Fails(UsbError::Gone)]), (false, Vec::new()));
        assert_eq!(asked(vec![answered(OK, 1, &[])]), (true, Vec::new()));
        // One that did not come back from a cancel has had its request.
        let data = container(ContainerKind::Data, Op::GetObject.code(), 1, &[1; 2000]);
        let mut link = ScriptedLink::new(512, vec![Transfer::Bytes(data)]);
        link.statuses = vec![Ok(crate::codes::DEVICE_BUSY); 100].into();
        let read = lent(&mut link, |link| {
            Session::alone(link, |turn| turn.read(Op::GetObject, &[3], &mut |_| Flow::Break(())))
        });
        assert_eq!((read, link.cancelled), (Err(MtpError::Cancelled), vec![1]));
    }

    #[test]
    fn a_silent_phone_ends_the_session() {
        let opened = Opened::new(phone());
        opened.phone.0.fail(Fault::Silent { operation: INFO });

        let asked = opened.turn(|turn| {
            assert_eq!(turn.object(handle(2)), Err(SILENT));
            // Nothing more is sent.
            turn.handles(STORAGE, None)
        });

        assert_eq!((asked, opened.operations()), (Err(SILENT), vec![INFO]));
        opened.assert_over(SessionEnd::Silent);
    }

    /// Whether `operation` is answered after so many slices without an answer.
    fn answers_after(operation: PhoneOperation, slices: u32) -> bool {
        let opened = Opened::new(phone());
        opened.phone.0.slow_at(operation, slices);
        let asked = opened.turn(|turn| {
            if operation == HANDLES { turn.handles(STORAGE, None).map(drop) } else { turn.object(handle(2)).map(drop) }
        });
        match asked {
            Ok(()) => opened.assert_goes_on(),
            Err(error) => {
                assert_eq!(error, SILENT);
                opened.assert_over(SessionEnd::Silent);
            }
        }
        asked.is_ok()
    }

    #[test]
    fn sixty_seconds_for_a_folder_are_waited_and_no_more() {
        assert_eq!([239, 240].map(|slices| answers_after(HANDLES, slices)), [true, false]);
    }

    #[test]
    fn ten_seconds_for_a_small_question_are_waited_and_no_more() {
        assert_eq!([39, 40].map(|slices| answers_after(INFO, slices)), [true, false]);
    }

    /// `slices` without a transfer, then each of `transfers` after as many.
    fn late(slices: usize, transfers: Vec<Transfer>) -> Vec<Transfer> {
        let silence = || (0..slices).map(|_| Transfer::Fails(UsbError::TimedOut));
        transfers.into_iter().flat_map(|transfer| silence().chain([transfer])).collect()
    }

    #[test]
    fn the_silence_of_a_question_is_counted_over_all_its_transfers() {
        let data = container(ContainerKind::Data, Op::GetObjectInfo.code(), 1, &[5; 40]);
        let read = |slices: usize| {
            let parts = vec![Transfer::Bytes(data[..16].to_vec()), Transfer::Bytes(data[16..].to_vec())];
            let mut script = late(slices, parts);
            script.push(answered(OK, 1, &[]));
            let mut link = ScriptedLink::new(16, script);
            let read = lent(&mut link, |link| Session::alone(link, |turn| turn.read_all(Op::GetObjectInfo, &[], 100)));
            assert!(link.received.iter().all(|(_, limit)| *limit == Duration::from_millis(250)));
            (read, link.received.len())
        };

        assert_eq!(read(19), (Ok(vec![5; 40]), 41));
        // 10 s of slices and the transfer between them.
        assert_eq!(read(20), (Err(SILENT), 41));
    }

    const MIB: usize = 1024 * 1024;

    /// A block of 4 MiB, each half a MiB of it after so many slices.
    fn slow_block(slices: usize) -> (Result<u64, MtpError>, usize) {
        let whole = container(ContainerKind::Data, Op::GetPartialObject64.code(), 1, &vec![5; 4 * MIB]);
        let (first, rest) = whole.split_at(512);
        let mut script = vec![Transfer::Bytes(first.to_vec())];
        script.extend(late(slices, rest.chunks(MIB / 2).map(|half| Transfer::Bytes(half.to_vec())).collect()));
        script.push(answered(OK, 1, &[u32::try_from(4 * MIB).unwrap()]));
        let mut link = ScriptedLink::new(512, script);
        let read = lent(&mut link, |link| {
            Session::alone(link, |turn| turn.block(handle(1), 0, 4 << 20, &mut |_| Flow::Continue(())))
        });
        (read, link.received.len())
    }

    #[test]
    fn a_block_that_crawls_ends_the_session_within_a_minute() {
        // Each transfer just within its 15 s: two minutes for the block.
        let (read, receives) = slow_block(59);

        assert_eq!(read, Err(SILENT));
        assert!(receives <= 4 * 60, "{receives}");
        // 128 KiB a second passes, however late it begins.
        assert_eq!(slow_block(16).0, Ok(4 << 20));
    }

    #[test]
    fn an_answer_longer_than_it_may_be_is_cut_at_once() {
        for length_said in [true, false] {
            let mut bytes = container(ContainerKind::Data, Op::GetObjectInfo.code(), 1, &vec![5; 8 * MIB]);
            if !length_said {
                bytes[..4].fill(0xFF);
            }
            let mut link = ScriptedLink::new(512, vec![Transfer::Bytes(bytes)]);

            let read = lent(&mut link, |link| {
                Session::alone(link, |turn| {
                    let read = turn.read_all(Op::GetObjectInfo, &[], 1000);
                    assert_eq!(turn.end_now(), Some(SessionEnd::Silent));
                    read
                })
            });

            // The phone is told as the link goes, and nothing more is read.
            assert_eq!((read, link.cancelled.len()), (Err(MtpError::Malformed), 1));
            assert!(link.received.len() <= 2, "{}", link.received.len());
        }
    }

    #[test]
    fn a_cancel_is_seen_inside_a_block_that_does_not_come() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        let operation = PhoneOperation::GetPartialObject64;
        let gate = opened.phone.0.hold_at(operation);
        opened.phone.0.slow_at(operation, 50);
        std::thread::scope(|scope| {
            let read = scope.spawn(|| {
                opened.session.turn(&cancel, |turn| turn.block(handle(3), 0, 1 << 20, &mut |_| Flow::Continue(())))
            });
            assert!(gate.wait_until_reached());
            cancel.cancel();
            gate.open();
            assert_eq!(read.join().unwrap(), Err(MtpError::Cancelled));
        });
        opened.assert_goes_on();
    }

    #[test]
    fn a_block_that_comes_is_ended_and_not_brought_back_from_a_cancel() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        opened.phone.0.cancel_at(PhoneOperation::GetPartialObject64, 1, &cancel);

        let read = opened.session.turn(&cancel, |turn| {
            assert_eq!(turn.block(handle(3), 0, 1 << 20, &mut |_| Flow::Continue(())), Ok(1 << 20));
            turn.block(handle(3), 1 << 20, 100, &mut |_| Flow::Continue(()))
        });

        assert_eq!((read, opened.operations().len()), (Err(MtpError::Cancelled), 1));
        opened.assert_goes_on();
    }

    #[test]
    fn what_nobody_wants_any_more_is_not_waited_for() {
        let mut bytes = container(ContainerKind::Data, Op::GetPartialObject64.code(), 1, &vec![5; MIB]);
        bytes.truncate(512);
        let mut link = ScriptedLink::new(512, vec![Transfer::Bytes(bytes)]);

        let read = lent(&mut link, |link| {
            Session::alone(link, |turn| turn.block(handle(1), 0, 1 << 20, &mut |_| Flow::Break(())))
        });

        // The packet, one slice in silence, the two of the recovery.
        assert_eq!((read, link.cancelled, link.received.len()), (Err(MtpError::Cancelled), vec![1], 4));
    }

    #[test]
    fn a_cancelled_folder_question_brings_the_phone_back() {
        // As the command came, and in the middle of the wait for the first byte.
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        opened.phone.0.cancel_at(HANDLES, 0, &cancel);
        assert_eq!(opened.session.turn(&cancel, |turn| turn.handles(STORAGE, None)), Err(MtpError::Cancelled));
        opened.assert_goes_on();

        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        let gate = opened.phone.0.hold_at(HANDLES);
        opened.phone.0.slow_at(HANDLES, 100);
        std::thread::scope(|scope| {
            let asked = scope.spawn(|| opened.session.turn(&cancel, |turn| turn.handles(STORAGE, None)));
            assert!(gate.wait_until_reached());
            cancel.cancel();
            gate.open();
            assert_eq!(asked.join().unwrap(), Err(MtpError::Cancelled));
        });
        opened.assert_goes_on();
    }

    #[test]
    fn a_cancel_in_the_middle_of_a_send_leaves_nothing_and_the_session() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        opened.phone.0.cancel_at(SEND, 600_000, &cancel);

        let (taken, sent) = send(&opened, 2_000_000, &cancel);

        assert_eq!((sent, taken.len()), (Err(MtpError::Cancelled), 2));
        assert!(!is_there(&opened, "DCIM/c.bin"));
        opened.assert_goes_on();
    }

    #[test]
    fn a_small_question_is_not_cut_by_a_cancel() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        opened.phone.0.cancel_at(INFO, 0, &cancel);
        opened.phone.0.slow_at(INFO, 3);

        let asked = opened.session.turn(&cancel, |turn| {
            assert!(turn.object(handle(2)).is_ok());
            turn.object(handle(3))
        });

        assert_eq!((asked, opened.operations()), (Err(MtpError::Cancelled), vec![INFO]));
        opened.assert_goes_on();
    }

    #[test]
    fn a_break_where_nothing_may_be_cut_reads_to_the_end_unseen() {
        let opened = Opened::new(phone());
        let mut blocks = 0;

        let read = opened.turn(|turn| {
            turn.block(handle(3), 0, 1_500_000, &mut |_| {
                blocks += 1;
                Flow::Break(())
            })
        });

        assert_eq!((read, blocks), (Err(MtpError::Cancelled), 1));
        opened.assert_goes_on();
    }

    #[test]
    fn an_act_is_never_cut_by_a_cancel() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        let end = PhoneOperation::EndEditObject;
        opened.phone.0.cancel_at(end, 0, &cancel);
        opened.phone.0.slow_at(end, 200);

        let ended = opened.session.turn(&cancel, |turn| {
            turn.ask(Op::BeginEditObject, &[2])?;
            turn.ask(Op::EndEditObject, &[2])
        });

        assert_eq!((ended, cancel.is_cancelled()), (Ok([0; 5]), true));
        opened.assert_goes_on();
    }

    /// The end of the edit of a file, as whoever sends it must take it.
    fn acted(fault: Option<Fault>, cancelled: bool) -> Result<[u32; 5], ActError> {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        if let Some(fault) = fault {
            opened.phone.0.fail(fault);
        }
        opened
            .session
            .turn(&cancel, |turn| {
                turn.ask(Op::BeginEditObject, &[2])?;
                if cancelled {
                    cancel.cancel();
                }
                Ok(turn.act(Op::EndEditObject, &[2]))
            })
            .unwrap()
    }

    #[test]
    fn an_act_is_not_done_only_when_nothing_began() {
        let operation = PhoneOperation::EndEditObject;
        let refused = |code| acted(Some(Fault::Refuse { operation, code }), false);

        for code in [0x2005, 0x2009, 0x200F] {
            assert_eq!(refused(code), Err(ActError::NotDone(MtpError::Refused { code })), "{code:#06x}");
        }
        // In part, cut short, its storage gone, cancelled, for a reason not said, and a maker's own.
        for code in [0x2012, 0x2007, 0x2013, 0x201F, 0x2002, 0xA000] {
            assert_eq!(refused(code), Err(ActError::Unknown(MtpError::Refused { code })), "{code:#06x}");
        }
        assert_eq!(acted(None, true), Err(ActError::NotDone(MtpError::Cancelled)));
        assert_eq!(acted(Some(Fault::Silent { operation }), false), Err(ActError::Unknown(SILENT)));
        assert_eq!(acted(Some(Fault::Malformed { operation }), false), Err(ActError::Unknown(MtpError::Malformed)));
        let gone = MtpError::Link(UsbError::Gone);
        assert_eq!(acted(Some(Fault::UnplugAfter { operation, bytes: 0 }), false), Err(ActError::Unknown(gone)));
        assert_eq!(acted(None, false), Ok([0; 5]));
    }

    #[test]
    fn a_refusal_after_the_first_byte_of_a_file_is_not_known_to_be_undone() {
        let code = 0x200F;
        for (size, expected) in [
            (0, ActError::NotDone(MtpError::Refused { code })),
            (1, ActError::Unknown(MtpError::Refused { code })),
            (600_000, ActError::Unknown(MtpError::Refused { code })),
        ] {
            let opened = Opened::new(phone());
            opened.phone.0.fail(Fault::Refuse { operation: SEND, code });

            let sent = opened.turn(|turn| {
                announce(turn, "c.bin", size)?;
                Ok(turn.act_with(Op::SendObject, &[], size, &mut std::io::repeat(5), &mut |_| {}))
            });

            assert_eq!(sent, Ok(Err(expected)), "{size} bytes");
            opened.assert_goes_on();
        }

        let opened = Opened::new(phone());
        opened.phone.0.fail(Fault::Refuse { operation: PhoneOperation::SendPartialObject, code });
        let sent = opened.turn(|turn| {
            turn.ask(Op::BeginEditObject, &[2])?;
            Ok(turn.act_with(Op::SendPartialObject, &[2, 0, 0, 5], 5, &mut std::io::repeat(5), &mut |_| {}))
        });
        assert_eq!(sent, Ok(Err(ActError::Unknown(MtpError::Refused { code }))));
    }

    #[test]
    fn an_announcement_refused_without_a_reason_may_have_left_an_entry() {
        let opened = Opened::new(phone().ignoring_case());
        let announced = |parent, object: NewObject<'_>| {
            let info = object.encode().unwrap();
            let size = info.len() as u64;
            let params = [STORAGE, parent];
            let data = &mut info.as_slice();
            opened.turn(|turn| Ok(turn.act_with(Op::SendObjectInfo, &params, size, data, &mut |_| {}))).unwrap()
        };
        let unknown = Err(ActError::Unknown(MtpError::Refused { code: 0x2002 }));

        // A folder beside another case of its name: the phone lists it before it cannot make it.
        assert_eq!(announced(u32::MAX, NewObject { name: "dcim", size: None, modified: None }), unknown);
        assert!(is_there(&opened, "dcim") && is_there(&opened, "DCIM/a.jpg"));
        // A file whose name is taken leaves nothing, but the answer is the same.
        assert_eq!(announced(1, NewObject { name: "a.jpg", size: Some(1), modified: None }), unknown);
        opened.assert_goes_on();
    }

    #[test]
    fn an_act_is_never_sent_as_a_reading() {
        let opened = Opened::new(phone());

        // Every operation that takes nothing from the phone; none by its name, as the guard reads this file too.
        let acts = Op::ALL.into_iter().filter(|op| op.changes());
        for op in acts {
            let refused = MtpError::Link(UsbError::Failed);
            let read = opened.turn(|turn| turn.read(op, &[2], &mut |_| Flow::Continue(())));
            assert_eq!(read, Err(refused), "{op:?}");
            assert_eq!(opened.turn(|turn| turn.read_all(op, &[2], 10)), Err(refused), "{op:?}");
            assert_eq!(opened.turn(|turn| turn.read_as(op, &[2], 10, |_| Ok(()))), Err(refused), "{op:?}");
        }

        assert_eq!(opened.operations(), []);
        opened.assert_goes_on();
    }

    #[test]
    fn a_cancel_between_the_announcement_and_the_file_sends_nothing_of_it() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());

        let sent = opened.session.turn(&cancel, |turn| {
            announce(turn, "c.bin", 100)?;
            cancel.cancel();
            Ok(turn.act_with(Op::SendObject, &[], 100, &mut std::io::repeat(5), &mut |_| {}))
        });

        assert_eq!(sent, Ok(Err(ActError::NotDone(MtpError::Cancelled))));
        assert_eq!(opened.operations(), [PhoneOperation::SendObjectInfo]);
        // Its entry is there, without a file.
        assert!(is_there(&opened, "DCIM/c.bin"));
        opened.assert_goes_on();
    }

    /// Cancels as it gives its last byte.
    struct CancelsAtItsEnd<'a>(u64, &'a CancelToken);

    impl Read for CancelsAtItsEnd<'_> {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            self.0 -= into.len() as u64;
            if self.0 == 0 {
                self.1.cancel();
            }
            Ok(into.len())
        }
    }

    #[test]
    fn a_cancel_while_the_last_block_is_read_does_not_send_it() {
        for size in [100, 600_000] {
            let (opened, cancel) = (Opened::new(phone()), CancelToken::new());

            let sent = opened.session.turn(&cancel, |turn| {
                announce(turn, "c.bin", size)?;
                turn.write(Op::SendObject, &[], size, &mut CancelsAtItsEnd(size, &cancel), &mut |_| {})
            });

            assert_eq!(sent, Err(MtpError::Cancelled), "{size} bytes");
            assert!(!is_there(&opened, "DCIM/c.bin"), "{size} bytes");
            opened.assert_goes_on();
        }
    }

    #[test]
    fn a_file_cancelled_on_its_way_is_not_known_to_be_undone() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        opened.phone.0.cancel_at(SEND, 600_000, &cancel);

        let sent = opened.session.turn(&cancel, |turn| {
            announce(turn, "c.bin", 2_000_000)?;
            let mut bytes = std::io::repeat(5).take(2_000_000);
            Ok(turn.act_with(Op::SendObject, &[], 2_000_000, &mut bytes, &mut |_| {}))
        });

        assert_eq!(sent, Ok(Err(ActError::Unknown(MtpError::Cancelled))));
        opened.assert_goes_on();
    }

    #[test]
    fn a_source_that_ends_early_is_a_cancel() {
        for (there, size) in [(0, 1), (10, 100), (600_000, 2_000_000)] {
            let opened = Opened::new(phone());
            let sent = opened.turn(|turn| {
                announce(turn, "c.bin", size)?;
                turn.write(Op::SendObject, &[], size, &mut std::io::repeat(5).take(there), &mut |_| {})
            });

            assert_eq!(sent, Err(MtpError::SourceEnded), "{there} of {size}");
            assert!(!is_there(&opened, "DCIM/c.bin"), "{there} of {size}");
            opened.assert_goes_on();
        }
    }

    #[test]
    fn a_source_that_fails_is_a_cancel() {
        struct Fails;
        impl Read for Fails {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("on purpose"))
            }
        }
        let opened = Opened::new(phone());

        let sent = opened.turn(|turn| {
            announce(turn, "c.bin", 2_000_000)?;
            let mut bytes = std::io::repeat(5).take(600_000).chain(Fails);
            turn.write(Op::SendObject, &[], 2_000_000, &mut bytes, &mut |_| {})
        });

        assert_eq!(sent, Err(MtpError::SourceEnded));
        opened.assert_goes_on();
    }

    #[test]
    fn a_phone_that_ignores_the_cancel_ends_stuck() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        opened.phone.0.fail(Fault::NoCancel);
        opened.phone.0.cancel_at(SEND, 600_000, &cancel);

        assert_eq!(send(&opened, 2_000_000, &cancel).1, Err(MtpError::Cancelled));
        assert_eq!(opened.turn(|_| Ok(())), Err(MtpError::Link(UsbError::Failed)));
        opened.assert_over(SessionEnd::Stuck);
    }

    #[test]
    fn a_halted_pipe_gives_the_phones_refusal() {
        for bytes in [0, 600_000] {
            let opened = Opened::new(phone());
            opened.phone.0.fail(Fault::Ends { operation: SEND, bytes });

            let sent = send(&opened, 2_000_000, &CancelToken::new()).1;

            assert_eq!(sent, Err(MtpError::Refused { code: 0x2007 }), "{bytes} bytes");
            opened.assert_goes_on();
        }
    }

    #[test]
    fn an_unplug_in_the_middle_of_a_read_ends_gone() {
        let unplug = Fault::UnplugAfter { operation: PhoneOperation::GetObject, bytes: 600_000 };
        let read = |opened: &Opened| opened.turn(|turn| turn.read(Op::GetObject, &[3], &mut |_| Flow::Continue(())));

        let opened = Opened::new(phone());
        opened.phone.0.fail(unplug.clone());
        assert_eq!(read(&opened), Err(MtpError::Link(UsbError::Gone)));
        opened.assert_over(SessionEnd::Gone);

        // A real one is said as failed first: only the bus knows that it left.
        let opened = Opened::new(phone().leaving_as_failed());
        opened.phone.0.fail(unplug);
        assert_eq!(read(&opened), Err(MtpError::Link(UsbError::Failed)));
        opened.assert_over(SessionEnd::Silent);
    }
}

mod positive {
    use commander_core::CancelToken;
    use commander_testing::PhoneOperation;

    use super::{SEND, send};
    use crate::codes::Op;
    use crate::container::HEADER;
    use crate::error::MtpError;
    use crate::session::Flow;
    use crate::session::testing::{BIG, Opened, STORAGE, handle, made, phone, sent_byte};

    const BLOCK: u64 = 512 * 1024;

    #[test]
    fn a_cancel_after_the_last_block_waits_for_the_answer() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        opened.phone.0.cancel_at(SEND, 600_000, &cancel);
        opened.phone.0.slow_at(SEND, 200);

        assert_eq!(send(&opened, 600_000, &cancel).1, Ok([0; 5]));
        assert!(cancel.is_cancelled() && opened.phone.0.holds("Internal/DCIM/c.bin", 600_000, sent_byte));
        opened.assert_goes_on();
    }

    #[test]
    fn the_session_goes_on_after_a_cancel() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        let read = PhoneOperation::GetObject;
        opened.phone.0.cancel_at(read, 600_000, &cancel);

        let stopped = opened.session.turn(&cancel, |turn| turn.read_all(Op::GetObject, &[3], 2_000_000));

        assert_eq!(stopped, Err(MtpError::Cancelled));
        let whole = opened.turn(|turn| turn.read_all(Op::GetObject, &[3], 2_000_000));
        assert_eq!(whole, Ok(made(3, 0..BIG)));
        assert_eq!(opened.operations(), [read; 2]);
        opened.assert_goes_on();
    }

    /// What a session reads of a file of 3 bytes and one of three blocks, and sends in sizes around a packet's.
    #[track_caller]
    fn assert_reads_and_sends(opened: &Opened, packet: u64) {
        let read = opened.turn(|turn| {
            assert_eq!(turn.handles(STORAGE, Some(handle(1))), Ok(vec![2, 3]));
            assert_eq!(turn.read_all(Op::GetObject, &[2], 3), Ok(made(2, 0..3)));
            turn.read_all(Op::GetObject, &[3], 2_000_000)
        });
        assert_eq!(read, Ok(made(3, 0..BIG)));
        // Blocks whose container fills its packets, and those one byte beside it.
        let filled = 4 * packet - HEADER as u64;
        for length in [filled - 1, filled, filled + 1, BLOCK - HEADER as u64] {
            let mut came = Vec::new();
            let read = opened.turn(|turn| {
                turn.block(handle(3), 100, u32::try_from(length).unwrap(), &mut |block| {
                    came.extend_from_slice(block);
                    Flow::Continue(())
                })
            });
            assert_eq!((read, came), (Ok(length), made(3, 100..100 + length)), "{length} bytes of {packet}");
        }
        for size in [0, 1, filled - 1, filled, filled + 1, BLOCK - HEADER as u64, BLOCK] {
            let path = "Internal/DCIM/c.bin";
            assert_eq!(send(opened, size, &CancelToken::new()).1, Ok([0; 5]), "{size} bytes by {packet}");
            assert!(opened.phone.0.holds(path, size, sent_byte), "{size} bytes by {packet}");
            opened.phone.0.remove_on_phone(path);
        }
        opened.assert_goes_on();
    }

    #[test]
    fn packets_of_64_512_and_1024_bytes_give_the_same() {
        for packet in [64, 512, 1024] {
            assert_reads_and_sends(&Opened::new(phone().with_packet(packet)), packet as u64);
        }
    }

    #[test]
    fn a_header_alone_is_accepted() {
        assert_reads_and_sends(&Opened::new(phone().splitting_headers()), 512);
    }

    #[test]
    fn a_missing_empty_packet_is_forgiven() {
        assert_reads_and_sends(&Opened::new(phone().without_empty_packets()), 512);
    }

    #[test]
    fn a_file_is_written_and_told_block_by_block() {
        let opened = Opened::new(phone());
        let size = 2 * BLOCK + 5;

        let (taken, sent) = send(&opened, size, &CancelToken::new());

        let first = BLOCK - HEADER as u64;
        assert_eq!((sent, taken), (Ok([0; 5]), vec![first, BLOCK, size - first - BLOCK]));
        assert!(opened.phone.0.holds("Internal/DCIM/c.bin", size, sent_byte));
    }

    #[test]
    fn an_empty_file_is_a_header_alone() {
        let opened = Opened::new(phone());

        assert_eq!(send(&opened, 0, &CancelToken::new()), (Vec::new(), Ok([0; 5])));
        assert!(opened.phone.0.holds("Internal/DCIM/c.bin", 0, sent_byte));
    }
}
