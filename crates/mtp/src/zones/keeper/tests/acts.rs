//! The acts of a run beside the other panel's listings and the phone's events.

use commander_core::{ByteSize, EntryKind, NewFile, ZoneError, ZoneFiles, ZoneItem};
use commander_testing::{move_item, remove_item, rename_item};

use super::*;
use crate::datasets::Handle;
use crate::tree::Trees;

/// `a/1` to `a/3` (2 to 4) in `a` (1), `b/4` (6) in `b` (5), and the files of a run that looked at `a/1`, `b` and `b/4`.
fn run() -> (FakePhone, Kept, Arc<PhoneFiles>, [ZoneItem; 3]) {
    let (phone, kept) = two_folders();
    let files = Arc::new(kept.files());
    let items = ["/a/1", "/b", "/b/4"].map(|path| look(&files, path));
    phone.forget_calls();
    (phone, kept, files, items)
}

fn look(files: &PhoneFiles, path: &str) -> ZoneItem {
    files.look(path.as_ref(), &CancelToken::new()).unwrap().unwrap()
}

/// Every question and act since the calls were forgotten, with its parameters.
fn calls(phone: &FakePhone) -> Vec<(Op, Vec<u32>)> {
    phone.calls().into_iter().map(|call| (call.operation, call.parameters)).collect()
}

fn info(handle: u32) -> (Op, Vec<u32>) {
    (Op::GetObjectInfo, vec![handle])
}

fn handles(folder: u32) -> (Op, Vec<u32>) {
    (Op::GetObjectHandles, vec![STORAGE, 0, folder])
}

fn handle(raw: u32) -> Handle {
    Handle::new(raw).unwrap()
}

/// `a` (1) with `one`, `two`, `three` (2 to 4), `b` (5) with `four`, `five` (6, 7), on a storage that ignores case
/// and without events of its own; the files of a run, and its items `a/one` and `b`.
fn ignoring_case() -> (FakePhone, Kept, PhoneFiles, [ZoneItem; 2], Arc<Mutex<Trees>>) {
    let files = [("a/one", 3), ("a/two", 4), ("a/three", 5), ("b/four", 6), ("b/five", 7)];
    let nodes: Vec<Node<'_>> = files.iter().map(|(path, size)| Node::File(path, *size)).collect();
    let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes).ignoring_case();
    phone.without_events();
    let kept = Kept::with(&phone);
    let files = kept.files();
    let items = ["/a/one", "/b"].map(|path| look(&files, path));
    phone.forget_calls();
    let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
    (phone, kept, files, items, trees)
}

/// Renames `a/one` to `new`, or moves it into `b`.
fn do_it(moves: bool, files: &PhoneFiles, [item, folder]: &[ZoneItem; 2]) -> Result<ZoneItem, ZoneError> {
    if moves { move_item(files, item, folder) } else { rename_item(files, item, "new".as_ref()) }
}

/// The questions for the names of `folder`, read anew.
fn list(folder: u32) -> [(Op, Vec<u32>); 2] {
    [handles(folder), (Op::GetPropertyList, vec![folder, 0, 0xDC07, 0, 1])]
}

/// Writes 3 bytes as the new file `path`.
fn write(files: &PhoneFiles, path: &str) -> Result<ZoneItem, ZoneError> {
    let new = NewFile { size: ByteSize::new(3), modified: None };
    let written = files.write_new(path.as_ref(), &new, &mut &b"new"[..], &CancelToken::new(), &mut |_| {});
    written.map_err(|failure| failure.error)
}

mod negative {
    use super::*;

    type Act = fn(&PhoneFiles, &[ZoneItem; 3]) -> Result<ZoneItem, ZoneError>;

    /// Does `act` between the first and the second question of a listing of `/a`, which ends after it.
    #[track_caller]
    fn beside_a_listing(act: Act) -> (FakePhone, Kept, Arc<PhoneFiles>, ZoneItem) {
        let (phone, mut kept, files, items) = run();
        let gate = phone.hold_at(Op::GetObjectHandles);
        let listing = Listing::start(&kept, "/a");
        assert!(gate.wait_until_reached());
        let acting = {
            let files = Arc::clone(&files);
            std::thread::spawn(move || act(&files, &items))
        };
        kept.session().until_waiting(1);
        gate.open();
        let item = acting.join().unwrap().unwrap();
        // It was asked what is in the folder before the act, and the other two after it.
        assert!(listing.answer(&mut kept).is_ok());
        phone.forget_calls();
        (phone, kept, files, item)
    }

    fn rename(files: &PhoneFiles, items: &[ZoneItem; 3]) -> Result<ZoneItem, ZoneError> {
        rename_item(files, &items[0], "new".as_ref())
    }

    fn move_out(files: &PhoneFiles, items: &[ZoneItem; 3]) -> Result<ZoneItem, ZoneError> {
        move_item(files, &items[0], &items[1])
    }

    fn move_in(files: &PhoneFiles, items: &[ZoneItem; 3]) -> Result<ZoneItem, ZoneError> {
        move_item(files, &items[2], &look(files, "/a"))
    }

    fn remove(files: &PhoneFiles, items: &[ZoneItem; 3]) -> Result<ZoneItem, ZoneError> {
        remove_item(files, &items[0]).map(|()| items[0].clone())
    }

    #[test]
    fn a_listing_that_began_before_an_act_does_not_put_back_what_was() {
        let cases: [(&str, Act, &[&str], &[&str]); 4] = [
            ("renamed", rename, &["new", "2", "3"], &["4"]),
            ("moved out", move_out, &["2", "3"], &["1", "4"]),
            ("moved in", move_in, &["1", "2", "3", "4"], &[]),
            ("removed", remove, &["2", "3"], &["4"]),
        ];
        for (case, act, in_a, in_b) in cases {
            let (phone, kept, files, _) = beside_a_listing(act);

            // The tree is right without a question about any object.
            assert_eq!(names(&kept.folders(), "/a"), strings(in_a), "{case}");
            assert_eq!(names(&kept.folders(), "/b"), strings(in_b), "{case}");
            assert_eq!(asked(&phone, Op::GetObjectInfo), [0; 0], "{case}");
            drop(files);
            kept.end(&phone);

            // And the item the act gave is itself for the next one.
            let (phone, kept, files, item) = beside_a_listing(act);
            let expected = if case == "removed" { Err(ZoneError::NotFound) } else { Ok(()) };
            assert_eq!(rename_item(&*files, &item, "again".as_ref()).map(drop), expected, "{case}");
            drop(files);
            kept.end(&phone);
        }
    }

    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_listing_that_began_before_an_act_nobody_knows_the_end_of_does_not_put_back_what_was() {
        let (phone, mut kept, files, items) = run();
        let gate = phone.hold_at(Op::GetObjectHandles);
        let listing = Listing::start(&kept, "/a");
        assert!(gate.wait_until_reached());
        phone.fail(Fault::Refuse { operation: Op::SetPropertyValue, code: 0x2012 });
        let acting = {
            let files = Arc::clone(&files);
            std::thread::spawn(move || rename_item(&*files, &items[0], "new".as_ref()).map(drop))
        };
        kept.session().until_waiting(1);
        gate.open();
        assert_eq!(acting.join().unwrap(), Err(ZoneError::Unconfirmed));
        assert!(listing.answer(&mut kept).is_ok());
        phone.forget_calls();

        assert_eq!(names(&kept.folders(), "/a").len(), 3);

        assert_eq!(asked(&phone, Op::GetObjectInfo), [2], "it is asked what it is now");
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn of_a_phone_whose_events_failed_the_names_are_read_right_before_each_act() {
        let rename = [&[info(2)][..], &list(1), &[info(2)]].concat();
        let to_b = [&[info(2), info(5)][..], &list(5), &[info(2)]].concat();
        for (operation, path, name, checks, parameters) in [
            (Op::SetPropertyValue, "Internal/a/2", "NEW", rename, vec![2, 0xDC07]),
            (Op::MoveObject, "Internal/b/4", "1", to_b, vec![2, STORAGE, 5]),
        ] {
            let (phone, mut kept, files, items) = run();
            assert_eq!(files.look("/b/none".as_ref(), &CancelToken::new()), Ok(None));
            fail_the_events(&mut kept, &phone);
            let act = || match operation {
                Op::MoveObject => move_item(&*files, &items[0], &items[1]),
                _ => rename_item(&*files, &items[0], "new".as_ref()),
            };
            // Its handle stays, and nobody hears of it.
            phone.rename_on_phone(path, name);
            phone.forget_calls();

            assert_eq!(act(), Err(ZoneError::Exists), "{operation:?}");
            assert_eq!(calls(&phone), checks, "{operation:?}");

            phone.rename_on_phone(&format!("{}/{name}", path.rsplit_once('/').unwrap().0), "free");
            phone.forget_calls();
            assert!(act().is_ok(), "{operation:?}");
            let done = [(operation, parameters), info(2)];
            assert_eq!(calls(&phone), [&checks[..], &done].concat(), "nothing comes between");
            drop(files);
            kept.end(&phone);
        }
    }

    fn acts_sent(phone: &FakePhone) -> usize {
        asked(phone, Op::SetPropertyValue).len() + asked(phone, Op::MoveObject).len()
    }

    #[test]
    fn a_name_taken_while_a_named_object_is_asked_again_is_exists() {
        // `first` is named by an event as the list is read, so it is asked once more; `taken` gets the name then.
        for (moves, first, taken, path, name) in
            [(false, 4, 3, "Internal/a/two", "NEW"), (true, 6, 7, "Internal/b/five", "ONE")]
        {
            let (phone, kept, files, items, trees) = ignoring_case();
            // The names of the folder are to be read by the act itself.
            trees.lock().unwrap().forget(handle(first));
            let heard = Arc::clone(&trees);
            phone.when(Op::GetPropertyList, 1, move |_| heard.lock().unwrap().forget(handle(first)));
            // After the item, and the folder of a move, comes the one that was named.
            phone.when(Op::GetObjectInfo, if moves { 3 } else { 2 }, move |phone| {
                phone.rename_on_phone(path, name);
                trees.lock().unwrap().forget(handle(taken));
            });
            let bytes = phone.content(path);

            assert_eq!(do_it(moves, &files, &items), Err(ZoneError::Exists), "moves: {moves}");

            assert_eq!(acts_sent(&phone), 0, "moves: {moves}");
            let now = format!("{}/{name}", path.rsplit_once('/').unwrap().0);
            assert_eq!(phone.content(&now), bytes, "moves: {moves}");
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn an_act_beside_events_without_an_end_sends_nothing() {
        for moves in [false, true] {
            let (phone, kept, files, items, trees) = ignoring_case();
            let named = if moves { 6 } else { 4 };
            trees.lock().unwrap().forget(handle(named));
            for operation in [Op::GetPropertyList, Op::GetObjectInfo] {
                for nth in 1..=100 {
                    let trees = Arc::clone(&trees);
                    phone.when(operation, nth, move |_| trees.lock().unwrap().forget(handle(named)));
                }
            }

            assert_eq!(do_it(moves, &files, &items), Err(ZoneError::Changed), "moves: {moves}");

            assert_eq!(acts_sent(&phone), 0, "moves: {moves}");
            phone.forget_cues();
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn an_item_or_a_folder_named_while_the_target_is_read_is_not_moved() {
        // The item has another name by now, one that is taken there in another case: the phone would replace that file.
        for (path, name, named) in [("Internal/a/one", "FOUR", 2), ("Internal/b", "c", 5)] {
            let (phone, kept, files, items, trees) = ignoring_case();
            phone.when(Op::GetPropertyList, 1, move |phone| {
                phone.rename_on_phone(path, name);
                trees.lock().unwrap().forget(handle(named));
            });

            assert_eq!(do_it(true, &files, &items), Err(ZoneError::Changed), "{path}");

            assert_eq!(acts_sent(&phone), 0, "{path}");
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn a_name_taken_as_the_item_is_asked_again_is_exists() {
        for (moves, folder, taken, path, name, infos) in [
            (false, 1, 3, "Internal/a/two", "NEW", vec![info(2)]),
            (true, 5, 7, "Internal/b/five", "ONE", vec![info(2), info(5)]),
        ] {
            let (phone, kept, files, items, trees) = ignoring_case();
            // The names of the folder are to be read by the act itself.
            trees.lock().unwrap().forget(handle(4));
            let heard = Arc::clone(&trees);
            phone.when(Op::GetPropertyList, 1, move |_| heard.lock().unwrap().forget(handle(2)));
            // The names are read and the item is asked for the last time: then one there gets the name.
            phone.when(Op::GetObjectInfo, infos.len() + 2, move |phone| {
                phone.rename_on_phone(path, name);
                trees.lock().unwrap().forget(handle(taken));
            });

            assert_eq!(do_it(moves, &files, &items), Err(ZoneError::Exists), "moves: {moves}");

            let again = [&list(folder)[..], &[info(2), info(2)], &list(folder)].concat();
            assert_eq!(calls(&phone), [infos, again].concat(), "moves: {moves}");
            drop(files);
            kept.end(&phone);
        }
    }

    /// `ignoring_case`, the names of `a` and `b` read by this run already.
    fn both_known() -> (FakePhone, Kept, PhoneFiles, [ZoneItem; 2], Arc<Mutex<Trees>>) {
        let known = ignoring_case();
        for path in ["/a/none", "/b/none"] {
            assert_eq!(known.2.look(path.as_ref(), &CancelToken::new()), Ok(None));
        }
        known.0.forget_calls();
        known
    }

    #[test]
    fn a_name_that_came_while_the_handles_were_asked_is_exists() {
        for (moves, folder, new, infos) in
            [(false, 1, "a/NEW", vec![info(2)]), (true, 5, "b/ONE", vec![info(2), info(5)])]
        {
            let (phone, kept, files, items, trees) = both_known();
            let gate = phone.hold_at(Op::GetObjectHandles);
            let acting = std::thread::spawn(move || do_it(moves, &files, &items).map(|item| item.path));
            // The list is made, and the new object is not in it; its event is heard before the list is.
            assert!(gate.wait_until_reached());
            phone.add_on_phone("Internal", Node::File(new, 9));
            trees.lock().unwrap().forget(handle(8));
            let bytes = phone.content(&format!("Internal/{new}"));
            gate.open();

            assert_eq!(acting.join().unwrap(), Err(ZoneError::Exists), "{new}");

            assert_eq!(calls(&phone), [&infos[..], &[handles(folder)], &list(folder)].concat(), "{new}");
            assert_eq!(phone.content(&format!("Internal/{new}")), bytes, "{new}");
            kept.end(&phone);
        }
    }

    #[test]
    fn what_came_into_a_folder_while_it_was_listed_is_not_deleted_with_it() {
        let nodes = [Node::File("a", 3), Node::Folder("empty")];
        let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes);
        phone.without_events();
        let kept = Kept::with(&phone);
        let files = kept.files();
        let folder = look(&files, "/empty");
        phone.forget_calls();
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        let gate = phone.hold_at(Op::GetObjectHandles);
        let acting = std::thread::spawn(move || remove_item(&files, &folder));
        // The list is made and empty; then something comes, and its event is heard before the list is.
        assert!(gate.wait_until_reached());
        phone.add_on_phone("Internal", Node::File("empty/new", 9));
        trees.lock().unwrap().forget(handle(3));
        gate.open();

        assert_eq!(acting.join().unwrap(), Err(ZoneError::NotEmpty));

        assert_eq!(calls(&phone), [info(2), handles(2), info(2), handles(2)]);
        assert!(phone.content("Internal/empty/new").is_some());
        kept.end(&phone);
    }

    #[test]
    fn a_delete_beside_events_without_an_end_sends_nothing() {
        let nodes = [Node::File("a", 3), Node::Folder("empty")];
        let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes);
        phone.without_events();
        let kept = Kept::with(&phone);
        let files = kept.files();
        let folder = look(&files, "/empty");
        phone.forget_calls();
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        for nth in 1..=100 {
            let trees = Arc::clone(&trees);
            phone.when(Op::GetObjectHandles, nth, move |_| trees.lock().unwrap().forget(handle(1)));
        }

        assert_eq!(remove_item(&files, &folder), Err(ZoneError::Changed));

        assert_eq!(asked(&phone, Op::DeleteObject), [0; 0]);
        assert!(phone.objects("Internal").iter().any(|object| object.path == "empty"));
        phone.forget_cues();
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn a_send_beside_events_without_an_end_sends_nothing() {
        for is_folder in [false, true] {
            let (phone, kept, files, _, trees) = ignoring_case();
            for operation in [Op::GetPropertyList, Op::GetObjectInfo] {
                for nth in 1..=100 {
                    let trees = Arc::clone(&trees);
                    phone.when(operation, nth, move |_| trees.lock().unwrap().forget(handle(4)));
                }
            }

            let done = if is_folder { files.make_folder("/a/new".as_ref()) } else { write(&files, "/a/new") };

            assert_eq!(done, Err(ZoneError::Changed));
            assert_eq!(asked(&phone, Op::SendObjectInfo), [0; 0]);
            phone.forget_cues();
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn a_name_that_came_while_the_handles_were_asked_is_never_sent_onto() {
        let (phone, kept, files, _, trees) = both_known();
        // The first list is the root's; the folder is asked about right before its own.
        let (send, gates) = mpsc::channel();
        phone.when(Op::GetObjectInfo, 1, move |phone| send.send(phone.hold_at(Op::GetObjectHandles)).unwrap());
        let acting = std::thread::spawn(move || write(&files, "/a/new"));
        let gate = gates.recv_timeout(GUARD).unwrap();
        // The list is made, and the new object is not in it.
        assert!(gate.wait_until_reached());
        phone.add_on_phone("Internal", Node::File("a/NEW", 9));
        trees.lock().unwrap().forget(handle(8));
        gate.open();

        assert_eq!(acting.join().unwrap(), Err(ZoneError::Exists));

        assert_eq!(asked(&phone, Op::SendObjectInfo), [0; 0]);
        assert_eq!(phone.content("Internal/a/NEW").map(|bytes| bytes.len()), Some(9));
        kept.end(&phone);
    }

    #[test]
    fn a_folder_renamed_while_its_names_are_read_gets_nothing() {
        for (is_folder, is_heard) in [(false, true), (true, true), (false, false), (true, false)] {
            let (phone, kept, files, _, trees) = ignoring_case();
            // The names of the folder are to be read by the send itself.
            trees.lock().unwrap().forget(handle(4));
            if !is_heard {
                trees.lock().unwrap().set_unheard();
            }
            phone.when(Op::GetPropertyList, 1, move |phone| {
                phone.rename_on_phone("Internal/a", "z");
                if is_heard {
                    trees.lock().unwrap().forget(handle(1));
                }
            });

            let done = if is_folder { files.make_folder("/a/new".as_ref()) } else { write(&files, "/a/new") };

            assert_eq!(done, Err(ZoneError::Changed), "{is_folder}, {is_heard}");
            assert_eq!(asked(&phone, Op::SendObjectInfo), [0; 0], "{is_folder}, {is_heard}");
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn another_case_that_comes_while_our_own_entry_is_found_alone_keeps_it() {
        for operation in [Op::GetObjectHandles, Op::GetPropertyList] {
            let nodes = [Node::File("a/one", 3)];
            let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes);
            phone.without_events();
            let kept = Kept::with(&phone);
            let files = kept.files();
            let ours = write(&files, "/a/new").unwrap();
            let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
            let gate = phone.hold_at(operation);
            let acting = std::thread::spawn(move || remove_item(&files, &ours));
            // The answer is made without it.
            assert!(gate.wait_until_reached());
            phone.add_on_phone("Internal", Node::File("a/NEW", 9));
            trees.lock().unwrap().forget(handle(4));
            gate.open();

            let expected = ZoneError::Failed { kind: "not-ours-alone".to_owned() };
            assert_eq!(acting.join().unwrap(), Err(expected), "{operation:?}");

            assert_eq!(asked(&phone, Op::DeleteObject), [0; 0], "{operation:?}");
            kept.end(&phone);
        }
    }

    #[test]
    fn an_entry_without_a_name_that_an_event_names_is_company_all_the_same() {
        let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &[Node::File("a/one", 3)]);
        phone.without_events();
        let kept = Kept::with(&phone);
        let files = kept.files();
        let ours = write(&files, "/a/new").unwrap();
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        phone.list_a_number("Internal/a", 77);
        phone.when(Op::GetPropertyList, 1, move |_| trees.lock().unwrap().forget(handle(77)));

        let expected = ZoneError::Failed { kind: "not-ours-alone".to_owned() };
        assert_eq!(remove_item(&files, &ours), Err(expected));

        assert_eq!(asked(&phone, Op::DeleteObject), [0; 0]);
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn an_entry_without_a_name_that_comes_after_the_list_is_company_too() {
        let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &[Node::File("a/one", 3)]);
        phone.without_events();
        let kept = Kept::with(&phone);
        let files = kept.files();
        let ours = write(&files, "/a/new").unwrap();
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        // The handles were asked before it came: only its event tells of it.
        phone.when(Op::GetPropertyList, 1, move |phone| {
            phone.list_a_number("Internal/a", 77);
            trees.lock().unwrap().forget(handle(77));
        });

        let expected = ZoneError::Failed { kind: "not-ours-alone".to_owned() };
        assert_eq!(remove_item(&files, &ours), Err(expected));

        assert_eq!(asked(&phone, Op::DeleteObject), [0; 0]);
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn a_file_rewritten_while_it_was_asked_about_is_not_deleted() {
        let (phone, kept, files, items, trees) = ignoring_case();
        let gate = phone.hold_at(Op::GetObjectInfo);
        let acting = std::thread::spawn(move || remove_item(&files, &items[0]));
        // Another case of its name: the new bytes are in its file.
        assert!(gate.wait_until_reached());
        phone.add_on_phone("Internal", Node::File("a/ONE", 9));
        trees.lock().unwrap().forget(handle(2));
        gate.open();

        assert_eq!(acting.join().unwrap(), Err(ZoneError::Changed));

        assert_eq!(calls(&phone), [info(2), info(2)]);
        kept.end(&phone);
    }

    #[test]
    fn events_that_fail_in_the_middle_of_an_act_have_the_names_read_anew() {
        for (moves, folder, path, name, infos) in [
            (false, 1, "Internal/a/two", "NEW", vec![info(2)]),
            (true, 5, "Internal/b/five", "ONE", vec![info(2), info(5)]),
        ] {
            let (phone, kept, files, items, trees) = both_known();
            let heard = Arc::clone(&trees);
            phone.when(Op::GetObjectHandles, 1, move |_| heard.lock().unwrap().forget(handle(2)));
            // The names are good and the item is asked again: the name is taken now, and its event is lost.
            phone.when(Op::GetObjectInfo, infos.len() + 1, move |phone| {
                phone.rename_on_phone(path, name);
                trees.lock().unwrap().set_unheard();
            });

            assert_eq!(do_it(moves, &files, &items), Err(ZoneError::Exists), "moves: {moves}");

            // The item is one of the names for a rename alone: there its event has them read anew already.
            let first = if moves { [handles(folder), handles(folder)] } else { list(folder) };
            let again = [&first[..], &[info(2)], &list(folder), &[info(2)]].concat();
            assert_eq!(calls(&phone), [infos, again].concat(), "moves: {moves}");
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn an_event_that_comes_in_our_own_act_is_not_taken_for_ours() {
        let (phone, kept, files, items) = run();
        phone.without_events();
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        phone.when(Op::SetPropertyValue, 1, move |phone| {
            phone.rename_on_phone("Internal/a/2", "X");
            // Its event, heard before the act is over.
            trees.lock().unwrap().forget(handle(3));
        });
        let item = rename_item(&*files, &items[0], "new".as_ref()).unwrap();
        phone.forget_calls();

        assert_eq!(rename_item(&*files, &item, "x".as_ref()), Err(ZoneError::Exists));

        assert_eq!(asked(&phone, Op::SetPropertyValue), [0; 0]);
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn an_item_an_event_names_as_its_new_name_is_read_is_asked_again() {
        let (phone, kept, files, items) = run();
        assert_eq!(names(&kept.folders(), "/a"), ["1", "2", "3"]);
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        // The second info is the one after the act.
        phone.when(Op::GetObjectInfo, 2, move |_| trees.lock().unwrap().forget(handle(2)));
        let item = rename_item(&*files, &items[0], "new".as_ref()).unwrap();
        phone.forget_calls();

        assert_eq!(names(&kept.folders(), "/a"), ["new", "2", "3"]);

        assert_eq!(asked(&phone, Op::GetObjectInfo), [2]);
        assert!(rename_item(&*files, &item, "again".as_ref()).is_ok());
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn what_the_tree_calls_a_folder_is_listed_before_its_delete() {
        // The item and the phone say a file; a listing said a folder.
        let (phone, kept, files, items) = run();
        let shared = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        let mut trees = shared.lock().unwrap();
        let tree = trees.of(STORAGE);
        let mut object = tree.object(Some(handle(1)), handle(2)).unwrap().clone();
        object.kind = EntryKind::Folder;
        tree.put(Some(handle(1)), object);
        drop(trees);

        let removed = remove_item(&*files, &items[0]);

        assert_eq!(removed, Err(ZoneError::Failed { kind: "mtp-201a".to_owned() }));
        assert_eq!(calls(&phone), [info(2), handles(2)]);
        drop(files);
        kept.end(&phone);
    }
}

mod positive {
    use super::*;

    fn moved(item: u32) -> (Op, Vec<u32>) {
        (Op::MoveObject, vec![item, STORAGE, 5])
    }

    #[test]
    fn an_event_that_changed_nothing_lets_the_act_through() {
        let renamed = [(Op::SetPropertyValue, vec![2, 0xDC07])];
        let (first, target) = ([info(2)], [info(2), info(5)]);
        let cases = [
            // The item is asked again by the reading, which cannot know that it is elsewhere, and as the last one.
            (false, 2, [&first[..], &list(1), &[info(2), info(2)], &renamed, &[info(2)]].concat()),
            (true, 2, [&target[..], &list(5), &[info(2), info(2)], &[moved(2)], &[info(2)]].concat()),
            // A folder that is named has its names read again.
            (false, 1, [&first[..], &list(1), &list(1), &renamed, &[info(2)]].concat()),
            (true, 5, [&target[..], &list(5), &list(5), &[info(5)], &[moved(2)], &[info(2)]].concat()),
        ];
        for (moves, named, asked) in cases {
            let (phone, kept, files, items, trees) = ignoring_case();
            // The names of the folder are to be read by the act itself.
            trees.lock().unwrap().forget(handle(4));
            phone.when(Op::GetPropertyList, 1, move |_| trees.lock().unwrap().forget(handle(named)));

            assert!(do_it(moves, &files, &items).is_ok(), "moves: {moves}, {named}");

            assert_eq!(calls(&phone), asked, "moves: {moves}, {named}");
            drop(files);
            kept.end(&phone);
        }
    }

    #[test]
    fn a_file_that_came_to_another_folder_costs_the_delete_of_ours_no_other_list() {
        let nodes = [Node::File("a/one", 3), Node::File("b/two", 3)];
        let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &nodes);
        phone.without_events();
        let kept = Kept::with(&phone);
        let files = kept.files();
        let ours = write(&files, "/a/new").unwrap();
        let trees = Arc::clone(&kept.folders().source.open().unwrap().0.trees);
        phone.when(Op::GetPropertyList, 1, move |_| trees.lock().unwrap().forget(handle(4)));
        phone.forget_calls();

        remove_item(&files, &ours).unwrap();

        let of_the_folder = calls(&phone).into_iter().filter(|call| *call == handles(1)).count();
        assert_eq!(of_the_folder, 1, "{:?}", calls(&phone));
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn a_late_event_of_our_own_entry_lets_its_delete_through() {
        let (phone, kept, files, _, trees) = ignoring_case();
        let new = NewFile { size: ByteSize::new(3), modified: None };
        let ours =
            files.write_new("/a/new".as_ref(), &new, &mut &b"new"[..], &CancelToken::new(), &mut |_| {}).unwrap();
        phone.forget_calls();
        phone.when(Op::GetPropertyList, 1, move |_| trees.lock().unwrap().forget(handle(8)));

        assert_eq!(remove_item(&files, &ours), Ok(()));

        // Asked again whole: by the reading, then as the item and among the names.
        let again = [&[info(8)][..], &list(1)].concat();
        let calls = calls(&phone);
        assert_eq!(calls[..3], again);
        assert_eq!(calls[calls.len() - 4..], [&again[..], &[(Op::DeleteObject, vec![8, 0])]].concat());
        drop(files);
        kept.end(&phone);
    }

    #[test]
    fn a_phone_that_names_the_folder_something_landed_in_loses_no_move() {
        let (phone, kept, files, items, trees) = ignoring_case();
        let second = look(&files, "/a/two");
        assert!(do_it(true, &files, &items).is_ok());
        phone.forget_calls();
        // Its event comes late, in the next move.
        phone.when(Op::GetObjectInfo, 1, move |_| trees.lock().unwrap().forget(handle(5)));

        assert!(move_item(&files, &second, &items[1]).is_ok());

        let asked = [&[info(3), info(5)][..], &list(5), &[info(5), moved(3), info(3)]].concat();
        assert_eq!(calls(&phone), asked);
        drop(files);
        kept.end(&phone);
    }
}
