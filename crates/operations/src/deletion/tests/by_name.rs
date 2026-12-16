//! The name on a disk without the exclusive rename (`deletion/by_name.rs`), over `Plain::fat()` and `Plain::ntfs()`.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::{fs, io};

use rustix::io::Errno;

use super::*;
use crate::deletion::plain::Call::{self, Case, Empty, Exclusive, Onto};
use crate::system::watched::files;

/// Where an item of `home` gets its new name: `home/docs/new`.
const NEW: &str = "home/docs/new";

/// What is renamed, each with its own way: a full file, an empty one, a link, a folder.
const KINDS: [&str; 4] = ["full", "empty", "link", "folder"];

/// The disks without the exclusive rename: FAT, whose empty file gets another inode at a rename, and NTFS through a
/// driver that writes, where every item keeps its own.
const DISKS: [fn() -> Plain; 2] = [Plain::fat, Plain::ntfs];

/// `home` with an item of each of `KINDS`.
fn ground() -> Arc<TestSandbox> {
    let sandbox = test_sandbox();
    fs::write(sandbox.path("home/full"), "1").unwrap();
    fs::write(sandbox.path("home/empty"), "").unwrap();
    symlink("nowhere", sandbox.path("home/link")).unwrap();
    fs::create_dir(sandbox.path("home/folder")).unwrap();
    fs::write(sandbox.path("home/folder/in"), "2").unwrap();
    Arc::new(sandbox)
}

/// `home/<name>` becomes `NEW`: the answer, and what the disk was asked.
fn named(sandbox: &TestSandbox, plain: Plain, name: &str) -> (Result<(), RenameError>, Vec<Call>) {
    let plain = Arc::new(plain);
    let (from, to) = (format!("home/{name}"), NEW);
    let renames = Renames::Plain(Arc::clone(&plain));
    let (from, to) = (admitted(sandbox, &from, Role::Existing), admitted(sandbox, to, Role::New));
    let answer = rename_new(&renames, &RunTrace::off(), &from, &to, true);
    (answer, plain.calls())
}

fn is_io(answer: &Result<(), RenameError>, errno: Errno) -> bool {
    let is = |error: &io::Error| Errno::from_io_error(error) == Some(errno);
    matches!(answer, Err(RenameError::Io(error)) if is(error))
}

fn snapshot(sandbox: &TestSandbox) -> TreeSnapshot {
    TreeSnapshot::take(sandbox.root.path()).unwrap()
}

/// `text` is written at `path`, over what is there.
fn writing(path: PathBuf, text: &'static str) -> impl Fn() + Send + Sync + 'static {
    move || fs::write(&path, text).unwrap()
}

/// `home/docs` is moved to `home/away`, and another folder is at its path, with what `fill` puts there.
fn another_folder(sandbox: &Arc<TestSandbox>, fill: &'static [&'static str]) -> impl Fn() + Send + Sync + 'static {
    let sandbox = Arc::clone(sandbox);
    move || {
        sandbox.tree.rename("sandbox/home/docs", "sandbox/home/away").unwrap();
        fs::create_dir(sandbox.path("home/docs")).unwrap();
        for name in fill {
            fs::write(sandbox.path("home/docs").join(name), "").unwrap();
        }
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_name_that_is_taken_is_never_replaced() {
        // Taken before anything is asked, and right after the exclusive rename was refused.
        for nth in [1, 2] {
            for name in KINDS {
                for taken in KINDS {
                    let sandbox = ground();
                    let there = Arc::clone(&sandbox);
                    let take = move || match taken {
                        "full" => fs::write(there.path(NEW), "his").unwrap(),
                        "empty" => fs::write(there.path(NEW), "").unwrap(),
                        "link" => symlink("his", there.path(NEW)).unwrap(),
                        _ => fs::create_dir(there.path(NEW)).unwrap(),
                    };
                    let inode = |path: &str| fs::symlink_metadata(sandbox.path(path)).unwrap().ino();
                    // An empty folder made in the instant before the rename of a folder is the one thing that goes.
                    if (nth, name, taken) == (2, "folder", "folder") {
                        continue;
                    }
                    let mine = inode(&format!("home/{name}"));

                    let (answer, calls) = named(&sandbox, Plain::fat().before(nth, take), name);

                    assert!(matches!(answer, Err(RenameError::Exists)), "{nth} {name} {taken}: {answer:?}");
                    assert_eq!(calls.len(), nth, "{name} {taken}");
                    assert_eq!(inode(&format!("home/{name}")), mine);
                    let now = fs::symlink_metadata(sandbox.path(NEW)).unwrap();
                    let kind = (now.is_file(), now.is_symlink(), now.is_dir(), now.len() == 0);
                    let is_as_it_was = match taken {
                        "full" => kind == (true, false, false, false),
                        "empty" => kind == (true, false, false, true),
                        "link" => fs::read_link(sandbox.path(NEW)).unwrap() == Path::new("his"),
                        _ => now.is_dir(),
                    };
                    assert!(is_as_it_was, "{nth} {name} {taken}");
                }
            }
        }
    }

    #[test]
    fn an_error_that_is_not_enotsup_goes_no_way_round() {
        let sandbox = ground();
        let before = snapshot(&sandbox);
        for errno in [Errno::IO, Errno::PERM, Errno::ACCESS, Errno::XDEV, Errno::INVAL, Errno::OPNOTSUPP, Errno::NXIO] {
            for name in KINDS {
                let (answer, calls) = named(&sandbox, Plain::fat().refusing(errno), name);

                assert!(is_io(&answer, errno), "{errno:?} {name}: {answer:?}");
                assert_eq!(calls, [Exclusive]);
                assert_eq!(before.diff(&snapshot(&sandbox)), "");
            }
        }
    }

    /// The disk went with the source, and a folder of the Mac's own is at the path of the new name by then.
    #[test]
    fn a_disk_that_went_takes_nothing_to_the_folder_at_its_path() {
        for name in KINDS {
            let sandbox = ground();
            let there = Arc::clone(&sandbox);
            let gone = move || {
                there.tree.rename("sandbox/home", "sandbox/away").unwrap();
                fs::create_dir_all(there.path("home/docs")).unwrap();
            };

            let (answer, calls) = named(&sandbox, Plain::ntfs().after(1, gone), name);

            assert!(is_io(&answer, Errno::NOENT), "{name}: {answer:?}");
            assert_eq!(calls, [Exclusive]);
            assert_eq!(fs::read_dir(sandbox.path("home/docs")).unwrap().count(), 0);
            assert!(fs::symlink_metadata(sandbox.path("away").join(name)).is_ok());
        }
    }

    /// A disk without `._` files: nothing beside the name is looked at, and a `._` file there stays as it is.
    #[test]
    fn a_disk_without_files_of_marks_looks_for_none() {
        for name in KINDS {
            let sandbox = ground();
            fs::write(sandbox.path("home/docs/._new"), b"\x00\x05\x16\x07 marks").unwrap();
            let plain = Arc::new(Plain::ntfs());
            let renames = Renames::Plain(Arc::clone(&plain));
            let from = admitted(&sandbox, &format!("home/{name}"), Role::Existing);

            let answer = rename_new(&renames, &RunTrace::off(), &from, &admitted(&sandbox, NEW, Role::New), false);

            assert!(answer.is_ok(), "{name}: {answer:?}");
            assert!(fs::symlink_metadata(sandbox.path(NEW)).is_ok(), "{name}");
            assert_eq!(fs::read(sandbox.path("home/docs/._new")).unwrap(), b"\x00\x05\x16\x07 marks", "{name}");
        }
    }

    #[test]
    fn a_folder_put_at_the_path_meanwhile_gets_no_file() {
        let sandbox = ground();

        let (answer, _) = named(&sandbox, Plain::fat().before(2, another_folder(&sandbox, &[])), "full");

        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(fs::read_dir(sandbox.path("home/docs")).unwrap().count(), 0);
        assert_eq!(fs::read_to_string(sandbox.path("home/away/new")).unwrap(), "1");
    }

    #[test]
    fn a_file_that_takes_the_place_of_our_empty_one_is_left() {
        for (name, text) in [("full", "his"), ("full", ""), ("empty", "his"), ("empty", ""), ("link", "")] {
            let sandbox = ground();
            fs::write(sandbox.path("home/his"), text).unwrap();
            let his = fs::metadata(sandbox.path("home/his")).unwrap().ino();
            let mv = Arc::new((sandbox.path("home/his"), sandbox.path(NEW)));
            let take = move || {
                let moved = std::process::Command::new("/bin/mv").arg("-f").arg(&mv.0).arg(&mv.1).status().unwrap();
                assert!(moved.success());
            };

            for disk in DISKS {
                let (answer, calls) = named(&sandbox, disk().after(2, take.clone()), name);

                assert!(matches!(answer, Err(RenameError::Exists)), "{name} {text:?}: {answer:?}");
                assert_eq!(calls, [Exclusive, Empty]);
                assert_eq!(fs::metadata(sandbox.path(NEW)).unwrap().ino(), his);
                assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_ok());
                sandbox.tree.rename(&format!("sandbox/{NEW}"), "sandbox/home/his").unwrap();
            }
        }
    }

    #[test]
    fn what_is_written_into_our_empty_file_before_the_look_is_left() {
        for name in ["full", "empty", "link"] {
            let sandbox = ground();

            let (answer, calls) = named(&sandbox, Plain::fat().after(2, writing(sandbox.path(NEW), "his")), name);

            assert!(matches!(answer, Err(RenameError::Exists)), "{name}: {answer:?}");
            assert_eq!(calls, [Exclusive, Empty]);
            assert_eq!(fs::read_to_string(sandbox.path(NEW)).unwrap(), "his");
            assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_ok());
        }
    }

    #[test]
    fn a_name_that_is_free_again_before_the_look_is_taken_by_nobody() {
        let sandbox = ground();
        let there = Arc::clone(&sandbox);
        let gone = move || there.tree.rename(&format!("sandbox/{NEW}"), "sandbox/home/aside").unwrap();

        let (answer, calls) = named(&sandbox, Plain::fat().after(2, gone), "full");

        assert!(matches!(answer, Err(RenameError::Exists)), "{answer:?}");
        assert_eq!(calls, [Exclusive, Empty]);
        assert_eq!(fs::read_to_string(sandbox.path("home/full")).unwrap(), "1");
    }

    #[test]
    fn a_failed_rename_removes_our_empty_file() {
        for (disk, name) in DISKS.into_iter().flat_map(|disk| ["full", "empty", "link"].map(|name| (disk, name))) {
            let sandbox = ground();
            let before = files_but_links(&sandbox);

            let (answer, calls) = named(&sandbox, disk().failing(1, Errno::IO), name);

            assert!(is_io(&answer, Errno::IO), "{name}: {answer:?}");
            assert_eq!(calls, [Exclusive, Empty, Onto]);
            assert_eq!(files_but_links(&sandbox), before, "{name}");
            assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_ok());
        }
    }

    #[test]
    fn a_failed_rename_never_removes_a_file_that_was_written_to() {
        for (disk, name) in DISKS.into_iter().flat_map(|disk| ["full", "empty", "link"].map(|name| (disk, name))) {
            let sandbox = ground();
            let plain = disk().failing(1, Errno::IO).after(3, writing(sandbox.path(NEW), "his"));

            let (answer, _) = named(&sandbox, plain, name);

            assert!(is_io(&answer, Errno::IO), "{name}: {answer:?}");
            assert_eq!(fs::read_to_string(sandbox.path(NEW)).unwrap(), "his");
            assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_ok());
        }
    }

    #[test]
    fn a_failed_rename_never_removes_another_empty_file() {
        let sandbox = ground();
        fs::write(sandbox.path("home/his"), "").unwrap();
        let his = fs::metadata(sandbox.path("home/his")).unwrap().ino();
        let mv = (sandbox.path("home/his"), sandbox.path(NEW));
        let take = move || {
            assert!(std::process::Command::new("/bin/mv").arg("-f").arg(&mv.0).arg(&mv.1).status().unwrap().success());
        };

        let (answer, _) = named(&sandbox, Plain::fat().failing(1, Errno::IO).after(3, take), "full");

        assert!(is_io(&answer, Errno::IO), "{answer:?}");
        assert_eq!(fs::metadata(sandbox.path(NEW)).unwrap().ino(), his);
    }

    #[test]
    fn a_rename_that_was_done_and_answered_as_failed_removes_nothing() {
        // The empty one is the only copy there is, whether the rename gave it another inode or not.
        for (plain, inodes) in
            [(Plain::fat as fn() -> Plain, "another"), (|| Plain::named("exfat"), "the same"), (Plain::ntfs, "kept")]
        {
            for name in ["full", "empty", "link"] {
                let sandbox = ground();

                let (answer, calls) = named(&sandbox, plain().failing_once_done(1, Errno::IO), name);

                assert!(is_io(&answer, Errno::IO), "{inodes} {name}: {answer:?}");
                assert_eq!(calls, [Exclusive, Empty, Onto]);
                assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_err());
                let now = fs::symlink_metadata(sandbox.path(NEW)).unwrap();
                assert_eq!((now.is_symlink(), now.len()), (name == "link", [1, 0, 7][order(name)]), "{name}");
            }
        }
    }

    /// The source went meanwhile, so nobody can tell whether an empty file at the name is the finished one: nothing is
    /// removed. Beside a file with something in it, the empty one is surely ours, and is told.
    #[test]
    fn an_empty_file_beside_a_source_that_went_stays() {
        for (name, is_told) in [("full", true), ("link", true), ("empty", false)] {
            for disk in DISKS {
                let sandbox = ground();
                let there = Arc::clone(&sandbox);
                let gone = move || there.tree.rename(&format!("sandbox/home/{name}"), "sandbox/home/aside").unwrap();

                let (answer, _) = named(&sandbox, disk().failing(1, Errno::IO).after(3, gone), name);

                let is_left = matches!(&answer, Err(RenameError::LeftEmpty { .. }));
                assert_eq!((is_left, is_io(&answer, Errno::IO)), (is_told, !is_told), "{name}: {answer:?}");
                assert_eq!(fs::metadata(sandbox.path(NEW)).unwrap().len(), 0);
            }
        }
    }

    #[test]
    fn the_clean_up_never_reaches_a_folder_put_at_the_path_meanwhile() {
        let sandbox = ground();
        let plain = Plain::fat().failing(1, Errno::IO).before(3, another_folder(&sandbox, &["new"]));

        let (answer, _) = named(&sandbox, plain, "full");

        assert!(is_io(&answer, Errno::IO), "{answer:?}");
        // The user's own empty file of that name stays, and ours is removed where it is.
        assert!(sandbox.path("home/docs/new").exists());
        assert!(!sandbox.path("home/away/new").exists());
        assert_eq!(fs::read_to_string(sandbox.path("home/full")).unwrap(), "1");
    }

    /// The answer is `LeftEmpty` with the path and why the rename failed.
    fn assert_left(sandbox: &TestSandbox, answer: &Result<(), RenameError>, errno: Errno) {
        let Err(RenameError::LeftEmpty { path, error }) = answer else { unreachable!("{answer:?}") };
        assert_eq!((path, Errno::from_io_error(error)), (&sandbox.path(NEW), Some(errno)));
    }

    #[test]
    fn an_empty_file_that_cannot_be_removed_is_told() {
        for name in ["full", "empty", "link"] {
            let sandbox = ground();

            let (answer, _) = named(&sandbox, Plain::fat().failing(1, Errno::NOSPC).no_removal(), name);

            assert_left(&sandbox, &answer, Errno::NOSPC);
            assert_eq!(fs::metadata(sandbox.path(NEW)).unwrap().len(), 0);
        }
    }

    /// The create answers an error and was done: nobody would say whose the empty file is.
    #[test]
    fn an_empty_file_made_though_the_disk_answered_an_error_is_told() {
        for name in ["full", "empty", "link"] {
            let sandbox = ground();

            let (answer, calls) = named(&sandbox, Plain::fat().denying(2), name);

            assert_left(&sandbox, &answer, Errno::IO);
            assert_eq!(calls, [Exclusive, Empty]);
            assert_eq!(fs::metadata(sandbox.path(NEW)).unwrap().len(), 0);
            assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_ok());

            // What another program wrote by then is no empty file of ours.
            let sandbox = ground();
            let plain = Plain::fat().denying(2).after(2, writing(sandbox.path(NEW), "his"));

            let (answer, _) = named(&sandbox, plain, name);

            assert!(is_io(&answer, Errno::IO), "{name}: {answer:?}");
            assert_eq!(fs::read_to_string(sandbox.path(NEW)).unwrap(), "his");
        }
    }

    #[test]
    fn an_empty_file_that_is_gone_is_not_told_whatever_its_removal_answers() {
        for name in ["full", "empty", "link"] {
            let sandbox = ground();

            let (answer, _) = named(&sandbox, Plain::fat().failing(1, Errno::NOSPC).removing_once_done(), name);

            assert!(is_io(&answer, Errno::NOSPC), "{name}: {answer:?}");
            assert!(fs::symlink_metadata(sandbox.path(NEW)).is_err());
        }
    }

    #[test]
    fn an_empty_file_that_cannot_be_looked_at_is_told() {
        // The folder of the one, or of the other, cannot be looked into after the rename, or before it.
        for (nth, folder, errno) in
            [(3, "home/docs", Errno::IO), (3, "home", Errno::IO), (2, "home/docs", Errno::ACCESS)]
        {
            let sandbox = ground();
            let mode = |path: PathBuf, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
            let path = sandbox.path(folder);
            let plain = Plain::fat().failing(1, Errno::IO).after(nth, move || mode(path.clone(), 0o000));

            let (answer, _) = named(&sandbox, plain, "full");

            mode(sandbox.path(folder), 0o755);
            assert_left(&sandbox, &answer, errno);
            assert_eq!(fs::metadata(sandbox.path(NEW)).unwrap().len(), 0);
            assert_eq!(fs::read_to_string(sandbox.path("home/full")).unwrap(), "1");
        }
    }

    #[test]
    fn a_folder_never_lands_on_a_file_or_a_full_folder_made_meanwhile() {
        for taken in ["file", "empty file", "link", "full folder"] {
            let sandbox = ground();
            let there = Arc::clone(&sandbox);
            let take = move || match taken {
                "file" => fs::write(there.path(NEW), "his").unwrap(),
                "empty file" => fs::write(there.path(NEW), "").unwrap(),
                "link" => symlink("his", there.path(NEW)).unwrap(),
                _ => {
                    fs::create_dir(there.path(NEW)).unwrap();
                    fs::write(there.path(NEW).join("his"), "his").unwrap();
                }
            };

            let (answer, calls) = named(&sandbox, Plain::fat().before(2, take), "folder");

            assert!(matches!(answer, Err(RenameError::Exists)), "{taken}: {answer:?}");
            assert_eq!(calls, [Exclusive, Onto]);
            assert_eq!(fs::read_to_string(sandbox.path("home/folder/in")).unwrap(), "2");
            assert!(!sandbox.path(NEW).join("in").exists());
            assert_eq!(sandbox.path(NEW).join("his").exists(), taken == "full folder");
        }
    }

    #[test]
    fn a_folder_never_lands_on_an_empty_folder_that_is_there() {
        let sandbox = ground();
        let there = Arc::clone(&sandbox);
        let take = move || fs::create_dir(there.path(NEW)).unwrap();

        // It came right after the exclusive rename was refused: the system itself would replace it.
        let (answer, calls) = named(&sandbox, Plain::fat().after(1, take), "folder");

        assert!(matches!(answer, Err(RenameError::Exists)), "{answer:?}");
        assert_eq!(calls, [Exclusive]);
        assert_eq!(fs::read_dir(sandbox.path(NEW)).unwrap().count(), 0);
        assert_eq!(fs::read_to_string(sandbox.path("home/folder/in")).unwrap(), "2");
    }

    #[test]
    fn a_folder_whose_rename_fails_stays() {
        let sandbox = ground();
        let before = snapshot(&sandbox);

        let (answer, calls) = named(&sandbox, Plain::fat().failing(1, Errno::IO), "folder");

        assert!(is_io(&answer, Errno::IO), "{answer:?}");
        assert_eq!(calls, [Exclusive, Onto]);
        assert_eq!(before.diff(&snapshot(&sandbox)), "");
    }

    #[test]
    fn another_item_under_another_case_of_the_name_is_never_renamed_onto() {
        let sandbox = ground();
        fs::write(sandbox.path("home/docs/NEW"), "").unwrap();

        for name in KINDS {
            let (answer, _) = named(&sandbox, Plain::fat(), name);

            assert!(matches!(answer, Err(RenameError::Exists)), "{name}: {answer:?}");
            assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_ok());
        }
        assert_eq!(names(&sandbox, "home/docs"), ["NEW", "b.txt"]);
    }

    fn order(name: &str) -> usize {
        ["full", "empty", "link"].iter().position(|known| *known == name).unwrap()
    }
}

/// Every name in `folder`, sorted, as it is spelled.
fn names(sandbox: &TestSandbox, folder: &str) -> Vec<String> {
    let entries = fs::read_dir(sandbox.path(folder)).unwrap();
    let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// The files of `home` with their texts; the link of `ground` leads nowhere, so it is put aside for the look.
fn files_but_links(sandbox: &TestSandbox) -> Vec<String> {
    sandbox.tree.rename("sandbox/home/link", "sandbox/link").unwrap();
    let found = files(&sandbox.path("home"));
    sandbox.tree.rename("sandbox/link", "sandbox/home/link").unwrap();
    found
}

mod positive {
    use super::*;

    #[test]
    fn no_marks_of_a_hidden_name_of_ours_are_left_by_a_name_of_marks() {
        // Our hidden file has its marks beside it: a temporary name, then a name of marks, and back.
        let sandbox = test_sandbox();
        let marks = b"\x00\x05\x16\x07 marks";
        fs::write(sandbox.path("home/docs/.._u.ccpart-1-1"), "u").unwrap();
        fs::write(sandbox.path("home/docs/._.._u.ccpart-1-1"), marks).unwrap();
        let renames = Renames::Plain(Arc::new(Plain::fat()));
        let at = |name: &str, role| admitted(&sandbox, &format!("home/docs/{name}"), role);

        rename_new(&renames, &RunTrace::off(), &at(".._u.ccpart-1-1", Role::Existing), &at("._u", Role::New), true)
            .unwrap();

        assert_eq!(files(&sandbox.path("home/docs")), ["._u=u", "b.txt=\0"]);

        // What the system gives our empty file there stays when a file of marks, which has none, takes its place.
        fs::write(sandbox.path("home/docs/._.._u.ccold-1-1"), marks).unwrap();
        rename_new(&renames, &RunTrace::off(), &at("._u", Role::Existing), &at(".._u.ccold-1-1", Role::New), true)
            .unwrap();

        assert_eq!(files(&sandbox.path("home/docs")), [".._u.ccold-1-1=u", "b.txt=\0"]);
    }

    #[test]
    fn the_marks_of_a_hidden_name_of_ours_removed_are_written() {
        let sandbox = test_sandbox();
        fs::write(sandbox.path("home/docs/.._u.ccpart-1-1"), "u").unwrap();
        fs::write(sandbox.path("home/docs/._.._u.ccpart-1-1"), b"\x00\x05\x16\x07 marks").unwrap();
        let renames = Renames::Plain(Arc::new(Plain::fat()));
        let at = |name: &str, role| admitted(&sandbox, &format!("home/docs/{name}"), role);
        let recording = Arc::new(commander_testing::RecordingTrace::new(true));
        let writer: Arc<dyn commander_core::Trace> = Arc::<commander_testing::RecordingTrace>::clone(&recording);
        let trace = RunTrace::begin(&writer, commander_core::OperationKind::Copy, 1);

        rename_new(&renames, &trace, &at(".._u.ccpart-1-1", Role::Existing), &at("._u", Role::New), true).unwrap();

        let marks = sandbox.path("home/docs/._.._u.ccpart-1-1");
        let removals: Vec<_> = recording
            .steps()
            .into_iter()
            .map(|(_, step)| step)
            .filter(|step| step.act == commander_core::TraceAct::Call("remove"))
            .map(|step| (step.paths, step.result))
            .collect();
        assert_eq!(removals, [(vec![marks], commander_core::TraceResult::Ok)]);
    }

    /// The way round is chosen by the disk's answer, whatever its file system is called.
    #[test]
    fn any_disk_that_refuses_the_exclusive_rename_takes_the_name_the_long_way() {
        for file_system in ["ntfs", "smbfs", "hfs", "apfs", "", "msdosfs"] {
            for name in KINDS {
                let sandbox = ground();

                let (answer, calls) = named(&sandbox, Plain::named(file_system), name);

                assert!(answer.is_ok(), "{file_system} {name}: {answer:?}");
                let way: &[Call] = if name == "folder" { &[Exclusive, Onto] } else { &[Exclusive, Empty, Onto] };
                assert_eq!(calls, way, "{file_system} {name}");
                assert!(fs::symlink_metadata(sandbox.path(NEW)).is_ok(), "{file_system} {name}");
                assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_err(), "{file_system} {name}");
            }
        }
    }

    /// macOS removes a `._x` that lies alone, or takes it for the marks of `x`, once `x` is made: as in Finder, it is
    /// in the way of nothing (the user's decision). A temporary folder keeps it.
    #[test]
    fn a_free_name_beside_a_lone_file_of_marks_is_taken() {
        for disk in DISKS {
            for name in KINDS {
                let sandbox = ground();
                fs::write(sandbox.path("home/docs/._new"), "alone").unwrap();

                let (answer, _) = named(&sandbox, disk(), name);

                assert!(answer.is_ok(), "{name}: {answer:?}");
                assert!(fs::symlink_metadata(sandbox.path(NEW)).is_ok(), "{name}");
                assert!(fs::symlink_metadata(sandbox.path("home").join(name)).is_err(), "{name}");
            }
        }
    }

    /// The Mac's own disk, whose answer is given as `ENOTSUP`: nobody asks which file system it is.
    #[test]
    fn the_long_way_needs_no_name_of_the_file_system() {
        let sandbox = ground();
        let (from, to) = (admitted(&sandbox, "home/full", Role::Existing), admitted(&sandbox, NEW, Role::New));

        let answer = crate::deletion::by_name::take_name(
            &Renames::System,
            &RunTrace::off(),
            (&from, &to),
            Errno::NOTSUP.into(),
            crate::deletion::Looks::Everything,
        );

        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(fs::read_to_string(sandbox.path(NEW)).unwrap(), "1");
        assert!(!sandbox.path("home/full").exists());
    }

    #[test]
    fn a_file_takes_a_free_name() {
        for disk in DISKS {
            let sandbox = ground();
            let inode = fs::metadata(sandbox.path("home/full")).unwrap().ino();

            let (answer, calls) = named(&sandbox, disk(), "full");

            assert!(answer.is_ok(), "{answer:?}");
            assert_eq!(calls, [Exclusive, Empty, Onto]);
            assert_eq!(fs::read_to_string(sandbox.path(NEW)).unwrap(), "1");
            assert_eq!(fs::metadata(sandbox.path(NEW)).unwrap().ino(), inode);
            assert!(!sandbox.path("home/full").exists());
        }
    }

    #[test]
    fn an_empty_file_takes_a_free_name() {
        for plain in [Plain::fat(), Plain::named("exfat"), Plain::ntfs()] {
            let sandbox = ground();
            let date = fs::metadata(sandbox.path("home/empty")).unwrap().modified().unwrap();

            let (answer, calls) = named(&sandbox, plain, "empty");

            assert!(answer.is_ok(), "{answer:?}");
            assert_eq!(calls, [Exclusive, Empty, Onto]);
            let now = fs::metadata(sandbox.path(NEW)).unwrap();
            assert_eq!((now.len(), now.modified().unwrap()), (0, date));
            assert!(!sandbox.path("home/empty").exists());
        }
    }

    #[test]
    fn a_link_is_renamed_as_itself() {
        let sandbox = ground();

        let (answer, calls) = named(&sandbox, Plain::fat(), "link");

        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(calls, [Exclusive, Empty, Onto]);
        assert_eq!(fs::read_link(sandbox.path(NEW)).unwrap(), Path::new("nowhere"));
        assert!(fs::symlink_metadata(sandbox.path("home/link")).is_err());
    }

    #[test]
    fn a_folder_takes_a_free_name_with_all_in_it() {
        let sandbox = ground();

        let (answer, calls) = named(&sandbox, Plain::fat(), "folder");

        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(calls, [Exclusive, Onto]);
        assert_eq!(fs::read_to_string(sandbox.path(NEW).join("in")).unwrap(), "2");
        assert!(!sandbox.path("home/folder").exists());
    }

    #[test]
    fn a_change_of_case_is_a_rename() {
        for name in ["full", "empty", "link", "folder"] {
            let sandbox = ground();
            let plain = Arc::new(Plain::fat());
            let renames = Renames::Plain(Arc::clone(&plain));
            let from = admitted(&sandbox, &format!("home/{name}"), Role::Existing);
            let to = admitted(&sandbox, &format!("home/{}", name.to_uppercase()), Role::New);

            let first = rename_new(&renames, &RunTrace::off(), &from, &to, true);
            let then =
                rename_case(&renames, &RunTrace::off(), &from, &to, true, || unreachable!("no name is asked for"));

            assert!(matches!(first, Err(RenameError::Exists)), "{name}: {first:?}");
            assert!(then.is_ok(), "{name}: {then:?}");
            assert_eq!(plain.calls(), [Exclusive, Case]);
            let names = names(&sandbox, "home");
            let ours: Vec<_> = names.iter().filter(|there| there.eq_ignore_ascii_case(name)).collect();
            assert_eq!(ours, [&name.to_uppercase()]);
        }
    }

    #[test]
    fn a_rename_into_another_folder() {
        let sandbox = ground();
        let (renames, inside) = (Renames::Plain(Arc::new(Plain::fat())), "home/folder/in");

        for (from, to) in [(inside, "home/in"), ("home/in", "home/docs/in"), ("home/docs/in", inside)] {
            rename_new(
                &renames,
                &RunTrace::off(),
                &admitted(&sandbox, from, Role::Existing),
                &admitted(&sandbox, to, Role::New),
                true,
            )
            .unwrap();

            assert_eq!(fs::read_to_string(sandbox.path(to)).unwrap(), "2");
            assert!(!sandbox.path(from).exists());
        }
    }
}
