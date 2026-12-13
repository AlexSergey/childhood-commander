//! The names of a folder as a run reads them, and what each item says of the others.

use std::ffi::OsString;
use std::path::Path;

use commander_core::{CancelToken, ZoneError, ZoneFiles, ZoneItem};
use commander_testing::{Ability, FakePhone, Fault, Leftover, Node, PhoneOperation as Op};

use super::{ROOT, children, failed, file_calls, handles, info, look, names, phone};
use crate::support::{ONE, hear_all_events, plugged};

/// `x` (1) with `a.jpg` (2, 5 bytes) and `b.jpg` (3, 7 bytes).
fn small() -> FakePhone {
    phone(&[Node::Folder("x"), Node::File("x/a.jpg", 5), Node::File("x/b.jpg", 7)])
}

fn found(files: &dyn ZoneFiles, path: &str) -> Result<Option<ZoneItem>, ZoneError> {
    files.look(path.as_ref(), &CancelToken::new())
}

fn path_of(item: &ZoneItem) -> &str {
    item.path.to_str().unwrap()
}

fn texts(names: &[OsString]) -> Vec<&str> {
    names.iter().map(|name| name.to_str().unwrap()).collect()
}

mod negative {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    #[test]
    fn what_is_not_there_is_none() {
        let phone = small();
        let watched = plugged(&phone);
        let files = watched.files(ONE);

        for path in ["/nope", "/x/nope", "/nope/a.jpg", "/x/a.jpg/deeper"] {
            assert_eq!(found(&*files, path), Ok(None), "{path}");
        }
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_path_that_climbs_is_none_and_asks_nothing() {
        let phone = small();
        let watched = plugged(&phone);
        let files = watched.files(ONE);

        for path in [b"/..".as_slice(), b"/x/../x", b"x", b"", b"/x/\xFF"] {
            assert_eq!(files.look(OsStr::from_bytes(path).as_ref(), &CancelToken::new()), Ok(None));
        }
        assert_eq!(phone.calls(), []);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn an_item_of_an_earlier_connection_is_changed_and_nothing_is_sent() {
        for keeps in [false, true] {
            let phone = small();
            let mut watched = plugged(&phone);
            let files = watched.files(ONE);
            let (folder, file) = (look(&*files, "/x"), look(&*files, "/x/a.jpg"));
            let root = look(&*files, "/");
            if keeps {
                phone.keeping_handles();
            }
            watched.bus.unplug(&phone);
            watched.until_empty();
            watched.bus.plug(&phone);
            watched.until_named(&[ONE]);
            phone.forget_calls();

            // By the run that looked at them, and by another one.
            for files in [files, watched.files(ONE)] {
                assert_eq!(children(&*files, &folder), Err(ZoneError::Changed));
                assert_eq!(children(&*files, &root), Err(ZoneError::Changed));
                assert!(matches!(files.open(&file, &CancelToken::new()), Err(ZoneError::Changed)));
            }
            assert_eq!(file_calls(&phone), []);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn an_item_that_is_another_by_now_is_not_read() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, ZoneError); 5] = [
            ("renamed", |phone| phone.rename_on_phone("Internal/x/a.jpg", "A.jpg"), ZoneError::Changed),
            ("moved", |phone| phone.move_on_phone("Internal/x/a.jpg", "Internal"), ZoneError::Changed),
            // On a storage that ignores case the new file takes the old one's place.
            ("rewritten", |phone| phone.add_on_phone("Internal", Node::File("x/A.jpg", 9)), ZoneError::Changed),
            ("another kind", |phone| phone.mistake_kind("Internal/x/a.jpg"), ZoneError::Changed),
            ("gone", |phone| phone.remove_on_phone("Internal/x/a.jpg"), ZoneError::NotFound),
        ];
        for (case, meanwhile, expected) in cases {
            let phone = small().ignoring_case();
            phone.hold_events(true);
            let watched = plugged(&phone);
            let files = watched.files(ONE);
            let item = look(&*files, "/x/a.jpg");
            meanwhile(&phone);
            phone.forget_calls();

            assert_eq!(files.open(&item, &CancelToken::new()).err(), Some(expected), "{case}");

            assert_eq!(file_calls(&phone), [info(2)], "{case}");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn an_item_listed_anew_under_another_name_is_not_what_was_looked_at() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile, &str); 3] = [
            ("renamed", |phone| phone.rename_on_phone("Internal/x/a.jpg", "c.jpg"), "/x"),
            ("moved", |phone| phone.move_on_phone("Internal/x/a.jpg", "Internal"), "/"),
            ("its folder renamed", |phone| phone.rename_on_phone("Internal/x", "y"), "/"),
        ];
        for (case, meanwhile, folder) in cases {
            let phone = small();
            let mut watched = plugged(&phone);
            let files = watched.files(ONE);
            let item = look(&*files, "/x/a.jpg");
            meanwhile(&phone);
            hear_all_events(&mut watched, &phone);
            // The other panel shows it, so the tree knows it by what it is now.
            watched.source(ONE).list(folder.as_ref(), &CancelToken::new(), &mut Vec::new()).unwrap();
            phone.forget_calls();

            assert_eq!(files.open(&item, &CancelToken::new()).err(), Some(ZoneError::Changed), "{case}");

            assert_eq!(file_calls(&phone), [], "{case}");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_list_that_cannot_be_read_is_never_an_empty_folder() {
        let broken = [
            (Fault::Refuse { operation: Op::GetObjectHandles, code: 0x2002 }, failed("mtp-2002")),
            (Fault::TrailingBytes { operation: Op::GetObjectHandles }, ZoneError::Silent),
            (Fault::Malformed { operation: Op::GetObjectHandles }, ZoneError::Silent),
            (Fault::TrailingBytes { operation: Op::GetPropertyList }, ZoneError::Silent),
            (Fault::Malformed { operation: Op::GetPropertyList }, ZoneError::Silent),
        ];
        for (fault, expected) in broken {
            for lists in [false, true] {
                let phone = small();
                let watched = plugged(&phone);
                let files = watched.files(ONE);
                let folder = look(&*files, "/x");
                phone.fail(fault.clone());

                let answer =
                    if lists { children(&*files, &folder).map(drop) } else { found(&*files, "/x/c").map(drop) };

                // To look at `x/c` asks the root first.
                assert_eq!(answer, Err(expected.clone()), "{fault:?}, lists: {lists}");
                drop(files);
                watched.end(&[&phone]);
            }
        }
    }

    #[test]
    fn a_folder_of_which_nothing_is_left_is_an_error_and_never_empty() {
        let phone = phone(&[Node::File("x/a.jpg", 3)])
            .ignoring_case()
            .with_second_entry("Internal/x/a.jpg", "A.jpg")
            .with_leftover(Leftover::Unknown);
        phone.remove_on_phone("Internal/x/a.jpg");
        let watched = plugged(&phone);
        let files = watched.files(ONE);

        assert_eq!(children(&*files, &look(&*files, "/x")), Err(failed("nothing-left-of-the-folder")));
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_file_has_no_children_and_nothing_is_asked() {
        let phone = small();
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        let item = look(&*files, "/x/a.jpg");
        phone.forget_calls();

        assert_eq!(children(&*files, &item), Err(ZoneError::Changed));
        assert_eq!(file_calls(&phone), []);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_cancel_stops_between_two_names() {
        let phone = small().without(Ability::PropertyList);
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        let folder = look(&*files, "/x");
        let token = CancelToken::new();
        phone.forget_calls();
        phone.cancel_at(Op::GetObjectInfo, 0, &token);

        assert_eq!(files.children(&folder, &token), Err(ZoneError::Cancelled));

        assert_eq!(file_calls(&phone), [info(1)]);
        assert_eq!(children(&*files, &folder).map(|items| items.len()), Ok(2), "the session goes on");
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_storage_that_is_gone_is_locked_only_when_there_is_no_other() {
        for (code, others, expected) in [
            (0x2013, false, ZoneError::Locked),
            (0x2008, false, ZoneError::Locked),
            (0x2013, true, failed("store-not-available")),
            (0x2008, true, failed("mtp-2008")),
        ] {
            let phone = small();
            phone.without_events();
            let phone = if others { phone.with_storage("Card", 1, 2, &[]) } else { phone };
            let watched = plugged(&phone);
            let files = watched.files(ONE);
            phone.when(Op::GetObjectHandles, 1, |phone| phone.take_card_out("Internal"));
            phone.fail(Fault::Refuse { operation: Op::GetObjectHandles, code });

            assert_eq!(found(&*files, "/x"), Err(expected), "{code:#06x}");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    /// Looks for `/x/c.jpg` twice in one run; what was asked the second time.
    #[track_caller]
    fn asked_again(phone: &FakePhone, meanwhile: impl FnOnce(&FakePhone), hears: bool) -> Vec<(Op, Vec<u32>)> {
        let mut watched = plugged(phone);
        let files = watched.files(ONE);
        assert_eq!(found(&*files, "/x/c.jpg"), Ok(None));
        meanwhile(phone);
        if hears {
            hear_all_events(&mut watched, phone);
        }
        phone.forget_calls();

        let there = found(&*files, "/x/C.JPG").unwrap().map(|item| path_of(&item).to_owned());

        assert_eq!(there.as_deref(), Some("/x/C.jpg"));
        let asked = file_calls(phone);
        drop(files);
        watched.end(&[phone]);
        asked
    }

    #[test]
    fn a_changed_handle_list_reads_the_names_again() {
        let phone = small();
        phone.hold_events(true);
        let asked = asked_again(&phone, |phone| phone.add_on_phone("Internal", Node::File("x/C.jpg", 1)), false);

        assert_eq!(asked, [handles(ROOT), handles(1), names(1), info(4)]);
    }

    #[test]
    fn an_event_in_the_folder_reads_the_names_again() {
        let renamed = |phone: &FakePhone| phone.rename_on_phone("Internal/x/b.jpg", "C.jpg");

        let asked = asked_again(&small(), renamed, true);
        assert_eq!(asked, [handles(ROOT), handles(1), names(1), info(3)]);

        // Both were asked by their info before, and are asked again.
        let asked = asked_again(&small().without(Ability::PropertyList), renamed, true);
        assert_eq!(asked, [handles(ROOT), handles(1), info(2), info(3)]);
    }

    #[test]
    fn an_event_at_the_root_reads_its_names_again() {
        let phone = phone(&[Node::File("a.jpg", 3), Node::File("b.jpg", 5)]);
        let mut watched = plugged(&phone);
        let files = watched.files(ONE);
        assert_eq!(found(&*files, "/c.jpg"), Ok(None));
        phone.rename_on_phone("Internal/b.jpg", "C.jpg");
        hear_all_events(&mut watched, &phone);
        phone.forget_calls();

        assert_eq!(path_of(&look(&*files, "/c.jpg")), "/C.jpg");

        assert_eq!(file_calls(&phone), [handles(ROOT), info(1), info(2)]);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_name_the_panel_listed_before_is_not_believed() {
        let phone = small();
        phone.hold_events(true);
        let watched = plugged(&phone);
        watched.source(ONE).list("/x".as_ref(), &CancelToken::new(), &mut Vec::new()).unwrap();
        phone.rename_on_phone("Internal/x/b.jpg", "C.jpg");
        phone.forget_calls();
        let files = watched.files(ONE);

        assert_eq!(path_of(&look(&*files, "/x/c.jpg")), "/x/C.jpg");

        assert_eq!(file_calls(&phone), [handles(ROOT), info(1), handles(1), names(1), info(3)]);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_replug_whose_handles_keep_their_numbers_reads_the_names_again() {
        let phone = small();
        let mut watched = plugged(&phone);
        let files = watched.files(ONE);
        assert_eq!(found(&*files, "/x/c.jpg"), Ok(None));
        phone.keeping_handles();
        watched.bus.unplug(&phone);
        watched.until_empty();
        phone.rename_on_phone("Internal/x/b.jpg", "C.jpg");
        watched.bus.plug(&phone);
        watched.until_named(&[ONE]);
        phone.forget_calls();

        assert_eq!(path_of(&look(&*files, "/x/c.jpg")), "/x/C.jpg");

        // All of it anew: the tree went with its session too.
        assert_eq!(file_calls(&phone), [handles(ROOT), info(1), handles(1), names(1), info(3)]);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn another_run_reads_the_names_again() {
        let phone = small();
        let watched = plugged(&phone);
        assert_eq!(found(&*watched.files(ONE), "/x/c.jpg"), Ok(None));
        phone.forget_calls();

        assert_eq!(found(&*watched.files(ONE), "/x/c.jpg"), Ok(None));

        assert_eq!(file_calls(&phone), [handles(ROOT), info(1), handles(1), names(1)]);
        watched.end(&[&phone]);
    }

    #[test]
    fn of_a_phone_that_tells_no_change_the_names_are_read_at_each_question() {
        let phone = small().without_change_events();
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        assert_eq!(found(&*files, "/x/c.jpg"), Ok(None));
        // Its handle stays, and nobody says so.
        phone.rename_on_phone("Internal/x/b.jpg", "C.jpg");
        phone.forget_calls();

        assert_eq!(path_of(&look(&*files, "/x/c.jpg")), "/x/C.jpg");

        assert_eq!(file_calls(&phone), [handles(ROOT), info(1), handles(1), names(1), info(3)]);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn of_such_a_phone_the_folders_on_the_way_are_read_once_in_a_run() {
        let phone = phone(&[Node::File("x/y/a.jpg", 5), Node::File("b.jpg", 7)]).without_change_events();
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        assert_eq!(found(&*files, "/x/y/c.jpg"), Ok(None));
        phone.forget_calls();

        assert_eq!(found(&*files, "/x/y/c.jpg"), Ok(None));

        // Each is asked whether it is still itself: no event would say so.
        assert_eq!(file_calls(&phone), [handles(ROOT), info(1), handles(1), info(2), handles(2), names(2)]);
        phone.rename_on_phone("Internal/x", "z");
        assert_eq!(found(&*files, "/x/y/c.jpg"), Err(ZoneError::Changed), "it is another folder now");
        assert_eq!(found(&*files, "/x/y/c.jpg"), Ok(None));
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn one_that_is_gone_does_not_hide_the_other_of_its_name() {
        // `X` (1) and `x` (3), the names of which are one; so are those of `x/a.jpg` (4) and `x/A.jpg` (5).
        let nodes = [Node::File("X/q", 1), Node::File("x/a.jpg", 5), Node::File("x/A.jpg", 7)];
        let phone = phone(&nodes).without_change_events();
        phone.hold_events(true);
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        // The names are read by the list; then the first one goes, before its info is asked.
        phone.when(Op::GetObjectInfo, 3, |phone| phone.remove_on_phone("Internal/x/a.jpg"));
        assert_eq!(path_of(&look(&*files, "/x/a.JPG")), "/x/A.jpg");

        // A folder on the way too.
        phone.when(Op::GetObjectInfo, 1, |phone| phone.remove_on_phone("Internal/X"));
        assert_eq!(path_of(&look(&*files, "/X/A.jpg")), "/x/A.jpg");
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn at_the_root_and_without_the_lists_each_name_is_asked_by_its_info() {
        for refused in [false, true] {
            let phone = if refused { small() } else { small().without(Ability::PropertyList) };
            let watched = plugged(&phone);
            let files = watched.files(ONE);
            if refused {
                phone.fail(Fault::Refuse { operation: Op::GetPropertyList, code: 0x2002 });
            }

            assert_eq!(path_of(&look(&*files, "/x/a.jpg")), "/x/a.jpg");

            let list = refused.then(|| names(1));
            let before = [handles(ROOT), info(1), handles(1)];
            // The item's own info is one of them.
            let expected: Vec<_> = before.into_iter().chain(list).chain([info(2), info(3)]).collect();
            assert_eq!(file_calls(&phone), expected);
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn names_that_are_none_are_one_with_no_other() {
        let phone = phone(&[Node::File("a", 1), Node::File("b", 2), Node::File("Object 2", 3)])
            .with_raw_name("Internal/a", &[])
            .with_raw_name("Internal/b", &[]);
        let watched = plugged(&phone);
        let files = watched.files(ONE);

        let items = children(&*files, &look(&*files, "/")).unwrap();

        let paths: Vec<&str> = items.iter().map(path_of).collect();
        assert_eq!(paths, ["/Object 1", "/Object 2", "/Object 2 (2)"]);
        for item in &items {
            assert_eq!((&item.one_file_with, &item.twins), (&vec![], &vec![]), "{}", item.path.display());
        }
        assert_eq!(items.iter().map(|item| item.own_name).collect::<Vec<_>>(), [false, false, false]);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn two_names_or_two_numbers_are_two_places() {
        let phone = phone(&[Node::Folder("x"), Node::File("x/a", 1), Node::File("x/b", 2), Node::File("a", 3)])
            .with_twin("Internal/x/a")
            .with_twin("Internal/x/a");
        let units: Vec<u16> = "p/q".encode_utf16().collect();
        let phone = phone.with_raw_name("Internal/x/a", &units).with_raw_name("Internal/x/a", &units);
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        let (one, other) = (look(&*files, "/x/Object 2"), look(&*files, "/x/Object 5"));
        let (deep, flat, next) = (look(&*files, "/x/a"), look(&*files, "/a"), look(&*files, "/x/b"));
        phone.forget_calls();

        for (one, other) in [(&one, &other), (&deep, &flat), (&deep, &next), (&one, &deep)] {
            assert!(!files.same_place(one, other), "{} and {}", one.path.display(), other.path.display());
        }
        assert_eq!(phone.calls(), [], "nothing is asked");
        drop(files);
        watched.end(&[&phone]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn two_paths_are_one_by_the_phones_rule_whatever_is_listed() {
        let phone = small();
        let composed = |name: &str| name.replace("e\u{301}", "\u{e9}");
        let bus = commander_testing::FakeUsbBus::new();
        let rules = commander_mtp::HostRules { composed, ..crate::support::rules() };
        let mut watched = crate::support::Watched::with_rules(&bus, rules);
        watched.bus.plug(&phone);
        watched.until(|zones| zones.iter().any(|zone| zone.space.is_some()));
        let files = watched.files(ONE);
        phone.forget_calls();

        let same = |one: &str, other: &str| files.path_key(Path::new(one)) == files.path_key(Path::new(other));
        assert!(same("/new/r\u{e9}", "/NEW/Re\u{301}"));
        for (one, other) in [("/new/a", "/new/b"), ("/new/a", "/a"), ("/new", "/new/a"), ("/new", "new")] {
            assert!(!same(one, other), "{one} {other}");
        }
        assert_eq!(phone.calls(), [], "nothing is asked");
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn the_names_are_read_once_in_a_run() {
        let phone = small();
        let watched = plugged(&phone);
        let files = watched.files(ONE);

        for name in ["/x/c.jpg", "/x/d.jpg"] {
            assert_eq!(found(&*files, name), Ok(None));
        }

        // The second time the handles alone.
        let first = [handles(ROOT), info(1), handles(1), names(1)];
        assert_eq!(file_calls(&phone), [&first[..], &[handles(ROOT), handles(1)]].concat());
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn an_event_elsewhere_reads_nothing_again() {
        let phone = phone(&[Node::File("x/a.jpg", 5), Node::File("y/b.jpg", 7)]);
        let mut watched = plugged(&phone);
        let files = watched.files(ONE);
        assert_eq!(found(&*files, "/x/c.jpg"), Ok(None));
        phone.rename_on_phone("Internal/y/b.jpg", "c.jpg");
        hear_all_events(&mut watched, &phone);
        phone.forget_calls();

        assert_eq!(found(&*files, "/x/c.jpg"), Ok(None));

        assert_eq!(file_calls(&phone), [handles(ROOT), handles(1)]);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn children_ask_each_object_once() {
        for (ability, list) in [(None, Some(names(1))), (Some(Ability::PropertyList), None)] {
            let phone = small();
            let phone = ability.into_iter().fold(phone, FakePhone::without);
            let watched = plugged(&phone);
            let files = watched.files(ONE);
            let folder = look(&*files, "/x");
            phone.forget_calls();

            let items = children(&*files, &folder).unwrap();

            let said: Vec<(&str, u64)> = items.iter().map(|item| (path_of(item), item.size.get())).collect();
            assert_eq!(said, [("/x/a.jpg", 5), ("/x/b.jpg", 7)]);
            let expected: Vec<_> = [info(1), handles(1)].into_iter().chain(list).chain([info(2), info(3)]).collect();
            assert_eq!(file_calls(&phone), expected);
            phone.forget_calls();
            assert_eq!(children(&*files, &folder).as_ref(), Ok(&items));
            assert_eq!(file_calls(&phone), [info(1), handles(1)], "and knows them the second time");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn two_entries_of_one_file_name_each_other() {
        let phone = phone(&[Node::File("a.jpg", 3), Node::File("b.jpg", 4)])
            .ignoring_case()
            .with_second_entry("Internal/a.jpg", "A.jpg");
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        let others = |path: &str| {
            let item = look(&*files, path);
            assert!(item.twins.is_empty() && item.own_name, "{path}");
            texts(&item.one_file_with).join(" ")
        };

        assert_eq!(
            (others("/a.jpg"), others("/A.jpg"), others("/b.jpg")),
            ("A.jpg".into(), "a.jpg".into(), String::new())
        );
        phone.add_second_entry("Internal/a.jpg", "a.JPG");
        assert_eq!((others("/a.jpg"), others("/a.JPG")), ("A.jpg a.JPG".into(), "a.jpg A.jpg".into()));
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn twins_name_each_other() {
        let phone = phone(&[Node::File("a.jpg", 3)]).with_twin("Internal/a.jpg").with_twin("Internal/a.jpg");
        let watched = plugged(&phone);
        let files = watched.files(ONE);

        let items = children(&*files, &look(&*files, "/")).unwrap();

        let twins: Vec<(&str, Vec<&str>)> = items.iter().map(|item| (path_of(item), texts(&item.twins))).collect();
        assert_eq!(
            twins,
            [
                ("/a.jpg", vec!["a (2).jpg", "a (3).jpg"]),
                ("/a (2).jpg", vec!["a.jpg", "a (3).jpg"]),
                ("/a (3).jpg", vec!["a.jpg", "a (2).jpg"]),
            ]
        );
        assert!(items.iter().all(|item| item.one_file_with.is_empty()));
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_numbered_item_has_not_its_own_name() {
        let phone = phone(&[Node::File("x/a.jpg", 3)]).with_twin("Internal/x/a.jpg");
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        assert!(look(&*files, "/x/a.jpg").own_name && !look(&*files, "/x/a (2).jpg").own_name);

        phone.remove_on_phone("Internal/x/a.jpg");

        let second = look(&*files, "/x/a (2).jpg");
        assert_eq!((second.own_name, second.twins.len()), (false, 0), "it keeps its number");
        // And stands in the way of the name that looks free.
        assert_eq!(look(&*files, "/x/a.jpg"), second);
        assert_eq!(look(&*files, "/x/A.jpg"), second);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_folder_of_equal_names_is_numbered_as_the_panel_lists_it() {
        // The list of the names does not say that they are folders.
        let phone = phone(&[Node::Folder("x/a.b"), Node::Folder("x/a.b"), Node::File("x/c", 1)]);
        let watched = plugged(&phone);
        let files = watched.files(ONE);

        assert_eq!(path_of(&look(&*files, "/x/a.b (2)")), "/x/a.b (2)");

        let mut entries: Vec<commander_core::Entry> = Vec::new();
        watched.source(ONE).list("/x".as_ref(), &CancelToken::new(), &mut entries).unwrap();
        assert_eq!(entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["a.b", "a.b (2)", "c"]);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn two_paths_of_one_folder_are_one_place() {
        let phone = phone(&[
            Node::File("Camera/x", 1),
            Node::File("camera/x", 2),
            Node::Folder("Camera"),
            Node::File("Camera/y", 4),
        ]);
        // The third folder has exactly the first one's name.
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        let (one, other) = (look(&*files, "/Camera/x"), look(&*files, "/camera/x"));
        let (first, twin) = (look(&*files, "/Camera"), look(&*files, "/Camera (2)"));
        phone.forget_calls();

        assert!(files.same_place(&one, &one) && files.same_place(&one, &other));
        assert!(files.same_place(&first, &twin), "by the phone's own names, not by the numbered one");
        assert_eq!(phone.calls(), [], "nothing is asked");
        drop(files);
        watched.end(&[&phone]);
    }
}
