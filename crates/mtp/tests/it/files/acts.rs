//! The three acts on the files of a phone, each with its check in the same turn.

use std::ffi::OsStr;
use std::sync::Arc;

use commander_core::{CancelToken, ZoneError, ZoneFiles, ZoneItem};
use commander_testing::{
    Ability, FakePhone, FakeUsbBus, Fault, Leftover, LeftoverActs, Node, PhoneOperation as Op, move_item, phone_byte,
    remove_item, rename_item,
};

use super::{INTERNAL, ROOT, children, failed, file_calls, handles, info, look, names, phone};
use crate::support::{ONE, Watched, plugged, rules};

/// `x` (1) with `a.jpg` (2, 5 bytes) and `b.jpg` (3, 7 bytes), `y` (4) with `c.jpg` (5, 9 bytes), the empty `e` (6).
fn small() -> FakePhone {
    phone(&[
        Node::Folder("x"),
        Node::File("x/a.jpg", 5),
        Node::File("x/b.jpg", 7),
        Node::Folder("y"),
        Node::File("y/c.jpg", 9),
        Node::Folder("e"),
    ])
}

/// The three acts, by the request each ends with.
const ACTS: [Op; 3] = [Op::DeleteObject, Op::SetPropertyValue, Op::MoveObject];

/// `x/a.jpg` removed, renamed to `new.jpg` or moved to `y`.
fn act(run: &Run, act: Op) -> Result<(), ZoneError> {
    let (item, folder) = (&run.item, &run.folder);
    match act {
        Op::DeleteObject => remove_item(&*run.files, item),
        Op::SetPropertyValue => rename(run, item, "new.jpg").map(drop),
        _ => move_item(&*run.files, item, folder).map(drop),
    }
}

/// What `act` asks when the names of `x` and `y` are known and have not changed.
fn checks(act: Op) -> Vec<(Op, Vec<u32>)> {
    match act {
        Op::DeleteObject => vec![info(2)],
        Op::SetPropertyValue => vec![info(2), handles(1)],
        _ => vec![info(2), info(4), handles(4)],
    }
}

fn request(act: Op) -> (Op, Vec<u32>) {
    match act {
        Op::DeleteObject => delete(2),
        Op::SetPropertyValue => set_name(2),
        _ => moved(2, 4),
    }
}

/// `asked` came first and whole. What follows is the phone opened anew, at any time: no act is in it.
#[track_caller]
fn assert_asked_first(phone: &FakePhone, asked: &[(Op, Vec<u32>)]) {
    let calls = file_calls(phone);
    assert_eq!(&calls[..asked.len()], asked);
    assert!(calls[asked.len()..].iter().all(|call| !ACTS.contains(&call.0)), "{calls:?}");
}

fn delete(handle: u32) -> (Op, Vec<u32>) {
    (Op::DeleteObject, vec![handle, 0])
}

fn set_name(handle: u32) -> (Op, Vec<u32>) {
    (Op::SetPropertyValue, vec![handle, 0xDC07])
}

fn moved(handle: u32, folder: u32) -> (Op, Vec<u32>) {
    (Op::MoveObject, vec![handle, INTERNAL, folder])
}

fn rename(run: &Run, item: &ZoneItem, name: &str) -> Result<ZoneItem, ZoneError> {
    rename_item(&*run.files, item, name.as_ref())
}

/// A run that looked at `x/a.jpg` and `y`, so that it knows the names of the root, `x` and `y`; the calls forgotten.
struct Run {
    phone: FakePhone,
    watched: Watched,
    files: Arc<dyn ZoneFiles>,
    item: ZoneItem,
    folder: ZoneItem,
}

impl Run {
    fn on(phone: FakePhone) -> Self {
        let watched = plugged(&phone);
        Self::of(phone, watched)
    }

    fn of(phone: FakePhone, watched: Watched) -> Self {
        let files = watched.files(ONE);
        let (item, folder) = (look(&*files, "/x/a.jpg"), look(&*files, "/y"));
        assert_eq!(files.look("/y/none".as_ref(), &CancelToken::new()), Ok(None));
        phone.forget_calls();
        Self { phone, watched, files, item, folder }
    }

    fn look(&self, path: &str) -> ZoneItem {
        let item = look(&*self.files, path);
        self.phone.forget_calls();
        item
    }

    /// Whether `path` still holds the bytes of the file that got `handle` first.
    fn holds(&self, path: &str, handle: u32, length: u64) -> bool {
        self.phone.holds(path, length, |offset| phone_byte("One", handle, offset))
    }

    #[track_caller]
    fn end(self) {
        let Self { phone, watched, files, .. } = self;
        drop(files);
        watched.end(&[&phone]);
    }
}

/// The paths of the storage's objects.
fn paths(phone: &FakePhone) -> Vec<String> {
    phone.objects("Internal").into_iter().map(|object| object.path).collect()
}

fn path_of(item: &ZoneItem) -> &str {
    item.path.to_str().unwrap()
}

mod negative {
    use super::*;

    #[test]
    fn an_item_of_an_earlier_connection_is_changed_and_nothing_is_sent() {
        for keeps in [false, true] {
            let mut run = Run::on(small());
            if keeps {
                run.phone.keeping_handles();
            }
            run.watched.bus.unplug(&run.phone);
            run.watched.until_empty();
            run.watched.bus.plug(&run.phone);
            run.watched.until_named(&[ONE]);
            run.phone.forget_calls();

            for operation in ACTS {
                assert_eq!(act(&run, operation), Err(ZoneError::Changed), "{operation:?}");
            }
            // The item is of this connection, the folder is not.
            let item = run.look("/x/a.jpg");
            assert_eq!(move_item(&*run.files, &item, &run.folder), Err(ZoneError::Changed));

            assert_eq!(file_calls(&run.phone), []);
            run.end();
        }
    }

    #[test]
    fn an_item_renamed_moved_rewritten_or_gone_is_never_touched() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, ZoneError); 4] = [
            ("renamed", |phone| phone.rename_on_phone("Internal/x/a.jpg", "A.jpg"), ZoneError::Changed),
            ("moved", |phone| phone.move_on_phone("Internal/x/a.jpg", "Internal"), ZoneError::Changed),
            ("rewritten", |phone| phone.add_on_phone("Internal", Node::File("x/A.jpg", 9)), ZoneError::Changed),
            ("gone", |phone| phone.remove_on_phone("Internal/x/a.jpg"), ZoneError::NotFound),
        ];
        for (case, meanwhile, expected) in cases {
            for operation in ACTS {
                let phone = small().ignoring_case();
                phone.hold_events(true);
                let run = Run::on(phone);
                meanwhile(&run.phone);
                let before = run.phone.objects("Internal");

                assert_eq!(act(&run, operation), Err(expected.clone()), "{case}, {operation:?}");

                assert_eq!(file_calls(&run.phone), [info(2)], "{case}, {operation:?}");
                assert_eq!(run.phone.objects("Internal"), before);
                run.end();
            }
        }
    }

    #[test]
    fn a_folder_that_gained_an_item_is_never_deleted() {
        let run = Run::on(small());
        let empty = run.look("/e");
        assert_eq!(children(&*run.files, &empty), Ok(Vec::new()));
        run.phone.forget_calls();
        run.phone.hold_events(true);
        run.phone.add_on_phone("Internal", Node::File("e/new.jpg", 3));

        assert_eq!(remove_item(&*run.files, &empty), Err(ZoneError::NotEmpty));

        assert_eq!(file_calls(&run.phone), [info(6), handles(6)]);
        assert!(run.holds("Internal/e/new.jpg", 7, 3));
        run.end();
    }

    #[test]
    fn what_is_called_another_kind_by_now_is_never_deleted() {
        for (path, handle) in [("x", 1), ("x/a.jpg", 2)] {
            let run = Run::on(small());
            let item = run.look(&format!("/{path}"));
            run.phone.mistake_kind(&format!("Internal/{path}"));

            assert_eq!(remove_item(&*run.files, &item), Err(ZoneError::Changed), "{path}");

            assert_eq!(file_calls(&run.phone), [info(handle)], "{path}");
            run.end();
        }
    }

    #[test]
    fn a_folder_whose_list_is_refused_or_broken_is_never_deleted() {
        let operation = Op::GetObjectHandles;
        for (fault, expected) in [
            (Fault::Refuse { operation, code: 0x2002 }, failed("mtp-2002")),
            (Fault::TrailingBytes { operation }, ZoneError::Silent),
            (Fault::Malformed { operation }, ZoneError::Silent),
        ] {
            let run = Run::on(small());
            let empty = run.look("/e");
            run.phone.fail(fault.clone());

            assert_eq!(remove_item(&*run.files, &empty), Err(expected), "{fault:?}");

            assert_eq!(file_calls(&run.phone), [info(6), handles(6)], "{fault:?}");
            run.end();
        }
    }

    #[test]
    fn a_folder_that_lists_a_number_that_is_no_handle_is_never_deleted() {
        for number in [0, u32::MAX] {
            let run = Run::on(small());
            let empty = run.look("/e");
            run.phone.list_a_number("Internal/e", number);

            assert_eq!(remove_item(&*run.files, &empty), Err(ZoneError::NotEmpty), "{number:#x}");

            assert_eq!(file_calls(&run.phone), [info(6), handles(6)], "{number:#x}");
            run.end();
        }
    }

    #[test]
    fn a_rename_and_a_move_beside_a_broken_list_send_nothing() {
        let (list, lists) = (Op::GetObjectHandles, Op::GetPropertyList);
        // Another case of the new name is there: a list read as empty would cost that file.
        for (fault, expected, asks_the_names) in [
            (Fault::Refuse { operation: list, code: 0x2002 }, failed("mtp-2002"), false),
            (Fault::TrailingBytes { operation: list }, ZoneError::Silent, false),
            (Fault::Malformed { operation: list }, ZoneError::Silent, false),
            (Fault::Refuse { operation: lists, code: 0x2002 }, ZoneError::Exists, true),
            (Fault::TrailingBytes { operation: lists }, ZoneError::Silent, true),
            (Fault::Malformed { operation: lists }, ZoneError::Silent, true),
        ] {
            for moves in [false, true] {
                let phone = small().ignoring_case();
                phone.add_on_phone("Internal", Node::File("y/A.JPG", 4));
                let mut run = Run::on(phone);
                // Another run of the same session: the items are good, the names not read yet.
                run.files = run.watched.files(ONE);
                run.phone.fail(fault.clone());

                let done = if moves {
                    move_item(&*run.files, &run.item, &run.folder)
                } else {
                    rename(&run, &run.item, "B.JPG")
                };

                assert_eq!(done, Err(expected.clone()), "{fault:?}, {moves}");
                let (checked, folder, inside) =
                    if moves { (vec![info(2), info(4)], 4, [5, 7]) } else { (vec![info(2)], 1, [2, 3]) };
                let mut asked = [checked, vec![handles(folder)]].concat();
                asked.extend(asks_the_names.then(|| names(folder)));
                if expected == ZoneError::Exists {
                    asked.extend(inside.map(info));
                }
                assert_eq!(file_calls(&run.phone), asked, "{fault:?}, {moves}");
                assert!(run.holds("Internal/x/b.jpg", 3, 7) && run.holds("Internal/y/A.JPG", 7, 4));
                run.end();
            }
        }
    }

    #[test]
    fn a_name_taken_on_the_phone_since_the_panel_listed_it_is_seen() {
        for (moves, path, name) in [(false, "x/b.jpg", "NEW.JPG"), (true, "y/c.jpg", "A.JPG")] {
            let phone = small().ignoring_case();
            phone.hold_events(true);
            let watched = plugged(&phone);
            for folder in ["/x", "/y"] {
                watched.source(ONE).list(folder.as_ref(), &CancelToken::new(), &mut Vec::new()).unwrap();
            }
            phone.rename_on_phone(&format!("Internal/{path}"), name);
            let run = Run::of(phone, watched);
            let (done, asked, kept) = if moves {
                (act(&run, Op::MoveObject), vec![info(2), info(4), handles(4)], ("Internal/y/A.JPG", 5, 9))
            } else {
                (act(&run, Op::SetPropertyValue), vec![info(2), handles(1)], ("Internal/x/NEW.JPG", 3, 7))
            };

            assert_eq!(done, Err(ZoneError::Exists), "{path}");

            assert_eq!(file_calls(&run.phone), asked, "{path}");
            assert!(run.holds(kept.0, kept.1, kept.2), "{path}");
            run.end();
        }
    }

    #[test]
    fn an_item_renamed_while_the_names_are_read_is_not_renamed() {
        type Meanwhile = fn(&FakePhone);
        let cases: [Meanwhile; 2] = [
            |phone| phone.rename_on_phone("Internal/x/a.jpg", "other.jpg"),
            |phone| phone.move_on_phone("Internal/x/a.jpg", "Internal/e"),
        ];
        for meanwhile in cases {
            let phone = small();
            phone.hold_events(true);
            let mut run = Run::on(phone);
            // Its names are not read yet.
            run.files = run.watched.files(ONE);
            run.phone.when(Op::GetObjectHandles, 1, meanwhile);

            assert_eq!(act(&run, Op::SetPropertyValue), Err(ZoneError::Changed));

            let asked = file_calls(&run.phone);
            assert_eq!(asked[..3], [info(2), handles(1), names(1)]);
            assert!(asked[3..].iter().all(|call| call.0 == Op::GetObjectInfo), "{asked:?}");
            run.end();
        }
    }

    #[test]
    fn of_a_phone_that_tells_no_change_the_names_are_read_right_before_each_act() {
        for (operation, path, name, folder) in
            [(Op::SetPropertyValue, "x/b.jpg", "NEW.JPG", 1), (Op::MoveObject, "y/c.jpg", "A.JPG", 4)]
        {
            let run = Run::on(small().ignoring_case().without_change_events());
            // Its handle stays, and nobody says so.
            run.phone.rename_on_phone(&format!("Internal/{path}"), name);

            assert_eq!(act(&run, operation), Err(ZoneError::Exists), "{operation:?}");
            // The item last: nobody would say that it was renamed while the names were read.
            let asked = [checks(operation), vec![names(folder), info(2)]].concat();
            assert_eq!(file_calls(&run.phone), asked, "{operation:?}");

            let (above, _) = path.split_once('/').unwrap();
            run.phone.rename_on_phone(&format!("Internal/{above}/{name}"), "free.jpg");
            run.phone.forget_calls();
            assert_eq!(act(&run, operation), Ok(()), "{operation:?}");
            let asked = [asked, vec![request(operation), info(2)]].concat();
            assert_eq!(file_calls(&run.phone), asked, "{operation:?}");
            run.end();
        }
    }

    #[test]
    fn an_item_renamed_unheard_while_the_names_are_read_is_not_touched() {
        for (operation, name, asked) in [
            (Op::SetPropertyValue, "other.jpg", vec![info(2), handles(1), info(2), info(3), info(2)]),
            // Another case of a name in the target: the phone would replace that file in silence.
            (Op::MoveObject, "C.JPG", vec![info(2), info(4), handles(4), info(5), info(2)]),
        ] {
            let run = Run::on(small().ignoring_case().without_change_events().without(Ability::PropertyList));
            // As the last name is read, the item's own known by then.
            run.phone.when(Op::GetObjectInfo, 3, move |phone| phone.rename_on_phone("Internal/x/a.jpg", name));

            assert_eq!(act(&run, operation), Err(ZoneError::Changed), "{operation:?}");

            assert_eq!(file_calls(&run.phone), asked, "{operation:?}");
            assert!(run.holds("Internal/y/c.jpg", 5, 9) && run.holds(&format!("Internal/x/{name}"), 2, 5));
            run.end();
        }
    }

    #[test]
    fn a_move_into_a_folder_that_is_another_by_now_is_not_sent() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, ZoneError); 4] = [
            ("renamed", |phone| phone.rename_on_phone("Internal/y", "z"), ZoneError::Changed),
            ("moved", |phone| phone.move_on_phone("Internal/y", "Internal/e"), ZoneError::Changed),
            ("a file", |phone| phone.mistake_kind("Internal/y"), ZoneError::Changed),
            ("gone", |phone| phone.remove_on_phone("Internal/y"), ZoneError::NotFound),
        ];
        for (case, meanwhile, expected) in cases {
            let run = Run::on(small());
            run.phone.hold_events(true);
            run.phone.when(Op::GetObjectInfo, 1, meanwhile);

            assert_eq!(act(&run, Op::MoveObject), Err(expected), "{case}");

            assert_eq!(file_calls(&run.phone), [info(2), info(4)], "{case}");
            run.end();
        }
    }

    #[test]
    fn a_move_into_a_file_asks_nothing() {
        let run = Run::on(small());
        let file = run.look("/x/b.jpg");

        assert_eq!(move_item(&*run.files, &run.item, &file), Err(ZoneError::Changed));

        assert_eq!(file_calls(&run.phone), []);
        run.end();
    }

    #[test]
    fn the_other_handle_of_a_deleted_file_is_not_found_or_refused_and_its_folder_stays() {
        for (leftover, first, again) in [
            // Answered as done, and listed on.
            (Leftover::StillListed, (Ok(()), vec![info(7), delete(7)]), Some(Ok(()))),
            (Leftover::Unknown, (Err(ZoneError::NotFound), vec![info(7)]), None),
            // It says 0 bytes by now; looked at again, its delete is refused in a part.
            (Leftover::Refused, (Err(ZoneError::Changed), vec![info(7)]), Some(Err(ZoneError::Unconfirmed))),
        ] {
            let phone = small().ignoring_case().with_second_entry("Internal/x/a.jpg", "A.jpg").with_leftover(leftover);
            let run = Run::on(phone);
            let (folder, other) = (run.look("/x"), run.look("/x/A.jpg"));
            assert_eq!(act(&run, Op::DeleteObject), Ok(()));
            assert_eq!(file_calls(&run.phone), [info(2), delete(2)], "{leftover:?}");
            run.phone.forget_calls();

            assert_eq!(remove_item(&*run.files, &other), first.0, "{leftover:?}");
            assert_eq!(file_calls(&run.phone), first.1, "{leftover:?}");

            let there = run.files.look("/x/A.jpg".as_ref(), &CancelToken::new()).unwrap();
            assert_eq!(there.map(|other| remove_item(&*run.files, &other)), again, "{leftover:?}");
            run.phone.forget_calls();
            assert_eq!(remove_item(&*run.files, &folder), Err(ZoneError::NotEmpty), "{leftover:?}");
            assert_eq!(file_calls(&run.phone), [info(1), handles(1)], "{leftover:?}");
            run.end();
        }
    }

    #[test]
    fn a_rename_onto_another_case_of_a_name_is_refused_before_it_is_sent() {
        let run = Run::on(small().ignoring_case());
        let folder = run.look("/e");

        assert_eq!(rename(&run, &run.item, "B.JPG"), Err(ZoneError::Exists));
        assert_eq!(file_calls(&run.phone), [info(2), handles(1)]);
        run.phone.forget_calls();
        assert_eq!(rename(&run, &folder, "X"), Err(ZoneError::Exists));
        assert_eq!(file_calls(&run.phone), [info(6), handles(ROOT)]);

        assert!(run.holds("Internal/x/b.jpg", 3, 7) && run.holds("Internal/x/a.jpg", 2, 5));
        run.end();
    }

    #[test]
    fn a_rename_onto_the_same_name_in_another_form_of_its_accents_is_refused_before_it_is_sent() {
        let phone = small().ignoring_case();
        phone.add_on_phone("Internal", Node::File("x/\u{e9}.jpg", 4));
        let composed = |name: &str| name.replace("e\u{301}", "\u{e9}");
        let mut watched = Watched::with_rules(&FakeUsbBus::new(), commander_mtp::HostRules { composed, ..rules() });
        watched.bus.plug(&phone);
        watched.until(|zones| zones.iter().any(|zone| zone.space.is_some()));
        let run = Run::of(phone, watched);

        assert_eq!(rename(&run, &run.item, "e\u{301}.jpg"), Err(ZoneError::Exists));

        assert_eq!(file_calls(&run.phone), [info(2), handles(1)]);
        assert!(run.holds("Internal/x/\u{e9}.jpg", 7, 4));
        run.end();
    }

    #[test]
    fn a_move_onto_another_case_of_a_name_is_refused_before_it_is_sent() {
        let phone = small().ignoring_case();
        phone.add_on_phone("Internal", Node::File("y/A.JPG", 4));
        phone.add_on_phone("Internal", Node::Folder("y/E"));
        let run = Run::on(phone);
        let empty = run.look("/e");

        assert_eq!(act(&run, Op::MoveObject), Err(ZoneError::Exists));
        assert_eq!(file_calls(&run.phone), checks(Op::MoveObject));
        run.phone.forget_calls();
        assert_eq!(move_item(&*run.files, &empty, &run.folder), Err(ZoneError::Exists));
        assert_eq!(file_calls(&run.phone), [info(6), info(4), handles(4)]);

        assert!(run.holds("Internal/y/A.JPG", 7, 4) && run.holds("Internal/x/a.jpg", 2, 5));
        run.end();
    }

    #[test]
    fn a_move_to_another_storage_is_unsupported_and_sends_nothing() {
        let nodes = [Node::File("x/a.jpg", 5), Node::Folder("y")];
        let phone = small().with_storage("Card", 1 << 33, 1 << 34, &nodes);
        let mut run = Run::on(phone);
        run.watched.until(|zones| zones.len() == 2);
        let card = run.watched.files("One — Card");
        // The same paths on both.
        let (item, folder) = (look(&*card, "/x/a.jpg"), look(&*card, "/y"));
        let (root, cards_root) = (look(&*run.files, "/"), look(&*card, "/"));
        assert_eq!((&item.path, &folder.path, &cards_root.path), (&run.item.path, &run.folder.path, &root.path));
        assert_ne!(cards_root.id, root.id);
        run.phone.forget_calls();

        for (files, item, folder) in [
            (&run.files, &run.item, &folder),
            (&run.files, &run.item, &cards_root),
            (&run.files, &item, &run.folder),
            (&run.files, &item, &root),
            (&card, &run.item, &folder),
            (&card, &item, &root),
        ] {
            assert_eq!(move_item(&**files, item, folder), Err(ZoneError::Unsupported));
        }
        // Nor is anything else done to the other storage's items.
        assert_eq!(remove_item(&*run.files, &item), Err(ZoneError::Changed));
        assert_eq!(rename(&run, &item, "new.jpg"), Err(ZoneError::Changed));
        assert_eq!(children(&*run.files, &cards_root), Err(ZoneError::Changed));

        assert_eq!(file_calls(&run.phone), []);
        drop(card);
        run.end();
    }

    #[test]
    fn an_item_listed_under_a_number_is_not_moved_and_nothing_is_sent() {
        let run = Run::on(small().with_twin("Internal/x/a.jpg"));
        let second = run.look("/x/a (2).jpg");

        assert_eq!(move_item(&*run.files, &second, &run.folder), Err(ZoneError::Unsupported));

        assert_eq!(file_calls(&run.phone), []);
        run.end();
    }

    #[test]
    fn the_second_of_two_equal_names_stands_in_the_way_of_the_name() {
        let run = Run::on(small().with_twin("Internal/x/a.jpg"));
        let (second, other) = (run.look("/x/a (2).jpg"), run.look("/x/b.jpg"));
        assert_eq!(act(&run, Op::DeleteObject), Ok(()));

        assert_eq!(look(&*run.files, "/x/a.jpg").id, second.id);
        run.phone.forget_calls();
        // By its own name and by the one it is listed under.
        for name in ["a.jpg", "A.jpg", "a (2).jpg"] {
            assert_eq!(rename(&run, &other, name), Err(ZoneError::Exists), "{name}");
            assert_eq!(file_calls(&run.phone), [info(3), handles(1)], "{name}");
            run.phone.forget_calls();
        }
        run.end();
    }

    #[test]
    fn without_its_ability_an_act_sends_nothing() {
        for (ability, operation) in [
            (Ability::Delete, Op::DeleteObject),
            (Ability::Rename, Op::SetPropertyValue),
            (Ability::Move, Op::MoveObject),
        ] {
            let run = Run::on(small().without(ability));

            assert_eq!(act(&run, operation), Err(ZoneError::Unsupported), "{ability:?}");

            assert_eq!(file_calls(&run.phone), [], "{ability:?}");
            run.end();
        }
    }

    #[test]
    fn the_root_is_never_removed_renamed_or_moved() {
        let run = Run::on(small());
        let root = run.look("/");

        assert_eq!(remove_item(&*run.files, &root), Err(ZoneError::Unsupported));
        assert_eq!(rename(&run, &root, "new"), Err(ZoneError::Unsupported));
        assert_eq!(move_item(&*run.files, &root, &run.folder), Err(ZoneError::Unsupported));

        assert_eq!(file_calls(&run.phone), []);
        run.end();
    }

    #[test]
    fn a_name_that_is_none_is_never_sent() {
        use std::os::unix::ffi::OsStrExt;

        let run = Run::on(small());
        let long = [b'a'; 255];

        for name in [&b""[..], b".", b"..", b"../y/new.jpg", b"a/b", b"a\0b", b"\xFF", &long] {
            let done = rename_item(&*run.files, &run.item, OsStr::from_bytes(name));
            assert_eq!(done, Err(ZoneError::Unsupported), "{name:?}");
        }

        assert_eq!(file_calls(&run.phone), []);
        run.end();
    }

    #[test]
    fn a_refused_act_is_not_unknown() {
        let refused = |code: u16| match code {
            0x200E | 0x200F => ZoneError::PermissionDenied,
            0x2009 => ZoneError::NotFound,
            0xA809 => ZoneError::TooLarge,
            code => failed(&format!("mtp-{code:04x}")),
        };
        // Those of 02/03 that say that nothing began.
        let codes = [
            0x2004, 0x2005, 0x2006, 0x2008, 0x2009, 0x200B, 0x200E, 0x200F, 0x2015, 0x2019, 0x201A, 0x201D, 0x2020,
            0xA801, 0xA803, 0xA809, 0xA80A,
        ];
        for operation in ACTS {
            let own = (operation == Op::SetPropertyValue).then_some(0x2002);
            let run = Run::on(small());
            for code in codes.into_iter().chain(own) {
                run.phone.fail(Fault::Refuse { operation, code });

                assert_eq!(act(&run, operation), Err(refused(code)), "{operation:?}, {code:#06x}");

                let asked = [checks(operation), vec![request(operation)]].concat();
                assert_eq!(file_calls(&run.phone), asked, "{operation:?}, {code:#06x}");
                run.phone.forget_calls();
            }
            assert_eq!(act(&run, operation), Ok(()), "{operation:?}: the session and the item go on");
            run.end();
        }
    }

    #[test]
    fn a_session_the_phone_lost_is_a_refusal_and_no_unknown() {
        for operation in ACTS {
            let run = Run::on(small());
            run.phone.fail(Fault::Refuse { operation, code: 0x2003 });

            assert_eq!(act(&run, operation), Err(failed("mtp-2003")), "{operation:?}");

            assert_asked_first(&run.phone, &[checks(operation), vec![request(operation)]].concat());
            run.end();
        }
    }

    #[test]
    fn a_refusal_in_part_is_unknown() {
        for (operation, codes) in [
            // A protected object may be one of many in a folder.
            (Op::DeleteObject, &[0x2012, 0x2007, 0x2002, 0x2013, 0x201F, 0x200D][..]),
            (Op::SetPropertyValue, &[0x2012, 0x2007, 0x2013, 0x201F]),
            (Op::MoveObject, &[0x2012, 0x2007, 0x2002, 0x2013, 0x201F]),
        ] {
            for code in codes {
                let run = Run::on(small());
                run.phone.fail(Fault::Refuse { operation, code: *code });

                assert_eq!(act(&run, operation), Err(ZoneError::Unconfirmed), "{operation:?}, {code:#06x}");

                let asked = [checks(operation), vec![request(operation)]].concat();
                assert_eq!(file_calls(&run.phone), asked, "{operation:?}, {code:#06x}");
                let item = run.look("/x/a.jpg");
                assert_eq!(item, run.item, "the session goes on");
                run.end();
            }
        }
    }

    #[test]
    fn a_write_protected_object_is_permission_denied() {
        for operation in [Op::SetPropertyValue, Op::MoveObject] {
            let run = Run::on(small());
            run.phone.fail(Fault::Refuse { operation, code: 0x200D });

            assert_eq!(act(&run, operation), Err(ZoneError::PermissionDenied), "{operation:?}");

            assert_eq!(file_calls(&run.phone), [checks(operation), vec![request(operation)]].concat());
            run.end();
        }
    }

    /// What is seen after a rename or a move that was answered as done.
    #[track_caller]
    fn assert_seen(afterwards: fn(&FakePhone), expected: &ZoneError) {
        for operation in [Op::SetPropertyValue, Op::MoveObject] {
            let run = Run::on(small());
            // Right after the act, as its result is asked for.
            run.phone.when(operation, 1, move |phone| {
                phone.when(Op::GetObjectInfo, 1, afterwards);
            });

            assert_eq!(act(&run, operation).as_ref(), Err(expected), "{operation:?}");

            let asked = [checks(operation), vec![request(operation), info(2)]].concat();
            assert_eq!(file_calls(&run.phone), asked, "{operation:?}");
            run.end();
        }
    }

    #[test]
    fn an_act_whose_result_is_not_seen_is_only_said() {
        let (operation, code) = (Op::GetObjectInfo, 0x2002);
        let others: [fn(&FakePhone); 2] = [
            |phone| phone.rename_on_phone(&found(phone), "other.jpg"),
            |phone| phone.move_on_phone(&found(phone), "Internal/e"),
        ];
        for other in others {
            assert_seen(other, &ZoneError::OnlySaid);
        }
        for act_of in [Op::SetPropertyValue, Op::MoveObject] {
            let run = Run::on(small());
            run.phone.fail_at(
                checks(act_of).iter().filter(|call| call.0 == operation).count() + 1,
                Fault::Refuse { operation, code },
            );
            assert_eq!(act(&run, act_of), Err(ZoneError::OnlySaid), "{act_of:?}");
            assert_eq!(file_calls(&run.phone), [checks(act_of), vec![request(act_of), info(2)]].concat());
            run.end();
        }
    }

    /// Where `a.jpg` is after its rename or its move.
    fn found(phone: &FakePhone) -> String {
        let object = phone.objects("Internal").into_iter().find(|object| object.handle == 2).unwrap();
        format!("Internal/{}", object.path)
    }

    #[test]
    fn an_entry_without_its_file_that_is_unknown_after_the_act_is_only_said() {
        for (operation, checked) in [
            (Op::SetPropertyValue, vec![info(7), handles(1), set_name(7), info(7)]),
            (Op::MoveObject, vec![info(7), info(4), handles(4), moved(7, 4), info(7)]),
        ] {
            let phone = small()
                .ignoring_case()
                .with_second_entry("Internal/x/a.jpg", "A.jpg")
                .with_leftover_acts(LeftoverActs::Done);
            let run = Run::on(phone);
            assert_eq!(act(&run, Op::DeleteObject), Ok(()));
            let entry = run.look("/x/A.jpg");
            run.phone.when(operation, 1, |phone| {
                phone.when(Op::GetObjectInfo, 1, |phone| drop(phone.clone().with_leftover(Leftover::Unknown)));
            });

            let done = match operation {
                Op::MoveObject => move_item(&*run.files, &entry, &run.folder),
                _ => rename(&run, &entry, "new.jpg"),
            };

            assert_eq!(done, Err(ZoneError::OnlySaid), "{operation:?}");
            assert_eq!(file_calls(&run.phone), checked, "{operation:?}");
            run.end();
        }
    }

    #[test]
    fn a_lost_answer_is_unconfirmed_and_never_sent_again() {
        for operation in ACTS {
            for (fault, expected) in [
                (Fault::Silent { operation }, ZoneError::Unconfirmed),
                (Fault::Malformed { operation }, ZoneError::Unconfirmed),
                (Fault::UnplugAfter { operation, bytes: 0 }, ZoneError::Gone),
            ] {
                // One that leaves may say so as any other failure.
                for phone in [small(), small().leaving_as_failed()] {
                    let run = Run::on(phone);
                    run.phone.fail(fault.clone());

                    assert_eq!(act(&run, operation), Err(expected.clone()), "{fault:?}");

                    assert_asked_first(&run.phone, &[checks(operation), vec![request(operation)]].concat());
                    run.end();
                }
            }
        }
    }

    #[test]
    fn an_answer_lost_after_the_act_is_unconfirmed_and_no_silence() {
        for operation in [Op::SetPropertyValue, Op::MoveObject] {
            let run = Run::on(small());
            let infos = checks(operation).iter().filter(|call| call.0 == Op::GetObjectInfo).count();
            run.phone.fail_at(infos + 1, Fault::Silent { operation: Op::GetObjectInfo });

            // "Silent" would mean that nothing was changed.
            assert_eq!(act(&run, operation), Err(ZoneError::Unconfirmed), "{operation:?}");

            assert_asked_first(&run.phone, &[checks(operation), vec![request(operation), info(2)]].concat());
            run.end();
        }
    }

    #[test]
    fn what_the_other_side_of_a_run_did_is_in_the_names() {
        // A move within one phone has a `PhoneFiles` for each side, and the handles stay the same.
        let run = Run::on(small().ignoring_case());
        let other = run.watched.files(ONE);
        let second = look(&*other, "/x/b.jpg");
        assert_eq!(rename_item(&*other, &second, "NEW.JPG".as_ref()).map(drop), Ok(()));
        run.phone.forget_calls();

        assert_eq!(act(&run, Op::SetPropertyValue), Err(ZoneError::Exists));

        assert_eq!(file_calls(&run.phone), [info(2), handles(1), names(1)]);
        assert!(run.holds("Internal/x/NEW.JPG", 3, 7));
        drop(other);
        run.end();
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_file_is_asked_about_right_before_it_is_deleted() {
        let run = Run::on(small());

        assert_eq!(act(&run, Op::DeleteObject), Ok(()));

        assert_eq!(file_calls(&run.phone), [info(2), delete(2)]);
        assert_eq!(paths(&run.phone), ["e", "x", "x/b.jpg", "y", "y/c.jpg"]);
        run.end();
    }

    #[test]
    fn a_folder_is_found_empty_right_before_it_is_deleted() {
        let run = Run::on(small());
        let empty = run.look("/e");

        assert_eq!(remove_item(&*run.files, &empty), Ok(()));

        assert_eq!(file_calls(&run.phone), [info(6), handles(6), delete(6)]);
        assert_eq!(paths(&run.phone), ["x", "x/a.jpg", "x/b.jpg", "y", "y/c.jpg"]);
        run.end();
    }

    #[test]
    fn a_rename_looks_at_the_folder_right_before() {
        let run = Run::on(small());

        let renamed = rename(&run, &run.item, "new.jpg").unwrap();

        assert_eq!(file_calls(&run.phone), [info(2), handles(1), set_name(2), info(2)]);
        assert_eq!(renamed, ZoneItem { path: "/x/new.jpg".into(), ..run.item.clone() });
        assert!(run.holds("Internal/x/new.jpg", 2, 5));
        run.end();
    }

    #[test]
    fn a_move_looks_at_the_target_right_before() {
        let run = Run::on(small());

        let moved_there = move_item(&*run.files, &run.item, &run.folder).unwrap();

        assert_eq!(file_calls(&run.phone), [info(2), info(4), handles(4), moved(2, 4), info(2)]);
        assert_eq!(moved_there, ZoneItem { path: "/y/a.jpg".into(), ..run.item.clone() });
        assert!(run.holds("Internal/y/a.jpg", 2, 5));
        run.end();
    }

    #[test]
    fn our_own_act_does_not_read_the_names_again() {
        let run = Run::on(small());
        let (second, third) = (run.look("/x/b.jpg"), run.look("/y/c.jpg"));

        let first = rename(&run, &run.item, "1.jpg").unwrap();
        rename(&run, &second, "2.jpg").unwrap();
        let first = move_item(&*run.files, &first, &run.folder).unwrap();
        // Into the folder it came from, and beside what came.
        let back = rename(&run, &first, "3.jpg").unwrap();
        let third = rename(&run, &third, "4.jpg").unwrap();
        assert_eq!(remove_item(&*run.files, &back), Ok(()));
        let source = look(&*run.files, "/x");
        move_item(&*run.files, &third, &source).unwrap();

        let renamed = |handle, folder| [info(handle), handles(folder), set_name(handle), info(handle)];
        let expected = [
            &renamed(2, 1)[..],
            &renamed(3, 1),
            &[info(2), info(4), handles(4), moved(2, 4), info(2)],
            &renamed(2, 4),
            &renamed(5, 4),
            &[info(2), delete(2)],
            &[handles(ROOT), info(1)],
            &[info(5), info(1), handles(1), moved(5, 1), info(5)],
        ];
        assert_eq!(file_calls(&run.phone), expected.concat());
        assert_eq!(paths(&run.phone), ["e", "x", "x/2.jpg", "x/4.jpg", "y"]);
        run.end();
    }

    #[test]
    fn a_name_our_own_act_gave_or_freed_is_known() {
        let run = Run::on(small().ignoring_case());
        let other = run.look("/x/b.jpg");
        let first = rename(&run, &run.item, "new.jpg").unwrap();

        assert_eq!(rename(&run, &other, "NEW.jpg"), Err(ZoneError::Exists));
        assert_eq!(rename(&run, &other, "A.JPG").map(|item| path_of(&item).to_owned()), Ok("/x/A.JPG".to_owned()));
        assert_eq!(remove_item(&*run.files, &first), Ok(()));

        assert_eq!(paths(&run.phone), ["e", "x", "x/A.JPG", "y", "y/c.jpg"]);
        run.end();
    }

    #[test]
    fn a_move_to_the_root_names_it_zero() {
        let run = Run::on(small());
        let root = run.look("/");

        let item = move_item(&*run.files, &run.item, &root).unwrap();

        assert_eq!(file_calls(&run.phone), [info(2), handles(ROOT), moved(2, 0), info(2)]);
        assert_eq!(path_of(&item), "/a.jpg");
        assert_eq!(rename(&run, &item, "b.jpg").map(|item| path_of(&item).to_owned()), Ok("/b.jpg".to_owned()));
        run.end();
    }

    #[test]
    fn a_change_of_case_renames_the_item_itself() {
        let run = Run::on(small().ignoring_case());

        let item = rename(&run, &run.item, "A.JPG").unwrap();

        assert_eq!(file_calls(&run.phone), [info(2), handles(1), set_name(2), info(2)]);
        assert_eq!((path_of(&item), &item.one_file_with, &item.twins), ("/x/A.JPG", &vec![], &vec![]));
        assert!(run.holds("Internal/x/A.JPG", 2, 5));
        run.end();
    }

    #[test]
    fn a_renamed_item_is_found_under_its_new_name_and_can_be_renamed_again() {
        let run = Run::on(small());

        let first = rename(&run, &run.item, "new.jpg").unwrap();
        assert_eq!(look(&*run.files, "/x/new.jpg"), first);
        assert_eq!(run.files.look("/x/a.jpg".as_ref(), &CancelToken::new()), Ok(None));
        let mut entries: Vec<commander_core::Entry> = Vec::new();
        run.watched.source(ONE).list("/x".as_ref(), &CancelToken::new(), &mut entries).unwrap();
        assert_eq!(entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["new.jpg", "b.jpg"]);

        let second = rename(&run, &first, "a.jpg").unwrap();
        assert_eq!(second, run.item);
        run.end();
    }

    #[test]
    fn a_folder_keeps_what_is_in_it() {
        let run = Run::on(small());
        let (folder, target) = (run.look("/x"), run.look("/e"));

        let renamed = rename(&run, &folder, "z").unwrap();
        assert_eq!(file_calls(&run.phone), [info(1), handles(ROOT), set_name(1), info(1)]);
        let there = move_item(&*run.files, &renamed, &target).unwrap();

        // What was looked at below it is looked at again.
        assert_eq!(act(&run, Op::DeleteObject), Err(ZoneError::Changed));
        let items = children(&*run.files, &there).unwrap();
        assert_eq!(items.iter().map(path_of).collect::<Vec<_>>(), ["/e/z/a.jpg", "/e/z/b.jpg"]);
        run.end();
    }

    #[test]
    fn the_second_of_two_equal_names_is_removed_by_its_own_handle() {
        let run = Run::on(small().with_twin("Internal/x/a.jpg"));
        let second = run.look("/x/a (2).jpg");

        assert_eq!(remove_item(&*run.files, &second), Ok(()));

        assert_eq!(file_calls(&run.phone), [info(7), delete(7)]);
        assert!(run.holds("Internal/x/a.jpg", 2, 5));
        run.end();
    }

    #[test]
    fn the_second_of_two_equal_names_takes_the_name_it_is_listed_under() {
        let run = Run::on(small().with_twin("Internal/x/a.jpg"));
        let second = run.look("/x/a (2).jpg");
        assert!(!second.own_name);

        let own = rename(&run, &second, "a (2).jpg").unwrap();

        assert!(own.own_name && own.twins.is_empty());
        assert_eq!(file_calls(&run.phone), [info(7), handles(1), set_name(7), info(7)]);
        run.end();
    }

    #[test]
    fn the_space_follows_a_delete() {
        let mut run = Run::on(small());

        assert_eq!(act(&run, Op::DeleteObject), Ok(()));

        run.watched.until(|zones| zones[0].space.is_some_and(|space| space.free.get() == (1 << 33) + 5));
        run.end();
    }
}
