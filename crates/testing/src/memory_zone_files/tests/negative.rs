use std::io::{self, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;

/// A source that does something before it ends.
struct Source<F>(F);

impl<F: FnMut() -> io::Result<usize>> Read for Source<F> {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        (self.0)()
    }
}

#[test]
fn the_head_of_a_missing_file_is_not_found() {
    let files = files();
    assert_eq!(head(&files, "/DCIM/none.txt", 10), Err(ContentError::NotFound));
    assert_eq!(files.reads(), Vec::<PathBuf>::new());
}

#[test]
fn the_head_of_a_folder_is_not_a_file() {
    let files = files();
    assert_eq!(head(&files, "/DCIM/Camera", 10), Err(ContentError::NotAFile));
    assert_eq!(files.reads(), Vec::<PathBuf>::new());
}

#[test]
fn a_cancelled_read_fails_and_ends() {
    let (files, gate) = files().held();
    let cancel = CancelToken::new();
    std::thread::scope(|scope| {
        let reading = scope.spawn(|| zone_head(&files, Path::new("/DCIM/a.txt"), 10, &cancel));
        assert!(gate.wait_until_reached());
        cancel.cancel();
        assert_eq!(reading.join().unwrap(), Err(ContentError::Failed));
    });
    assert_eq!(files.reads(), [PathBuf::from("/DCIM/a.txt")]);
}

#[test]
fn a_token_cancelled_between_two_reads_stops_the_reader() {
    let files = files();
    let cancel = CancelToken::new();
    let mut reader = files.open(&look(&files, "/DCIM/a.txt"), &cancel).unwrap();
    assert_eq!(reader.read(&mut [0; 2]).unwrap(), 2);
    cancel.cancel();
    assert_eq!(ZoneError::of(&reader.read(&mut [0; 2]).unwrap_err()), ZoneError::Cancelled);
}

#[test]
fn a_taken_name_is_never_written_over() {
    for files in [phone(), phone().ignoring_case()] {
        let sensitive = files.facts().unwrap().limits.case == commander_core::CaseRule::Sensitive;
        let before = files.files();
        let names: &[&str] = if sensitive { &["a.txt"] } else { &["a.txt", "A.TXT"] };
        for name in names {
            let path = format!("/DCIM/{name}");
            let taken = WriteFailure { error: ZoneError::Exists, left: Leftover::Nothing };
            assert_eq!(write(&files, &path, b"new"), Err(taken.clone()), "{name}");
            assert_eq!(copy(&files, "/DCIM/Camera/b.txt", &path), Err(taken), "{name}");
            assert_eq!(make_folder(&files, &path), Err(ZoneError::Exists), "{name}");
            assert_eq!(rename(&files, "/DCIM/Camera", name), Err(ZoneError::Exists), "{name}");
        }
        assert_eq!(files.files(), before);
        write(&files, "/DCIM/Camera/a.txt", b"other").unwrap();
        assert_eq!(move_to(&files, "/DCIM/Camera/a.txt", "/DCIM"), Err(ZoneError::Exists));
        assert_eq!(bytes_at(&files, "/DCIM/a.txt").unwrap(), b"01234");
    }
}

#[test]
fn a_name_that_comes_right_before_the_act_is_taken() {
    let files = phone().adding_before(Kind::WriteNew, 2, "/DCIM/new", file(b"app")).adding_before(
        Kind::Rename,
        1,
        "/DCIM/other",
        file(b"app"),
    );
    write(&files, "/DCIM/first", b"1").unwrap();
    assert_eq!(write(&files, "/DCIM/new", b"2").unwrap_err().error, ZoneError::Exists);
    assert_eq!(rename(&files, "/DCIM/a.txt", "other"), Err(ZoneError::Exists));
    assert_eq!(bytes_at(&files, "/DCIM/new").unwrap(), b"app");
    files.assert_kept();
}

#[test]
fn a_folder_with_something_in_it_is_never_removed() {
    let files = phone().adding_before(Kind::Remove, 2, "/DCIM/empty/new", file(b"app"));
    make_folder(&files, "/DCIM/empty").unwrap();
    assert_eq!(remove(&files, "/DCIM/Camera"), Err(ZoneError::NotEmpty));
    assert_eq!(remove(&files, "/DCIM/empty"), Err(ZoneError::NotEmpty));
    assert_eq!(on_disk(&files), ["/DCIM/Camera/b.txt", "/DCIM/a.txt", "/DCIM/empty/new"]);
    files.assert_kept();
}

#[test]
fn a_folder_that_lists_an_entry_without_its_file_is_never_removed() {
    for acts in BOTH {
        let files = phone().with_leftover_acts(acts);
        files.lose_file("/DCIM/Camera/b.txt");
        assert_eq!(remove(&files, "/DCIM/Camera/b.txt"), Ok(()));
        assert_eq!(remove(&files, "/DCIM/Camera"), Err(ZoneError::NotEmpty), "{acts:?}");
    }
}

#[test]
fn an_item_of_an_earlier_connection_is_changed() {
    let files = phone();
    let (item, folder) = (look(&files, "/DCIM/a.txt"), look(&files, "/DCIM/Camera"));
    let cancel = CancelToken::new();
    let mut reader = files.open(&item, &cancel).unwrap();
    files.replug();

    assert_eq!(ZoneError::of(&reader.read(&mut [0; 2]).unwrap_err()), ZoneError::Changed);
    assert_eq!(files.children(&folder, &cancel), Err(ZoneError::Changed));
    assert_eq!(read(&files, &item), Err(ZoneError::Changed));
    assert_eq!(remove_item(&files, &item), Err(ZoneError::Changed));
    assert_eq!(rename_item(&files, &item, OsStr::new("c")), Err(ZoneError::Changed));
    assert_eq!(move_item(&files, &item, &folder), Err(ZoneError::Changed));
    assert_eq!(move_item(&files, &look(&files, "/DCIM/a.txt"), &folder), Err(ZoneError::Changed));
    let copied = files.copy_within(&item, Path::new("/c"), &cancel, &mut |_| ());
    assert_eq!(copied.unwrap_err().error, ZoneError::Changed);
    assert_eq!(read(&files, &look(&files, "/DCIM/a.txt")), Ok(b"01234".to_vec()));
}

#[test]
fn an_item_of_another_zone_is_changed() {
    let (one, other) = (phone(), phone());
    let cancel = CancelToken::new();
    let (item, folder) = (look(&one, "/DCIM/a.txt"), look(&one, "/DCIM/Camera"));
    let (own, own_folder) = (look(&other, "/DCIM/a.txt"), look(&other, "/DCIM/Camera"));
    // They differ in nothing but the zone they are of.
    let facts = |item: &ZoneItem| (item.path.clone(), item.kind, item.size, item.modified);
    assert_eq!(facts(&item), facts(&own));
    let before = other.files();

    assert_eq!(read(&other, &item), Err(ZoneError::Changed));
    assert_eq!(other.children(&folder, &cancel), Err(ZoneError::Changed));
    assert_eq!(remove_item(&other, &item), Err(ZoneError::Changed));
    assert_eq!(rename_item(&other, &item, OsStr::new("c")), Err(ZoneError::Changed));
    assert_eq!(move_item(&other, &item, &own_folder), Err(ZoneError::Changed));
    assert_eq!(move_item(&other, &own, &folder), Err(ZoneError::Changed));
    let copied = other.copy_within(&item, Path::new("/c"), &cancel, &mut |_| ());
    assert_eq!(copied, Err(WriteFailure { error: ZoneError::Changed, left: Leftover::Nothing }));
    assert_eq!(other.files(), before);

    let other = other.with_facts(|facts| facts.placing = Placing::Swap);
    let b = look(&other, "/DCIM/Camera/b.txt");
    assert_eq!(swap_items(&other, &item, &b), Err(ZoneError::Changed));
    assert_eq!(swap_items(&other, &b, &item), Err(ZoneError::Changed));
    assert_eq!(other.files(), before);
}

#[test]
fn an_item_that_is_another_by_now_is_changed_and_one_that_went_is_not_found() {
    let files = phone();
    let item = look(&files, "/DCIM/a.txt");
    rename(&files, "/DCIM/a.txt", "b.txt").unwrap();
    assert_eq!(remove_item(&files, &item), Err(ZoneError::Changed));
    write(&files, "/DCIM/a.txt", b"01234").unwrap();
    assert_eq!(remove_item(&files, &item), Err(ZoneError::Changed));
    let item = look(&files, "/DCIM/a.txt");
    remove_item(&files, &item).unwrap();
    assert_eq!(remove_item(&files, &item), Err(ZoneError::NotFound));
    assert_eq!(on_disk(&files), ["/DCIM/Camera/b.txt", "/DCIM/b.txt"]);
}

#[test]
fn a_file_written_by_an_app_while_it_is_read_is_changed() {
    let files = phone().adding_before(Kind::Look, 2, "/DCIM/a.txt", file(b"longer than before"));
    let item = look(&files, "/DCIM/a.txt");
    let cancel = CancelToken::new();
    let mut reader = files.open(&item, &cancel).unwrap();
    assert_eq!(reader.read(&mut [0; 2]).unwrap(), 2);
    look(&files, "/DCIM");
    assert_eq!(ZoneError::of(&reader.read(&mut [0; 2]).unwrap_err()), ZoneError::Changed);
    assert_eq!(remove_item(&files, &item), Err(ZoneError::Changed));
    files.assert_kept();
}

#[test]
fn after_the_cable_is_out_every_call_is_gone() {
    let files = phone().unplugged_at(Kind::Look, 4);
    let (item, folder) = (look(&files, "/DCIM/a.txt"), look(&files, "/DCIM/Camera"));
    let cancel = CancelToken::new();
    let mut reader = files.open(&item, &cancel).unwrap();
    look(&files, "/DCIM");
    let before = files.files();
    assert_eq!(files.look(Path::new("/DCIM"), &cancel), Err(ZoneError::Gone));

    assert_eq!(ZoneError::of(&reader.read(&mut [0; 2]).unwrap_err()), ZoneError::Gone);
    assert_eq!(files.facts(), Err(ZoneError::Gone));
    assert_eq!(files.look(Path::new("/DCIM"), &cancel), Err(ZoneError::Gone));
    assert_eq!(files.children(&folder, &cancel), Err(ZoneError::Gone));
    assert_eq!(read(&files, &item), Err(ZoneError::Gone));
    assert_eq!(write(&files, "/c", b"1").unwrap_err().error, ZoneError::Gone);
    assert_eq!(make_folder(&files, "/c"), Err(ZoneError::Gone));
    assert_eq!(rename_item(&files, &item, OsStr::new("c")), Err(ZoneError::Gone));
    assert_eq!(move_item(&files, &item, &folder), Err(ZoneError::Gone));
    assert_eq!(remove_item(&files, &item), Err(ZoneError::Gone));
    assert_eq!(swap_items(&files, &item, &item), Err(ZoneError::Gone));
    let copied = files.copy_within(&item, Path::new("/c"), &cancel, &mut |_| ());
    assert_eq!(copied.unwrap_err().error, ZoneError::Gone);
    assert_eq!(files.files(), before);
    files.assert_kept();
}

#[test]
fn a_fault_happens_at_its_call_and_at_no_other() {
    let refused = ZoneError::PermissionDenied;
    let files = phone().failing(Kind::Remove, refused.clone()).unplugged_at(Kind::MakeFolder, 3);
    make_folder(&files, "/1").unwrap();
    // A refused call counts too, and one of another kind does not.
    assert_eq!(make_folder(&files, "/1"), Err(ZoneError::Exists));
    assert_eq!(remove(&files, "/1"), Err(refused));
    remove(&files, "/1").unwrap();
    assert_eq!(make_folder(&files, "/3"), Err(ZoneError::Gone));
    assert_eq!(files.files().len(), 4);
    files.assert_kept();
}

#[test]
fn what_it_made_and_has_company_is_not_removed() {
    let alone = ZoneError::Failed { kind: "not-ours-alone".to_owned() };
    let second: fn(&MemoryZoneFiles) = |files| files.add_second_entry("/new", "NEW");
    let twin: fn(&MemoryZoneFiles) = |files| files.add_twin("/new", "new (2)", file(b"old"));
    for company in [second, twin] {
        for copied in [false, true] {
            let files = phone();
            if copied {
                copy(&files, "/DCIM/a.txt", "/new").unwrap()
            } else {
                write(&files, "/new", b"1").unwrap()
            };
            company(&files);
            let before = files.files();
            assert_eq!(remove(&files, "/new"), Err(alone.clone()));
            assert_eq!(files.files(), before);
            files.assert_kept();
        }
    }
    // Another case is company where the zone tells the two apart too.
    let files = phone().adding_before(Kind::Remove, 1, "/NEW", file(b"old"));
    make_folder(&files, "/new").unwrap();
    assert_eq!(remove(&files, "/new"), Err(alone));
    // What was there before is removed with company.
    let files = phone().with_second_entry("/DCIM/a.txt", "A.txt");
    assert_eq!(remove(&files, "/DCIM/a.txt"), Ok(()));
}

#[test]
fn a_folder_moved_in_the_list_alone_may_list_nothing_while_its_files_lie_where_they_were() {
    let files = phone().with_node("/DCIM/Sub/old/x", file(b"kept"));
    let files = files.changing_the_list_alone_and_emptying_it(Kind::MoveTo, 1);

    move_to(&files, "/DCIM/Sub/old", "/DCIM/Camera").unwrap();

    files.assert_kept();
    assert_eq!(listed(&files, "/DCIM/Camera/old"), Vec::<String>::new());
    assert_eq!(bytes_at(&files, "/DCIM/Sub/old/x").unwrap(), b"kept");
    // The folder above lists nothing, and takes it along.
    remove(&files, "/DCIM/Sub").unwrap();
    assert!(!files.files().values().any(|node| *node == file(b"kept")));
}

#[test]
fn a_list_changed_alone_leaves_the_file_where_it_was() {
    for acts in BOTH {
        for (kind, new) in [(Kind::Rename, "/DCIM/Sub/new"), (Kind::MoveTo, "/DCIM/Camera/old")] {
            for folder in [false, true] {
                let (old, inner) = if folder { ("/DCIM/Sub/old/x", "/x") } else { ("/DCIM/Sub/old", "") };
                let zone = || {
                    let files = phone().with_node(old, file(b"kept")).with_leftover_acts(acts);
                    let files = files.changing_the_list_alone(kind, 1);
                    let placed = if kind == Kind::Rename {
                        rename(&files, "/DCIM/Sub/old", "new")
                    } else {
                        move_to(&files, "/DCIM/Sub/old", "/DCIM/Camera")
                    };
                    assert_eq!(placed.unwrap().path, Path::new(new));
                    files.assert_kept();
                    files
                };
                let files = zone();
                assert_eq!(bytes_at(&files, old).unwrap(), b"kept", "{acts:?} {kind:?} {folder}");
                assert_eq!(find(&files, "/DCIM/Sub/old"), None);
                assert!(!files.files().contains_key(Path::new(new)));
                let entry = look(&files, &format!("{new}{inner}"));
                assert_eq!(entry.size, ByteSize::new(4));
                let nothing = if acts == LeftoverActs::Done { Ok(Vec::new()) } else { Err(no_file()) };
                assert_eq!(read(&files, &entry), nothing);

                // A write onto the old path takes the file.
                write(&files, "/DCIM/Sub/old", b"new").unwrap();
                assert_eq!(bytes_at(&files, "/DCIM/Sub/old").unwrap(), b"new");
                assert!(!files.files().values().any(|node| *node == file(b"kept")));

                // So does a rename, and the folder above it that lists nothing.
                let files = zone();
                move_to(&files, "/DCIM/a.txt", "/DCIM/Sub").unwrap();
                rename(&files, "/DCIM/Sub/a.txt", "old").unwrap();
                assert_eq!(bytes_at(&files, "/DCIM/Sub/old").unwrap(), b"01234");

                let files = zone();
                if kind == Kind::Rename && acts == LeftoverActs::Done {
                    move_to(&files, "/DCIM/Sub/new", "/DCIM").unwrap();
                }
                if kind == Kind::MoveTo || acts == LeftoverActs::Done {
                    assert_eq!(listed(&files, "/DCIM/Sub"), Vec::<String>::new());
                    remove(&files, "/DCIM/Sub").unwrap();
                    assert_eq!(on_disk(&files), ["/DCIM/Camera/b.txt", "/DCIM/a.txt"]);
                }
            }
        }
    }
}

#[test]
fn an_entry_that_finds_another_file_at_its_path_says_its_own_size_still() {
    let files = phone().with_leftover("/lost", file(b"123")).with_leftover_acts(LeftoverActs::Done);
    let files = files.changing_the_list_alone(Kind::Rename, 1);
    rename(&files, "/DCIM/a.txt", "x").unwrap();
    move_to(&files, "/lost", "/DCIM").unwrap();
    let placed = rename(&files, "/DCIM/lost", "a.txt").unwrap();
    assert_eq!(placed.size.get(), 3);
    assert_eq!(read(&files, &placed), Ok(b"01234".to_vec()));
    files.assert_kept();
}

#[test]
fn a_write_stopped_before_its_first_byte_stands_for_the_unlisted_file_there() {
    let files = phone().changing_the_list_alone(Kind::Rename, 1).stopping_after(
        0,
        ZoneError::PermissionDenied,
        LeftBehind::TheItem,
    );
    rename(&files, "/DCIM/a.txt", "x").unwrap();
    let failure = write(&files, "/DCIM/a.txt", b"new").unwrap_err();
    let left = look(&files, "/DCIM/a.txt");
    assert_eq!((failure.left, left.size.get()), (Leftover::Item(Box::new(left.clone())), 0));
    assert_eq!(bytes_at(&files, "/DCIM/a.txt").unwrap(), b"01234");
    // So its delete takes the old file.
    remove_item(&files, &left).unwrap();
    assert_eq!(on_disk(&files), ["/DCIM/Camera/b.txt"]);
    files.assert_kept();
}

#[test]
fn a_folder_made_where_an_unlisted_one_lies_has_what_is_in_it() {
    let files = phone().changing_the_list_alone(Kind::Rename, 1).with_node("/DCIM/Camera/b.txt", file(b"kept"));
    rename(&files, "/DCIM/Camera", "x").unwrap();
    make_folder(&files, "/DCIM/Camera").unwrap();
    assert_eq!(listed(&files, "/DCIM/Camera"), Vec::<String>::new());
    assert_eq!(bytes_at(&files, "/DCIM/Camera/b.txt").unwrap(), b"kept");
    remove(&files, "/DCIM/Camera").unwrap();
    assert_eq!(on_disk(&files), ["/DCIM/a.txt"]);
    files.assert_kept();

    let files = phone().changing_the_list_alone(Kind::Rename, 1);
    rename(&files, "/DCIM/a.txt", "x").unwrap();
    assert_eq!(make_folder(&files, "/DCIM/a.txt"), Err(ZoneError::Failed { kind: "not-made".to_owned() }));
    assert_eq!(bytes_at(&files, "/DCIM/a.txt").unwrap(), b"01234");
}

#[test]
fn a_file_that_goes_while_it_moves_takes_nothing_along() {
    for acts in BOTH {
        let files = phone().with_leftover_acts(acts);
        let item = look(&files, "/DCIM/a.txt");
        files.lose_file("/DCIM/a.txt");
        assert_eq!(look(&files, "/DCIM/a.txt"), item);
        let moved = move_to(&files, "/DCIM/a.txt", "/DCIM/Camera");
        match acts {
            LeftoverActs::Refused => assert_eq!(moved, Err(no_file())),
            LeftoverActs::Done => assert_eq!(moved.unwrap().path, Path::new("/DCIM/Camera/a.txt")),
        }
        assert_eq!(on_disk(&files), ["/DCIM/Camera/b.txt"]);
    }
}

#[test]
fn a_write_that_stops_leaves_what_the_test_said() {
    let error = ZoneError::PermissionDenied;
    for copied in [false, true] {
        for bytes in [0, 3, 5] {
            let stopped = |left| {
                let files = phone().stopping_after(bytes, error.clone(), left);
                let failure = if copied {
                    copy(&files, "/DCIM/a.txt", "/new").unwrap_err()
                } else {
                    write(&files, "/new", b"01234").unwrap_err()
                };
                assert_eq!(failure.error, error);
                if !copied {
                    assert_eq!(files.acts(), [ZoneCall::WriteNew { path: PathBuf::from("/new"), bytes }]);
                }
                files.assert_kept();
                (files, failure.left)
            };
            let part = (bytes > 0).then(|| b"01234"[..usize::try_from(bytes).unwrap()].to_vec());

            let (files, left) = stopped(LeftBehind::Nothing);
            assert_eq!((left, find(&files, "/new")), (Leftover::Nothing, None));
            assert_eq!(bytes_at(&files, "/new"), None);

            let (files, left) = stopped(LeftBehind::TheItem);
            let item = look(&files, "/new");
            assert_eq!(left, Leftover::Item(Box::new(item.clone())));
            assert_eq!((item.size.get(), bytes_at(&files, "/new")), (bytes, part.clone()));
            assert_eq!(read(&files, &item), part.clone().ok_or_else(no_file));

            let (files, left) = stopped(LeftBehind::Unknown);
            assert_eq!((left, bytes_at(&files, "/new")), (Leftover::Unknown, part));
            assert!(find(&files, "/new").is_some());
        }
    }
}

#[test]
fn a_write_stopped_by_the_cable_is_the_last_call() {
    let files = phone().stopping_after(2, ZoneError::Gone, LeftBehind::Unknown);
    let failure = write(&files, "/new", b"01234").unwrap_err();
    assert_eq!(failure, WriteFailure { error: ZoneError::Gone, left: Leftover::Unknown });
    assert_eq!(files.facts(), Err(ZoneError::Gone));
    assert_eq!(bytes_at(&files, "/new").unwrap(), b"01");
}

#[test]
fn a_source_that_ends_fails_or_is_cancelled_leaves_the_part() {
    let files = phone();
    let new = NewFile { size: ByteSize::new(9), modified: None };
    let cancel = CancelToken::new();
    let send = |path: &str, source: &mut dyn Read| {
        files.write_new(Path::new(path), &new, source, &cancel, &mut |_| ()).unwrap_err()
    };
    let left = |path: &str| Leftover::Item(Box::new(look(&files, path)));

    let short = send("/short", &mut &b"0123"[..]);
    assert_eq!(short, WriteFailure { error: ZoneError::Changed, left: left("/short") });
    assert_eq!(bytes_at(&files, "/short").unwrap(), b"0123");

    let failed = send("/failed", &mut Source(|| Err(ZoneError::Silent.into_io())));
    assert_eq!(failed, WriteFailure { error: ZoneError::Silent, left: left("/failed") });
    assert_eq!(bytes_at(&files, "/failed"), None);

    let cancelled = send(
        "/cancelled",
        &mut Source(|| {
            cancel.cancel();
            Ok(1)
        }),
    );
    let there = files.look(Path::new("/cancelled"), &CancelToken::new()).unwrap().unwrap();
    assert_eq!(cancelled, WriteFailure { error: ZoneError::Cancelled, left: Leftover::Item(Box::new(there)) });
    assert_eq!(bytes_at(&files, "/cancelled").unwrap().len(), 1);
}

#[test]
fn an_unplug_or_a_replug_while_it_sends_is_gone_and_unknown() {
    for replugged in [false, true] {
        let files = phone().unplugged_at(Kind::Facts, 1);
        let new = NewFile { size: ByteSize::new(3), modified: None };
        // The source runs with no lock held, or this test would never end.
        let mut source = Source(|| {
            let _ = files.facts();
            if replugged {
                files.replug();
            }
            Ok(1)
        });
        let failure = files.write_new(Path::new("/new"), &new, &mut source, &CancelToken::new(), &mut |_| ());
        assert_eq!(failure, Err(WriteFailure { error: ZoneError::Gone, left: Leftover::Unknown }));
        assert_eq!(bytes_at(&files, "/new").unwrap().len(), 1);
        files.assert_kept();
    }
}

#[test]
fn a_zone_refuses_what_it_can_not() {
    let files = files();
    let (item, folder) = (look(&files, "/DCIM/a.txt"), look(&files, "/DCIM/Camera"));
    assert_eq!(move_item(&files, &item, &folder), Err(ZoneError::Unsupported));
    assert_eq!(swap_items(&files, &item, &item), Err(ZoneError::Unsupported));
    assert_eq!(copy(&files, "/DCIM/a.txt", "/c").unwrap_err().error, ZoneError::Unsupported);
    assert_eq!(files.set_permissions(&item, 0o644), Err(ZoneError::Unsupported));
    let files = files.with_facts(|facts| facts.placing = Placing::Direct);
    assert_eq!(rename(&files, "/DCIM/a.txt", "c"), Err(ZoneError::Unsupported));

    let files = phone().with_facts(|facts| {
        facts.free = Some(ByteSize::new(4));
        facts.limits.max_file_size = Some(ByteSize::new(8));
    });
    write(&files, "/1", b"123").unwrap();
    assert_eq!(write(&files, "/2", b"12").unwrap_err().error, ZoneError::NoSpace);
    assert_eq!(write(&files, "/3", b"123456789").unwrap_err().error, ZoneError::TooLarge);
    assert_eq!(write(&files, "/none/4", b"1").unwrap_err().error, ZoneError::NotFound);
    assert_eq!(move_to(&files, "/DCIM", "/DCIM/Camera"), Err(ZoneError::Failed { kind: "into-itself".to_owned() }));

    let files = files.with_facts(|facts| facts.read_only = true);
    let before = files.files();
    assert_eq!(write(&files, "/5", b"").unwrap_err().error, ZoneError::PermissionDenied);
    assert_eq!(make_folder(&files, "/5"), Err(ZoneError::PermissionDenied));
    assert_eq!(rename(&files, "/1", "5"), Err(ZoneError::PermissionDenied));
    assert_eq!(move_to(&files, "/1", "/DCIM"), Err(ZoneError::PermissionDenied));
    assert_eq!(remove(&files, "/1"), Err(ZoneError::PermissionDenied));
    assert_eq!(files.files(), before);
}

/// Whether the test of a zone that `run` gives back would fail, by `assert_kept` and by the drop.
#[track_caller]
fn fails(run: impl Fn() -> MemoryZoneFiles) {
    let files = run();
    assert!(catch_unwind(AssertUnwindSafe(|| files.assert_kept())).is_err(), "{:?}", files.unused_cues());
    files.forget_cues();
    files.assert_kept();
    assert!(catch_unwind(AssertUnwindSafe(|| drop(run()))).is_err());
}

#[test]
fn a_cue_that_never_happened_fails_the_test() {
    fails(|| phone().failing(Kind::Look, ZoneError::Silent));
    fails(|| phone().stopping_after(0, ZoneError::Silent, LeftBehind::Nothing));
    fails(|| phone().watching(Kind::Look, 1, || ()));
    fails(|| phone().adding_before(Kind::Look, 1, "/x", file(b"")));
    fails(|| {
        let files = phone().unplugged_at(Kind::Look, 2);
        look(&files, "/");
        files
    });
    // The second fault of one call.
    fails(|| {
        let files = phone().unplugged_at(Kind::Look, 1).losing_the_answer(Kind::Look, 1);
        assert_eq!(files.look(Path::new("/"), &CancelToken::new()), Err(ZoneError::Gone));
        files
    });
}

#[test]
fn a_cue_that_changed_nothing_fails_the_test() {
    // The act was refused, so no answer was lost: it says so, and the zone is there.
    fails(|| {
        let files = phone().losing_the_answer(Kind::WriteNew, 1);
        assert_eq!(write(&files, "/DCIM/a.txt", b"").unwrap_err().error, ZoneError::Exists);
        files.facts().unwrap();
        files
    });
    fails(|| {
        let files = phone().losing_the_answer(Kind::MakeFolder, 1);
        assert_eq!(make_folder(&files, "/DCIM"), Err(ZoneError::Exists));
        files
    });
    // The file was shorter than where it was to stop.
    fails(|| {
        let files = phone().stopping_after(4, ZoneError::Silent, LeftBehind::Nothing);
        write(&files, "/new", b"123").unwrap();
        files
    });
    // The entry had no file to leave behind.
    fails(|| {
        let files = phone().with_leftover("/lost", file(b"1")).changing_the_list_alone(Kind::Rename, 1);
        assert_eq!(rename(&files, "/lost", "x"), Err(no_file()));
        files
    });
    // Another case in a zone that has one: a phone would lose the file that was there.
    fails(|| {
        let files = phone().ignoring_case().adding_before(Kind::Look, 1, "/DCIM/A.TXT", file(b"app"));
        look(&files, "/DCIM");
        assert_eq!(bytes_at(&files, "/DCIM/a.txt").unwrap(), b"01234");
        files
    });
    // The wait at the gate ended before the answer that was to be lost.
    fails(|| {
        let (files, _gate) = phone().losing_the_answer(Kind::Open, 1).held();
        let item = look(&files, "/DCIM/a.txt");
        let cancel = CancelToken::new();
        cancel.cancel();
        assert_eq!(files.open(&item, &cancel).err(), Some(ZoneError::Cancelled));
        files
    });
    fails(|| {
        let (files, gate) = phone().losing_the_answer(Kind::Open, 1).unplugged_at(Kind::Facts, 1).held();
        let item = look(&files, "/DCIM/a.txt");
        std::thread::scope(|scope| {
            let opening = scope.spawn(|| files.open(&item, &CancelToken::new()).err());
            assert!(gate.wait_until_reached());
            assert_eq!(files.facts(), Err(ZoneError::Gone));
            gate.open();
            assert_eq!(opening.join().unwrap(), Some(ZoneError::Gone));
        });
        files
    });
    // The entry had no file to leave behind, and its rename is called done all the same.
    fails(|| {
        let files = phone().with_leftover("/lost", file(b"1")).with_leftover_acts(LeftoverActs::Done);
        let files = files.changing_the_list_alone(Kind::Rename, 1);
        rename(&files, "/lost", "x").unwrap();
        files
    });
    // What is added is there already.
    for (path, node) in [("/DCIM/Camera", MemoryNode::Folder), ("/DCIM/a.txt", file(b"01234"))] {
        fails(|| {
            let files = phone().adding_before(Kind::Look, 1, path, node.clone());
            look(&files, "/DCIM");
            files
        });
    }
    fails(|| {
        let files = phone();
        files.lose_file("/none");
        files
    });
    fails(|| {
        let files = phone().with_leftover("/lost", file(b"1"));
        files.lose_file("/lost");
        files
    });
    let two = || files().with_node("/DCIM/A.TXT", file(b""));
    assert!(catch_unwind(|| two().ignoring_case()).is_err());
}

#[test]
fn a_rename_on_the_disk_alone_leaves_the_file_unlisted_where_it_went() {
    let files = phone().changing_the_disk_alone(Kind::Rename, 1);
    let item = look(&files, "/DCIM/a.txt");

    assert_eq!(rename(&files, "/DCIM/a.txt", "new"), Err(ZoneError::OnlySaid));

    assert_eq!(look(&files, "/DCIM/a.txt"), item);
    assert_eq!(read(&files, &item), Err(no_file()));
    assert_eq!(find(&files, "/DCIM/new"), None);
    assert_eq!(on_disk(&files), ["/DCIM/Camera/b.txt", "/DCIM/new"]);
    assert_eq!(bytes_at(&files, "/DCIM/new").unwrap(), b"01234");
    // What lands there replaces it in silence.
    write(&files, "/DCIM/new", b"his").unwrap();
    assert_eq!(on_disk(&files), ["/DCIM/Camera/b.txt", "/DCIM/new"]);
    files.assert_kept();
}

#[test]
fn a_file_written_over_after_its_rename_is_answered_as_it_is_then() {
    let files = phone().written_over_as(Kind::Rename, 1, file(b"longer than before"));

    let renamed = rename(&files, "/DCIM/a.txt", "new").unwrap();

    assert_eq!((renamed.size, renamed == look(&files, "/DCIM/new")), (ByteSize::new(18), true));
    files.assert_kept();
}
