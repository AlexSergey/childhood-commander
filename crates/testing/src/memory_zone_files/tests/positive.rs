use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, Weak};

use super::*;

#[test]
fn the_head_stops_at_the_limit_and_says_so() {
    assert_eq!(head(&files(), "/DCIM/a.txt", 3), Ok(Head { bytes: b"012".to_vec(), whole: false }));
}

#[test]
fn the_head_of_a_file_as_long_as_the_limit_is_whole() {
    let files = files();
    assert_eq!(head(&files, "/DCIM/a.txt", 5), Ok(Head { bytes: b"01234".to_vec(), whole: true }));
    assert_eq!(head(&files, "/DCIM/Camera/b.txt", 5), Ok(Head { bytes: Vec::new(), whole: true }));
    assert_eq!(files.reads(), [PathBuf::from("/DCIM/a.txt"), PathBuf::from("/DCIM/Camera/b.txt")]);
}

#[test]
fn a_folder_gives_its_own_items() {
    let files = files();
    let found = files.children(&look(&files, "/DCIM"), &CancelToken::new()).unwrap();
    let names: Vec<&Path> = found.iter().map(|item| item.path.as_path()).collect();
    assert_eq!(names, [Path::new("/DCIM/Camera"), Path::new("/DCIM/a.txt")]);
    assert!(!files.same_place(&found[0], &found[1]));
}

#[test]
fn an_entry_without_its_file_answers_both_ways() {
    for acts in BOTH {
        for bytes in [&b"123"[..], b""] {
            let files = phone().with_leftover("/lost", file(bytes)).with_leftover_acts(acts);
            let item = look(&files, "/lost");
            assert_eq!(item.size.get(), bytes.len() as u64);
            assert_eq!(listed(&files, "/"), ["DCIM", "lost"]);
            match acts {
                LeftoverActs::Refused => {
                    assert_eq!(read(&files, &item), Err(no_file()));
                    assert_eq!(rename(&files, "/lost", "x"), Err(no_file()));
                    assert_eq!(move_to(&files, "/lost", "/DCIM"), Err(no_file()));
                    let refused = WriteFailure { error: no_file(), left: Leftover::Nothing };
                    assert_eq!(copy(&files, "/lost", "/copy"), Err(refused));
                    assert_eq!(remove(&files, "/lost"), Ok(()));
                    assert_eq!(look(&files, "/lost"), item);
                }
                LeftoverActs::Done => {
                    assert_eq!(read(&files, &item), Ok(Vec::new()));
                    rename(&files, "/lost", "x").unwrap();
                    let moved = move_to(&files, "/x", "/DCIM").unwrap();
                    assert_eq!((moved.path.as_path(), moved.size), (Path::new("/DCIM/x"), item.size));
                    assert_eq!(read(&files, &moved), Ok(Vec::new()));
                    if !bytes.is_empty() {
                        assert_eq!(copy(&files, "/DCIM/x", "/copy").unwrap_err().error, ZoneError::Changed);
                    }
                    assert_eq!(remove(&files, "/DCIM/x"), Ok(()));
                    assert_eq!(look(&files, "/DCIM/x"), moved);
                }
            }
            let others: Vec<String> = on_disk(&files).into_iter().filter(|path| path != "/copy").collect();
            assert_eq!(others, ["/DCIM/Camera/b.txt", "/DCIM/a.txt"]);
            assert_eq!(write(&files, "/lost", b"1").is_ok(), acts == LeftoverActs::Done);
        }
    }
}

#[test]
fn a_swap_with_an_entry_without_its_file_answers_both_ways() {
    for acts in BOTH {
        let files = phone().with_leftover("/lost", file(b"123")).with_leftover_acts(acts);
        let files = files.with_facts(|facts| facts.placing = Placing::Swap);
        let before = files.files();
        let done = swap_items(&files, &look(&files, "/lost"), &look(&files, "/DCIM/a.txt"));
        match acts {
            LeftoverActs::Refused => {
                assert_eq!(done, Err(no_file()));
                assert_eq!(files.files(), before);
            }
            LeftoverActs::Done => {
                assert_eq!(done, Ok(()));
                assert_eq!(on_disk(&files), ["/DCIM/Camera/b.txt", "/lost"]);
                assert_eq!(bytes_at(&files, "/lost").unwrap(), b"01234");
                assert_eq!(look(&files, "/DCIM/a.txt").size.get(), 3);
            }
        }
    }
}

#[test]
fn a_name_given_back_finds_the_file_the_list_left_behind() {
    for (from, name, inner) in [("/DCIM/a.txt", "a.txt", ""), ("/DCIM/Camera", "Camera", "/b.txt")] {
        let files = phone().with_leftover_acts(LeftoverActs::Done).changing_the_list_alone(Kind::Rename, 1);
        let before = files.files();
        rename(&files, from, "x").unwrap();
        assert_eq!(files.files(), before);
        rename(&files, "/DCIM/x", name).unwrap();
        let expected = before.get(Path::new(&format!("{from}{inner}"))).cloned();
        let bytes = read(&files, &look(&files, &format!("{from}{inner}"))).unwrap();
        assert_eq!(expected, Some(file(&bytes)));
        // It is whole again: the next rename takes the file along.
        rename(&files, from, "y").unwrap();
        assert!(files.files().contains_key(Path::new(&format!("/DCIM/y{inner}"))));
        assert!(!files.files().contains_key(Path::new(from)));
        files.assert_kept();
    }
}

#[test]
fn two_entries_of_one_file_name_each_other_and_one_takes_the_bytes() {
    let acts: [fn(&MemoryZoneFiles); 3] = [
        |files| remove(files, "/DCIM/a.txt").unwrap(),
        |files| drop(rename(files, "/DCIM/a.txt", "c").unwrap()),
        |files| drop(move_to(files, "/DCIM/a.txt", "/DCIM/Camera").unwrap()),
    ];
    for (at, act) in acts.into_iter().enumerate() {
        let files = phone().ignoring_case().with_second_entry("/DCIM/a.txt", "A.TXT");
        let (one, other) = (look(&files, "/DCIM/a.txt"), look(&files, "/DCIM/A.TXT"));
        assert_eq!((&one.one_file_with, &other.one_file_with), (&vec!["A.TXT".into()], &vec!["a.txt".into()]));
        assert!(one.id != other.id && files.same_place(&one, &other));
        assert_eq!(read(&files, &other), Ok(b"01234".to_vec()));
        act(&files);
        let left = look(&files, "/DCIM/A.TXT");
        assert_eq!((left.size, read(&files, &left)), (one.size, Err(no_file())));
        assert_eq!(on_disk(&files).len(), if at == 0 { 1 } else { 2 });
        // The entry that stayed has the name in every case.
        assert_eq!(write(&files, "/DCIM/a.txt", b"").unwrap_err().error, ZoneError::Exists);
    }
}

#[test]
fn two_entries_of_one_folder_list_the_same_files() {
    let files = phone().with_second_entry("/DCIM/Camera", "camera").with_node("/DCIM/Camera/c", file(b"c"));
    let (one, other) = (look(&files, "/DCIM/Camera/c"), look(&files, "/DCIM/camera/c"));
    assert!(one.id != other.id && files.same_place(&one, &other));
    assert_eq!(listed(&files, "/DCIM/Camera"), listed(&files, "/DCIM/camera"));
    assert_eq!(files.files().keys().filter(|path| path.ends_with("c")).count(), 1);

    remove(&files, "/DCIM/camera/b.txt").unwrap();
    rename(&files, "/DCIM/camera/c", "d").unwrap();
    assert_eq!(listed(&files, "/DCIM/Camera"), ["d"]);
    let into_itself = ZoneError::Failed { kind: "into-itself".to_owned() };
    assert_eq!(move_to(&files, "/DCIM/Camera", "/DCIM/camera"), Err(into_itself));

    // One that goes elsewhere takes the files, the other lists them still.
    rename(&files, "/DCIM/Camera", "Other").unwrap();
    assert_eq!(read(&files, &look(&files, "/DCIM/Other/d")), Ok(b"c".to_vec()));
    assert_eq!(read(&files, &look(&files, "/DCIM/camera/d")), Err(no_file()));
    assert_eq!(on_disk(&files), ["/DCIM/Other/d", "/DCIM/a.txt"]);
}

#[test]
fn a_twin_is_another_file_of_the_same_name() {
    let files = phone().with_twin("/DCIM/a.txt", "a (2).txt", file(b"twin"));
    let (first, twin) = (look(&files, "/DCIM/a.txt"), look(&files, "/DCIM/a (2).txt"));
    assert_eq!((first.own_name, twin.own_name), (true, false));
    assert_eq!((&first.twins, &twin.twins), (&vec!["a (2).txt".into()], &vec!["a.txt".into()]));
    assert_eq!(move_to(&files, "/DCIM/a (2).txt", "/DCIM/Camera"), Err(ZoneError::Unsupported));
    remove(&files, "/DCIM/a.txt").unwrap();
    // It stands in the way of its name on the zone.
    assert_eq!(write(&files, "/DCIM/a.txt", b"").unwrap_err().error, ZoneError::Exists);
    assert!(rename(&files, "/DCIM/a (2).txt", "a (2).txt").unwrap().own_name);
    move_to(&files, "/DCIM/a (2).txt", "/DCIM/Camera").unwrap();
    assert_eq!(bytes_at(&files, "/DCIM/Camera/a (2).txt").unwrap(), b"twin");
}

#[test]
fn records_each_act_in_order() {
    let files = phone();
    let path = PathBuf::from;
    write(&files, "/new", b"123").unwrap();
    make_folder(&files, "/made").unwrap();
    rename(&files, "/new", "named").unwrap();
    move_to(&files, "/named", "/made").unwrap();
    copy(&files, "/made/named", "/copy").unwrap();
    remove(&files, "/made/named").unwrap();
    let files = files.with_facts(|facts| facts.placing = Placing::Swap);
    swap_items(&files, &look(&files, "/copy"), &look(&files, "/DCIM/a.txt")).unwrap();
    assert_eq!(
        files.acts(),
        [
            ZoneCall::WriteNew { path: path("/new"), bytes: 3 },
            ZoneCall::MakeFolder(path("/made")),
            ZoneCall::Rename { from: path("/new"), to: path("/named") },
            ZoneCall::MoveTo { from: path("/named"), to: path("/made/named") },
            ZoneCall::CopyWithin { from: path("/made/named"), to: path("/copy") },
            ZoneCall::Remove(path("/made/named")),
            ZoneCall::Swap { new: path("/copy"), old: path("/DCIM/a.txt") },
        ]
    );
    assert_eq!(bytes_at(&files, "/DCIM/a.txt").unwrap(), b"123");
    assert_eq!(bytes_at(&files, "/copy").unwrap(), b"01234");
    assert_eq!(files.calls()[1], ZoneCall::MakeFolder(path("/made")));
    assert_eq!(files.calls()[2], ZoneCall::Look(path("/new")));
}

#[test]
fn a_lost_answer_did_the_act() {
    type Act = fn(&MemoryZoneFiles) -> ZoneError;
    let acts: [(Kind, Act, &[&str]); 8] = [
        (
            Kind::WriteNew,
            |files| {
                let failure = write(files, "/new", b"1").unwrap_err();
                assert_eq!(failure.left, Leftover::Unknown);
                failure.error
            },
            &["/DCIM/Camera/b.txt", "/DCIM/a.txt", "/new"],
        ),
        (
            Kind::CopyWithin,
            |files| copy(files, "/DCIM/a.txt", "/new").unwrap_err().error,
            &["/DCIM/Camera/b.txt", "/DCIM/a.txt", "/new"],
        ),
        (Kind::Rename, |files| rename(files, "/DCIM/a.txt", "c").unwrap_err(), &["/DCIM/Camera/b.txt", "/DCIM/c"]),
        (Kind::MoveTo, |files| move_to(files, "/DCIM/a.txt", "/").unwrap_err(), &["/DCIM/Camera/b.txt", "/a.txt"]),
        (Kind::MakeFolder, |files| make_folder(files, "/made").unwrap_err(), &["/DCIM/Camera/b.txt", "/DCIM/a.txt"]),
        (
            Kind::Swap,
            |files| swap_items(files, &look(files, "/DCIM/a.txt"), &look(files, "/DCIM/Camera/b.txt")).unwrap_err(),
            &["/DCIM/Camera/b.txt", "/DCIM/a.txt"],
        ),
        (Kind::Remove, |files| remove(files, "/DCIM/a.txt").unwrap_err(), &["/DCIM/Camera/b.txt"]),
        (
            Kind::Look,
            |files| files.look(Path::new("/"), &CancelToken::new()).unwrap_err(),
            &["/DCIM/Camera/b.txt", "/DCIM/a.txt"],
        ),
    ];
    for (kind, act, left) in acts {
        let mut files = phone().losing_the_answer(kind, 1);
        if kind == Kind::Swap {
            files = files.with_facts(|facts| facts.placing = Placing::Swap);
        }
        let expected = if kind == Kind::Look { ZoneError::Silent } else { ZoneError::Unconfirmed };
        assert_eq!(act(&files), expected, "{kind:?}");
        assert_eq!(on_disk(&files), left, "{kind:?}");
        assert_eq!(files.files().contains_key(Path::new("/made")), kind == Kind::MakeFolder);
        assert_eq!(bytes_at(&files, "/DCIM/Camera/b.txt").unwrap() == b"01234", kind == Kind::Swap);
        assert_eq!(files.facts(), Err(ZoneError::Gone), "{kind:?}");
        files.assert_kept();
    }
}

#[test]
fn a_watcher_runs_once_right_before_its_call_with_no_lock_held() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let ran = Arc::new(AtomicUsize::new(0));
    let files = Arc::new_cyclic(|zone: &Weak<MemoryZoneFiles>| {
        let (zone, seen, ran) = (Weak::clone(zone), Arc::clone(&seen), Arc::clone(&ran));
        phone().watching(Kind::Remove, 2, move || {
            let zone = zone.upgrade().unwrap();
            ran.fetch_add(1, Ordering::Relaxed);
            // A call on the zone itself, and a change of it.
            seen.lock().unwrap().extend(zone.acts());
            zone.add_second_entry("/DCIM/a.txt", "A.txt");
            assert!(find(&zone, "/DCIM/A.txt").is_some());
        })
    });
    remove(&files, "/DCIM/Camera/b.txt").unwrap();
    assert_eq!(ran.load(Ordering::Relaxed), 0);
    remove(&files, "/DCIM/a.txt").unwrap();
    remove(&files, "/DCIM/Camera").unwrap();
    assert_eq!(ran.load(Ordering::Relaxed), 1);
    assert_eq!(*seen.lock().unwrap(), [ZoneCall::Remove(PathBuf::from("/DCIM/Camera/b.txt"))]);
    assert_eq!(listed(&files, "/DCIM"), ["A.txt"]);
    files.assert_kept();
}

#[test]
fn a_date_is_kept_or_dropped_and_the_facts_say_which() {
    let files = files();
    assert_eq!(files.facts().unwrap().keeps_dates, None);
    assert_eq!(write(&files, "/new", b"1").unwrap().modified, Some(sent()));
    assert_eq!(files.facts().unwrap().keeps_dates, Some(true));
    let files = files.dropping_dates();
    assert_ne!(write(&files, "/other", b"1").unwrap().modified, Some(sent()));
    assert_eq!(files.facts().unwrap().keeps_dates, Some(false));
}

#[test]
fn a_write_is_told_block_by_block_and_reads_no_byte_too_many() {
    let files = files();
    let bytes = vec![7; 150_000];
    let new = NewFile { size: ByteSize::new(140_000), modified: None };
    let mut source = bytes.as_slice();
    let mut told = Vec::new();
    let mut written = |block| told.push(block);
    files.write_new(Path::new("/new"), &new, &mut source, &CancelToken::new(), &mut written).unwrap();
    assert_eq!((told.len() > 1, told.iter().sum::<u64>(), source.len()), (true, 140_000, 10_000));
    assert_eq!(bytes_at(&files, "/new").unwrap(), bytes[..140_000]);
}

#[test]
fn another_case_of_its_own_name_is_free() {
    let files = files().ignoring_case();
    rename(&files, "/DCIM/a.txt", "A.TXT").unwrap();
    assert_eq!(look(&files, "/dcim/a.txt").path, Path::new("/DCIM/A.TXT"));
    assert_eq!(bytes_at(&files, "/DCIM/A.TXT").unwrap(), b"01234");
}
