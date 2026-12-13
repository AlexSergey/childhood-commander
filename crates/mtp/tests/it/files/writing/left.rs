//! What a stopped send leaves: when it is handed back as ours, and when it may be deleted.

use super::*;

mod negative {
    use super::*;

    #[test]
    fn a_phone_that_keeps_a_part_hands_it_back() {
        for phone in [small(), small().without(Ability::PartialReads)] {
            let run = Run::on(phone);
            let (bytes, token) = (data(LONG), CancelToken::new());
            run.phone.fail(Fault::KeepsPartial);
            run.phone.cancel_at(Op::SendObject, 600_000, &token);

            let failure = run.send("/x/new.bin", &bytes, &token).unwrap_err();

            assert_eq!(failure.error, ZoneError::Cancelled);
            let part = item_of(failure.left);
            let there = run.phone.content("Internal/x/new.bin").unwrap();
            assert!(bytes.starts_with(&there) && there.len() >= 600_000 && there.len() < LONG);
            let facts = (part.path.to_str(), part.size.get(), part.kind, part.own_name);
            assert_eq!(facts, (Some("/x/new.bin"), there.len() as u64, EntryKind::File, true));

            // And it can be removed, in the same session.
            assert_eq!(remove_item(&*run.files, &part), Ok(()));
            assert_eq!(paths(&run.phone), ["x", "x/a.jpg", "y"]);
            run.end();
        }
    }

    #[test]
    fn a_part_the_phone_took_before_it_halted_is_handed_back() {
        let run = Run::on(small());
        run.phone.fail(Fault::KeepsPartial);
        run.phone.fail(Fault::Ends { operation: Op::SendObject, bytes: 700 });

        let failure = run.write("/x/new.bin", &data(2000)).unwrap_err();

        assert_eq!((failure.error, item_of(failure.left).size.get()), (failed("mtp-2007"), 700));
        run.end();
    }

    #[test]
    fn a_phone_that_does_not_come_back_leaves_unknown_and_sends_no_more() {
        let run = Run::on(small());
        let token = CancelToken::new();
        run.phone.fail(Fault::NoCancel);
        run.phone.cancel_at(Op::SendObject, 600_000, &token);

        let failure = run.send("/x/new.bin", &data(LONG), &token);

        assert_eq!(failure, Err(WriteFailure { error: ZoneError::Cancelled, left: Leftover::Unknown }));
        // What follows is the phone opened anew, at any time: nothing is asked of a file any more.
        let after = file_calls(&run.phone).into_iter().skip_while(|call| *call != SEND).skip(1);
        let opening = [Op::GetDeviceInfo, Op::OpenSession, Op::CloseSession];
        let about_files: Vec<_> = after.filter(|call| !opening.contains(&call.0)).collect();
        assert_eq!(about_files, []);
        run.end();
    }

    #[test]
    fn an_announcement_without_its_send_is_handed_back() {
        type Stop = fn(&FakePhone, &CancelToken);
        let stops: [(Stop, ZoneError); 2] = [
            // Before the command of the bytes, as the answer to the announcement comes.
            (
                |phone, token| {
                    let token = token.clone();
                    phone.when(Op::SendObjectInfo, 1, move |_| token.cancel());
                },
                ZoneError::Cancelled,
            ),
            (|phone, _| phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 }), failed("mtp-2002")),
        ];
        for (stop, error) in stops {
            for phone in [small(), small().without(Ability::PartialReads)] {
                let (run, token) = (Run::on(phone), CancelToken::new());
                stop(&run.phone, &token);

                let failure = run.send("/x/new.bin", &data(9), &token).unwrap_err();

                assert_eq!(failure.error, error);
                let entry = item_of(failure.left);
                assert_eq!((entry.path.to_str(), entry.size.get()), (Some("/x/new.bin"), 0), "{error:?}");
                assert_eq!(remove_item(&*run.files, &entry), Ok(()), "{error:?}");
                run.end();
            }
        }
    }

    #[test]
    fn a_send_stopped_before_its_first_byte_leaves_what_the_phone_kept() {
        // The command of the bytes came, so the file is there, empty.
        type Source = fn() -> Failing<'static>;
        let cases: [(bool, Source, ZoneError); 2] = [
            (true, || Failing(b"123456789", None), ZoneError::Cancelled),
            (false, || Failing(b"", Some(ZoneError::Gone)), ZoneError::Gone),
        ];
        for (is_cancelled, source, error) in cases {
            for keeps in [false, true] {
                let (run, token) = (Run::on(small()), CancelToken::new());
                if keeps {
                    run.phone.fail(Fault::KeepsPartial);
                }
                if is_cancelled {
                    run.phone.cancel_at(Op::SendObject, 0, &token);
                }

                let failure = run.send_by("/x/new.bin", &new_file(9), &mut source(), &token).unwrap_err();

                assert_eq!(failure.error, error);
                if keeps {
                    assert_eq!(item_of(failure.left).size.get(), 0);
                } else {
                    assert_eq!(failure.left, Leftover::Nothing);
                }
                run.still_answers();
                run.end();
            }
        }
    }

    #[test]
    fn an_unplug_before_the_first_byte_is_unknown() {
        let run = Run::on(small());
        run.phone.fail(Fault::UnplugAfter { operation: Op::SendObject, bytes: 0 });

        let failure = run.write("/x/new.bin", &data(9));

        assert_eq!(failure, Err(WriteFailure { error: ZoneError::Gone, left: Leftover::Unknown }));
        assert!(!run.acts().contains(&Op::DeleteObject));
        run.end();
    }

    #[test]
    fn an_entry_that_is_listed_and_not_known_is_unknown() {
        let phone = small().with_leftover(commander_testing::Leftover::Unknown);
        let run = Run::on(phone);
        run.phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 });

        let failure = run.write("/x/new.bin", &data(9));

        assert_eq!(failure, Err(WriteFailure { error: failed("mtp-2002"), left: Leftover::Unknown }));
        assert_eq!(file_calls(&run.phone).split_off(4), [announce(1), SEND, info(4), handles(1)]);
        run.end();
    }

    #[test]
    fn our_own_entry_that_stands_for_an_old_file_is_never_handed_back() {
        type Meanwhile = fn(&FakePhone);
        // An app's file of another case of the name, its event lost: what is done to our entry is done to that file.
        let cases: [(Meanwhile, u32, u64); 3] = [
            (|phone| phone.add_on_phone("Internal", Node::File("x/NEW.bin", 9)), 4, 9),
            (|phone| phone.add_on_phone("Internal", Node::File("x/NEW.bin", 3)), 4, 3),
            (|phone| phone.rename_on_phone("Internal/x/a.jpg", "NEW.bin"), 2, 5),
        ];
        for (meanwhile, handle, length) in cases {
            for is_refused in [false, true] {
                let (run, token) = (Run::on(small().ignoring_case()), CancelToken::new());
                let theirs = token.clone();
                run.phone.when(Op::SendObjectInfo, 1, move |phone| {
                    phone.without_events();
                    meanwhile(phone);
                    if !is_refused {
                        theirs.cancel();
                    }
                });
                if is_refused {
                    // The bytes were handed over, so the size alone tells nothing.
                    run.phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 });
                }

                let failure = run.send("/x/new.bin", &data(9), &token).unwrap_err();

                assert_eq!(failure.left, Leftover::Unknown, "{length}, {is_refused}");
                assert!(!run.acts().contains(&Op::DeleteObject));
                assert!(run.holds("Internal/x/NEW.bin", handle, length), "{length}, {is_refused}");
                run.end();
            }
        }
    }

    #[test]
    fn our_own_entry_beside_another_case_is_never_deleted() {
        type Meanwhile = fn(&FakePhone);
        // A hidden name, and a real one of a phone that cannot rename.
        let cases: [(Meanwhile, &str, &str); 2] = [
            (|phone| phone.add_on_phone("Internal", Node::File("x/.NEW.part", 9)), "/x/.new.part", "/x/.NEW.part"),
            (|phone| phone.rename_on_phone("Internal/x/a.jpg", "NEW.bin"), "/x/new.bin", "/x/NEW.bin"),
        ];
        for (meanwhile, path, other) in cases {
            for is_whole in [false, true] {
                for (phone, expected) in [
                    // Our entry is as it was, so the names alone tell of the other one.
                    (small(), failed("not-ours-alone")),
                    // It has the other one's file now, with its size and its date.
                    (small().ignoring_case(), ZoneError::Changed),
                ] {
                    let run = Run::on(phone);
                    let ours = if is_whole {
                        run.write(path, &data(9)).unwrap()
                    } else {
                        run.phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 });
                        item_of(run.write(path, &data(9)).unwrap_err().left)
                    };
                    // After what was left was looked at; its event is never sent.
                    run.phone.without_events();
                    meanwhile(&run.phone);
                    let there = run.phone.content(&format!("Internal{other}"));
                    run.phone.forget_calls();

                    assert_eq!(remove_item(&*run.files, &ours), Err(expected), "{path}, {is_whole}");

                    assert_eq!(run.acts(), [], "{path}, {is_whole}");
                    assert!(there.is_some() && run.phone.content(&format!("Internal{other}")) == there, "{path}");
                    run.end();
                }
            }
        }
    }

    #[test]
    fn our_own_folder_beside_another_case_is_never_deleted() {
        let run = Run::on(small());
        let ours = run.files.make_folder("/x/new".as_ref()).unwrap();
        run.phone.without_events();
        run.phone.add_on_phone("Internal", Node::File("x/NEW/old.bin", 9));

        assert_eq!(remove_item(&*run.files, &ours), Err(failed("not-ours-alone")));

        assert!(!run.acts().contains(&Op::DeleteObject));
        run.end();
    }

    #[test]
    fn an_apps_file_of_our_name_under_our_handle_is_never_handed_back() {
        // As long as what was sent, shorter, longer; all at our handle, under our name, in our folder.
        for (at, size) in [(Op::GetObjectInfo, 9), (Op::GetObjectInfo, 3), (Op::GetObjectInfo, 90)] {
            let run = Run::on(small());
            run.phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 });
            run.phone.when(at, 2, move |phone| phone.rewrite_on_phone("Internal/x/new.bin", size));

            let failure = run.write("/x/new.bin", &data(9));

            assert_eq!(failure, Err(WriteFailure { error: failed("mtp-2002"), left: Leftover::Unknown }), "{size}");
            assert!(!run.acts().contains(&Op::DeleteObject));
            assert!(run.holds("Internal/x/new.bin", 4, size), "{size}");
            run.end();
        }
    }

    #[test]
    fn a_longer_file_that_begins_as_ours_is_never_handed_back() {
        let run = Run::on(small());
        let (bytes, token) = (data(LONG), CancelToken::new());
        run.phone.fail(Fault::KeepsPartial);
        run.phone.cancel_at(Op::SendObject, 600_000, &token);
        // Another program put a whole copy of it there: more than we handed over.
        let whole = bytes.clone();
        run.phone.when(Op::GetObjectInfo, 2, move |phone| {
            drop(phone.clone().with_content("Internal/x/new.bin", &whole));
        });

        let failure = run.send("/x/new.bin", &bytes, &token);

        assert_eq!(failure, Err(WriteFailure { error: ZoneError::Cancelled, left: Leftover::Unknown }));
        run.end();
    }

    #[test]
    fn an_empty_entry_that_has_a_byte_after_all_is_never_handed_back() {
        for (ability, read) in [(None, Op::GetPartialObject64), (Some(Ability::PartialReads), Op::GetObject)] {
            let run = Run::on(ability.into_iter().fold(small(), FakePhone::without));
            run.phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 });
            run.phone.when(read, 1, |phone| phone.rewrite_on_phone("Internal/x/new.bin", 7));

            let failure = run.write("/x/new.bin", &data(9)).unwrap_err();

            assert_eq!(failure.left, Leftover::Unknown, "{read:?}");
            assert!(run.holds("Internal/x/new.bin", 4, 7), "{read:?}");
            run.end();
        }
    }

    #[test]
    fn what_is_not_as_sent_is_handed_back_only_when_it_is_ours() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, Option<u64>); 5] = [
            ("cut", |phone| drop(phone.clone().with_content("Internal/x/new.bin", &data(9)[..4])), Some(4)),
            ("rewritten", |phone| phone.rewrite_on_phone("Internal/x/new.bin", 4), None),
            ("longer", |phone| phone.rewrite_on_phone("Internal/x/new.bin", 10), None),
            ("renamed", |phone| phone.rename_on_phone("Internal/x/new.bin", "b.bin"), None),
            // Perhaps it is under another handle now: the phone said that it was done.
            ("gone", |phone| phone.remove_on_phone("Internal/x/new.bin"), None),
        ];
        for (case, meanwhile, ours) in cases {
            let run = Run::on(small());
            run.phone.when(Op::GetObjectInfo, 2, meanwhile);

            let failure = run.write("/x/new.bin", &data(9)).unwrap_err();

            assert_eq!(failure.error, failed("not-as-sent"), "{case}");
            match ours {
                Some(size) => assert_eq!(item_of(failure.left).size.get(), size, "{case}"),
                None => assert_eq!(failure.left, Leftover::Unknown, "{case}"),
            }
            assert!(!run.acts().contains(&Op::DeleteObject), "{case}");
            run.end();
        }
    }

    #[test]
    fn a_leftover_of_an_earlier_connection_is_never_deleted() {
        let mut run = Run::on(small());
        run.phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 });
        let entry = item_of(run.write("/x/new.bin", &data(9)).unwrap_err().left);
        run.phone.keeping_handles();
        run.watched.bus.unplug(&run.phone);
        run.watched.until_empty();
        run.watched.bus.plug(&run.phone);
        run.watched.until_named(&[ONE]);
        run.phone.forget_calls();

        assert_eq!(remove_item(&*run.files, &entry), Err(ZoneError::Changed));

        assert_eq!(run.acts(), []);
        run.end();
    }

    type Comes = fn(&FakePhone);

    /// What the folder lists beside our own entry, and nobody knows the name of.
    const NAMELESS: [(&str, Comes); 4] = [
        // Its info is refused, or it is no handle at all.
        ("refused", |phone| phone.list_a_number("Internal/x", 77)),
        ("no handle", |phone| phone.list_a_number("Internal/x", 0)),
        // Its info names another folder.
        ("elsewhere", |phone| phone.list_a_number("Internal/x", 3)),
        ("empty", |phone| drop(phone.clone().with_raw_name("Internal/x/a.jpg", &[]))),
    ];

    #[test]
    fn our_own_entry_beside_one_without_a_name_is_never_deleted() {
        for (case, comes) in NAMELESS {
            for phone in [small(), small().without(Ability::PropertyList)] {
                let run = Run::on(phone);
                let file = run.write("/x/new.bin", b"abc").unwrap();
                let folder = run.files.make_folder("/x/new".as_ref()).unwrap();
                run.phone.without_events();
                comes(&run.phone);
                run.phone.forget_calls();

                for ours in [file, folder] {
                    // It may be another case of the name, and ours may stand for its file.
                    assert_eq!(remove_item(&*run.files, &ours), Err(failed("not-ours-alone")), "{case}");
                }

                assert_eq!(run.acts(), [], "{case}");
                run.end();
            }
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn our_own_entry_is_deleted_after_a_new_reading_of_the_names() {
        let run = Run::on(small());
        let item = run.write("/x/new.bin", b"abc").unwrap();
        let folder = run.files.make_folder("/x/new".as_ref()).unwrap();
        run.phone.forget_calls();

        assert_eq!(remove_item(&*run.files, &item), Ok(()));
        let delete = |handle| (Op::DeleteObject, vec![handle, 0]);
        assert_eq!(file_calls(&run.phone), [info(4), handles(1), names(1), delete(4)]);
        run.phone.forget_calls();

        // A folder would go with what is in it, so that is asked last.
        assert_eq!(remove_item(&*run.files, &folder), Ok(()));
        assert_eq!(file_calls(&run.phone), [info(5), handles(1), names(1), handles(5), delete(5)]);
        run.phone.forget_calls();

        // An item of the user's is not asked so.
        let users = look(&*run.files, "/x/a.jpg");
        run.phone.forget_calls();
        assert_eq!(remove_item(&*run.files, &users), Ok(()));
        assert_eq!(file_calls(&run.phone), [info(2), delete(2)]);
        run.end();
    }

    #[test]
    fn a_part_is_proved_by_its_first_64_kib() {
        const MOST: u64 = 64 * 1024;
        let bytes = data(200_000);
        for part in [1, MOST - 1, MOST, MOST + 1] {
            for phone in [small(), small().without(Ability::PartialReads)] {
                let run = Run::on(phone);
                run.phone.fail(Fault::KeepsPartial);
                run.phone.fail(Fault::Ends { operation: Op::SendObject, bytes: part });

                let failure = run.write("/x/new.bin", &bytes).unwrap_err();

                let ours = item_of(failure.left);
                assert_eq!(ours.size.get(), part);
                assert_eq!(remove_item(&*run.files, &ours), Ok(()), "{part}");
                run.end();
            }
        }
    }

    #[test]
    fn the_number_of_the_folder_itself_is_no_company() {
        let run = Run::on(small());
        let ours = run.write("/x/new.bin", b"abc").unwrap();
        // A phone may list it in itself.
        run.phone.list_a_number("Internal/x", 1);

        assert_eq!(remove_item(&*run.files, &ours), Ok(()));
        run.end();
    }
}
