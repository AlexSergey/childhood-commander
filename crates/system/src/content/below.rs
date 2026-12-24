//! A file read below a folder, without ever leaving that folder.

use std::fs::File;
use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;

use commander_core::{ContentError, parts_below};
use rustix::fs::{AtFlags, CWD, FileType, Mode, OFlags, fstat, open, openat, statat};
use rustix::io::Errno;

use super::{AS_ITSELF, open_error, without_a_last_slash};

/// How the root is opened: as `AS_ITSELF`, but no link is followed at any part of its path. macOS refuses the flag
/// (`EINVAL`) together with `NOFOLLOW`, which it holds.
const ROOT: OFlags = OFlags::RDONLY.union(OFlags::NOFOLLOW_ANY).union(OFlags::CLOEXEC).union(OFlags::NONBLOCK);

/// The file `inside` below `root`, opened, and its size. The parts are checked before any call; then each is opened
/// from the one above it, so a folder swapped for a link meanwhile, one above the root too, is met as a link. No part
/// is opened with `O_DIRECTORY`, not even the root: with it macOS answers `ENOTDIR` for a link, as for a file.
///
/// The root and each part are looked at before they are opened, as the open alone may fetch one from the cloud:
/// `NotFound` for one whose flags (`st_flags`) are `refused`.
pub(super) fn open_below(
    root: &Path,
    inside: &Path,
    refused: impl Fn(u32) -> bool,
) -> Result<(File, u64), ContentError> {
    let parts = parts_below(inside)?;
    let root = without_a_last_slash(root);
    // What cannot be looked at cannot be opened either, and the open says why.
    let look = |folder: BorrowedFd<'_>, name: &Path| match statat(folder, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if refused(stat.st_flags) => Err(ContentError::NotFound),
        _ => Ok(()),
    };
    look(CWD, root)?;
    let mut opened = open(root, ROOT, Mode::empty()).map_err(part_error)?;
    for part in parts {
        look(opened.as_fd(), Path::new(part))?;
        opened = openat(&opened, part, AS_ITSELF, Mode::empty()).map_err(part_error)?;
    }
    let stat = fstat(&opened).map_err(|_| ContentError::Failed)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(ContentError::NotAFile);
    }
    let size = u64::try_from(stat.st_size).map_err(|_| ContentError::Failed)?;
    Ok((File::from(opened), size))
}

/// As `open_error`, but a link leads out of the folder, wherever it points.
fn part_error(error: Errno) -> ContentError {
    if error == Errno::LOOP { ContentError::Outside } else { open_error(error) }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::PathBuf;

    use commander_core::{CancelToken, ContentSource, InTheCloud, whole_in_blocks};
    use commander_macos::set_flags;
    use commander_testing::{FixtureTree, Node};

    use super::*;
    use crate::LocalContent;

    const LIMIT: u64 = 100;

    /// `page/` holds `a.txt` and `img/b.txt`; `secret.txt` lies beside it.
    fn page() -> FixtureTree {
        let tree = FixtureTree::build(&[Node::Folder("page/img")]).unwrap();
        for (file, text) in [("page/a.txt", "a"), ("page/img/b.txt", "bb"), ("secret.txt", "secret")] {
            fs::write(tree.root().join(file), text).unwrap();
        }
        tree
    }

    /// The tree's root, resolved as a root of `read_below` is: macOS's temporary folder lies behind a link.
    fn resolved(tree: &FixtureTree) -> PathBuf {
        LocalContent.resolve(tree.root()).unwrap()
    }

    fn read(tree: &FixtureTree, inside: &str) -> Result<Vec<u8>, ContentError> {
        LocalContent.read_below(
            &resolved(tree).join("page"),
            Path::new(inside),
            InTheCloud::Fetched,
            LIMIT,
            &CancelToken::new(),
        )
    }

    mod negative {
        use super::*;

        #[test]
        fn an_absolute_path_is_outside() {
            let tree = page();
            let inside = tree.root().join("page/a.txt");
            assert_eq!(read(&tree, inside.to_str().unwrap()), Err(ContentError::Outside));
        }

        #[test]
        fn a_parent_part_is_outside() {
            let tree = page();
            for inside in ["..", "../secret.txt", "img/../a.txt", "img/.."] {
                assert_eq!(read(&tree, inside), Err(ContentError::Outside), "{inside}");
            }
        }

        #[test]
        fn an_empty_or_dot_part_is_outside() {
            let tree = page();
            for inside in ["img//b.txt", "a.txt/", ".", "./a.txt", "img/./b.txt", "a.txt/."] {
                assert_eq!(read(&tree, inside), Err(ContentError::Outside), "{inside}");
            }
        }

        #[test]
        fn an_empty_path_is_outside() {
            assert_eq!(read(&page(), ""), Err(ContentError::Outside));
        }

        #[test]
        fn a_link_as_the_last_part_is_outside() {
            let tree = page();
            symlink("../secret.txt", tree.root().join("page/link")).unwrap();
            assert_eq!(read(&tree, "link"), Err(ContentError::Outside));
        }

        #[test]
        fn a_link_as_a_middle_part_is_outside() {
            let tree = page();
            symlink("..", tree.root().join("page/up")).unwrap();
            assert_eq!(read(&tree, "up/secret.txt"), Err(ContentError::Outside));
        }

        #[test]
        fn a_link_that_stays_inside_is_outside_too() {
            let tree = page();
            symlink("a.txt", tree.root().join("page/file")).unwrap();
            symlink("img", tree.root().join("page/folder")).unwrap();
            assert_eq!(read(&tree, "file"), Err(ContentError::Outside));
            assert_eq!(read(&tree, "folder/b.txt"), Err(ContentError::Outside));
        }

        #[test]
        fn a_root_that_is_a_link_is_outside() {
            let tree = page();
            symlink("page", tree.root().join("link")).unwrap();
            for root in ["link", "link/", "link/."] {
                let read = LocalContent.read_below(
                    &resolved(&tree).join(root),
                    Path::new("a.txt"),
                    InTheCloud::Fetched,
                    LIMIT,
                    &CancelToken::new(),
                );
                assert_eq!(read, Err(ContentError::Outside), "{root}");
            }
        }

        #[test]
        fn a_folder_above_the_root_that_became_a_link_is_outside() {
            let tree = FixtureTree::build(&[Node::Folder("up/page"), Node::Folder("other/page")]).unwrap();
            for folder in ["up", "other"] {
                fs::write(tree.root().join(folder).join("page/a.txt"), folder).unwrap();
            }
            let root = LocalContent.resolve(&tree.root().join("up/page")).unwrap();
            let read =
                || LocalContent.read_below(&root, Path::new("a.txt"), InTheCloud::Fetched, LIMIT, &CancelToken::new());
            assert_eq!(read(), Ok(b"up".to_vec()));

            tree.rename("up", "moved").unwrap();
            for target in ["other", "moved"] {
                symlink(target, tree.root().join("up")).unwrap();
                assert_eq!(read(), Err(ContentError::Outside), "{target}");
                tree.rename("up", &format!("link to {target}")).unwrap();
            }
        }

        #[test]
        fn a_cancelled_read_gives_nothing() {
            let tree = page();
            let cancel = CancelToken::new();
            cancel.cancel();
            let read = LocalContent.read_below(
                &resolved(&tree).join("page"),
                Path::new("a.txt"),
                InTheCloud::Fetched,
                LIMIT,
                &cancel,
            );
            assert_eq!(read, Err(ContentError::Failed));
        }

        #[test]
        fn a_missing_part_is_not_found() {
            let tree = page();
            for inside in ["missing", "missing/b.txt", "img/missing"] {
                assert_eq!(read(&tree, inside), Err(ContentError::NotFound), "{inside}");
            }
        }

        /// `UF_NODUMP` stands for the flag of what is in the cloud, which only macOS sets. None of the three may be
        /// read, so an open answers `PermissionDenied`: `NotFound` comes before it.
        #[test]
        fn a_refused_root_folder_or_file_is_not_found_before_it_is_opened() {
            const UF_NODUMP: u32 = 1;
            for name in ["page", "page/img", "page/img/b.txt"] {
                let tree = page();
                let path = resolved(&tree).join(name);
                set_flags(File::open(&path).unwrap().as_fd(), UF_NODUMP).unwrap();
                let mode = fs::metadata(&path).unwrap().permissions();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
                let open = |refused: fn(u32) -> bool| {
                    open_below(&resolved(&tree).join("page"), Path::new("img/b.txt"), refused).map(|_| ())
                };

                let answers = (open(|flags| flags & UF_NODUMP != 0), open(|_| false));

                fs::set_permissions(&path, mode).unwrap();
                assert_eq!(answers, (Err(ContentError::NotFound), Err(ContentError::PermissionDenied)), "{name}");
            }
        }

        #[test]
        fn a_file_as_a_middle_part_is_not_found() {
            let tree = page();
            assert_eq!(read(&tree, "a.txt/b.txt"), Err(ContentError::NotFound));
            let file = resolved(&tree).join("secret.txt");
            assert_eq!(
                LocalContent.read_below(&file, Path::new("a.txt"), InTheCloud::Fetched, LIMIT, &CancelToken::new()),
                Err(ContentError::NotFound)
            );
        }

        #[test]
        fn a_folder_is_not_a_file() {
            assert_eq!(read(&page(), "img"), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_pipe_is_not_a_file_and_does_not_wait() {
            let tree = page();
            tree.fifo("page/pipe").unwrap();
            assert_eq!(read(&tree, "pipe"), Err(ContentError::NotAFile));
            assert_eq!(read(&tree, "pipe/b.txt"), Err(ContentError::NotFound));
        }

        #[test]
        fn a_file_above_the_limit_is_too_large() {
            let tree = page();
            fs::write(tree.root().join("page/big.txt"), [0; 101]).unwrap();
            assert_eq!(read(&tree, "big.txt"), Err(ContentError::TooLarge));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_file_replaced_once_it_is_open_is_read_as_it_was_opened() {
            let tree = page();
            let (file, size) = open_below(&resolved(&tree).join("page"), Path::new("a.txt"), |_| false).unwrap();

            tree.rename("secret.txt", "page/a.txt").unwrap();

            assert_eq!(whole_in_blocks(file, size, LIMIT, &CancelToken::new()), Ok(b"a".to_vec()));
            assert_eq!(read(&tree, "a.txt"), Ok(b"secret".to_vec()));
        }

        #[test]
        fn a_file_in_the_folder_is_read_whole() {
            assert_eq!(read(&page(), "a.txt"), Ok(b"a".to_vec()));
        }

        #[test]
        fn a_file_two_folders_below_is_read_whole() {
            let tree = page();
            fs::create_dir(tree.root().join("page/img/small")).unwrap();
            fs::write(tree.root().join("page/img/small/c.txt"), "ccc").unwrap();
            assert_eq!(read(&tree, "img/b.txt"), Ok(b"bb".to_vec()));
            assert_eq!(read(&tree, "img/small/c.txt"), Ok(b"ccc".to_vec()));
        }

        #[test]
        fn what_is_on_this_mac_is_read_where_the_cloud_is_refused() {
            let tree = page();
            let root = resolved(&tree).join("page");
            let read = |inside| {
                LocalContent.read_below(&root, Path::new(inside), InTheCloud::Refused, LIMIT, &CancelToken::new())
            };
            assert_eq!(read("a.txt"), Ok(b"a".to_vec()));
            assert_eq!(read("img/b.txt"), Ok(b"bb".to_vec()));
        }

        #[test]
        fn a_file_of_exactly_the_limit_is_read() {
            let tree = page();
            fs::write(tree.root().join("page/full.txt"), [7; 100]).unwrap();
            assert_eq!(read(&tree, "full.txt"), Ok(vec![7; 100]));
        }
    }
}
