use std::fs;
use std::os::fd::AsFd;
use std::os::unix::fs::symlink;
use std::path::Path;

use commander_testing::{FakeTrash, TreeSnapshot};

use super::{Removal, RemoveError, RenameError, remove, rename_case, rename_new, swap, trash};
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
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/none.txt", Role::New),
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
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/b.txt", Role::New),
        );

        assert!(matches!(result, Err(RenameError::Exists)), "{result:?}");
        assert_eq!(before.diff(&TreeSnapshot::take(sandbox.root.path()).unwrap()), "");
    }

    #[test]
    fn rename_case_refuses_another_item() {
        let sandbox = test_sandbox();
        let before = TreeSnapshot::take(sandbox.root.path()).unwrap();

        let result = rename_case(
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/b.txt", Role::Existing),
        );

        assert!(matches!(result, Err(RenameError::Exists)), "{result:?}");
        assert_eq!(before.diff(&TreeSnapshot::take(sandbox.root.path()).unwrap()), "");
    }

    #[test]
    fn remove_refuses_a_folder_that_is_not_empty() {
        let sandbox = test_sandbox();

        let result = remove(&admitted(&sandbox, "home/docs", Role::Existing), Removal::EmptyFolder);

        assert!(matches!(result, Err(RemoveError::NotEmpty)), "{result:?}");
        assert!(sandbox.path("home/docs/b.txt").exists());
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

        let result = remove(&admitted(&sandbox, "home/a.txt", Role::Existing), Removal::File);

        assert!(matches!(result, Err(RemoveError::Locked)), "{result:?}");
        assert!(sandbox.path("home/a.txt").exists());
    }

    #[test]
    fn remove_never_follows_a_link() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/a.txt"), sandbox.path("home/l")).unwrap();

        remove(&admitted(&sandbox, "home/l", Role::Existing), Removal::Link).unwrap();

        assert!(fs::symlink_metadata(sandbox.path("home/l")).is_err());
        assert_eq!(fs::read(sandbox.path("home/a.txt")).unwrap().len(), 1);
    }

    #[test]
    fn rename_new_moves_a_link_as_itself() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/docs/b.txt"), sandbox.path("home/link")).unwrap();

        rename_new(&admitted(&sandbox, "home/link", Role::Existing), &admitted(&sandbox, "home/moved", Role::New))
            .unwrap();

        assert_eq!(fs::read_link(sandbox.path("home/moved")).unwrap(), sandbox.path("home/docs/b.txt"));
        assert!(fs::symlink_metadata(sandbox.path("home/link")).is_err());
        assert_eq!(fs::read(sandbox.path("home/docs/b.txt")).unwrap().len(), 1);
    }
}

mod positive {
    use super::*;

    #[test]
    fn swap_exchanges_two_files() {
        let sandbox = test_sandbox();
        fs::write(sandbox.path("home/a.txt"), "1").unwrap();
        fs::write(sandbox.path("home/docs/b.txt"), "2").unwrap();

        swap(&admitted(&sandbox, "home/a.txt", Role::Existing), &admitted(&sandbox, "home/docs/b.txt", Role::Existing))
            .unwrap();

        assert_eq!(fs::read_to_string(sandbox.path("home/a.txt")).unwrap(), "2");
        assert_eq!(fs::read_to_string(sandbox.path("home/docs/b.txt")).unwrap(), "1");
    }

    #[test]
    fn remove_deletes_an_admitted_file() {
        let sandbox = test_sandbox();

        remove(&admitted(&sandbox, "home/a.txt", Role::Existing), Removal::File).unwrap();

        assert!(fs::symlink_metadata(sandbox.path("home/a.txt")).is_err());
    }

    #[test]
    fn remove_deletes_an_empty_folder() {
        let sandbox = test_sandbox();
        fs::create_dir(sandbox.path("home/empty")).unwrap();

        remove(&admitted(&sandbox, "home/empty", Role::Existing), Removal::EmptyFolder).unwrap();

        assert!(fs::symlink_metadata(sandbox.path("home/empty")).is_err());
    }

    #[test]
    fn trash_hands_the_item_to_the_port() {
        let sandbox = test_sandbox();
        let port = FakeTrash::new();

        let moved = trash(&admitted(&sandbox, "home/a.txt", Role::Existing), &port).unwrap();

        assert_eq!(moved, Path::new("/fake-trash/a.txt"));
        assert_eq!(port.trashed(), [sandbox.path("home/a.txt")]);
    }

    #[test]
    fn rename_case_renames_the_same_inode() {
        use std::os::unix::fs::MetadataExt;
        let sandbox = test_sandbox();
        let before = fs::symlink_metadata(sandbox.path("home/a.txt")).unwrap().ino();

        rename_case(&admitted(&sandbox, "home/a.txt", Role::Existing), &admitted(&sandbox, "home/A.txt", Role::New))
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
            &admitted(&sandbox, "home/a.txt", Role::Existing),
            &admitted(&sandbox, "home/docs/c.txt", Role::New),
        )
        .unwrap();

        assert!(fs::symlink_metadata(sandbox.path("home/a.txt")).is_err());
        assert_eq!(fs::read(sandbox.path("home/docs/c.txt")).unwrap().len(), 1);
    }
}
