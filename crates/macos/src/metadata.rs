//! An item's metadata that `rustix` cannot set or read: the ACL, the creation date and the flags.

use std::fs::OpenOptions;
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use commander_core::Timestamp;

use crate::ffi;

/// The locked flag (`uchg`), `libc::UF_IMMUTABLE`.
pub const UF_IMMUTABLE: u32 = libc::UF_IMMUTABLE;

/// Copies the ACL of `from` to `to`, and with it the quarantine mark (`com.apple.quarantine`), which the system's call
/// always carries.
pub fn copy_acl(from: BorrowedFd<'_>, to: BorrowedFd<'_>) -> io::Result<()> {
    ffi::fcopyfile_acl(from, to)
}

/// Sets the creation date of `fd` to `at`, to the second.
pub fn set_created(fd: BorrowedFd<'_>, at: Timestamp) -> io::Result<()> {
    let secs = i64::try_from(at.secs()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    ffi::fsetattrlist_crtime(fd, secs, 0)
}

/// Sets the flags of `fd` (`chflags`'s: hidden, locked, …) to `flags`.
pub fn set_flags(fd: BorrowedFd<'_>, flags: u32) -> io::Result<()> {
    ffi::fchflags(fd, flags)
}

/// The text of the ACL of `fd`; `None` when it has no extended ACL.
pub fn acl_text(fd: BorrowedFd<'_>) -> io::Result<Option<String>> {
    ffi::acl_text(fd)
}

/// Opens `path` without following a link (`O_RDONLY | O_SYMLINK | O_NONBLOCK`, so a link's own ACL is read and a FIFO
/// never blocks) and reads its ACL's text.
pub fn acl_text_of(path: &Path) -> io::Result<Option<String>> {
    let item = OpenOptions::new().read(true).custom_flags(libc::O_SYMLINK | libc::O_NONBLOCK).open(path)?;
    ffi::acl_text(item.as_fd())
}

/// `UF_IMMUTABLE` or `SF_IMMUTABLE` set: the one test of "locked" (the deletion point, the conflicts, the sandbox).
pub fn is_locked(flags: u32) -> bool {
    flags & (libc::UF_IMMUTABLE | libc::SF_IMMUTABLE) != 0
}

/// The flag of an item whose content is not on this Mac (`<sys/stat.h>`); `libc` does not declare it.
const SF_DATALESS: u32 = 0x4000_0000;

/// Whether `flags` (`st_flags`) say the content is not on this Mac (`SF_DATALESS`, `0x4000_0000`).
pub fn is_dataless(flags: u32) -> bool {
    flags & SF_DATALESS != 0
}

/// The process's effective user id (`geteuid`, which cannot fail): whose items the user may change or own.
pub fn effective_uid() -> u32 {
    ffi::geteuid()
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::io::ErrorKind;

        use commander_testing::{FixtureTree, Node};

        use crate::{acl_text_of, is_locked, path_limits};

        #[test]
        fn a_missing_file_has_no_metadata() {
            let tree = FixtureTree::build(&[]).unwrap();
            let missing = tree.root().join("missing");

            assert_eq!(path_limits(&missing).unwrap_err().kind(), ErrorKind::NotFound);
            assert_eq!(acl_text_of(&missing).unwrap_err().kind(), ErrorKind::NotFound);
        }

        #[test]
        fn a_file_without_an_acl_has_none() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();

            assert_eq!(acl_text_of(&tree.root().join("a.txt")).unwrap(), None);
        }

        #[test]
        fn the_hidden_flag_is_not_locked() {
            assert!(!is_locked(libc::UF_HIDDEN));
        }
    }

    mod positive {
        use std::fs::File;
        use std::os::fd::AsFd;
        use std::os::macos::fs::MetadataExt;
        use std::path::Path;
        use std::process::Command;

        use commander_core::Timestamp;
        use commander_testing::{FixtureTree, Node};

        use crate::{
            UF_IMMUTABLE, acl_text_of, copy_acl, effective_uid, is_dataless, is_locked, set_created, set_flags,
        };

        fn chmod(args: &[&str], path: &Path) {
            let status = Command::new("/bin/chmod").args(args).arg(path).status().unwrap();
            assert!(status.success());
        }

        #[test]
        fn copy_acl_keeps_an_access_rule() {
            let tree = FixtureTree::build(&[Node::File("from.txt", 1), Node::File("to.txt", 1)]).unwrap();
            let (from, to) = (tree.root().join("from.txt"), tree.root().join("to.txt"));
            chmod(&["+a", "everyone deny delete"], &from);

            let copied = copy_acl(File::open(&from).unwrap().as_fd(), File::open(&to).unwrap().as_fd());
            let (original, copy) = (acl_text_of(&from), acl_text_of(&to));
            // The rule forbids deleting the files: remove it before asserting, so the tree is removed whatever happens.
            chmod(&["-N"], &from);
            chmod(&["-N"], &to);

            copied.unwrap();
            let original = original.unwrap().unwrap();
            assert!(original.contains(":deny:delete"), "{original}");
            assert_eq!(copy.unwrap(), Some(original));
        }

        #[test]
        fn set_created_reads_back() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            let path = tree.root().join("a.txt");

            set_created(File::open(&path).unwrap().as_fd(), Timestamp::from_secs(86_400)).unwrap();

            assert_eq!(path.metadata().unwrap().st_birthtime(), 86_400);
        }

        #[test]
        fn set_flags_sets_the_hidden_flag() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();
            let path = tree.root().join("a.txt");

            set_flags(File::open(&path).unwrap().as_fd(), libc::UF_HIDDEN).unwrap();

            assert_eq!(path.metadata().unwrap().st_flags() & libc::UF_HIDDEN, libc::UF_HIDDEN);
        }

        #[test]
        fn either_immutable_flag_is_locked() {
            assert_eq!(UF_IMMUTABLE, libc::UF_IMMUTABLE);
            assert!(is_locked(UF_IMMUTABLE));
            assert!(is_locked(libc::SF_IMMUTABLE));
            assert!(is_locked(UF_IMMUTABLE | libc::UF_HIDDEN));
        }

        #[test]
        fn only_the_dataless_flag_is_in_the_cloud() {
            assert!(!is_dataless(0));
            assert!(!is_dataless(!0x4000_0000));
            assert!(is_dataless(0x4000_0000));
            assert!(is_dataless(0x4000_0000 | libc::UF_HIDDEN));
        }

        #[test]
        fn the_effective_uid_owns_a_new_file() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();

            assert_eq!(tree.root().join("a.txt").metadata().unwrap().st_uid(), effective_uid());
        }
    }
}
