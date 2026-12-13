//! A phone's storages listed as folders, through the zones' sources.

use std::collections::BTreeSet;
use std::time::Instant;

use commander_core::{CancelToken, Entry, SourceError};
use commander_testing::{Ability, FakePhone, Node, PhoneOperation as Op};

use crate::support::{ONE, Watched, hear_all_events, operations, plugged};

/// The phone `One` with one storage that holds `nodes`.
fn phone(nodes: &[Node<'_>]) -> FakePhone {
    FakePhone::new("One").with_storage("Internal", 1 << 33, 1 << 34, nodes)
}

/// `DCIM` (1), `DCIM/b.jpg` (2, 5 bytes), `DCIM/c.jpg` (3, 7 bytes) and `a.jpg` (4, 3 bytes).
fn small() -> FakePhone {
    phone(&[Node::Folder("DCIM"), Node::File("DCIM/b.jpg", 5), Node::File("DCIM/c.jpg", 7), Node::File("a.jpg", 3)])
}

/// `DCIM` (1) with `count` files, `DCIM/000.jpg` (2) the first of them.
fn many(count: usize) -> FakePhone {
    with_many(FakePhone::new("One"), count)
}

fn with_many(phone: FakePhone, count: usize) -> FakePhone {
    let files: Vec<String> = (0..count).map(|number| format!("DCIM/{number:03}.jpg")).collect();
    let nodes: Vec<Node<'_>> =
        std::iter::once(Node::Folder("DCIM")).chain((0..).zip(&files).map(|(at, path)| Node::File(path, at))).collect();
    phone.with_storage("Internal", 1 << 33, 1 << 34, &nodes)
}

/// Lists `folder` of the zone `zone` as a panel does.
#[track_caller]
fn list_in(watched: &Watched, zone: &str, folder: &str) -> Result<Vec<Entry>, SourceError> {
    let mut entries = Vec::new();
    watched.source(zone).list(folder.as_ref(), &CancelToken::new(), &mut entries)?;
    Ok(entries)
}

#[track_caller]
fn list(watched: &Watched, folder: &str) -> Result<Vec<Entry>, SourceError> {
    list_in(watched, ONE, folder)
}

/// The names and the sizes in the order they came.
#[track_caller]
fn listed(watched: &Watched, folder: &str) -> Vec<(String, u64)> {
    let entries = list(watched, folder).unwrap();
    entries.into_iter().map(|entry| (entry.name, entry.size)).collect()
}

fn said(entries: &[(&str, u64)]) -> Vec<(String, u64)> {
    entries.iter().map(|(name, size)| ((*name).to_owned(), *size)).collect()
}

/// The first parameter of each `operation` since the calls were forgotten.
fn asked(phone: &FakePhone, operation: Op) -> Vec<u32> {
    phone.calls().iter().filter(|call| call.operation == operation).map(|call| call.parameters[0]).collect()
}

mod negative {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use commander_core::{EntryKind, ListingSink, ZoneState};
    use commander_testing::{Fault, Leftover};

    use super::*;

    #[test]
    fn a_missing_folder_is_not_found() {
        let phone = small();
        let watched = plugged(&phone);

        for folder in ["/nope", "/DCIM/nope", "/DCIM/nope/deeper", "/dcim"] {
            assert_eq!(list(&watched, folder), Err(SourceError::NotFound), "{folder}");
        }
        watched.end(&[&phone]);
    }

    #[test]
    fn a_folder_deleted_since_it_was_listed_is_not_found() {
        let phone = small();
        let watched = plugged(&phone);
        list(&watched, "/DCIM").unwrap();
        phone.hold_events(true);

        phone.remove_on_phone("Internal/DCIM");
        assert_eq!(list(&watched, "/DCIM"), Err(SourceError::NotFound));

        // Made again under another handle, no event heard: the old one does not stand in its way.
        phone.add_on_phone("Internal", Node::File("DCIM/new.jpg", 9));
        assert_eq!(listed(&watched, "/DCIM"), said(&[("new.jpg", 9)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_file_is_not_a_folder() {
        let phone = small();
        let watched = plugged(&phone);

        for folder in ["/a.jpg", "/a.jpg/deeper", "/DCIM/b.jpg"] {
            assert_eq!(list(&watched, folder), Err(SourceError::NotAFolder), "{folder}");
        }
        watched.end(&[&phone]);
    }

    #[test]
    fn a_path_that_climbs_is_not_found_and_asks_nothing() {
        let phone = small();
        let watched = plugged(&phone);

        for folder in [b"/..".as_slice(), b"/DCIM/..", b"/DCIM/../DCIM", b"../DCIM", b"DCIM", b"", b"/DCIM/\xFF"] {
            let folder = Path::new(OsStr::from_bytes(folder));
            let answer = watched.source(ONE).list(folder, &CancelToken::new(), &mut Vec::new());

            assert_eq!(answer, Err(SourceError::NotFound), "{}", folder.display());
        }
        assert_eq!(operations(&phone), []);
        watched.end(&[&phone]);
    }

    /// Lists `DCIM` of a phone that `fault` happens to, in the folder's handles, an object's info and a property list.
    fn assert_fails_by(fault: impl Fn(Op) -> Fault, expected: SourceError, build: impl Fn(FakePhone) -> FakePhone) {
        for operation in [Op::GetObjectHandles, Op::GetObjectInfo, Op::GetPropertyList] {
            let count = if operation == Op::GetPropertyList { 200 } else { 3 };
            let phone = with_many(build(FakePhone::new("One")), count);
            let watched = plugged(&phone);
            phone.fail_at(if operation == Op::GetPropertyList { 2 } else { 1 }, fault(operation));
            let mut entries = Vec::new();

            let answer = watched.source(ONE).list("/DCIM".as_ref(), &CancelToken::new(), &mut entries);

            assert_eq!((answer, entries), (Err(expected), Vec::new()), "{operation:?}");
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn unplugged_while_listing_is_gone() {
        let unplugged = |operation| Fault::UnplugAfter { operation, bytes: 4 };
        assert_fails_by(unplugged, SourceError::Gone, |phone| phone);
    }

    #[test]
    fn unplugged_as_failed_while_listing_is_gone() {
        let unplugged = |operation| Fault::UnplugAfter { operation, bytes: 4 };
        assert_fails_by(unplugged, SourceError::Gone, FakePhone::leaving_as_failed);
    }

    #[test]
    fn a_phone_that_stops_answering_is_silent() {
        assert_fails_by(|operation| Fault::Silent { operation }, SourceError::Silent, |phone| phone);
    }

    #[test]
    fn a_malformed_answer_is_silent() {
        assert_fails_by(|operation| Fault::Malformed { operation }, SourceError::Silent, |phone| phone);
    }

    #[test]
    fn a_broken_handle_list_is_silent_and_never_an_empty_folder() {
        let phone = small();
        let watched = plugged(&phone);
        phone.fail(Fault::TrailingBytes { operation: Op::GetObjectHandles });

        assert_eq!(list(&watched, "/"), Err(SourceError::Silent));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_refusal_is_said_by_its_code() {
        for (code, expected) in [
            (0x2009, SourceError::NotFound),
            (0x201A, SourceError::NotFound),
            (0x200F, SourceError::PermissionDenied),
            (0x2002, SourceError::Failed),
        ] {
            let phone = small();
            let watched = plugged(&phone);
            phone.fail(Fault::Refuse { operation: Op::GetObjectHandles, code });

            assert_eq!(list(&watched, "/"), Err(expected), "{code:#06x}");
            assert_eq!(list(&watched, "/").map(|entries| entries.len()), Ok(2), "the session goes on");
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_phone_whose_storages_are_all_gone_while_listing_is_locked() {
        let phone = small();
        // Only the listing can tell of it.
        phone.without_events();
        let mut watched = plugged(&phone);
        phone.when(Op::GetObjectHandles, 1, |phone| phone.take_card_out("Internal"));

        assert_eq!(list(&watched, "/"), Err(SourceError::Locked));

        let zones = watched.until_named(&["One"]);
        assert_eq!(zones[0].state, ZoneState::Locked);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_storage_that_is_gone_among_others_is_not_found() {
        let phone = small().with_storage("Card", 1, 2, &[]);
        phone.without_events();
        let mut watched = plugged(&phone);
        phone.when(Op::GetObjectHandles, 1, |phone| phone.take_card_out("Card"));

        assert_eq!(list_in(&watched, "One — Card", "/"), Err(SourceError::NotFound));

        watched.until_named(&[ONE]);
        assert!(watched.never(ZoneState::Locked));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_refused_storage_that_is_still_listed_fails_and_the_phone_stays_ready() {
        for code in [0x2008, 0x2013] {
            let phone = small();
            let watched = plugged(&phone);
            phone.fail(Fault::Refuse { operation: Op::GetObjectHandles, code });

            assert_eq!(list(&watched, "/"), Err(SourceError::Failed), "{code:#06x}");

            assert_eq!(list(&watched, "/").map(|entries| entries.len()), Ok(2));
            assert_eq!(watched.bus.opened(&phone), 1, "the session goes on");
            assert!(watched.never(ZoneState::Locked));
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_cancel_stops_between_two_objects_and_keeps_nothing() {
        let phone = many(5);
        let watched = plugged(&phone);
        list(&watched, "/").unwrap();
        phone.forget_calls();
        let (token, mut entries) = (CancelToken::new(), Vec::new());
        phone.cancel_at(Op::GetObjectInfo, 0, &token);

        let answer = watched.source(ONE).list("/DCIM".as_ref(), &token, &mut entries);

        assert_eq!((answer, entries), (Err(SourceError::Cancelled), Vec::new()));
        assert_eq!(operations(&phone), [Op::GetObjectHandles, Op::GetObjectInfo]);
        phone.forget_calls();
        assert_eq!(listed(&watched, "/DCIM").len(), 5);
        assert_eq!(asked(&phone, Op::GetObjectInfo).len(), 5, "nothing was kept");
        watched.end(&[&phone]);
    }

    #[test]
    fn a_cancelled_listing_asks_nothing() {
        let phone = small();
        let watched = plugged(&phone);
        let token = CancelToken::new();
        token.cancel();

        let answer = watched.source(ONE).list("/DCIM".as_ref(), &token, &mut Vec::new());

        assert_eq!((answer, operations(&phone)), (Err(SourceError::Cancelled), vec![]));
        watched.end(&[&phone]);
    }

    #[test]
    fn an_object_deleted_while_listing_is_left_out() {
        let phone = small();
        let watched = plugged(&phone);
        list(&watched, "/").unwrap();
        phone.when(Op::GetObjectInfo, 2, |phone| phone.remove_on_phone("Internal/DCIM/c.jpg"));

        assert_eq!(listed(&watched, "/DCIM"), said(&[("b.jpg", 5)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_handle_whose_file_is_gone_is_left_out() {
        for (leftover, expected) in [
            (Leftover::Unknown, vec![("b.jpg", 5)]),
            (Leftover::StillListed, vec![("b.jpg", 5), ("A.jpg", 3)]),
            (Leftover::Refused, vec![("b.jpg", 5), ("A.jpg", 0)]),
        ] {
            let phone = phone(&[Node::File("a.jpg", 3), Node::File("b.jpg", 5)])
                .ignoring_case()
                .with_second_entry("Internal/a.jpg", "A.jpg")
                .with_leftover(leftover);
            phone.remove_on_phone("Internal/a.jpg");
            let watched = plugged(&phone);

            assert_eq!(listed(&watched, "/"), said(&expected), "{leftover:?}");
            if expected.len() == 2 {
                assert_eq!(list(&watched, "/A.jpg"), Err(SourceError::NotAFolder));
            }
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_folder_of_which_nothing_is_left_is_an_error_and_never_empty() {
        type Meanwhile = fn(&FakePhone);
        let cases: [(&str, Meanwhile); 3] = [
            ("its folder deleted", |phone| phone.remove_on_phone("Internal/x")),
            ("moved into another folder", |phone| phone.move_on_phone("Internal/x/a.jpg", "Internal/y")),
            ("moved to the root", |phone| phone.move_on_phone("Internal/x/a.jpg", "Internal")),
        ];
        for (case, meanwhile) in cases {
            let phone = phone(&[Node::File("x/a.jpg", 3), Node::Folder("y")]);
            let watched = plugged(&phone);
            list(&watched, "/").unwrap();
            phone.when(Op::GetObjectInfo, 1, meanwhile);

            assert_eq!(list(&watched, "/x"), Err(SourceError::Failed), "{case}");
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_root_whose_only_handle_is_not_known_is_an_error_each_time() {
        let phone = phone(&[Node::File("a.jpg", 3)])
            .ignoring_case()
            .with_second_entry("Internal/a.jpg", "A.jpg")
            .with_leftover(Leftover::Unknown);
        phone.remove_on_phone("Internal/a.jpg");
        let watched = plugged(&phone);

        assert_eq!(list(&watched, "/"), Err(SourceError::Failed));
        assert_eq!(list(&watched, "/"), Err(SourceError::Failed), "no empty folder was kept");
        watched.end(&[&phone]);
    }

    #[test]
    fn an_object_of_another_storage_is_not_listed() {
        let phone = phone(&[Node::File("a.jpg", 3), Node::File("b.jpg", 5)]).with_storage("Card", 100, 200, &[]);
        let watched = plugged(&phone);
        // At both roots the parent is 0: the storage alone tells them apart.
        phone.when(Op::GetObjectInfo, 1, |phone| phone.move_on_phone("Internal/a.jpg", "Card"));

        assert_eq!(listed(&watched, "/"), said(&[("b.jpg", 5)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn an_object_moved_away_while_the_property_lists_are_read_is_left_out() {
        for nth in 1..=4 {
            let phone = many(200);
            let watched = plugged(&phone);
            phone.when(Op::GetPropertyList, nth, |phone| phone.move_on_phone("Internal/DCIM/007.jpg", "Internal"));

            let entries = list(&watched, "/DCIM").unwrap();

            assert!(entries.len() == 199 && entries.iter().all(|entry| entry.name != "007.jpg"), "list {nth}");
            watched.end(&[&phone]);
        }
    }

    /// Cancels its token at the first page.
    struct Enough(CancelToken, Vec<usize>);

    impl ListingSink for Enough {
        fn page(&mut self, entries: Vec<Entry>) {
            self.1.push(entries.len());
            self.0.cancel();
        }
    }

    #[test]
    fn a_cancel_between_two_pages_gives_no_more_and_asks_nothing_twice() {
        let phone = many(130);
        let watched = plugged(&phone);
        let token = CancelToken::new();
        let mut sink = Enough(token.clone(), Vec::new());

        let answer = watched.source(ONE).list("/DCIM".as_ref(), &token, &mut sink);

        assert_eq!((answer, sink.1), (Err(SourceError::Cancelled), vec![64]));
        phone.forget_calls();
        assert_eq!(listed(&watched, "/DCIM").len(), 130);
        assert_eq!(operations(&phone), [Op::GetObjectHandles], "the phone had said it all");
        watched.end(&[&phone]);
    }

    #[test]
    fn on_a_phone_that_tells_no_change_every_listing_reads_anew() {
        let phone = phone(&[Node::File("a.jpg", 3)]).with_twin("Internal/a.jpg").without_change_events();
        let watched = plugged(&phone);
        assert_eq!(listed(&watched, "/"), said(&[("a.jpg", 3), ("a (2).jpg", 7)]));

        phone.rename_on_phone("Internal/a.jpg", "b.jpg");

        assert_eq!(listed(&watched, "/"), said(&[("b.jpg", 3), ("a (2).jpg", 7)]), "and a number stays");
        watched.end(&[&phone]);
    }

    #[test]
    fn a_file_renamed_on_the_phone_is_listed_anew_once_its_event_came() {
        let phone = phone(&[Node::File("a.jpg", 3)]);
        let mut watched = plugged(&phone);
        assert_eq!(listed(&watched, "/"), said(&[("a.jpg", 3)]));
        phone.hold_events(true);

        phone.rename_on_phone("Internal/a.jpg", "b.jpg");
        assert_eq!(listed(&watched, "/"), said(&[("a.jpg", 3)]), "a listing asks only for new handles");

        phone.hold_events(false);
        hear_all_events(&mut watched, &phone);
        assert_eq!(listed(&watched, "/"), said(&[("b.jpg", 3)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn each_of_several_joined_events_is_heard() {
        let nodes = ["a", "b", "c", "d"].map(|name| Node::File(name, 3));
        let phone = phone(&nodes).joining_events();
        let mut watched = plugged(&phone);
        listed(&watched, "/");
        phone.hold_events(true);
        for (name, new) in [("a", "1"), ("b", "2"), ("c", "3"), ("d", "4")] {
            phone.rename_on_phone(&format!("Internal/{name}"), new);
        }

        phone.hold_events(false);
        hear_all_events(&mut watched, &phone);

        assert_eq!(listed(&watched, "/"), said(&[("1", 3), ("2", 3), ("3", 3), ("4", 3)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_name_with_a_slash_never_names_a_path() {
        let name: Vec<u16> = "x/../DCIM".encode_utf16().collect();
        let phone = small().with_raw_name("Internal/a.jpg", &name);
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/"), said(&[("DCIM", 0), ("Object 4", 3)]));
        assert_eq!(list(&watched, "/x"), Err(SourceError::NotFound));
        watched.end(&[&phone]);
    }

    #[test]
    fn an_empty_name_and_two_dots_are_objects_by_number() {
        let nodes = [Node::File("a", 1), Node::File("b", 2), Node::File("c", 3)];
        let phone = phone(&nodes)
            .with_raw_name("Internal/a", &[])
            .with_raw_name("Internal/b", &[0x2E, 0x2E])
            .with_raw_name("Internal/c", &[0x2E]);
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/"), said(&[("Object 1", 1), ("Object 2", 2), ("Object 3", 3)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_replug_forgets_every_handle() {
        let phone = small();
        let mut watched = plugged(&phone);
        list(&watched, "/DCIM").unwrap();

        watched.bus.unplug(&phone);
        watched.until_empty();
        watched.bus.plug(&phone);
        watched.until_named(&[ONE]);
        phone.forget_calls();

        assert_eq!(listed(&watched, "/DCIM"), said(&[("b.jpg", 5), ("c.jpg", 7)]));
        assert_eq!(asked(&phone, Op::GetObjectInfo), [2, 5, 3, 4], "by the new handles, each asked again");
        watched.end(&[&phone]);
    }

    #[test]
    fn a_source_of_a_phone_that_left_says_gone() {
        let phone = small();
        let mut watched = plugged(&phone);
        let source = watched.source(ONE);
        watched.bus.unplug(&phone);
        watched.until_empty();

        assert_eq!(source.list("/".as_ref(), &CancelToken::new(), &mut Vec::new()), Err(SourceError::Gone));
        watched.end(&[&phone]);
    }

    #[test]
    fn zero_is_never_asked_as_a_parent() {
        // The fake breaks a test that asks so (`assert_kept`, at the end of each one here); this one looks itself.
        let phone = small();
        let watched = plugged(&phone);
        for folder in ["/", "/DCIM", "/nope", "/a.jpg"] {
            let _ = list(&watched, folder);
        }

        let calls = phone.calls();
        let mut parents = calls.iter().filter(|call| call.operation == Op::GetObjectHandles);
        assert!(parents.clone().count() == 3 && parents.all(|call| call.parameters[2] != 0));
        watched.end(&[&phone]);
    }

    #[test]
    fn listing_writes_nothing_and_reads_no_content() {
        let phone = many(200).with_storage("Card", 5, 9, &[Node::File("x/y.mp4", 5 << 30)]);
        let watched = plugged(&phone);
        for (zone, folder) in [(ONE, "/"), (ONE, "/DCIM"), ("One — Card", "/x")] {
            list_in(&watched, zone, folder).unwrap();
        }

        let sent: BTreeSet<Op> = operations(&phone).into_iter().collect();
        let allowed =
            [Op::GetStorageInfo, Op::GetObjectHandles, Op::GetObjectInfo, Op::GetPropertyValue, Op::GetPropertyList];
        assert_eq!(sent, BTreeSet::from(allowed));
        watched.end(&[&phone]);
    }

    #[test]
    fn the_space_stays_when_it_is_refused() {
        let phone = phone(&[Node::File("a.jpg", 3)]);
        let watched = plugged(&phone);
        let before = watched.list();
        phone.fail(Fault::Refuse { operation: Op::GetStorageInfo, code: 0x2002 });

        assert_eq!(listed(&watched, "/"), said(&[("a.jpg", 3)]));

        assert_eq!(watched.list(), before);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_phone_that_cannot_rename_says_no_such_ability() {
        use commander_core::{Capabilities, Capability};
        let (able, unable) = (small(), small().without(Ability::Rename));
        for (phone, expected) in [
            (unable, Capabilities::none()),
            (able, Capabilities::new(&[Capability::Rename, Capability::PartialWrites])),
        ] {
            let watched = plugged(&phone);
            assert_eq!(watched.source(ONE).capabilities(), expected);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_handle_gone_from_a_list_is_asked_by_its_info() {
        let phone = many(200);
        let watched = plugged(&phone);
        list(&watched, "/").unwrap();
        phone.forget_calls();
        phone.when(Op::GetPropertyList, 2, |phone| phone.remove_on_phone("Internal/DCIM/007.jpg"));

        assert_eq!(list(&watched, "/DCIM").unwrap().len(), 199);

        assert_eq!(asked(&phone, Op::GetObjectInfo), [9]);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_hidden_name_is_hidden_and_a_folder_has_no_size() {
        let phone = phone(&[Node::File(".thumbs/x", 4)]);
        let watched = plugged(&phone);

        let entries = list(&watched, "/").unwrap();

        assert_eq!((entries.len(), entries[0].kind, entries[0].size), (1, EntryKind::Folder, 0));
        assert!(entries[0].hidden);
        watched.end(&[&phone]);
    }
}

mod positive {
    use commander_core::{ListingSink, Timestamp};
    use commander_testing::Fault;

    use super::*;

    /// 2026-01-02 03:04:05 UTC, every node's date.
    const DATE: u64 = 1_767_323_045;

    #[test]
    fn lists_a_storage_root_and_a_folder_below() {
        let phone = phone(&[Node::File("DCIM/Camera/a.jpg", 5), Node::File("b.txt", 3)]);
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/"), said(&[("DCIM", 0), ("b.txt", 3)]));
        assert_eq!(listed(&watched, "/DCIM/Camera"), said(&[("a.jpg", 5)]));
        assert_eq!(listed(&watched, "/DCIM/Camera/"), said(&[("a.jpg", 5)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn an_empty_folder_is_empty() {
        let phone = phone(&[Node::Folder("x")]).with_storage("Card", 1, 2, &[]);
        let watched = plugged(&phone);

        assert_eq!(list(&watched, "/x"), Ok(Vec::new()));
        assert_eq!(list_in(&watched, "One — Card", "/"), Ok(Vec::new()));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_phone_that_says_no_storage_in_its_infos_is_listed() {
        let phone = small().without_storages_in_infos();
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/"), said(&[("DCIM", 0), ("a.jpg", 3)]));
        assert_eq!(listed(&watched, "/DCIM"), said(&[("b.jpg", 5), ("c.jpg", 7)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn two_handles_of_one_file_are_both_listed() {
        let phone = phone(&[Node::File("a.jpg", 3)]).ignoring_case().with_second_entry("Internal/a.jpg", "A.jpg");
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/"), said(&[("a.jpg", 3), ("A.jpg", 3)]));
        watched.end(&[&phone]);
    }

    /// `DCIM` of the same phone by the property lists and by the infos.
    fn both_ways(build: impl Fn(FakePhone) -> FakePhone) -> [Vec<Entry>; 2] {
        [false, true].map(|by_infos| {
            let phone = with_many(build(FakePhone::new("One")), 199);
            phone.add_on_phone("Internal", Node::File("DCIM/film.mp4", 5 << 30));
            phone.add_on_phone("Internal", Node::File("DCIM/deeper/x", 5));
            phone.add_twin("Internal/DCIM/003.jpg");
            let phone = if by_infos { phone.without(Ability::PropertyList) } else { phone };
            let watched = plugged(&phone);

            let entries = list(&watched, "/DCIM").unwrap();

            let (lists, infos) = (asked(&phone, Op::GetPropertyList).len(), asked(&phone, Op::GetObjectInfo).len());
            // The info of `DCIM` itself comes first.
            assert_eq!((lists, infos), if by_infos { (0, 203) } else { (4, 1) });
            watched.end(&[&phone]);
            entries
        })
    }

    #[test]
    fn both_ways_list_the_same() {
        let [by_lists, by_infos] = both_ways(|phone| phone);

        assert_eq!(by_lists, by_infos);
        assert_eq!(by_lists.len(), 202);
    }

    #[test]
    fn a_phone_like_the_first_is_listed_the_same_both_ways() {
        let [by_lists, by_infos] = both_ways(FakePhone::like_the_first);

        assert_eq!(by_lists, by_infos);
        assert_eq!(by_lists.len(), 202);
    }

    #[test]
    fn the_folders_own_entry_is_no_child() {
        for phone in [many(200), with_many(FakePhone::new("One").like_the_first(), 200)] {
            let watched = plugged(&phone);

            let entries = list(&watched, "/DCIM").unwrap();

            assert_eq!(asked(&phone, Op::GetPropertyList), [1; 4]);
            assert!(entries.len() == 200 && entries.iter().all(|entry| entry.name != "DCIM"));
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_root_and_a_folder_of_fewer_go_by_the_infos() {
        let names: Vec<String> = (0..200).map(|number| format!("{number}.jpg")).collect();
        let root: Vec<Node<'_>> = names.iter().map(|name| Node::File(name, 1)).collect();
        for (phone, folder) in [(phone(&root), "/"), (many(199), "/DCIM")] {
            let watched = plugged(&phone);

            list(&watched, folder).unwrap();

            assert_eq!(asked(&phone, Op::GetPropertyList), [0_u32; 0]);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_refused_list_falls_back() {
        for nth in 1..=4 {
            let phone = many(200);
            let watched = plugged(&phone);
            list(&watched, "/").unwrap();
            phone.forget_calls();
            phone.fail_at(nth, Fault::Refuse { operation: Op::GetPropertyList, code: 0x2002 });

            assert_eq!(list(&watched, "/DCIM").unwrap().len(), 200);

            let sent = (asked(&phone, Op::GetPropertyList).len(), asked(&phone, Op::GetObjectInfo).len());
            assert_eq!(sent, (nth, 200));
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn two_storages_list_apart() {
        let phone = small().with_storage("Card", 1, 2, &[Node::File("DCIM/card.jpg", 8)]);
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/DCIM"), said(&[("b.jpg", 5), ("c.jpg", 7)]));
        assert_eq!(list_in(&watched, "One — Card", "/DCIM").unwrap()[0].name, "card.jpg");
        assert_eq!(list_in(&watched, "One — Card", "/").unwrap().len(), 1);
        watched.end(&[&phone]);
    }

    #[test]
    fn two_equal_names_get_two_paths_by_handle() {
        let phone = phone(&[Node::File("x/a.jpg", 3), Node::Folder("x")]).with_twin("Internal/x/a.jpg");
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/"), said(&[("x", 0), ("x (2)", 0)]));
        assert_eq!(listed(&watched, "/x"), said(&[("a.jpg", 3), ("a (2).jpg", 7)]));
        assert_eq!(listed(&watched, "/x (2)"), []);
        watched.end(&[&phone]);
    }

    #[test]
    fn the_second_of_two_keeps_its_number_when_the_first_is_gone() {
        let phone = phone(&[Node::File("a.jpg", 3)]).with_twin("Internal/a.jpg");
        let mut watched = plugged(&phone);
        assert_eq!(listed(&watched, "/"), said(&[("a.jpg", 3), ("a (2).jpg", 7)]));

        phone.remove_on_phone("Internal/a.jpg");
        assert_eq!(listed(&watched, "/"), said(&[("a (2).jpg", 7)]));

        // A newcomer takes the name that is free, never the number of the one that is there.
        phone.add_on_phone("Internal", Node::File("a.jpg", 9));
        hear_all_events(&mut watched, &phone);
        assert_eq!(listed(&watched, "/"), said(&[("a (2).jpg", 7), ("a.jpg", 9)]));

        // Renamed on the phone it has no number any more.
        phone.rename_on_phone("Internal/a.jpg", "b.jpg");
        phone.take_card_out("Barrier");
        watched.until_named(&[ONE]);
        assert_eq!(listed(&watched, "/"), said(&[("b.jpg", 7), ("a.jpg", 9)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_second_listing_asks_only_for_new_objects() {
        let phone = small();
        let watched = plugged(&phone);
        list(&watched, "/DCIM").unwrap();
        phone.add_on_phone("Internal", Node::File("DCIM/new.jpg", 9));
        phone.forget_calls();

        assert_eq!(listed(&watched, "/DCIM"), said(&[("b.jpg", 5), ("c.jpg", 7), ("new.jpg", 9)]));

        assert_eq!(operations(&phone), [Op::GetObjectHandles, Op::GetObjectInfo]);
        assert_eq!(asked(&phone, Op::GetObjectInfo), [5]);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_size_over_4_gib_is_asked() {
        let phone = phone(&[Node::File("film.mp4", 5 << 30)]);
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/"), said(&[("film.mp4", 5 << 30)]));
        assert_eq!(asked(&phone, Op::GetPropertyValue), [1]);
        watched.end(&[&phone]);
    }

    #[test]
    fn without_properties_it_stays_4_gib() {
        let phone = phone(&[Node::File("film.mp4", 5 << 30)]).without(Ability::PropertyValues);
        let watched = plugged(&phone);

        assert_eq!(listed(&watched, "/"), said(&[("film.mp4", 0xFFFF_FFFF)]));
        watched.end(&[&phone]);
    }

    #[test]
    fn a_date_is_this_macs_local_time() {
        let phone = phone(&[Node::File("a.jpg", 3)]).in_time_zone(120);
        let watched = plugged(&phone);

        // The rules here read local time as UTC, so the phone's two hours stay in it.
        let entries = list(&watched, "/").unwrap();

        assert_eq!(entries[0].modified, Some(Timestamp::from_secs(DATE + 2 * 60 * 60)));
        watched.end(&[&phone]);
    }

    /// The size of every page.
    struct Pages(Vec<usize>);

    impl ListingSink for Pages {
        fn page(&mut self, entries: Vec<Entry>) {
            self.0.push(entries.len());
        }
    }

    #[test]
    fn pages_of_64() {
        for (count, expected) in [(0, vec![]), (64, vec![64]), (130, vec![64, 64, 2])] {
            let phone = many(count);
            let watched = plugged(&phone);
            let mut pages = Pages(Vec::new());

            watched.source(ONE).list("/DCIM".as_ref(), &CancelToken::new(), &mut pages).unwrap();

            assert_eq!(pages.0, expected);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn the_space_is_read_again_after_the_root() {
        let phone = phone(&[Node::Folder("DCIM")]);
        let mut watched = plugged(&phone);
        let free = |watched: &Watched| watched.list()[0].space.unwrap().free.get();
        let (before, seen) = (free(&watched), watched.seen.len());
        phone.add_on_phone("Internal", Node::File("new.jpg", 1000));

        list(&watched, "/DCIM").unwrap();
        assert_eq!(free(&watched), before, "only the root's listing asks");
        list(&watched, "/").unwrap();
        assert_eq!(free(&watched), before - 1000);

        // It outlives the next change of the list, and nobody was told of it alone.
        hear_all_events(&mut watched, &phone);
        assert_eq!(free(&watched), before - 1000);
        assert_eq!(watched.seen.len(), seen + 1);
        watched.end(&[&phone]);
    }
}

/// Our own cost per object, the fake's answers in it and no cable. Asserts no time.
#[test]
#[ignore = "a measurement, run by hand in release"]
fn measures_the_listing_of_10_000_objects() {
    const COUNT: u32 = 10_000;
    for (way, phone) in
        [("by the infos", many(10_000).without(Ability::PropertyList)), ("by the property lists", many(10_000))]
    {
        let watched = plugged(&phone);
        list(&watched, "/").unwrap();
        for which in ["first", "second"] {
            let start = Instant::now();
            let count = list(&watched, "/DCIM").unwrap().len();
            let took = start.elapsed();
            println!("{way}, the {which} listing of {count}: {took:?}, {:?} an object", took / COUNT);
        }
        watched.end(&[&phone]);
    }
}
