//! New files and folders on a phone, and what a stopped send leaves there.

mod left;

use std::io::{self, Read};
use std::sync::Arc;

use commander_core::{
    ByteSize, CancelToken, EntryKind, Leftover, NewFile, Timestamp, WriteFailure, ZoneError, ZoneFiles, ZoneItem,
};
use commander_testing::{Ability, FakePhone, Fault, Node, PhoneOperation as Op, phone_byte, remove_item};

use super::{INTERNAL, ROOT, failed, file_calls, handles, info, look, names, phone};
use crate::support::{ONE, Watched, plugged, rules};

/// The moment a phone that keeps no date gives a file.
const PHONES_OWN: u64 = 1_780_272_000;
/// 2025-01-01 00:00:00 UTC.
const SENT: u64 = 1_735_689_600;
/// More than two transfers.
const LONG: usize = 1_300_000;

/// `x` (1) with `a.jpg` (2, 5 bytes), the empty `y` (3); what is sent gets handles from 4 on.
pub(super) fn small() -> FakePhone {
    phone(&[Node::Folder("x"), Node::File("x/a.jpg", 5), Node::Folder("y")])
}

/// The bytes of a file that is no phone's.
pub(super) fn data(length: usize) -> Vec<u8> {
    (0..length as u64).map(|offset| phone_byte("Mac", 1, offset)).collect()
}

fn new_file(size: u64) -> NewFile {
    NewFile { size: ByteSize::new(size), modified: None }
}

/// A run that looked at `x` alone, so it knows the names of the root; the calls forgotten.
pub(super) struct Run {
    pub(super) phone: FakePhone,
    pub(super) watched: Watched,
    pub(super) files: Arc<dyn ZoneFiles>,
}

impl Run {
    pub(super) fn on(phone: FakePhone) -> Self {
        let watched = plugged(&phone);
        Self::of(phone, watched)
    }

    fn of(phone: FakePhone, watched: Watched) -> Self {
        let files = watched.files(ONE);
        look(&*files, "/x");
        phone.forget_calls();
        Self { phone, watched, files }
    }

    fn send_by(
        &self,
        path: &str,
        new: &NewFile,
        bytes: &mut dyn Read,
        cancel: &CancelToken,
    ) -> Result<ZoneItem, WriteFailure> {
        self.files.write_new(path.as_ref(), new, bytes, cancel, &mut |_| {})
    }

    fn send(&self, path: &str, bytes: &[u8], cancel: &CancelToken) -> Result<ZoneItem, WriteFailure> {
        self.send_by(path, &new_file(bytes.len() as u64), &mut &*bytes, cancel)
    }

    pub(super) fn write(&self, path: &str, bytes: &[u8]) -> Result<ZoneItem, WriteFailure> {
        self.send(path, bytes, &CancelToken::new())
    }

    fn write_dated(&self, path: &str, secs: u64) -> ZoneItem {
        let new = NewFile { modified: Some(Timestamp::from_secs(secs)), ..new_file(3) };
        self.send_by(path, &new, &mut &b"abc"[..], &CancelToken::new()).unwrap()
    }

    /// Why nothing was made at `path`, a folder or a file: of the file nothing is left either.
    #[track_caller]
    fn refused(&self, is_folder: bool, path: &str) -> ZoneError {
        if is_folder {
            return self.files.make_folder(path.as_ref()).unwrap_err();
        }
        let WriteFailure { error, left } = self.write(path, &data(9)).unwrap_err();
        assert_eq!(left, Leftover::Nothing, "{path}");
        error
    }

    /// The acts since the calls were forgotten.
    fn acts(&self) -> Vec<Op> {
        let changes = [Op::SendObjectInfo, Op::SendObject, Op::DeleteObject, Op::SetPropertyValue, Op::MoveObject];
        let calls = self.phone.calls().into_iter().map(|call| call.operation);
        calls.filter(|operation| changes.contains(operation)).collect()
    }

    #[track_caller]
    pub(super) fn still_answers(&self) {
        assert_eq!(look(&*self.files, "/x").kind, EntryKind::Folder);
    }

    /// Whether `path` holds the bytes the phone made for `handle`.
    pub(super) fn holds(&self, path: &str, handle: u32, length: u64) -> bool {
        self.phone.holds(path, length, |offset| phone_byte("One", handle, offset))
    }

    #[track_caller]
    pub(super) fn end(self) {
        let Self { phone, watched, files } = self;
        drop(files);
        watched.end(&[&phone]);
    }
}

pub(super) fn announce(folder: u32) -> (Op, Vec<u32>) {
    (Op::SendObjectInfo, vec![INTERNAL, folder])
}

pub(super) const SEND: (Op, Vec<u32>) = (Op::SendObject, Vec::new());

/// The item of a leftover.
#[track_caller]
pub(super) fn item_of(left: Leftover) -> ZoneItem {
    let Leftover::Item(item) = left else { unreachable!("{left:?}") };
    *item
}

pub(super) fn paths(phone: &FakePhone) -> Vec<String> {
    phone.objects("Internal").into_iter().map(|object| object.path).collect()
}

/// Gives its bytes, then the error.
struct Failing<'a>(&'a [u8], Option<ZoneError>);

impl Read for Failing<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.0.is_empty() {
            return self.1.clone().map_or(Ok(0), |error| Err(error.into_io()));
        }
        self.0.read(into)
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_taken_name_sends_nothing() {
        for is_folder in [false, true] {
            for name in ["a.jpg", "A.JPG"] {
                let run = Run::on(small().ignoring_case());

                assert_eq!(run.refused(is_folder, &format!("/x/{name}")), ZoneError::Exists, "{name}");

                assert_eq!(run.acts(), [], "{name}");
                assert!(run.holds("Internal/x/a.jpg", 2, 5), "{name}");
                // And in the root, where the names come one by one.
                assert_eq!(run.refused(is_folder, "/X"), ZoneError::Exists);
                assert_eq!(run.acts(), []);
                run.end();
            }
        }
    }

    #[test]
    fn a_name_taken_in_another_form_of_its_accents_sends_nothing() {
        for is_folder in [false, true] {
            let phone = small().ignoring_case();
            phone.add_on_phone("Internal", Node::File("x/\u{e9}.jpg", 4));
            let composed = |name: &str| name.replace("e\u{301}", "\u{e9}");
            let bus = commander_testing::FakeUsbBus::new();
            let mut watched = Watched::with_rules(&bus, commander_mtp::HostRules { composed, ..rules() });
            watched.bus.plug(&phone);
            watched.until(|zones| zones.iter().any(|zone| zone.space.is_some()));
            let run = Run::of(phone, watched);

            assert_eq!(run.refused(is_folder, "/x/e\u{301}.jpg"), ZoneError::Exists);

            assert_eq!(run.acts(), []);
            assert!(run.holds("Internal/x/\u{e9}.jpg", 4, 4));
            run.end();
        }
    }

    #[test]
    fn a_name_taken_on_the_phone_since_the_panel_listed_it_sends_nothing() {
        for is_folder in [false, true] {
            let phone = small().ignoring_case();
            phone.hold_events(true);
            let run = Run::on(phone);
            run.watched.source(ONE).list("/x".as_ref(), &CancelToken::new(), &mut Vec::new()).unwrap();
            // Its handle stays, and its event never comes.
            run.phone.rename_on_phone("Internal/x/a.jpg", "NEW.bin");
            run.phone.forget_calls();

            assert_eq!(run.refused(is_folder, "/x/new.bin"), ZoneError::Exists);

            assert_eq!(run.acts(), []);
            assert!(run.holds("Internal/x/NEW.bin", 2, 5));
            run.end();
        }
    }

    #[test]
    fn of_a_phone_that_tells_no_change_the_names_are_read_right_before_each_send() {
        for is_folder in [false, true] {
            let run = Run::on(small().ignoring_case().without_change_events());
            assert!(run.write("/x/first.bin", b"abc").is_ok());
            run.phone.rename_on_phone("Internal/x/a.jpg", "NEW.bin");
            run.phone.forget_calls();

            assert_eq!(run.refused(is_folder, "/x/new.bin"), ZoneError::Exists);

            assert_eq!(run.acts(), []);
            assert!(run.holds("Internal/x/NEW.bin", 2, 5));
            run.end();
        }
    }

    #[test]
    fn a_twin_of_the_name_sends_nothing() {
        for is_folder in [false, true] {
            let run = Run::on(small().with_twin("Internal/x/a.jpg"));
            remove_item(&*run.files, &look(&*run.files, "/x/a.jpg")).unwrap();
            run.phone.forget_calls();

            // The second one is listed under a number, and its own name is this one.
            assert_eq!(run.refused(is_folder, "/x/a.jpg"), ZoneError::Exists);
            assert_eq!(run.refused(is_folder, "/x/a (2).jpg"), ZoneError::Exists);

            assert_eq!(run.acts(), []);
            run.end();
        }
    }

    #[test]
    fn no_room_sends_nothing() {
        let nodes = [Node::Folder("x")];
        for (free, size) in [(100, 101), (1 << 32, (1 << 32) + 5), (100, u64::MAX)] {
            let run = Run::on(FakePhone::new("One").with_storage("Internal", free, 1 << 34, &nodes));

            let failure = run.send_by("/x/new.bin", &new_file(size), &mut io::empty(), &CancelToken::new());

            assert_eq!(failure, Err(WriteFailure { error: ZoneError::NoSpace, left: Leftover::Nothing }), "{size}");
            assert_eq!(run.acts(), [], "{size}");
            run.end();
        }
    }

    #[test]
    fn a_size_that_could_not_be_read_back_sends_nothing() {
        let run = Run::on(small().without(Ability::PropertyValues));

        let failure = run.send_by("/x/new.bin", &new_file((1 << 32) - 1), &mut io::empty(), &CancelToken::new());

        assert_eq!(failure, Err(WriteFailure { error: ZoneError::TooLarge, left: Leftover::Nothing }));
        assert_eq!(run.phone.calls(), []);
        run.end();
    }

    #[test]
    fn a_gone_folder_sends_nothing() {
        for is_folder in [false, true] {
            let phone = small();
            phone.hold_events(true);
            let run = Run::on(phone);
            assert_eq!(run.refused(is_folder, "/none/new.bin"), ZoneError::NotFound);
            assert_eq!(run.refused(is_folder, "/x/a.jpg/new.bin"), ZoneError::NotFound);
            run.phone.remove_on_phone("Internal/x");

            assert_eq!(run.refused(is_folder, "/x/new.bin"), ZoneError::NotFound);

            assert_eq!(run.acts(), []);
            run.end();
        }
    }

    #[test]
    fn a_folder_that_is_another_by_now_gets_nothing() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, ZoneError); 4] = [
            ("renamed", |phone| phone.rename_on_phone("Internal/x", "z"), ZoneError::Changed),
            ("moved", |phone| phone.move_on_phone("Internal/x", "Internal/y"), ZoneError::Changed),
            ("a file", |phone| phone.mistake_kind("Internal/x"), ZoneError::Changed),
            ("gone", |phone| phone.remove_on_phone("Internal/x"), ZoneError::NotFound),
        ];
        for (case, meanwhile, expected) in cases {
            for is_folder in [false, true] {
                let phone = small();
                phone.hold_events(true);
                let run = Run::on(phone);
                // It was found under its name, and is asked about right before the send.
                run.phone.when(Op::GetObjectInfo, 1, meanwhile);

                assert_eq!(run.refused(is_folder, "/x/new.bin"), expected, "{case}");

                assert_eq!(file_calls(&run.phone), [handles(ROOT), info(1)], "{case}");
                run.end();
            }
        }
    }

    #[test]
    fn a_broken_list_of_the_folder_sends_nothing() {
        for is_folder in [false, true] {
            for (operation, nth) in [(Op::GetObjectHandles, 2), (Op::GetPropertyList, 1)] {
                for fault in [Fault::TrailingBytes { operation }, Fault::Malformed { operation }] {
                    let run = Run::on(small());
                    // The first list of handles is the root's.
                    run.phone.fail_at(nth, fault.clone());

                    assert_eq!(run.refused(is_folder, "/x/new.bin"), ZoneError::Silent, "{fault:?}");

                    assert_eq!(run.acts(), [], "{fault:?}");
                    run.end();
                }
            }
        }
    }

    #[test]
    fn a_read_only_storage_sends_nothing() {
        let run = Run::on(small().with_read_only("Internal"));

        assert!(run.files.facts().unwrap().read_only);
        assert_eq!(run.refused(false, "/x/new.bin"), ZoneError::PermissionDenied);
        assert_eq!(run.acts(), []);
        // A folder needs no room, so the storage is not asked: the phone itself says no.
        assert_eq!(run.refused(true, "/x/new"), ZoneError::PermissionDenied);

        assert_eq!((run.acts(), paths(&run.phone)), (vec![Op::SendObjectInfo], strings(&["x", "x/a.jpg", "y"])));
        run.end();
    }

    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_phone_that_cannot_send_or_clean_up_is_sent_nothing() {
        for ability in [Ability::Send, Ability::Delete] {
            for is_folder in [false, true] {
                let run = Run::on(small().without(ability));

                assert_eq!(run.refused(is_folder, "/x/new.bin"), ZoneError::Unsupported, "{ability:?}");

                assert_eq!(run.phone.calls(), [], "{ability:?}");
                run.end();
            }
        }
    }

    #[test]
    fn a_name_that_is_none_is_never_sent() {
        let run = Run::on(small());
        let long = format!("/x/{}", "a".repeat(255));

        for path in ["/", "/x/..", "x/new", "", "/x/a\0b", &long] {
            for is_folder in [false, true] {
                assert_eq!(run.refused(is_folder, path), ZoneError::Unsupported, "{path:?}");
            }
        }

        assert_eq!(run.phone.calls(), []);
        run.end();
    }

    #[test]
    fn a_cancelled_write_sends_nothing() {
        let run = Run::on(small());
        let token = CancelToken::new();
        let cancelled = || WriteFailure { error: ZoneError::Cancelled, left: Leftover::Nothing };
        token.cancel();
        assert_eq!(run.send("/x/new.bin", b"abc", &token), Err(cancelled()));
        assert_eq!(run.phone.calls(), []);

        // As the last question before the send is asked.
        let token = CancelToken::new();
        let theirs = token.clone();
        run.phone.when(Op::GetPropertyList, 1, move |_| theirs.cancel());
        assert_eq!(run.send("/x/new.bin", b"abc", &token), Err(cancelled()));
        assert_eq!(run.acts(), []);
        run.end();
    }

    /// What the phone answers to the announcement in place of the storage, the parent and the handle.
    fn elsewhere(storage: Option<u32>, parent: Option<u32>, handle: Option<u32>) -> Fault {
        Fault::PutsElsewhere { storage, parent, handle }
    }

    #[test]
    fn no_bytes_follow_an_answer_that_names_another_place() {
        let answers = [
            elsewhere(Some(0x0002_0001), None, None),
            elsewhere(None, Some(3), None),
            elsewhere(None, Some(0), None),
            elsewhere(None, Some(u32::MAX), None),
            elsewhere(None, None, Some(0)),
            elsewhere(None, None, Some(u32::MAX)),
            // One listed in the folder, the folder itself, and an old file that this session knows elsewhere.
            elsewhere(None, None, Some(2)),
            elsewhere(None, None, Some(1)),
            elsewhere(None, None, Some(4)),
        ];
        for answer in answers {
            for is_folder in [false, true] {
                let phone = small();
                phone.add_on_phone("Internal", Node::File("y/old.bin", 9));
                let run = Run::on(phone);
                look(&*run.files, "/y/old.bin");
                run.phone.fail(answer.clone());

                let (error, left) = if is_folder {
                    (run.files.make_folder("/x/new".as_ref()).unwrap_err(), Leftover::Unknown)
                } else {
                    let WriteFailure { error, left } = run.write("/x/new", &data(9)).unwrap_err();
                    (error, left)
                };

                assert_eq!((error, left), (failed("put-elsewhere"), Leftover::Unknown), "{answer:?}");
                assert_eq!(run.acts(), [Op::SendObjectInfo], "{answer:?}");
                if !is_folder {
                    // In the place of the bytes: the phone waits for none any more.
                    let last = run.phone.calls().into_iter().skip_while(|call| call.operation != Op::SendObjectInfo);
                    assert_eq!(last.map(|call| call.operation).nth(1), Some(Op::GetStorageInfo), "{answer:?}");
                }
                run.still_answers();
                assert!(run.holds("Internal/y/old.bin", 4, 9) && run.holds("Internal/x/a.jpg", 2, 5), "{answer:?}");
                run.end();
            }
        }
    }

    #[test]
    fn an_answer_with_the_handle_of_an_old_file_nobody_listed_is_never_handed_back() {
        for is_folder in [false, true] {
            let phone = small();
            phone.add_on_phone("Internal", Node::File("y/old.bin", 9));
            let run = Run::on(phone);
            run.phone.fail(elsewhere(None, None, Some(4)));

            let (error, left) = if is_folder {
                (run.files.make_folder("/x/new".as_ref()).unwrap_err(), Leftover::Unknown)
            } else {
                let WriteFailure { error, left } = run.write("/x/new", &data(9)).unwrap_err();
                (error, left)
            };

            // Its name and its folder are not those that were sent.
            assert_eq!((error, left), (failed("not-as-sent"), Leftover::Unknown));
            assert!(!run.acts().contains(&Op::DeleteObject));
            assert!(run.holds("Internal/y/old.bin", 4, 9));
            run.end();
        }
    }

    #[test]
    fn a_number_the_folder_lists_is_no_new_handle() {
        let phone = small();
        // The phone says nothing of it, so it has no name that this session could know.
        phone.list_a_number("Internal/x", 77);
        let run = Run::on(phone);
        run.phone.fail(elsewhere(None, None, Some(77)));

        let failure = run.write("/x/new.bin", &data(9));

        assert_eq!(failure, Err(WriteFailure { error: failed("put-elsewhere"), left: Leftover::Unknown }));
        assert_eq!(run.acts(), [Op::SendObjectInfo]);
        run.end();
    }

    #[test]
    fn a_handle_of_an_earlier_announcement_is_no_new_one() {
        let run = Run::on(small());
        let ended = run.send_by("/x/one.bin", &new_file(9), &mut io::empty(), &CancelToken::new()).unwrap_err();
        assert_eq!(ended.left, Leftover::Nothing);
        run.phone.fail(elsewhere(None, None, Some(4)));

        let failure = run.write("/x/two.bin", &data(9));

        assert_eq!(failure, Err(WriteFailure { error: failed("put-elsewhere"), left: Leftover::Unknown }));
        assert_eq!(run.acts(), [Op::SendObjectInfo, Op::SendObject, Op::SendObjectInfo]);
        run.end();
    }

    #[test]
    fn an_announcement_refused_before_anything_began_leaves_nothing() {
        let operation = Op::SendObjectInfo;
        for (code, expected) in [
            (0x200C, ZoneError::NoSpace),
            (0x200D, ZoneError::PermissionDenied),
            (0x200F, ZoneError::PermissionDenied),
            (0xA809, ZoneError::TooLarge),
            (0x2019, failed("mtp-2019")),
        ] {
            for is_folder in [false, true] {
                let run = Run::on(small());
                run.phone.fail(Fault::Refuse { operation, code });

                assert_eq!(run.refused(is_folder, "/x/new.bin"), expected, "{code:#06x}");

                assert_eq!(run.acts(), [operation], "{code:#06x}");
                assert!(run.write("/x/new.bin", b"abc").is_ok(), "the session goes on");
                run.end();
            }
        }
    }

    #[test]
    fn an_announcement_refused_in_any_other_way_is_unknown() {
        let operation = Op::SendObjectInfo;
        for code in [0x2002, 0x2007, 0x2012, 0x201F] {
            let run = Run::on(small());
            run.phone.fail(Fault::Refuse { operation, code });
            let failure = run.write("/x/new.bin", b"abc");
            let error = failed(&format!("mtp-{code:04x}"));
            assert_eq!(failure, Err(WriteFailure { error, left: Leftover::Unknown }), "{code:#06x}");

            // Nothing beside the error says it of a folder, so the error does.
            run.phone.fail(Fault::Refuse { operation, code });
            assert_eq!(run.files.make_folder("/x/new".as_ref()), Err(ZoneError::Unconfirmed), "{code:#06x}");

            assert_eq!(run.acts(), [operation; 2], "{code:#06x}");
            run.end();
        }
    }

    #[test]
    fn a_folder_the_phone_could_not_make_is_never_deleted() {
        // An app makes another case of its name right before: the entry the phone leaves stands for that folder.
        let run = Run::on(small().ignoring_case());
        run.phone.when(Op::SendObjectInfo, 1, |phone| {
            phone.without_events();
            phone.add_on_phone("Internal", Node::File("x/NEW/old.bin", 9));
        });

        assert_eq!(run.files.make_folder("/x/new".as_ref()), Err(ZoneError::Unconfirmed));

        assert_eq!(run.acts(), [Op::SendObjectInfo]);
        assert!(run.holds("Internal/x/NEW/old.bin", 5, 9));
        run.end();
    }

    #[test]
    fn a_lost_answer_to_the_info_is_unknown() {
        let operation = Op::SendObjectInfo;
        for (fault, expected) in [
            (Fault::Silent { operation }, ZoneError::Unconfirmed),
            (Fault::Malformed { operation }, ZoneError::Unconfirmed),
            (Fault::UnplugAfter { operation, bytes: 10 }, ZoneError::Gone),
        ] {
            for phone in [small(), small().leaving_as_failed()] {
                let run = Run::on(phone);
                run.phone.fail(fault.clone());
                let failure = run.write("/x/new.bin", b"abc").unwrap_err();
                assert_eq!(failure, WriteFailure { error: expected.clone(), left: Leftover::Unknown }, "{fault:?}");
                assert_eq!(run.acts(), [operation], "{fault:?}");
                run.end();
            }
            let run = Run::on(small());
            run.phone.fail(fault.clone());
            assert_eq!(run.files.make_folder("/x/new".as_ref()), Err(expected), "{fault:?}");
            assert_eq!(run.acts(), [operation], "{fault:?}");
            run.end();
        }
    }

    #[test]
    fn a_source_that_ends_early_leaves_nothing() {
        for length in [0, 3, 600_000] {
            let run = Run::on(small());

            let failure = run.send_by("/x/new.bin", &new_file(700_000), &mut &*data(length), &CancelToken::new());

            let expected = WriteFailure { error: ZoneError::Changed, left: Leftover::Nothing };
            assert_eq!(failure, Err(expected), "{length}");
            assert_eq!(paths(&run.phone), ["x", "x/a.jpg", "y"], "{length}");
            assert_eq!(run.acts(), [Op::SendObjectInfo, Op::SendObject], "{length}");
            assert!(run.write("/x/new.bin", b"abc").is_ok(), "the name is free");
            run.end();
        }
    }

    #[test]
    fn a_source_that_fails_keeps_its_own_error() {
        for error in [ZoneError::Gone, ZoneError::PermissionDenied, ZoneError::Cancelled, failed("other")] {
            for length in [0, 600_000] {
                let run = Run::on(small());
                let bytes = data(length);
                let mut source = Failing(&bytes, Some(error.clone()));

                let failure = run.send_by("/x/new.bin", &new_file(700_000), &mut source, &CancelToken::new());

                assert_eq!(failure, Err(WriteFailure { error: error.clone(), left: Leftover::Nothing }), "{length}");
                run.still_answers();
                run.end();
            }
        }
    }

    #[test]
    fn a_reader_of_this_phone_is_refused_and_never_waited_for() {
        // By blocks, and whole in a thread of its own, which would wait for the turn of the write it feeds.
        for phone in [small(), small().without(Ability::PartialReads)] {
            let run = Run::on(phone);
            for other in [Arc::clone(&run.files), run.watched.files(ONE)] {
                let token = CancelToken::new();
                let mut bytes = other.open(&look(&*other, "/x/a.jpg"), &token).unwrap();

                let failure = run.send_by("/y/copy.jpg", &new_file(5), &mut *bytes, &token).unwrap_err();

                // Not that the phone was silent: it was never asked.
                let expected = WriteFailure { error: failed("read-in-a-turn"), left: Leftover::Nothing };
                assert_eq!(failure, expected);
                drop(bytes);
                run.still_answers();
            }
            run.end();
        }
    }

    #[test]
    fn an_answer_lost_after_the_bytes_is_unknown_and_never_called_not_done() {
        let operation = Op::SendObject;
        for (fault, expected) in [
            (Fault::Silent { operation }, ZoneError::Unconfirmed),
            (Fault::Malformed { operation }, ZoneError::Unconfirmed),
            (Fault::UnplugAfter { operation, bytes: 9 }, ZoneError::Gone),
        ] {
            let run = Run::on(small());
            run.phone.fail(fault.clone());

            let failure = run.write("/x/new.bin", &data(9));

            assert_eq!(failure, Err(WriteFailure { error: expected, left: Leftover::Unknown }), "{fault:?}");
            assert!(!run.acts().contains(&Op::DeleteObject), "{fault:?}");
            run.end();
        }
    }

    #[test]
    fn an_answer_lost_after_the_send_is_unknown() {
        let operation = Op::GetObjectInfo;
        for is_folder in [false, true] {
            let run = Run::on(small());
            // The first is of the folder.
            run.phone.fail_at(2, Fault::Silent { operation });
            if is_folder {
                assert_eq!(run.files.make_folder("/x/new".as_ref()), Err(ZoneError::Unconfirmed));
            } else {
                let expected = WriteFailure { error: ZoneError::Unconfirmed, left: Leftover::Unknown };
                assert_eq!(run.write("/x/new.bin", &data(9)), Err(expected));
            }
            run.end();
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_order_of_a_send() {
        let run = Run::on(small());

        let item = run.write("/x/new.bin", b"abc").unwrap();

        let calls: Vec<_> = run.phone.calls().into_iter().map(|call| (call.operation, call.parameters)).collect();
        let storage = (Op::GetStorageInfo, vec![INTERNAL]);
        let order = [handles(ROOT), storage, info(1), handles(1), names(1), announce(1), SEND, info(4)];
        // What comes after belongs to the space the tabs show.
        assert_eq!(calls[..order.len()], order);
        assert_eq!(run.phone.content("Internal/x/new.bin").unwrap(), b"abc");
        assert_eq!((item.path.to_str(), item.size.get(), item.own_name), (Some("/x/new.bin"), 3, true));
        run.phone.forget_calls();

        assert!(run.write("/x/two.bin", b"de").is_ok());

        assert_eq!(file_calls(&run.phone), [handles(ROOT), info(1), handles(1), announce(1), SEND, info(5)]);
        assert_eq!(look(&*run.files, "/x/new.bin"), item);
        run.end();
    }

    #[test]
    fn a_folder_is_made_by_the_announcement_alone() {
        let run = Run::on(small());

        let folder = run.files.make_folder("/x/new".as_ref()).unwrap();

        let order = [handles(ROOT), info(1), handles(1), names(1), announce(1), info(4)];
        assert_eq!(file_calls(&run.phone), order);
        assert_eq!((folder.path.to_str(), folder.kind), (Some("/x/new"), EntryKind::Folder));
        assert!(run.write("/x/new/a.bin", b"abc").is_ok());
        assert_eq!(paths(&run.phone), ["x", "x/a.jpg", "x/new", "x/new/a.bin", "y"]);
        run.end();
    }

    #[test]
    fn a_folder_is_made_at_the_root() {
        // A phone may name the root by either number.
        for said in [None, Some(u32::MAX)] {
            let run = Run::on(small());
            for path in ["/new", "/new.bin"] {
                if said.is_some() {
                    run.phone.fail(Fault::PutsElsewhere { storage: None, parent: said, handle: None });
                }
                let made = if path == "/new" {
                    run.files.make_folder(path.as_ref()).map_err(|error| error.to_string())
                } else {
                    run.write(path, b"abc").map_err(|failure| failure.to_string())
                };
                assert_eq!(made.map(|item| item.path), Ok(path.into()));
            }

            let sent: Vec<_> = file_calls(&run.phone).into_iter().filter(|call| call.0 == Op::SendObjectInfo).collect();
            assert_eq!(sent, vec![announce(ROOT); 2]);
            assert_eq!(paths(&run.phone), ["new", "new.bin", "x", "x/a.jpg", "y"]);
            run.end();
        }
    }

    #[test]
    fn an_empty_file_sends_an_empty_phase() {
        let run = Run::on(small());

        let item = run.write("/x/empty", b"").unwrap();

        assert_eq!((item.size.get(), run.acts()), (0, vec![Op::SendObjectInfo, Op::SendObject]));
        assert_eq!(run.phone.content("Internal/x/empty"), Some(Vec::new()));
        run.end();
    }

    #[test]
    fn a_size_that_divides_by_the_packet_ends_with_an_empty_one() {
        // The fake tells of a missing one as a broken rule.
        let run = Run::on(small());
        for (number, length) in [500, 512 * 3 - 12, 512 * 1024 - 12, 1024 * 1024 - 12].into_iter().enumerate() {
            let (path, bytes) = (format!("/x/{number}"), data(length));
            let mut written = Vec::new();
            let new = new_file(length as u64);
            let token = CancelToken::new();

            let item = run.files.write_new(path.as_ref(), &new, &mut &*bytes, &token, &mut |count| written.push(count));

            assert_eq!(item.map(|item| item.size), Ok(new.size), "{length}");
            assert_eq!(written.iter().sum::<u64>(), new.size.get(), "{length}");
            assert!(run.phone.content(&format!("Internal{path}")).unwrap() == bytes, "{length}");
        }
        run.end();
    }

    #[test]
    fn no_more_than_the_size_is_taken_from_the_source() {
        let run = Run::on(small());
        let mut source = &b"abcdef"[..];

        run.send_by("/x/new.bin", &new_file(3), &mut source, &CancelToken::new()).unwrap();

        assert_eq!((source, run.phone.content("Internal/x/new.bin").unwrap()), (&b"def"[..], b"abc".to_vec()));
        run.end();
    }

    #[test]
    fn over_4_gib_the_info_says_so_and_the_property_is_read_back() {
        let run = Run::on(small());
        let size = (1 << 32) + 5;

        let item = run.send_by("/x/film.mp4", &new_file(size), &mut io::repeat(0), &CancelToken::new()).unwrap();

        assert_eq!(item.size.get(), size);
        let calls = file_calls(&run.phone);
        assert_eq!(calls[calls.len() - 2..], [info(4), (Op::GetPropertyValue, vec![4, 0xDC04])]);
        let there = run.phone.objects("Internal").into_iter().find(|object| object.handle == 4).unwrap();
        assert_eq!(there.size, Some(size));
        run.end();
    }

    #[test]
    fn a_cancel_after_the_last_byte_leaves_the_whole_file() {
        let run = Run::on(small());
        let token = CancelToken::new();
        run.phone.cancel_at(Op::SendObject, 9, &token);

        let item = run.send("/x/new.bin", &data(9), &token).unwrap();

        assert!(token.is_cancelled());
        assert_eq!((item.size.get(), run.phone.content("Internal/x/new.bin")), (9, Some(data(9))));
        run.end();
    }

    #[test]
    fn the_date_is_sent_as_utc() {
        for minutes in [0, 120, -570] {
            let run = Run::on(small().in_time_zone(minutes));

            run.write_dated("/x/new.bin", SENT);

            let there = run.phone.objects("Internal").into_iter().find(|object| object.handle == 4).unwrap();
            assert_eq!(there.modified, Timestamp::from_secs(SENT), "{minutes}");
            run.end();
        }
    }

    #[test]
    fn each_date_tells_whether_dates_are_kept() {
        for phone in [small(), small().in_time_zone(120)] {
            let run = Run::on(phone);
            assert_eq!(run.files.facts().unwrap().keeps_dates, None);
            assert!(run.write("/x/undated", b"abc").is_ok());
            assert_eq!(run.files.facts().unwrap().keeps_dates, None, "one sent without a date says nothing");
            run.write_dated("/x/new.bin", SENT);
            assert_eq!(run.files.facts().unwrap().keeps_dates, Some(true));
            run.end();
        }

        let run = Run::on(small().dropping_dates());
        // The first and the third are of the very moment the phone gives.
        for (name, secs, kept) in [("1", PHONES_OWN, true), ("2", SENT, false), ("3", PHONES_OWN, false)] {
            run.write_dated(&format!("/x/{name}"), secs);
            assert_eq!(run.files.facts().unwrap().keeps_dates, Some(kept), "{name}");
        }
        // It is the storage's, whichever run asks.
        assert_eq!(run.watched.files(ONE).facts().unwrap().keeps_dates, Some(false));
        run.end();
    }

    #[test]
    fn the_space_follows_a_send() {
        let mut run = Run::on(small());

        assert!(run.write("/x/new.bin", b"abc").is_ok());

        run.watched.until(|zones| zones[0].space.is_some_and(|space| space.free.get() == (1 << 33) - 3));
        run.end();
    }

    #[test]
    fn an_entry_without_a_name_does_not_stop_a_new_file() {
        // Else nothing could be written into that folder any more.
        let run = Run::on(small());
        run.phone.list_a_number("Internal/x", 77);

        assert!(run.write("/x/new.bin", b"abc").is_ok());
        assert!(run.files.make_folder("/x/new".as_ref()).is_ok());
        run.end();
    }

    #[test]
    fn a_phone_that_does_not_know_its_room_is_written_to() {
        let phone = FakePhone::new("One").with_storage("Internal", u64::MAX, u64::MAX, &[Node::Folder("x")]);
        let mut watched = Watched::new(&commander_testing::FakeUsbBus::new());
        watched.bus.plug(&phone);
        // No space is ever shown for it.
        watched.until_named(&[ONE]);
        let run = Run::of(phone, watched);
        assert_eq!(run.files.facts().unwrap().free, None);

        assert!(run.write("/x/new.bin", b"abc").is_ok());
        run.end();
    }

    #[test]
    fn whether_dates_are_kept_is_known_for_each_storage() {
        let mut run = Run::on(small().dropping_dates().with_storage("Card", 100, 200, &[]));
        run.watched.until(|zones| zones.len() == 2);
        let card = run.watched.files("One — Card");

        run.write_dated("/x/new.bin", SENT);

        assert_eq!(run.files.facts().unwrap().keeps_dates, Some(false));
        assert_eq!(card.facts().unwrap().keeps_dates, None, "nothing was written there");
        drop(card);
        run.end();
    }
}
