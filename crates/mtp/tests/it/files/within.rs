//! A file copied within a phone: the new object alone is ever written to, and an edit that was begun is ended.

use std::cell::Cell;
use std::sync::Arc;

use commander_core::{CancelToken, EntryKind, Leftover, WriteFailure, ZoneError, ZoneItem};
use commander_testing::{Ability, FakePhone, Fault, Node, PhoneOperation as Op, phone_byte, remove_item};

use super::writing::{Run, SEND, announce, item_of, paths, small};
use super::{INTERNAL, ROOT, failed, file_calls, handles, info, look, names, part, phone};
use crate::support::ONE;

/// What is copied at once.
const BLOCK: u32 = 4 * 1024 * 1024;
/// Two blocks and a few bytes.
const LONG: u32 = 2 * BLOCK + 5;
/// As much as proves a file.
const FIRST: u32 = 64 * 1024;

/// As `small`, `x/a.jpg` (2) of `length` bytes; a new object gets the handle 4.
fn with_a_file_of(length: u32) -> FakePhone {
    phone(&[Node::Folder("x"), Node::File("x/a.jpg", length.into()), Node::Folder("y")])
}

/// A run and its item `x/a.jpg`, the calls forgotten.
fn run(phone: FakePhone) -> (Run, ZoneItem) {
    let run = Run::on(phone);
    let item = look(&*run.files, "/x/a.jpg");
    run.phone.forget_calls();
    (run, item)
}

fn copy_by(
    run: &Run,
    item: &ZoneItem,
    path: &str,
    token: &CancelToken,
    written: &mut dyn FnMut(u64),
) -> Result<ZoneItem, WriteFailure> {
    run.files.copy_within(item, path.as_ref(), token, written)
}

fn copy(run: &Run, item: &ZoneItem, path: &str) -> Result<ZoneItem, WriteFailure> {
    copy_by(run, item, path, &CancelToken::new(), &mut |_| {})
}

fn nothing(error: ZoneError) -> Result<ZoneItem, WriteFailure> {
    Err(WriteFailure { error, left: Leftover::Nothing })
}

fn unknown(error: ZoneError) -> Result<ZoneItem, WriteFailure> {
    Err(WriteFailure { error, left: Leftover::Unknown })
}

const EDITS: [Op; 4] = [Op::BeginEditObject, Op::SendPartialObject, Op::TruncateObject, Op::EndEditObject];

/// Each request that changes the phone, with the object it names.
fn changes(phone: &FakePhone) -> Vec<(Op, Option<u32>)> {
    let acts = [Op::SendObjectInfo, Op::SendObject, Op::DeleteObject, Op::SetPropertyValue, Op::MoveObject];
    let calls = phone.calls().into_iter().filter(|call| [&acts[..], &EDITS].concat().contains(&call.operation));
    calls.map(|call| (call.operation, call.parameters.first().copied())).collect()
}

fn count(phone: &FakePhone, operation: Op) -> usize {
    phone.calls().iter().filter(|call| call.operation == operation).count()
}

fn begin(handle: u32) -> (Op, Vec<u32>) {
    (Op::BeginEditObject, vec![handle])
}

/// `length` bytes written into a file below 4 GiB at `offset`.
fn send_part(handle: u32, offset: u32, length: u32) -> (Op, Vec<u32>) {
    (Op::SendPartialObject, vec![handle, offset, 0, length])
}

fn end(handle: u32) -> (Op, Vec<u32>) {
    (Op::EndEditObject, vec![handle])
}

/// The source is as it was, and nothing but the new object was ever edited.
#[track_caller]
fn assert_source_kept(run: &Run, length: u32) {
    assert!(run.holds("Internal/x/a.jpg", 2, length.into()), "the source lost its bytes");
    for (operation, handle) in changes(&run.phone) {
        assert!(!EDITS.contains(&operation) || handle == Some(4), "{operation:?} of {handle:?}");
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_phone_that_lacks_an_ability_is_sent_nothing() {
        for ability in [Ability::PartialReads, Ability::Edits, Ability::Send, Ability::Delete] {
            let (run, item) = run(small().without(ability));

            assert_eq!(copy(&run, &item, "/y/copy.jpg"), nothing(ZoneError::Unsupported), "{ability:?}");

            assert_eq!(run.phone.calls(), [], "{ability:?}");
            run.end();
        }
    }

    #[test]
    fn a_folder_the_root_and_a_name_that_is_none_send_nothing() {
        let (run, item) = run(small());
        let [folder, root] = ["/x", "/"].map(|path| look(&*run.files, path));
        run.phone.forget_calls();

        for no_file in [folder, root] {
            assert_eq!(copy(&run, &no_file, "/y/copy"), nothing(ZoneError::Changed));
        }
        for path in ["/", "/y/..", "y/copy", "/y/a\0b"] {
            assert_eq!(copy(&run, &item, path), nothing(ZoneError::Unsupported), "{path:?}");
        }

        assert_eq!(run.phone.calls(), []);
        run.end();
    }

    #[test]
    fn a_taken_name_sends_nothing() {
        // Another file's, in another case too, and the source's own.
        for path in ["/y/old.jpg", "/y/OLD.JPG", "/x/a.jpg", "/x/A.JPG"] {
            let phone = small().ignoring_case();
            phone.add_on_phone("Internal", Node::File("y/old.jpg", 9));
            let (run, item) = run(phone);

            assert_eq!(copy(&run, &item, path), nothing(ZoneError::Exists), "{path}");

            assert_eq!(changes(&run.phone), [], "{path}");
            assert!(run.holds("Internal/y/old.jpg", 4, 9) && run.holds("Internal/x/a.jpg", 2, 5), "{path}");
            run.end();
        }
    }

    #[test]
    fn a_name_taken_on_the_phone_since_the_panel_listed_it_sends_nothing() {
        let phone = small().ignoring_case();
        phone.add_on_phone("Internal", Node::File("y/old.jpg", 9));
        phone.hold_events(true);
        let (run, item) = run(phone);
        run.watched.source(ONE).list("/y".as_ref(), &CancelToken::new(), &mut Vec::new()).unwrap();
        // Its handle stays, and its event never comes.
        run.phone.rename_on_phone("Internal/y/old.jpg", "COPY.jpg");

        assert_eq!(copy(&run, &item, "/y/copy.jpg"), nothing(ZoneError::Exists));

        assert_eq!(changes(&run.phone), []);
        assert!(run.holds("Internal/y/COPY.jpg", 4, 9));
        run.end();
    }

    #[test]
    fn a_target_folder_that_is_another_by_now_gets_nothing() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, ZoneError); 4] = [
            ("renamed", |phone| phone.rename_on_phone("Internal/y", "z"), ZoneError::Changed),
            ("moved", |phone| phone.move_on_phone("Internal/y", "Internal/x"), ZoneError::Changed),
            ("a file", |phone| phone.mistake_kind("Internal/y"), ZoneError::Changed),
            ("gone", |phone| phone.remove_on_phone("Internal/y"), ZoneError::NotFound),
        ];
        for (case, meanwhile, expected) in cases {
            let phone = small();
            phone.hold_events(true);
            let (run, item) = run(phone);
            // The first is the source.
            run.phone.when(Op::GetObjectInfo, 2, meanwhile);

            assert_eq!(copy(&run, &item, "/y/copy.jpg"), nothing(expected), "{case}");

            assert_eq!(file_calls(&run.phone), [info(2), handles(ROOT), info(3)], "{case}");
            run.end();
        }
        let (run, item) = run(small());
        assert_eq!(copy(&run, &item, "/none/copy.jpg"), nothing(ZoneError::NotFound));
        assert_eq!(changes(&run.phone), []);
        run.end();
    }

    #[test]
    fn a_source_that_is_another_by_now_sends_nothing() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, ZoneError); 5] = [
            ("renamed", |phone| phone.rename_on_phone("Internal/x/a.jpg", "b.jpg"), ZoneError::Changed),
            ("moved", |phone| phone.move_on_phone("Internal/x/a.jpg", "Internal/y"), ZoneError::Changed),
            ("rewritten", |phone| phone.rewrite_on_phone("Internal/x/a.jpg", 5), ZoneError::Changed),
            ("a folder", |phone| phone.mistake_kind("Internal/x/a.jpg"), ZoneError::Changed),
            ("gone", |phone| phone.remove_on_phone("Internal/x/a.jpg"), ZoneError::NotFound),
        ];
        for (case, meanwhile, expected) in cases {
            let (run, item) = run(small());
            run.phone.without_events();
            meanwhile(&run.phone);

            assert_eq!(copy(&run, &item, "/y/copy.jpg"), nothing(expected), "{case}");

            assert_eq!(changes(&run.phone), [], "{case}");
            run.end();
        }
    }

    #[test]
    fn a_source_whose_size_the_phone_cannot_say_sends_nothing() {
        let phone = phone(&[Node::Folder("x"), Node::File("x/a.jpg", 1 << 32)]).without(Ability::PropertyValues);
        let (run, item) = run(phone);

        // No copy of it could be checked.
        assert_eq!(copy(&run, &item, "/x/copy.jpg"), nothing(ZoneError::Unsupported));

        assert_eq!(changes(&run.phone), []);
        run.end();
    }

    #[test]
    fn a_broken_list_of_the_folder_sends_nothing() {
        // The first list of handles is the root's; of an empty folder no names are asked.
        for (operation, nth) in [(Op::GetObjectHandles, 2), (Op::GetPropertyList, 1)] {
            for fault in [Fault::TrailingBytes { operation }, Fault::Malformed { operation }] {
                let phone = small();
                phone.add_on_phone("Internal", Node::File("y/old.jpg", 9));
                let (run, item) = run(phone);
                run.phone.fail_at(nth, fault.clone());

                assert_eq!(copy(&run, &item, "/y/copy.jpg"), nothing(ZoneError::Silent), "{fault:?}");

                assert_eq!(changes(&run.phone), [], "{fault:?}");
                run.end();
            }
        }
    }

    #[test]
    fn no_room_sends_nothing() {
        // What is announced has no bytes, so the phone would say nothing of it.
        let nodes = [Node::Folder("x"), Node::File("x/a.jpg", 101)];
        let (run, item) = run(FakePhone::new("One").with_storage("Internal", 100, 1000, &nodes));

        assert_eq!(copy(&run, &item, "/x/copy.jpg"), nothing(ZoneError::NoSpace));

        assert_eq!(changes(&run.phone), []);
        run.end();
    }

    #[test]
    fn a_read_only_storage_sends_nothing() {
        let (run, item) = run(small().with_read_only("Internal"));

        assert_eq!(copy(&run, &item, "/y/copy.jpg"), nothing(ZoneError::PermissionDenied));

        assert_eq!(changes(&run.phone), []);
        run.end();
    }

    #[test]
    fn no_bytes_follow_an_answer_that_names_another_place() {
        let elsewhere = |storage, parent, handle| Fault::PutsElsewhere { storage, parent, handle };
        let answers = [
            elsewhere(Some(0x0002_0001), None, None),
            elsewhere(None, Some(1), None),
            elsewhere(None, Some(0), None),
            elsewhere(None, None, Some(0)),
            elsewhere(None, None, Some(u32::MAX)),
            // The source, its folder and the target's.
            elsewhere(None, None, Some(2)),
            elsewhere(None, None, Some(1)),
            elsewhere(None, None, Some(3)),
        ];
        for answer in answers {
            let (run, item) = run(small());
            run.phone.fail(answer.clone());

            assert_eq!(copy(&run, &item, "/y/copy.jpg"), unknown(failed("put-elsewhere")), "{answer:?}");

            // Neither the bytes nor an edit.
            assert_eq!(changes(&run.phone), [(Op::SendObjectInfo, Some(INTERNAL))], "{answer:?}");
            run.still_answers();
            assert_source_kept(&run, 5);
            run.end();
        }
    }

    #[test]
    fn a_new_entry_that_is_not_the_empty_one_we_made_is_never_opened() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile); 4] = [
            ("an app's file", |phone| phone.rewrite_on_phone("Internal/y/copy.jpg", 7)),
            ("renamed", |phone| phone.rename_on_phone("Internal/y/copy.jpg", "b.jpg")),
            ("moved", |phone| phone.move_on_phone("Internal/y/copy.jpg", "Internal/x")),
            ("gone", |phone| phone.remove_on_phone("Internal/y/copy.jpg")),
        ];
        for (case, meanwhile) in cases {
            let (run, item) = run(small());
            run.phone.without_events();
            // Asked in this order: the source, the folder, the source, the new one.
            run.phone.when(Op::GetObjectInfo, 4, meanwhile);

            let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

            assert_eq!(failure.error, failed("not-as-sent"), "{case}");
            let left = if case == "gone" { Leftover::Nothing } else { Leftover::Unknown };
            assert_eq!(failure.left, left, "{case}");
            assert_eq!(changes(&run.phone), [(Op::SendObjectInfo, Some(INTERNAL)), (Op::SendObject, None)], "{case}");
            if case == "an app's file" {
                assert!(run.holds("Internal/y/copy.jpg", 4, 7));
            }
            run.end();
        }
    }

    #[test]
    fn a_source_that_took_another_case_of_the_name_is_never_handed_back() {
        let (run, item) = run(small().ignoring_case());
        // An app gives the source another case of the new name, right before that is announced.
        run.phone.when(Op::SendObjectInfo, 1, |phone| {
            phone.without_events();
            phone.move_on_phone("Internal/x/a.jpg", "Internal/y");
            phone.rename_on_phone("Internal/y/a.jpg", "COPY.jpg");
        });
        // The file is the source's still, as no send emptied it.
        run.phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 });

        assert_eq!(copy(&run, &item, "/y/copy.jpg"), unknown(failed("mtp-2002")));

        assert_eq!(changes(&run.phone), [(Op::SendObjectInfo, Some(INTERNAL)), (Op::SendObject, None)]);
        assert!(run.holds("Internal/y/COPY.jpg", 2, 5));
        run.end();
    }

    #[test]
    fn a_source_that_went_before_the_first_block_is_never_followed_by_an_edit() {
        let (run, item) = run(small().ignoring_case());
        run.phone.when(Op::SendObjectInfo, 1, |phone| {
            phone.without_events();
            phone.move_on_phone("Internal/x/a.jpg", "Internal/y");
            phone.rename_on_phone("Internal/y/a.jpg", "COPY.jpg");
        });

        let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

        // What the phone put in its place in silence is gone; nothing more is done to it.
        assert_eq!(failure.error, ZoneError::Changed);
        assert!(!changes(&run.phone).iter().any(|(operation, _)| EDITS.contains(operation)));
        // Empty as the one we made, and found beside the other name before it could be deleted.
        assert_eq!(remove_item(&*run.files, &item_of(failure.left)), Err(failed("not-ours-alone")));
        run.end();
    }

    #[test]
    fn an_announcement_without_its_send_is_handed_back() {
        let (run, item) = run(small());
        run.phone.fail(Fault::Refuse { operation: Op::SendObject, code: 0x2002 });

        let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

        assert_eq!(failure.error, failed("mtp-2002"));
        assert_eq!(remove_item(&*run.files, &item_of(failure.left)), Ok(()));
        assert_source_kept(&run, 5);
        run.end();
    }

    #[test]
    fn a_source_that_shrank_leaves_nothing() {
        // In the middle of the second block; before it, where a phone gives zeros and calls it done; to nothing.
        for length in [u64::from(BLOCK) + 9, 9, 0] {
            for nth in [2, 3] {
                let (run, item) = run(with_a_file_of(LONG));
                run.phone.without_events();
                run.phone.when(Op::GetPartialObject64, nth, move |phone| {
                    phone.rewrite_on_phone("Internal/x/a.jpg", length);
                });

                let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

                assert_eq!(failure.error, ZoneError::Changed, "{length}, {nth}");
                assert_eq!(count(&run.phone, Op::EndEditObject), 1, "{length}, {nth}");
                assert_eq!(remove_item(&*run.files, &item_of(failure.left)), Ok(()), "{length}, {nth}");
                assert_eq!(paths(&run.phone), ["x", "x/a.jpg", "y"], "{length}, {nth}");
                run.end();
            }
        }
    }

    #[test]
    fn a_source_rewritten_meanwhile_leaves_no_copy_of_two_halves() {
        let (run, item) = run(with_a_file_of(LONG));
        run.phone.without_events();
        run.phone.when(Op::GetPartialObject64, 2, |phone| {
            phone.rewrite_on_phone("Internal/x/a.jpg", LONG.into());
        });

        let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

        assert_eq!(failure.error, ZoneError::Changed);
        assert_eq!(item_of(failure.left).size.get(), u64::from(LONG));
        run.end();
    }

    #[test]
    fn a_stop_ends_the_edit_before_it_looks() {
        let (run, item) = run(with_a_file_of(LONG));
        let token = CancelToken::new();

        let failure = copy_by(&run, &item, "/y/copy.jpg", &token, &mut |_| token.cancel()).unwrap_err();

        assert_eq!(failure.error, ZoneError::Cancelled);
        let after = file_calls(&run.phone).into_iter().skip_while(|call| *call != begin(4));
        let expected = [begin(4), part(2, 0, BLOCK), send_part(4, 0, BLOCK), end(4), info(4), part(4, 0, FIRST)];
        assert_eq!(after.collect::<Vec<_>>(), expected);
        let ours = item_of(failure.left);
        assert_eq!((ours.path.to_str(), ours.size.get()), (Some("/y/copy.jpg"), u64::from(BLOCK)));
        assert_eq!(remove_item(&*run.files, &ours), Ok(()));
        assert_eq!(paths(&run.phone), ["x", "x/a.jpg", "y"]);
        assert_source_kept(&run, LONG);
        run.end();
    }

    #[test]
    fn a_cancel_before_the_first_byte_hands_the_empty_entry_back() {
        // As the bytes of the new object are asked for, as it is opened, and as the first block is read.
        for (operation, is_opened) in
            [(Op::SendObject, false), (Op::BeginEditObject, true), (Op::GetPartialObject64, true)]
        {
            let (run, item) = run(small());
            let token = CancelToken::new();
            let theirs = token.clone();
            run.phone.when(operation, 1, move |_| theirs.cancel());

            let failure = copy_by(&run, &item, "/y/copy.jpg", &token, &mut |_| {}).unwrap_err();

            assert_eq!(failure.error, ZoneError::Cancelled, "{operation:?}");
            assert_eq!(count(&run.phone, Op::EndEditObject), usize::from(is_opened), "{operation:?}");
            assert_eq!(count(&run.phone, Op::SendPartialObject), 0, "{operation:?}");
            match failure.left {
                Leftover::Item(ours) => assert_eq!(remove_item(&*run.files, &ours), Ok(()), "{operation:?}"),
                left => assert_eq!(left, Leftover::Nothing, "{operation:?}"),
            }
            assert_eq!(paths(&run.phone), ["x", "x/a.jpg", "y"], "{operation:?}");
            run.end();
        }
    }

    #[test]
    fn a_cancelled_copy_sends_nothing() {
        let (run, item) = run(small());
        let token = CancelToken::new();
        token.cancel();

        assert_eq!(copy_by(&run, &item, "/y/copy.jpg", &token, &mut |_| {}), nothing(ZoneError::Cancelled));

        assert_eq!(run.phone.calls(), []);
        run.end();
    }

    #[test]
    fn a_phone_that_does_not_come_back_leaves_unknown_and_sends_no_more() {
        let (run, item) = run(small());
        let token = CancelToken::new();
        run.phone.fail(Fault::NoCancel);
        run.phone.slow_at(Op::GetPartialObject64, 2);
        let theirs = token.clone();
        run.phone.when(Op::GetPartialObject64, 1, move |_| theirs.cancel());

        assert_eq!(copy_by(&run, &item, "/y/copy.jpg", &token, &mut |_| {}), unknown(ZoneError::Cancelled));

        // The handle is another connection's by now, so the edit is not ended by it.
        let after = file_calls(&run.phone).into_iter().skip_while(|call| call.0 != Op::GetPartialObject64).skip(1);
        let opening = [Op::GetDeviceInfo, Op::OpenSession, Op::CloseSession];
        let about_files: Vec<_> = after.filter(|call| !opening.contains(&call.0)).collect();
        assert_eq!(about_files, []);
        assert_source_kept(&run, 5);
        run.end();
    }

    #[test]
    fn a_replug_between_two_blocks_is_changed() {
        for keeps in [false, true] {
            let (mut run, item) = run(with_a_file_of(LONG));
            let (files, token) = (Arc::clone(&run.files), CancelToken::new());
            let (phone, watched) = (&run.phone, &mut run.watched);
            let mut replug = |_| {
                if keeps {
                    phone.keeping_handles();
                }
                watched.bus.unplug(phone);
                watched.until_empty();
                watched.bus.plug(phone);
                watched.until_named(&[ONE]);
                phone.forget_calls();
            };

            let failure = files.copy_within(&item, "/y/copy.jpg".as_ref(), &token, &mut replug);

            assert_eq!(failure, unknown(ZoneError::Changed), "{keeps}");
            assert_eq!(file_calls(&run.phone), [], "another file may have the number");
            drop(files);
            run.end();
        }
    }

    #[test]
    fn an_item_of_an_earlier_connection_sends_nothing() {
        let (mut run, item) = run(small());
        run.phone.keeping_handles();
        run.watched.bus.unplug(&run.phone);
        run.watched.until_empty();
        run.watched.bus.plug(&run.phone);
        run.watched.until_named(&[ONE]);
        run.phone.forget_calls();

        assert_eq!(copy(&run, &item, "/y/copy.jpg"), nothing(ZoneError::Changed));

        assert_eq!(file_calls(&run.phone), []);
        run.end();
    }

    #[test]
    fn an_edit_that_is_refused_by_a_code_that_says_so_is_not_ended() {
        for (code, ends) in [(0x200E, 0), (0x200F, 0), (0x2002, 1)] {
            let (run, item) = run(small());
            run.phone.fail(Fault::Refuse { operation: Op::BeginEditObject, code });

            let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

            assert_eq!((count(&run.phone, Op::EndEditObject), count(&run.phone, Op::SendPartialObject)), (ends, 0));
            assert_eq!(count(&run.phone, Op::BeginEditObject), 1, "{code:#06x}");
            assert_eq!(remove_item(&*run.files, &item_of(failure.left)), Ok(()), "{code:#06x}");
            run.end();
        }
    }

    #[test]
    fn an_end_that_is_refused_is_not_asked_for_again() {
        let (run, item) = run(small());
        run.phone.fail(Fault::Refuse { operation: Op::EndEditObject, code: 0x2002 });

        let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

        // The phone says the size from before the edit, and gives bytes all the same.
        assert_eq!(failure, WriteFailure { error: failed("mtp-2002"), left: Leftover::Unknown });
        assert_eq!(count(&run.phone, Op::EndEditObject), 1);
        run.end();
    }

    #[test]
    fn a_stop_whose_end_is_lost_leaves_unknown_and_asks_no_more() {
        let operation = Op::EndEditObject;
        for fault in [
            Fault::Silent { operation },
            Fault::UnplugAfter { operation, bytes: 0 },
            Fault::Malformed { operation },
            // The session goes on, and the phone says the size from before the edit beside bytes it has.
            Fault::Refuse { operation, code: 0x2009 },
        ] {
            let (run, item) = run(with_a_file_of(LONG));
            let token = CancelToken::new();
            run.phone.fail(fault.clone());

            let failure = copy_by(&run, &item, "/y/copy.jpg", &token, &mut |_| token.cancel()).unwrap_err();

            assert_eq!(failure, WriteFailure { error: ZoneError::Cancelled, left: Leftover::Unknown }, "{fault:?}");
            assert_eq!(count(&run.phone, operation), 1, "{fault:?}");
            assert_source_kept(&run, LONG);
            run.end();
        }
    }

    #[test]
    fn a_block_the_phone_took_a_part_of_is_never_sent_again() {
        let (run, item) = run(with_a_file_of(LONG));
        run.phone.fail_at(2, Fault::Ends { operation: Op::SendPartialObject, bytes: 700 });

        let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

        assert_eq!(failure.error, failed("mtp-2007"));
        assert_eq!(count(&run.phone, Op::SendPartialObject), 2);
        let ours = item_of(failure.left);
        assert_eq!(ours.size.get(), u64::from(BLOCK) + 700, "handed over, so it may be there");
        assert_eq!(remove_item(&*run.files, &ours), Ok(()));
        run.end();
    }

    #[test]
    fn an_apps_file_under_our_handle_gets_no_block_and_is_never_handed_back() {
        // A phone that tells no change is asked right before each block.
        for size in [7, u64::from(BLOCK) + 7, u64::from(LONG)] {
            let (run, item) = run(with_a_file_of(LONG).without_change_events());
            run.phone.when(Op::GetPartialObject64, 2, move |phone| {
                phone.rewrite_on_phone("Internal/y/copy.jpg", size);
            });

            assert_eq!(copy(&run, &item, "/y/copy.jpg"), unknown(failed("not-as-sent")), "{size}");

            assert_eq!(count(&run.phone, Op::SendPartialObject), 1, "{size}");
            assert!(run.holds("Internal/y/copy.jpg", 4, size), "{size}");
            assert!(!changes(&run.phone).iter().any(|(operation, _)| *operation == Op::DeleteObject), "{size}");
            run.end();
        }
    }

    #[test]
    fn a_copy_that_is_not_as_sent_is_handed_back_only_when_it_is_ours() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, bool); 4] = [
            ("cut", |phone| drop(phone.clone().with_content("Internal/y/copy.jpg", &[first_byte()])), true),
            ("rewritten", |phone| phone.rewrite_on_phone("Internal/y/copy.jpg", 4), false),
            ("renamed", |phone| phone.rename_on_phone("Internal/y/copy.jpg", "b.jpg"), false),
            ("gone", |phone| phone.remove_on_phone("Internal/y/copy.jpg"), false),
        ];
        for (case, meanwhile, is_ours) in cases {
            let (run, item) = run(small());
            run.phone.without_events();
            // The fifth asks for the copy after the edit.
            run.phone.when(Op::GetObjectInfo, 5, meanwhile);

            let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

            assert_eq!(failure.error, failed("not-as-sent"), "{case}");
            assert_eq!(failure.left != Leftover::Unknown, is_ours, "{case}");
            assert_source_kept(&run, 5);
            run.end();
        }
    }

    /// The first byte of the source.
    fn first_byte() -> u8 {
        phone_byte("One", 2, 0)
    }

    #[test]
    fn a_source_that_changed_by_the_end_hands_the_copy_back_only_when_it_is_ours() {
        for is_ours in [true, false] {
            let (run, item) = run(small());
            run.phone.without_events();
            // The sixth asks for the source once more.
            run.phone.when(Op::GetObjectInfo, 6, move |phone| {
                phone.rewrite_on_phone("Internal/x/a.jpg", 5);
                if !is_ours {
                    phone.rewrite_on_phone("Internal/y/copy.jpg", 5);
                }
            });

            let failure = copy(&run, &item, "/y/copy.jpg").unwrap_err();

            assert_eq!(failure.error, ZoneError::Changed, "{is_ours}");
            assert_eq!(matches!(failure.left, Leftover::Item(_)), is_ours);
            run.end();
        }
    }

    /// Every request of a copy, each with every way to go wrong: the source and an old file beside the copy keep their
    /// bytes, no part is called whole, and what is handed back can go.
    #[test]
    fn nothing_is_lost_whatever_fails_at_whatever_request() {
        let bytes: Vec<u8> = (0..u64::from(BLOCK) + 5).map(|offset| phone_byte("One", 2, offset)).collect();
        let phone = || {
            let phone = small().with_content("Internal/x/a.jpg", &bytes);
            phone.add_on_phone("Internal", Node::File("y/old.jpg", 9));
            phone
        };
        let (requests, [source, old]) = {
            let (run, item) = run(phone());
            let kept = ["Internal/x/a.jpg", "Internal/y/old.jpg"].map(|path| run.phone.content(path));
            copy(&run, &item, "/y/copy.jpg").unwrap();
            let calls: Vec<Op> = file_calls(&run.phone).into_iter().map(|call| call.0).collect();
            run.end();
            (calls, kept)
        };
        assert_eq!((requests.len(), source.as_ref().map(Vec::len)), (17, Some(4 * 1024 * 1024 + 5)));
        for (place, operation) in requests.iter().copied().enumerate() {
            let nth = requests[..=place].iter().filter(|request| **request == operation).count();
            for fault in [
                Fault::UnplugAfter { operation, bytes: 0 },
                Fault::UnplugAfter { operation, bytes: 600_000 },
                Fault::Silent { operation },
                Fault::Malformed { operation },
                Fault::Refuse { operation, code: 0x2002 },
                Fault::Refuse { operation, code: 0x2009 },
            ] {
                let case = format!("{fault:?}, number {nth}");
                let (run, item) = run(phone());
                run.phone.fail_at(nth, fault.clone());

                let copied = copy(&run, &item, "/y/copy.jpg");

                // Compared whole: byte by byte is slow in a debug build.
                let holds = |path: &str, bytes: &Option<Vec<u8>>| run.phone.content(path) == *bytes;
                assert!(holds("Internal/x/a.jpg", &source) && holds("Internal/y/old.jpg", &old), "{case}");
                assert!(count(&run.phone, Op::EndEditObject) <= 1, "{case}");
                match copied {
                    Ok(_) => assert!(holds("Internal/y/copy.jpg", &source), "{case}"),
                    Err(WriteFailure { error, left }) => {
                        // `Silent` says that nothing was changed, so not once the announcement went out.
                        let is_announced = !changes(&run.phone).is_empty();
                        assert!(!is_announced || error != ZoneError::Silent, "{case}: an act went out");
                        // Where the phone is asked nothing more, nobody knows what is left.
                        if is_announced && matches!(fault, Fault::UnplugAfter { .. } | Fault::Silent { .. }) {
                            assert_eq!(left, Leftover::Unknown, "{case}");
                        }
                        if let Leftover::Item(ours) = left {
                            assert_eq!(remove_item(&*run.files, &ours), Ok(()), "{case}");
                        }
                    }
                }
                run.end();
            }
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_phone_may_give_less_of_the_source_than_it_is_asked_for() {
        let (run, item) = run(with_a_file_of(LONG).giving_at_most(3_000_000));

        copy(&run, &item, "/y/copy.jpg").unwrap();

        assert!(run.holds("Internal/y/copy.jpg", 2, LONG.into()) && run.holds("Internal/x/a.jpg", 2, LONG.into()));
        // Each block is sent once it is whole.
        assert_eq!((count(&run.phone, Op::GetPartialObject64), count(&run.phone, Op::SendPartialObject)), (5, 3));
        run.end();
    }

    #[test]
    fn the_order_of_a_copy_within() {
        let phone = with_a_file_of(LONG);
        phone.add_on_phone("Internal", Node::File("y/old.jpg", 9));
        let (run, item) = run(phone);
        let written = Cell::new(Vec::new());

        let copy = copy_by(&run, &item, "/y/copy.jpg", &CancelToken::new(), &mut |count| {
            let mut all = written.take();
            all.push(count);
            written.set(all);
        });

        let copy = copy.unwrap();
        let order = [
            info(2),
            handles(ROOT),
            info(3),
            handles(3),
            names(3),
            announce(3),
            SEND,
            info(2),
            info(5),
            begin(5),
            part(2, 0, BLOCK),
            send_part(5, 0, BLOCK),
            part(2, BLOCK, BLOCK),
            send_part(5, BLOCK, BLOCK),
            part(2, 2 * BLOCK, 5),
            send_part(5, 2 * BLOCK, 5),
            end(5),
            info(5),
            info(2),
        ];
        assert_eq!(file_calls(&run.phone), order);
        assert_eq!(written.take(), [BLOCK.into(), BLOCK.into(), 5]);
        assert!(run.holds("Internal/y/copy.jpg", 2, LONG.into()) && run.holds("Internal/x/a.jpg", 2, LONG.into()));
        let facts = (copy.path.to_str(), copy.size, copy.kind, copy.own_name);
        assert_eq!(facts, (Some("/y/copy.jpg"), item.size, EntryKind::File, true));
        assert_eq!(look(&*run.files, "/y/copy.jpg"), copy);
        run.end();
    }

    #[test]
    fn the_storage_is_asked_for_its_room_right_before_the_folder() {
        let (run, item) = run(small());

        copy(&run, &item, "/y/copy.jpg").unwrap();

        let calls: Vec<_> = run.phone.calls().into_iter().map(|call| (call.operation, call.parameters)).collect();
        assert_eq!(calls[..4], [info(2), handles(ROOT), (Op::GetStorageInfo, vec![INTERNAL]), info(3)]);
        run.end();
    }

    #[test]
    fn the_number_answered_to_a_partial_send_is_not_compared() {
        // The phone leaves out the bytes that came with the header: of a few it says 0.
        for length in [1, 5, 500, 501, 512 * 1024 - 12, BLOCK - 1, BLOCK, BLOCK + 1] {
            let (run, item) = run(with_a_file_of(length));

            assert_eq!(copy(&run, &item, "/y/copy.jpg").map(|copy| copy.size), Ok(item.size), "{length}");

            assert!(run.holds("Internal/y/copy.jpg", 2, length.into()), "{length}");
            run.end();
        }
    }

    #[test]
    fn past_4_gib_the_offsets_are_64_bits() {
        let nodes = [Node::Folder("x"), Node::File("x/a.jpg", 1), Node::Folder("y")];
        let phone = FakePhone::new("One").with_storage("Internal", 1 << 34, 1 << 35, &nodes);
        let size = (1 << 32) + 5;
        let (run, item) = run(phone.with_zeros("Internal/x/a.jpg", size));
        assert_eq!(item.size.get(), size);

        assert_eq!(copy(&run, &item, "/y/copy.jpg").map(|copy| copy.size), Ok(item.size));

        let calls = file_calls(&run.phone);
        let last = calls.iter().rposition(|call| call.0 == Op::SendPartialObject).unwrap();
        let parts = [(Op::GetPartialObject64, vec![2, 0, 1, 5]), (Op::SendPartialObject, vec![4, 0, 1, 5])];
        assert_eq!(calls[last - 1..=last], parts);
        run.end();
    }

    #[test]
    fn an_empty_file_is_copied_without_an_edit() {
        let (run, item) = run(with_a_file_of(0));

        let copy = copy(&run, &item, "/y/copy.jpg").unwrap();

        assert_eq!((copy.size.get(), run.phone.content("Internal/y/copy.jpg")), (0, Some(Vec::new())));
        assert_eq!(changes(&run.phone), [(Op::SendObjectInfo, Some(INTERNAL)), (Op::SendObject, None)]);
        run.end();
    }

    #[test]
    fn a_file_of_the_other_storage_is_copied_into_this_one() {
        // Its path is one this storage has too.
        let nodes = [Node::Folder("x"), Node::File("x/a.jpg", 7)];
        let mut run = Run::on(small().with_storage("Card", 100, 200, &nodes));
        run.watched.until(|zones| zones.len() == 2);
        let card = run.watched.files("One — Card");
        let item = look(&*card, "/x/a.jpg");

        let copied = copy(&run, &item, "/y/copy.jpg").unwrap();

        assert_eq!(copied.size.get(), 7);
        assert!(run.holds("Internal/y/copy.jpg", 5, 7) && run.holds("Card/x/a.jpg", 5, 7));
        // It is of this storage, and can go from here.
        assert_eq!(remove_item(&*run.files, &copied), Ok(()));
        // And back, where the room is another.
        let item = look(&*run.files, "/x/a.jpg");
        let there = card.copy_within(&item, "/x/b.jpg".as_ref(), &CancelToken::new(), &mut |_| {});
        assert_eq!(there.map(|copy| copy.size), Ok(item.size));
        assert!(run.holds("Card/x/b.jpg", 2, 5));
        drop(card);
        run.end();
    }

    #[test]
    fn a_cancel_after_the_last_byte_leaves_the_whole_file() {
        let (run, item) = run(small());
        let token = CancelToken::new();

        let copied = copy_by(&run, &item, "/y/copy.jpg", &token, &mut |_| token.cancel());

        assert_eq!(copied.map(|copy| copy.size), Ok(item.size));
        assert!(run.holds("Internal/y/copy.jpg", 2, 5));
        run.end();
    }

    #[test]
    fn the_date_is_lost_and_says_nothing_of_the_dates_the_storage_keeps() {
        for phone in [small(), small().dropping_dates()] {
            let (run, item) = run(phone);

            let copied = copy(&run, &item, "/y/copy.jpg").unwrap();

            assert!(copied.modified.is_some() && copied.modified != item.modified);
            assert_eq!(run.files.facts().unwrap().keeps_dates, None);
            run.end();
        }
    }

    #[test]
    fn a_whole_copy_can_be_removed_and_made_again() {
        let (run, item) = run(small());
        for _ in 0..2 {
            let copied = copy(&run, &item, "/y/copy.jpg").unwrap();
            assert_eq!(remove_item(&*run.files, &copied), Ok(()));
        }
        assert_eq!(paths(&run.phone), ["x", "x/a.jpg", "y"]);
        assert!(run.write("/y/copy.jpg", b"abc").is_ok(), "the name is free");
        run.end();
    }
}
