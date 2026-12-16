use std::fs;
use std::os::fd::AsFd;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::Arc;

use commander_core::RunTrace;
use commander_testing::{FakeTrash, TreeSnapshot};

use super::plain::Plain;
use super::{Removal, RemoveError, RenameError, Renames, Swapped, remove, rename_case, rename_new, swap, trash};
use crate::executor::walk::Itself;
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{Admitted, Reach, Role};

fn admitted(sandbox: &TestSandbox, relative: &str, role: Role) -> Admitted {
    Reach::Sandbox(sandbox.root.clone()).admit(&sandbox.path(relative), role).unwrap()
}

mod negative {
    use super::*;

    #[test]
    fn swap_refuses_a_missing_target() {
        let sandbox = test_sandbox();

        let result = swap(
            &Renames::System,
            &RunTrace::off(),
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/none.txt", Role::New),
            &Itself::at(&sandbox.path("home/a.txt")).unwrap(),
            false,
            || unreachable!("no name is asked for"),
        );

        assert!(matches!(result, Err(RenameError::Io(_))), "{result:?}");
        assert_eq!(fs::read(sandbox.path("home/a.txt")).unwrap().len(), 1);
        assert!(fs::symlink_metadata(sandbox.path("home/docs/none.txt")).is_err());
    }

    #[test]
    fn rename_new_never_replaces() {
        let sandbox = test_sandbox();
        let before = TreeSnapshot::take(sandbox.root.path()).unwrap();

        let result = rename_new(
            &Renames::System,
            &RunTrace::off(),
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/b.txt", Role::New),
            false,
        );

        assert!(matches!(result, Err(RenameError::Exists)), "{result:?}");
        assert_eq!(before.diff(&TreeSnapshot::take(sandbox.root.path()).unwrap()), "");
    }

    #[test]
    fn rename_case_refuses_another_item() {
        let sandbox = test_sandbox();
        let before = TreeSnapshot::take(sandbox.root.path()).unwrap();

        let result = rename_case(
            &Renames::System,
            &RunTrace::off(),
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/b.txt", Role::Existing),
            false,
            || unreachable!("no name is asked for"),
        );

        assert!(matches!(result, Err(RenameError::Exists)), "{result:?}");
        assert_eq!(before.diff(&TreeSnapshot::take(sandbox.root.path()).unwrap()), "");
    }

    #[test]
    fn remove_refuses_a_folder_that_is_not_empty() {
        let sandbox = test_sandbox();

        let result = remove(&RunTrace::off(), &admitted(&sandbox, "home/docs", Role::Existing), Removal::EmptyFolder);

        assert!(matches!(result, Err(RemoveError::NotEmpty)), "{result:?}");
        assert!(sandbox.path("home/docs/b.txt").exists());
    }

    #[test]
    fn a_folder_that_holds_files_of_marks_alone_is_not_removed() {
        // macOS would remove it with them, whatever they hold.
        for bytes in [&b"a file of the user's"[..], b"\x00\x05\x16\x07 marks"] {
            let sandbox = test_sandbox();
            fs::create_dir(sandbox.path("home/t")).unwrap();
            fs::write(sandbox.path("home/t/._u"), bytes).unwrap();

            let result = remove(&RunTrace::off(), &admitted(&sandbox, "home/t", Role::Existing), Removal::EmptyFolder);

            assert!(matches!(result, Err(RemoveError::NotEmpty)), "{result:?}");
            assert_eq!(fs::read(sandbox.path("home/t/._u")).unwrap(), bytes);
        }
    }

    #[test]
    fn a_locked_file_is_not_removed() {
        struct Unlock(fs::File);
        impl Drop for Unlock {
            fn drop(&mut self) {
                let _ = commander_macos::set_flags(self.0.as_fd(), 0);
            }
        }
        let sandbox = test_sandbox();
        let file = fs::File::open(sandbox.path("home/a.txt")).unwrap();
        commander_macos::set_flags(file.as_fd(), commander_macos::UF_IMMUTABLE).unwrap();
        let _unlock = Unlock(file);

        let result = remove(&RunTrace::off(), &admitted(&sandbox, "home/a.txt", Role::Existing), Removal::File);

        assert!(matches!(result, Err(RemoveError::Locked)), "{result:?}");
        assert!(sandbox.path("home/a.txt").exists());
    }

    #[test]
    fn remove_never_follows_a_link() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/a.txt"), sandbox.path("home/l")).unwrap();

        remove(&RunTrace::off(), &admitted(&sandbox, "home/l", Role::Existing), Removal::Link).unwrap();

        assert!(fs::symlink_metadata(sandbox.path("home/l")).is_err());
        assert_eq!(fs::read(sandbox.path("home/a.txt")).unwrap().len(), 1);
    }

    #[test]
    fn rename_new_moves_a_link_as_itself() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/docs/b.txt"), sandbox.path("home/link")).unwrap();

        rename_new(
            &Renames::System,
            &RunTrace::off(),
            &admitted(&sandbox, "home/link", Role::Existing),
            &admitted(&sandbox, "home/moved", Role::New),
            false,
        )
        .unwrap();

        assert_eq!(fs::read_link(sandbox.path("home/moved")).unwrap(), sandbox.path("home/docs/b.txt"));
        assert!(fs::symlink_metadata(sandbox.path("home/link")).is_err());
        assert_eq!(fs::read(sandbox.path("home/docs/b.txt")).unwrap().len(), 1);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_double_changes_the_case_of_an_empty_file_once() {
        let sandbox = test_sandbox();
        fs::write(sandbox.path("home/empty"), "").unwrap();
        let renames = Renames::Plain(Arc::new(Plain::another_inode()));

        let (from, to) = ("home/empty", "home/EMPTY");
        let (from, to) = (admitted(&sandbox, from, Role::Existing), admitted(&sandbox, to, Role::New));
        rename_case(&renames, &RunTrace::off(), &from, &to, false, || unreachable!("no name is asked for")).unwrap();

        let names = fs::read_dir(sandbox.path("home")).unwrap().map(|entry| entry.unwrap().file_name());
        assert_eq!(names.filter(|name| name.eq_ignore_ascii_case("empty")).collect::<Vec<_>>(), ["EMPTY"]);
    }

    /// Another file system gives an empty file another inode, and nothing else another anything: what the tests of both
    /// executors stand on.
    #[test]
    fn the_double_gives_an_empty_file_alone_another_inode() {
        use std::os::unix::fs::MetadataExt;
        let sandbox = test_sandbox();
        fs::write(sandbox.path("home/empty"), "").unwrap();
        fs::write(sandbox.path("home/full"), "1").unwrap();
        fs::create_dir(sandbox.path("home/folder")).unwrap();
        symlink("nowhere", sandbox.path("home/link")).unwrap();
        for (name, keeps) in [("empty", false), ("full", true), ("folder", true), ("link", true)] {
            for (plain, keeps) in [(Plain::another_inode(), keeps), (Plain::as_the_mac(), true)] {
                let (from, to) = (format!("home/{name}"), format!("home/docs/{name}"));
                let facts = |at: &str| {
                    let now = fs::symlink_metadata(sandbox.path(at)).unwrap();
                    (now.ino(), (now.len(), now.modified().unwrap(), now.created().unwrap(), now.mode()))
                };
                let before = facts(&from);
                let renames = Renames::Plain(Arc::new(plain));

                let admitted = (admitted(&sandbox, &from, Role::Existing), admitted(&sandbox, &to, Role::New));
                rename_new(&renames, &RunTrace::off(), &admitted.0, &admitted.1, false).unwrap();

                let after = facts(&to);
                assert_eq!((before.0 == after.0, before.1), (keeps, after.1), "{name}");
                sandbox.tree.rename(&format!("sandbox/{to}"), &format!("sandbox/{from}")).unwrap();
            }
        }
    }

    #[test]
    fn swap_exchanges_two_files() {
        let sandbox = test_sandbox();
        fs::write(sandbox.path("home/a.txt"), "1").unwrap();
        fs::write(sandbox.path("home/docs/b.txt"), "2").unwrap();

        let swapped = swap(
            &Renames::System,
            &RunTrace::off(),
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/b.txt", Role::Existing),
            &Itself::at(&sandbox.path("home/docs/b.txt")).unwrap(),
            false,
            || unreachable!("no name is asked for"),
        );

        assert_eq!(swapped.unwrap(), Swapped::AtOnce);
        assert_eq!(fs::read_to_string(sandbox.path("home/a.txt")).unwrap(), "2");
        assert_eq!(fs::read_to_string(sandbox.path("home/docs/b.txt")).unwrap(), "1");
    }

    #[test]
    fn remove_deletes_an_admitted_file() {
        let sandbox = test_sandbox();

        remove(&RunTrace::off(), &admitted(&sandbox, "home/a.txt", Role::Existing), Removal::File).unwrap();

        assert!(fs::symlink_metadata(sandbox.path("home/a.txt")).is_err());
    }

    #[test]
    fn remove_deletes_an_empty_folder() {
        let sandbox = test_sandbox();
        fs::create_dir(sandbox.path("home/empty")).unwrap();

        remove(&RunTrace::off(), &admitted(&sandbox, "home/empty", Role::Existing), Removal::EmptyFolder).unwrap();

        assert!(fs::symlink_metadata(sandbox.path("home/empty")).is_err());
    }

    #[test]
    fn trash_hands_the_item_to_the_port() {
        let sandbox = test_sandbox();
        let port = FakeTrash::new();

        let moved = trash(&RunTrace::off(), &admitted(&sandbox, "home/a.txt", Role::Existing), &port).unwrap();

        assert_eq!(moved, Path::new("/fake-trash/a.txt"));
        assert_eq!(port.trashed(), [sandbox.path("home/a.txt")]);
    }

    #[test]
    fn rename_case_renames_the_same_inode() {
        use std::os::unix::fs::MetadataExt;
        let sandbox = test_sandbox();
        let before = fs::symlink_metadata(sandbox.path("home/a.txt")).unwrap().ino();

        rename_case(
            &Renames::System,
            &RunTrace::off(),
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/A.txt", Role::New),
            false,
            || unreachable!("no name is asked for"),
        )
        .unwrap();

        let names: Vec<_> =
            fs::read_dir(sandbox.path("home")).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert!(names.iter().any(|name| name == "A.txt") && !names.iter().any(|name| name == "a.txt"), "{names:?}");
        assert_eq!(fs::symlink_metadata(sandbox.path("home/A.txt")).unwrap().ino(), before);
    }

    #[test]
    fn rename_new_takes_a_free_name() {
        let sandbox = test_sandbox();

        rename_new(
            &Renames::System,
            &RunTrace::off(),
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/c.txt", Role::New),
            false,
        )
        .unwrap();

        assert!(fs::symlink_metadata(sandbox.path("home/a.txt")).is_err());
        assert_eq!(fs::read(sandbox.path("home/docs/c.txt")).unwrap().len(), 1);
    }
}

mod by_case;
mod by_name;
mod by_renames;
