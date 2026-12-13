//! Who has the turn, and how a session is over.

use crate::session::testing::STORAGE;

mod negative {
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use commander_core::{CancelToken, UsbBus, UsbError};
    use commander_testing::PhoneOperation;

    use crate::codes::Op;
    use crate::error::MtpError;
    use crate::session::scripted_link::{ScriptedLink, SharedLink};
    use crate::session::testing::{Opened, announce, handle, phone};
    use crate::session::{Notice, Session, SessionEnd};

    const GONE: MtpError = MtpError::Link(UsbError::Gone);

    #[test]
    fn a_cancel_before_the_turn_sends_nothing() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        cancel.cancel();
        let mut ran = false;

        let turn = opened.session.turn(&cancel, |_| {
            ran = true;
            Ok(())
        });

        assert_eq!((turn, ran, opened.operations()), (Err(MtpError::Cancelled), false, Vec::new()));
        opened.assert_goes_on();
    }

    #[test]
    fn a_cancel_before_the_command_sends_nothing() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());

        let asked = opened.session.turn(&cancel, |turn| {
            cancel.cancel();
            assert_eq!(turn.object(handle(2)), Err(MtpError::Cancelled));
            turn.write(Op::SendObjectInfo, &[], 0, &mut std::io::empty(), &mut |_| {})
        });

        assert_eq!((asked, opened.operations()), (Err(MtpError::Cancelled), Vec::new()));
        opened.assert_goes_on();
    }

    #[test]
    fn a_waiting_caller_cancelled_gives_up_its_place() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        let gate = opened.phone.0.hold_at(PhoneOperation::GetObjectInfo);
        thread::scope(|scope| {
            let holder = scope.spawn(|| opened.turn(|turn| turn.object(handle(2))));
            assert!(gate.wait_until_reached());
            let second = scope.spawn(|| opened.session.turn(&cancel, |_| Ok(())));
            opened.session.until_waiting(1);
            let third = scope.spawn(|| opened.turn(|turn| turn.handles(super::STORAGE, None)));
            opened.session.until_waiting(2);

            cancel.cancel();
            assert_eq!(second.join().unwrap(), Err(MtpError::Cancelled));
            gate.open();

            assert!(holder.join().unwrap().is_ok());
            assert_eq!(third.join().unwrap(), Ok(vec![1]));
        });
        opened.assert_goes_on();
    }

    #[test]
    fn a_turn_within_a_turn_is_refused() {
        let opened = Opened::new(phone());

        let outer = opened.turn(|turn| {
            assert_eq!(opened.turn(|_| Ok(())), Err(MtpError::Link(UsbError::Failed)));
            assert_eq!(opened.session.turn_if_free(&CancelToken::new(), |_| Ok(())), None);
            turn.handles(super::STORAGE, None)
        });

        assert_eq!(outer, Ok(vec![1]));
        assert_eq!(opened.told.all(), [Notice::Idle]);
        opened.assert_goes_on();
    }

    #[test]
    fn a_panic_in_a_turn_ends_the_session() {
        let opened = Opened::new(phone());

        let panicked = catch_unwind(AssertUnwindSafe(|| {
            opened.turn(|turn| turn.read(Op::GetObject, &[3], &mut |_| resume_unwind(Box::new("on purpose"))))
        }));

        assert!(panicked.is_err());
        opened.assert_over(SessionEnd::Silent);
    }

    #[test]
    fn a_source_that_panics_ends_the_session() {
        struct Panics;
        impl std::io::Read for Panics {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                resume_unwind(Box::new("on purpose"))
            }
        }
        let opened = Opened::new(phone());

        let panicked = catch_unwind(AssertUnwindSafe(|| {
            opened.turn(|turn| turn.write(Op::SendObjectInfo, &[super::STORAGE, 1], 10, &mut Panics, &mut |_| {}))
        }));

        assert!(panicked.is_err());
        opened.assert_over(SessionEnd::Silent);
    }

    #[test]
    fn a_panic_between_two_transactions_frees_the_turn() {
        let opened = Opened::new(phone());

        let panicked = catch_unwind(AssertUnwindSafe(|| {
            opened.turn::<()>(|turn| {
                turn.handles(super::STORAGE, None)?;
                resume_unwind(Box::new("on purpose"))
            })
        }));

        assert!(panicked.is_err());
        opened.assert_goes_on();
    }

    #[test]
    fn a_turn_of_a_session_that_is_over_is_refused_at_once() {
        let opened = Opened::new(phone());
        opened.session.unplugged();
        opened.assert_over(SessionEnd::Gone);

        let opened = Opened::new(phone());
        opened.session.close();
        opened.assert_over(SessionEnd::Closed);
    }

    #[test]
    fn nothing_is_sent_in_a_turn_once_the_session_is_over() {
        let opened = Opened::new(phone());

        let asked = opened.turn(|turn| {
            opened.session.unplugged();
            assert_eq!(opened.told.all(), [], "told with the turn held");
            turn.object(handle(2))
        });

        assert_eq!((asked, opened.operations()), (Err(GONE), Vec::new()));
        opened.assert_over(SessionEnd::Gone);
    }

    #[test]
    fn an_unplug_wakes_those_who_wait() {
        let opened = Opened::new(phone());
        let gate = opened.phone.0.hold_at(PhoneOperation::GetObjectInfo);
        thread::scope(|scope| {
            let holder = scope.spawn(|| opened.turn(|turn| turn.object(handle(2))));
            assert!(gate.wait_until_reached());
            let waiting = [(); 2].map(|()| scope.spawn(|| opened.turn(|_| Ok(()))));
            opened.session.until_waiting(2);

            opened.session.unplugged();

            // The one that has the turn is still at the gate.
            for waiting in waiting {
                assert_eq!(waiting.join().unwrap(), Err(GONE));
            }
            assert_eq!(opened.told.all(), [Notice::Ended(SessionEnd::Gone)]);
            opened.bus.unplug(&opened.phone.0);
            assert_eq!(holder.join().unwrap(), Err(GONE));
        });
        opened.assert_over(SessionEnd::Gone);
    }

    #[test]
    fn the_end_is_told_once() {
        let opened = Opened::new(phone());
        opened.bus.unplug(&opened.phone.0);

        assert_eq!(opened.turn(|turn| turn.object(handle(2))), Err(GONE));
        opened.session.unplugged();
        opened.session.close();
        opened.session.unplugged();

        opened.assert_over(SessionEnd::Gone);
    }

    #[test]
    fn closing_stops_a_running_transaction() {
        let opened = Opened::new(phone());
        let gate = opened.phone.0.hold_at(PhoneOperation::GetObjectInfo);
        // An answer that a cancel may not cut, and that does not come.
        opened.phone.0.slow_at(PhoneOperation::GetObjectInfo, 10);
        thread::scope(|scope| {
            let holder = scope.spawn(|| opened.turn(|turn| turn.object(handle(2))));
            assert!(gate.wait_until_reached());
            let closing = scope.spawn(|| opened.session.close());
            opened.session.until_over();
            gate.open();

            assert_eq!(holder.join().unwrap(), Err(GONE));
            closing.join().unwrap();
        });
        // Nothing more could be said to a phone in the middle of an answer.
        assert_eq!(opened.operations(), [PhoneOperation::GetObjectInfo]);
        opened.assert_over(SessionEnd::Closed);
    }

    /// Says that it is read, then waits for the end of the session before it gives its bytes.
    struct ReadAtTheEnd<'a>(&'a Session, mpsc::Sender<()>);

    impl std::io::Read for ReadAtTheEnd<'_> {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            let _ = self.1.send(());
            self.0.until_over();
            into.fill(5);
            Ok(into.len())
        }
    }

    #[test]
    fn closing_stops_a_send() {
        let opened = Opened::new(phone());
        let (is_read, reached) = mpsc::channel();
        let mut taken = 0;
        thread::scope(|scope| {
            let holder = scope.spawn(|| {
                opened.turn(|turn| {
                    announce(turn, "c.bin", 2_000_000)?;
                    let mut source = ReadAtTheEnd(&opened.session, is_read);
                    turn.write(Op::SendObject, &[], 2_000_000, &mut source, &mut |bytes| taken += bytes)
                })
            });
            reached.recv().unwrap();
            opened.session.close();
            assert_eq!(holder.join().unwrap(), Err(GONE));
        });
        assert_eq!(taken, 0);
        // Nothing more could be said to a phone that waits for the bytes.
        assert_eq!(opened.operations(), [PhoneOperation::SendObjectInfo, PhoneOperation::SendObject]);
        opened.assert_over(SessionEnd::Closed);
    }

    #[test]
    fn closing_takes_three_seconds_at_most() {
        let link = SharedLink::new(ScriptedLink::new(64, Vec::new()));
        let session = Session::unopened(Box::new(link.clone()));

        session.close();

        let link = link.lock();
        assert_eq!(link.commands().len(), 1);
        let waits = link.send_limits.iter().sum::<Duration>() + link.received.iter().map(|(_, limit)| *limit).sum();
        // A send that is taken back may need its time for that too, on the real link.
        let most = crate::session::CLOSING + waits + crate::usb::RETURN_LIMIT;
        assert!(most <= Duration::from_secs(3), "{most:?}");
    }

    #[test]
    fn closing_does_not_wait_for_a_holder_for_ever() {
        let opened = Opened::new(phone());
        let (let_go, held) = mpsc::channel::<()>();
        let (has_the_turn, reached) = mpsc::channel();
        thread::scope(|scope| {
            let holder = scope.spawn(|| {
                opened.turn(move |_| {
                    has_the_turn.send(()).unwrap();
                    held.recv().unwrap();
                    Ok(())
                })
            });
            reached.recv().unwrap();

            opened.session.close_within(Duration::ZERO);

            assert_eq!(opened.told.all(), [Notice::Ended(SessionEnd::Closed)]);
            assert_eq!(opened.bus.open(opened.bus.phones()[0].id).err(), Some(UsbError::Busy));
            let_go.send(()).unwrap();
            assert_eq!(holder.join().unwrap(), Ok(()));
        });
        // The holder dropped the link itself, without a word to the phone.
        assert_eq!(opened.operations(), []);
        opened.assert_over(SessionEnd::Closed);
    }

    #[test]
    fn who_closes_in_its_own_turn_does_not_wait_for_itself() {
        let opened = Opened::new(phone());

        let turn = opened.turn(|_| {
            opened.session.close();
            assert_eq!(opened.told.all(), [], "told with the turn held");
            Ok(())
        });

        assert_eq!(turn, Ok(()));
        opened.assert_over(SessionEnd::Closed);
    }
}

mod positive {
    use std::sync::{Arc, Mutex, mpsc};
    use std::thread;

    use commander_core::CancelToken;
    use commander_testing::{FakePhone, Node, PhoneOperation};

    use crate::codes::Op;
    use crate::error::MtpError;
    use crate::session::testing::{BIG, Opened, handle, phone};
    use crate::session::{Flow, Notice, SessionEnd};

    #[test]
    fn callers_are_served_in_the_order_they_came() {
        let opened = Opened::new(phone());
        let gate = opened.phone.0.hold_at(PhoneOperation::GetObjectInfo);
        let served = Mutex::new(Vec::new());
        thread::scope(|scope| {
            scope.spawn(|| opened.turn(|turn| turn.object(handle(2))).unwrap());
            assert!(gate.wait_until_reached());
            for number in 1..=4 {
                let (opened, served) = (&opened, &served);
                scope.spawn(move || {
                    opened.turn(|_| {
                        served.lock().unwrap().push(number);
                        Ok(())
                    })
                });
                opened.session.until_waiting(number);
            }
            gate.open();
        });

        assert_eq!(served.into_inner().unwrap(), [1, 2, 3, 4]);
        opened.assert_goes_on();
    }

    #[test]
    fn a_turn_keeps_its_transactions_together() {
        let opened = Opened::new(phone());
        let gate = opened.phone.0.hold_at(PhoneOperation::GetObjectInfo);
        thread::scope(|scope| {
            scope.spawn(|| {
                opened.turn(|turn| {
                    turn.object(handle(2))?;
                    turn.object(handle(3))
                })
            });
            assert!(gate.wait_until_reached());
            scope.spawn(|| opened.turn(|turn| turn.handles(super::STORAGE, None)));
            opened.session.until_waiting(1);
            gate.open();
        });

        let info = PhoneOperation::GetObjectInfo;
        assert_eq!(opened.operations(), [info, info, PhoneOperation::GetObjectHandles]);
    }

    #[test]
    fn a_free_turn_is_taken_at_once() {
        let opened = Opened::new(phone());

        assert_eq!(
            opened.session.turn_if_free(&CancelToken::new(), |turn| turn.handles(super::STORAGE, None)),
            Some(Ok(vec![1]))
        );
        assert_eq!(opened.told.all(), []);
        opened.assert_goes_on();
    }

    #[test]
    fn a_refused_free_turn_is_told_when_idle() {
        let opened = Opened::new(phone());
        let gate = opened.phone.0.hold_at(PhoneOperation::GetObjectInfo);
        let (release, held) = mpsc::channel::<()>();
        thread::scope(|scope| {
            scope.spawn(|| opened.turn(|turn| turn.object(handle(2))).unwrap());
            assert!(gate.wait_until_reached());
            assert_eq!(opened.session.turn_if_free(&CancelToken::new(), |_| Ok(())), None);
            assert_eq!(opened.session.turn_if_free(&CancelToken::new(), |_| Ok(())), None);
            let (has_the_turn, reached) = mpsc::channel();
            scope.spawn(|| {
                opened.turn(move |_| {
                    has_the_turn.send(()).unwrap();
                    held.recv().unwrap();
                    Ok(())
                })
            });
            opened.session.until_waiting(1);
            gate.open();
            reached.recv().unwrap();
            // Somebody waited: it was not free in between.
            assert_eq!(opened.told.all(), []);
            release.send(()).unwrap();
        });

        assert_eq!(opened.told.all(), [Notice::Idle]);
        assert_eq!(opened.session.turn_if_free(&CancelToken::new(), |_| Ok(())), Some(Ok(())));
        assert_eq!(opened.told.all(), [Notice::Idle]);
    }

    #[test]
    fn the_last_one_to_give_up_leaves_the_turn_free() {
        let (opened, cancel) = (Opened::new(phone()), CancelToken::new());
        let (release, held) = mpsc::channel::<()>();
        let (has_the_turn, reached) = mpsc::channel();
        thread::scope(|scope| {
            let holder = scope.spawn(|| {
                opened.turn(move |_| {
                    has_the_turn.send(()).unwrap();
                    held.recv().unwrap();
                    Ok(())
                })
            });
            reached.recv().unwrap();
            let waiting = scope.spawn(|| opened.session.turn(&cancel, |_| Ok(())));
            opened.session.until_waiting(1);
            assert_eq!(opened.session.turn_if_free(&CancelToken::new(), |_| Ok(())), None);
            cancel.cancel();
            assert_eq!(waiting.join().unwrap(), Err(MtpError::Cancelled));
            assert_eq!(opened.told.all(), []);
            release.send(()).unwrap();
            holder.join().unwrap().unwrap();
        });

        assert_eq!(opened.told.all(), [Notice::Idle]);
        opened.assert_goes_on();
    }

    #[test]
    fn what_is_told_may_ask_the_session() {
        let opened = Opened::new(phone());
        let session: Arc<Mutex<Option<Arc<crate::session::Session>>>> = Arc::default();
        let (seen, inside) = (Arc::new(Mutex::new(Vec::new())), Arc::clone(&session));
        let notify = {
            let seen = Arc::clone(&seen);
            Box::new(move |notice| {
                // Each takes the queue's lock, the second the turn too.
                let session = inside.lock().unwrap().clone().unwrap();
                let free = session.turn_if_free(&CancelToken::new(), |_| Ok(())).is_some();
                seen.lock().unwrap().push((notice, session.end(), free));
            })
        };
        opened.session.close();
        let bus = &opened.bus;
        let (link, _events) = commander_core::UsbBus::open(bus, commander_core::UsbBus::phones(bus)[0].id).unwrap();
        let epoch = crate::session::Epochs::default().next();
        let told = Arc::new(crate::session::Session::open(link, epoch, &CancelToken::new(), notify).unwrap());
        *session.lock().unwrap() = Some(Arc::clone(&told));

        told.turn(&CancelToken::new(), |_| {
            assert_eq!(told.turn_if_free(&CancelToken::new(), |_| Ok(())), None);
            Ok(())
        })
        .unwrap();
        told.close();

        let closed = SessionEnd::Closed;
        assert_eq!(*seen.lock().unwrap(), [(Notice::Idle, None, true), (Notice::Ended(closed), Some(closed), true)]);
        session.lock().unwrap().take();
    }

    #[test]
    fn two_phones_are_held_by_one_thread() {
        let source = Opened::new(phone());
        let target =
            Opened::new(FakePhone::new("Two").with_storage("Internal", 1 << 30, 1 << 31, &[Node::Folder("DCIM")]));

        let mut copied = 0;
        target
            .turn(|writing| {
                writing.handles(super::STORAGE, None)?;
                source.turn(|reading| {
                    reading.read(Op::GetObject, &[3], &mut |block| {
                        copied += block.len() as u64;
                        Flow::Continue(())
                    })
                })?;
                writing.handles(super::STORAGE, None)
            })
            .unwrap();

        assert_eq!(copied, BIG);
        source.assert_goes_on();
        target.assert_goes_on();
    }

    #[test]
    fn closing_says_so_to_the_phone() {
        let opened = Opened::new(phone());
        opened.session.close();
        assert_eq!(opened.operations(), [PhoneOperation::CloseSession]);
        opened.assert_over(SessionEnd::Closed);

        // Also when somebody has the turn, and gives it back between two transactions.
        let opened = Opened::new(phone());
        let (has_the_turn, reached) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                opened.turn(|_| {
                    has_the_turn.send(()).unwrap();
                    opened.session.until_over();
                    Ok(())
                })
            });
            reached.recv().unwrap();
            opened.session.close();
        });
        assert_eq!(opened.operations(), [PhoneOperation::CloseSession]);
        opened.assert_over(SessionEnd::Closed);
    }
}
