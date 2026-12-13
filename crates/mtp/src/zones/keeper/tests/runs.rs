//! A run of an operation holds the session of its phone.

use std::io::Read;

use commander_core::{ZoneError, ZoneFiles, ZoneItem};
use commander_testing::Ability;

use super::*;
use crate::datasets::Handle;
use crate::tree::Trees;

/// `a/1` to `a/3` (2 to 4, 1 byte each) in `a` (1) and `film` (5, 200 000 bytes), both folders known; the phone's calls
/// forgotten.
fn phone_with_a_film() -> (FakePhone, Kept) {
    let nodes = [Node::File("a/1", 1), Node::File("a/2", 1), Node::File("a/3", 1), Node::File("film", 200_000)];
    let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes);
    let kept = Kept::with(&phone);
    assert_eq!(names(&kept.folders(), "/"), ["a", "film"]);
    phone.forget_calls();
    (phone, kept)
}

fn look(files: &PhoneFiles, path: &str) -> Result<Option<ZoneItem>, ZoneError> {
    files.look(path.as_ref(), &CancelToken::new())
}

/// The next wake that says that the storages are to be read.
#[track_caller]
fn hear_the_storages(kept: &mut Kept) {
    let wanted = Wake::Storages(kept.id(), kept.session().epoch());
    loop {
        let wake = kept.wakes.recv_timeout(GUARD).expect("nobody woke the keeper");
        let last = wake == wanted;
        kept.hear(wake);
        if last {
            break;
        }
    }
}

mod negative {
    use super::*;

    #[test]
    fn events_that_fail_in_a_run_do_not_end_its_session() {
        let (phone, mut kept) = phone_with_a_film();
        let epoch = kept.session().epoch();
        let (files, token) = (kept.files(), CancelToken::new());
        let item = look(&files, "/film").unwrap().unwrap();
        let mut reader = files.open(&item, &token).unwrap();
        reader.read_exact(&mut vec![0; 64 * 1024]).unwrap();

        fail_the_events(&mut kept, &phone);
        // A listing would have given way by now.
        for _ in 0..=PUT_OFF {
            files.facts().unwrap();
        }
        kept.hear(Wake::Storages(kept.id(), epoch));

        assert_eq!((kept.session().epoch(), kept.session().end()), (epoch, None));
        assert_eq!(reader.read_to_end(&mut Vec::new()).unwrap(), 200_000 - 64 * 1024, "the file goes on");
        drop(reader);
        drop(files);
        kept.until(|kept| kept.session().epoch() != epoch);
        kept.end(&phone);
    }

    #[test]
    fn a_listing_beside_a_run_is_let_in_though_the_phone_is_to_be_opened_anew() {
        let (phone, mut kept) = phone_with_a_film();
        let epoch = kept.session().epoch();
        let files = kept.files();
        files.facts().unwrap();
        fail_the_events(&mut kept, &phone);

        for _ in 0..2 {
            let listing = Listing::start(&kept, "/a");
            assert_eq!(listing.answer(&mut kept).map(|names| names.len()), Ok(3));
        }

        assert_eq!(kept.session().epoch(), epoch, "nothing was cut for it");
        drop(files);
        kept.until(|kept| kept.session().epoch() != epoch);
        kept.end(&phone);
    }

    #[test]
    fn a_listing_that_waits_already_goes_on_when_a_run_begins() {
        let (phone, mut kept) = two_folders();
        let (session, epoch) = (kept.session(), kept.session().epoch());
        let gate = phone.hold_at(Op::GetObjectInfo);
        let first = Listing::start(&kept, "/a");
        assert!(gate.wait_until_reached());
        fail_the_events(&mut kept, &phone);
        let second = Listing::start(&kept, "/b");
        kept.until_renewal();

        // Only the reopening waits: the run takes the session, and the listing would wait for its whole copy.
        let files = Arc::new(kept.files());
        let run = {
            let files = Arc::clone(&files);
            std::thread::spawn(move || files.facts().map(drop))
        };
        session.until_waiting(2);
        gate.open();

        assert_eq!(run.join().unwrap(), Ok(()));
        assert_eq!(second.answer(&mut kept), Ok(vec!["4".to_owned()]));
        assert_eq!(first.answer(&mut kept).map(|names| names.len()), Ok(3));
        assert_eq!(kept.session().epoch(), epoch);
        drop(files);
        kept.until(|kept| kept.session().epoch() != epoch);
        kept.end(&phone);
    }

    #[test]
    fn the_end_of_a_run_lets_the_phone_be_opened_anew() {
        type Run = fn(&FakePhone, PhoneFiles);
        let runs: [(&str, Run); 5] = [
            ("done", |_, files| drop(look(&files, "/film").unwrap())),
            ("failed", |phone, files| {
                phone.fail(Fault::Refuse { operation: Op::GetObjectHandles, code: 0x2002 });
                assert!(look(&files, "/film").is_err());
            }),
            ("cancelled", |phone, files| {
                let token = CancelToken::new();
                phone.cancel_at(Op::GetObjectHandles, 0, &token);
                assert_eq!(files.look("/film".as_ref(), &token), Err(ZoneError::Cancelled));
            }),
            ("panicked", |_, files| {
                let run = std::thread::spawn(move || {
                    files.facts().unwrap();
                    std::panic::resume_unwind(Box::new("on purpose"));
                });
                assert!(run.join().is_err());
            }),
            ("a file left half read", |_, files| {
                let token = CancelToken::new();
                let item = look(&files, "/film").unwrap().unwrap();
                files.open(&item, &token).unwrap().read_exact(&mut [0; 9]).unwrap();
            }),
        ];
        for (end, run) in runs {
            let (phone, mut kept) = phone_with_a_film();
            let epoch = kept.session().epoch();
            let files = kept.files();
            // Its first question holds the session, also one that fails.
            phone.fail(Fault::Refuse { operation: Op::GetStorageInfo, code: 0x2002 });
            files.facts().unwrap_err();
            fail_the_events(&mut kept, &phone);
            assert_eq!(kept.session().epoch(), epoch, "{end}");

            run(&phone, files);

            hear_the_storages(&mut kept);
            assert_ne!(kept.session().epoch(), epoch, "{end}");
            kept.end(&phone);
        }
    }

    #[test]
    fn files_nobody_asked_hold_nothing() {
        let (phone, mut kept) = phone_with_a_film();
        let epoch = kept.session().epoch();
        let files = kept.files();

        fail_the_events(&mut kept, &phone);

        assert_ne!(kept.session().epoch(), epoch);
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn a_run_that_begins_as_the_session_closes_waits_for_the_next() {
        let (phone, mut kept) = phone_with_a_film();
        let epoch = kept.session().epoch();
        let open = kept.folders().source.open().unwrap().0;
        assert!(open.holds.want_the_end() && open.holds.begin_the_end());
        let files = kept.files();
        let run = std::thread::spawn(move || look(&files, "/film").map(|item| item.map(|item| item.id)));
        kept.until_renewal();
        assert_eq!(phone.calls(), [], "nothing is asked in the old one");

        fail_the_events(&mut kept, &phone);
        kept.until(|kept| kept.session().epoch() != epoch);

        let id = run.join().unwrap().unwrap().unwrap();
        assert_eq!(id.as_str(), format!("{}:5", kept.session().epoch()));
        drop(open);
        kept.end(&phone);
    }

    #[test]
    fn a_run_that_comes_before_the_session_closes_keeps_it() {
        let (phone, mut kept) = phone_with_a_film();
        let open = kept.folders().source.open().unwrap().0;
        assert!(open.holds.want_the_end(), "nobody works in it");
        let files = kept.files();
        files.facts().unwrap();

        assert!(!open.holds.begin_the_end(), "the keeper looks once more in its own turn");

        drop(files);
        hear_the_storages(&mut kept);
        assert!(open.holds.begin_the_end());
        drop(open);
        kept.end(&phone);
    }

    #[test]
    fn a_stuck_session_and_an_unplug_end_a_run_at_once() {
        let (phone, mut kept) = phone_with_a_film();
        let epoch = kept.session().epoch();
        let (files, token) = (kept.files(), CancelToken::new());
        let item = look(&files, "/film").unwrap().unwrap();
        let mut reader = files.open(&item, &token).unwrap();
        reader.read_exact(&mut [0; 9]).unwrap();

        get_stuck(&kept, &phone);
        phone.forget_calls();
        assert_eq!(files.facts(), Err(ZoneError::Silent));
        assert_eq!(phone.calls(), [], "refused unsent");
        kept.until(|kept| kept.keeper.session(kept.id()).is_some_and(|session| session.epoch() != epoch));
        phone.forget_calls();
        // What came already is handed on first.
        let error = reader.read_to_end(&mut Vec::new()).unwrap_err();
        assert_eq!(ZoneError::of(&error), ZoneError::Changed);
        assert_eq!(phone.calls(), []);

        // It works in the new session from here on, and the cable ends that one.
        files.facts().unwrap();
        kept.bus.bus.unplug(&phone);
        kept.hear(Wake::Bus);
        assert_eq!(kept.states(), [], "nobody waits for the run");
        assert_eq!(files.facts(), Err(ZoneError::Gone));
        drop(reader);
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn a_replug_heard_as_one_wake_changes_every_item() {
        let (phone, mut kept) = phone_with_a_film();
        let (files, token) = (kept.files(), CancelToken::new());
        let item = look(&files, "/film").unwrap().unwrap();
        let root = look(&files, "/").unwrap().unwrap();
        let (keys, calls) = (kept.keys(), kept.counted());
        phone.keeping_handles();

        kept.bus.bus.replug(&phone);
        kept.hear(Wake::Bus);
        phone.forget_calls();

        // The zones are the same and nobody was told: the number of the session alone says it.
        assert_eq!((kept.keys(), calls.load(Ordering::SeqCst)), (keys, 0));
        for files in [files, kept.files()] {
            assert_eq!(files.open(&item, &token).err(), Some(ZoneError::Changed));
            assert_eq!(files.children(&root, &token), Err(ZoneError::Changed));
        }
        assert_eq!(phone.calls(), []);
        kept.end(&phone);
    }

    #[test]
    fn an_event_while_the_names_are_read_asks_that_name_again() {
        for (handle, what) in [
            // Renamed after its info was asked.
            (2, "renamed"),
            // Made after the handles were asked.
            (6, "made"),
            // Of another folder: asked too, as nobody knows where it is.
            (5, "elsewhere"),
        ] {
            let nodes = [Node::File("a/1", 1), Node::File("a/2", 1), Node::File("a/3", 1), Node::File("film", 9)];
            let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes).without(Ability::PropertyList);
            phone.without_events();
            let kept = Kept::with(&phone);
            let files = kept.files();
            assert_eq!(look(&files, "/nope"), Ok(None));
            phone.forget_calls();
            let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
            phone.when(Op::GetObjectInfo, 2, move |phone| {
                match handle {
                    2 => phone.rename_on_phone("Internal/a/1", "X"),
                    6 => phone.add_on_phone("Internal", Node::File("a/X", 1)),
                    _ => phone.rename_on_phone("Internal/film", "X"),
                }
                // Its event, heard before the reading is over.
                trees.lock().unwrap().forget(Handle::new(handle).unwrap());
            });

            let found = look(&files, "/a/x").unwrap();

            assert_eq!(found.is_some(), what != "elsewhere", "{what}");
            assert_eq!(asked(&phone, Op::GetObjectInfo), [2, 3, 4, handle], "{what}");
            phone.forget_calls();
            if handle != 5 {
                assert_eq!(look(&files, "/a/y"), Ok(None));
                assert_eq!(asked(&phone, Op::GetObjectInfo), [0; 0], "{what}: the event is in the names now");
            }
            drop(files);
            kept.end(&phone);
        }
    }

    /// `a` (1) with `1` to `3` (2 to 4), of a phone without the property list and without events of its own; the names
    /// of the root are read. An event is heard when the test says so.
    fn without_lists() -> (FakePhone, Kept, PhoneFiles, Arc<Mutex<Trees>>) {
        let nodes = [Node::File("a/1", 1), Node::File("a/2", 1), Node::File("a/3", 1)];
        let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes).without(Ability::PropertyList);
        phone.without_events();
        let kept = Kept::with(&phone);
        let files = kept.files();
        assert_eq!(look(&files, "/nope"), Ok(None));
        phone.forget_calls();
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        (phone, kept, files, trees)
    }

    fn hear(trees: &Mutex<Trees>, handle: u32) {
        trees.lock().unwrap().forget(Handle::new(handle).unwrap());
    }

    #[test]
    fn an_event_while_a_named_object_is_asked_again_is_not_missed() {
        let (phone, kept, files, trees) = without_lists();
        let first = Arc::clone(&trees);
        phone.when(Op::GetObjectInfo, 2, move |_| hear(&first, 2));
        // The fourth question is the second one about `1`: what was asked before it is old now.
        phone.when(Op::GetObjectInfo, 4, move |phone| {
            phone.rename_on_phone("Internal/a/2", "X");
            hear(&trees, 3);
        });

        let found = look(&files, "/a/x").unwrap();

        assert_eq!(found.map(|item| item.path), Some("/a/X".into()));
        assert_eq!(asked(&phone, Op::GetObjectInfo), [2, 3, 4, 2, 3]);
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn an_event_that_names_the_folder_as_its_names_are_read_has_them_read_again() {
        for nth in [1, 3] {
            let (phone, kept, files, trees) = without_lists();
            phone.when(Op::GetObjectInfo, nth, move |phone| {
                // Asked already, or about to be; the event says the folder alone.
                phone.rename_on_phone("Internal/a/1", "X");
                hear(&trees, 1);
            });

            assert!(look(&files, "/a/x").unwrap().is_some(), "{nth}");

            // `a` itself is asked by nobody here: its name was read before.
            assert_eq!(asked(&phone, Op::GetObjectHandles).len(), 3, "the root, and `a` twice");
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn an_event_that_names_the_folder_alone_reads_its_names_again() {
        let (phone, kept, files, trees) = without_lists();
        assert_eq!(look(&files, "/a/x"), Ok(None));
        phone.rename_on_phone("Internal/a/1", "X");
        hear(&trees, 1);

        assert!(look(&files, "/a/x").unwrap().is_some());

        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn names_that_never_come_to_rest_are_an_error() {
        for handle in [1, 2] {
            let (phone, kept, files, trees) = without_lists();
            let stop = Arc::new(AtomicUsize::new(0));
            // Far more than are asked for.
            for nth in 1..=100 {
                let (trees, stop) = (Arc::clone(&trees), Arc::clone(&stop));
                phone.when(Op::GetObjectInfo, nth, move |_| {
                    stop.fetch_add(1, Ordering::SeqCst);
                    hear(&trees, handle);
                });
            }

            assert_eq!(look(&files, "/a/x"), Err(ZoneError::Changed), "{handle}");

            assert!(stop.load(Ordering::SeqCst) < 100, "{handle}: it came to an end by itself");
            phone.forget_cues();
            assert_eq!(look(&files, "/a/x"), Ok(None), "{handle}: nothing of it is believed, and the session goes on");
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn the_keeper_looks_for_a_run_once_more_in_the_turn_it_closes_in() {
        let (phone, mut kept) = phone_with_a_film();
        let (session, epoch) = (kept.session(), kept.session().epoch());
        let source = kept.folders().source;
        let (ready, still) = mpsc::channel();
        let run = std::thread::spawn(move || {
            let open = source.open().unwrap().0;
            Arc::clone(&open.session).standing_still(|| {
                ready.send(()).unwrap();
                // The keeper has seen that nobody works in it, and cannot get the turn yet.
                while open.holds.lets_listings_in() {
                    std::thread::yield_now();
                }
                source.for_a_run(&CancelToken::new()).unwrap()
            })
        });
        still.recv_timeout(GUARD).unwrap();

        kept.hear(Wake::Unheard(kept.id(), epoch));

        let run = run.join().unwrap();
        assert_eq!((kept.session().epoch(), session.end()), (epoch, None), "the run keeps it");
        drop(run);
        hear_the_storages(&mut kept);
        assert_ne!(kept.session().epoch(), epoch);
        kept.end(&phone);
    }

    #[test]
    fn of_a_phone_whose_events_failed_the_names_are_read_at_each_question() {
        let (phone, mut kept) = phone_with_a_film();
        let files = kept.files();
        assert_eq!(look(&files, "/a/x"), Ok(None));
        fail_the_events(&mut kept, &phone);
        phone.rename_on_phone("Internal/a/1", "X");

        let found = look(&files, "/a/x").unwrap().unwrap();

        assert_eq!(found.path.to_str(), Some("/a/X"), "in the same run and session, the handles the same");
        drop(files);
        kept.end(&phone);
    }
}

mod positive {
    use super::*;

    #[test]
    fn another_listing_gets_its_turn_between_two_blocks() {
        let (phone, mut kept) = phone_with_a_film();
        let files = kept.files();
        let item = look(&files, "/film").unwrap().unwrap();
        phone.forget_calls();
        let gate = phone.hold_at(Op::GetPartialObject64);
        let run = std::thread::spawn(move || {
            let token = CancelToken::new();
            files.open(&item, &token).unwrap().read_to_end(&mut Vec::new()).unwrap()
        });
        assert!(gate.wait_until_reached());
        let listing = Listing::start(&kept, "/a");
        kept.session().until_waiting(1);
        gate.open();

        assert_eq!(run.join().unwrap(), 200_000);
        assert_eq!(listing.answer(&mut kept).map(|names| names.len()), Ok(3));

        let calls: Vec<Op> = phone.calls().iter().map(|call| call.operation).collect();
        let (part, handles) = (Op::GetPartialObject64, Op::GetObjectHandles);
        assert_eq!(calls[..3], [Op::GetObjectInfo, part, handles], "it came between the two blocks");
        kept.end(&phone);
    }

    /// `film` (1) of two blocks beside the folder `a` (2) with `1` (3); a copy gets the handle 4.
    fn phone_with_two_blocks() -> (FakePhone, Kept, Arc<PhoneFiles>, ZoneItem) {
        let nodes = [Node::File("film", 2 * BLOCK), Node::File("a/1", 1)];
        let phone = FakePhone::new("One").with_storage("Internal", 1 << 30, 1 << 31, &nodes);
        phone.without_events();
        let kept = Kept::with(&phone);
        let files = Arc::new(kept.files());
        let item = look(&files, "/film").unwrap().unwrap();
        phone.forget_calls();
        (phone, kept, files, item)
    }

    const BLOCK: u64 = 4 * 1024 * 1024;

    fn copy_within(files: &PhoneFiles, item: &ZoneItem) -> Result<u64, ZoneError> {
        let copied = files.copy_within(item, "/a/copy".as_ref(), &CancelToken::new(), &mut |_| {});
        copied.map(|copy| copy.size.get()).map_err(|failure| failure.error)
    }

    #[test]
    fn another_listing_gets_its_turn_between_two_blocks_of_a_copy_within() {
        let (phone, mut kept, files, item) = phone_with_two_blocks();
        let gate = phone.hold_at(Op::SendPartialObject);
        let run = std::thread::spawn(move || copy_within(&files, &item));
        assert!(gate.wait_until_reached());
        let listing = Listing::start(&kept, "/a");
        kept.session().until_waiting(1);
        gate.open();

        assert_eq!(run.join().unwrap(), Ok(2 * BLOCK));
        assert!(listing.answer(&mut kept).is_ok());

        let calls = phone.calls().into_iter().map(|call| call.operation);
        let after: Vec<Op> = calls.skip_while(|operation| *operation != Op::SendPartialObject).take(2).collect();
        assert_eq!(after, [Op::SendPartialObject, Op::GetObjectHandles], "it came between the two blocks");
        kept.end(&phone);
    }

    #[test]
    fn events_of_our_own_blocks_do_not_stop_a_copy_within() {
        let (phone, kept, files, item) = phone_with_two_blocks();
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        for nth in 1..=2 {
            let trees = Arc::clone(&trees);
            phone.when(Op::SendPartialObject, nth, move |_| trees.lock().unwrap().forget(Handle::new(4).unwrap()));
        }

        assert_eq!(copy_within(&files, &item), Ok(2 * BLOCK));

        let calls = phone.calls().into_iter().map(|call| (call.operation, call.parameters.first().copied()));
        let second: Vec<_> = calls.skip_while(|call| call.0 != Op::SendPartialObject).skip(1).take(3).collect();
        let expected =
            [(Op::GetPartialObject64, Some(1)), (Op::GetObjectInfo, Some(4)), (Op::SendPartialObject, Some(4))];
        assert_eq!(second, expected, "it was asked about right before the next block");
        drop(files);
        kept.end(&phone);
    }
}
