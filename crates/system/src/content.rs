//! The local disk's content: what the system says of a file, its start, any part of it and a file below a folder, read
//! without following a link.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use commander_core::{
    CancelToken, Chunk, ContentError, ContentSource, EntryKind, FileFacts, FileStamp, Head, InTheCloud, Timestamp,
    whole_in_blocks,
};
use commander_macos::{is_dataless, owner_names};
use rustix::fs::{FileType, Mode, OFlags, Stat, fstat, lstat, open, readlink};
use rustix::io::Errno;

mod below;

/// How every file is opened: to read, as itself and never waiting on a pipe.
const AS_ITSELF: OFlags = OFlags::RDONLY.union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC).union(OFlags::NONBLOCK);

/// The bits of `st_mode` that are permissions.
const PERMISSIONS: u32 = 0o7777;

/// The local disk's content: a file opened as itself. `O_NOFOLLOW` refuses a link and `O_NONBLOCK` keeps a FIFO from
/// blocking the open; only a regular file is read.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalContent;

impl ContentSource for LocalContent {
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError> {
        let fd = open(path, AS_ITSELF, Mode::empty()).map_err(open_error)?;
        let stat = fstat(&fd).map_err(|_| ContentError::Failed)?;
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
            return Err(ContentError::NotAFile);
        }
        let mut file = File::from(fd);
        let mut bytes = Vec::new();
        (&mut file).take(limit).read_to_end(&mut bytes).map_err(|_| ContentError::Failed)?;
        let whole = if u64::try_from(bytes.len()).is_ok_and(|read| read < limit) { true } else { at_end(&mut file)? };
        Ok(Head { bytes, whole })
    }

    fn facts(&self, path: &Path) -> Result<FileFacts, ContentError> {
        let path = without_a_last_slash(path);
        let stat = lstat(path).map_err(open_error)?;
        let kind = match FileType::from_raw_mode(stat.st_mode) {
            FileType::RegularFile => EntryKind::File,
            FileType::Directory => EntryKind::Folder,
            FileType::Symlink => EntryKind::Link,
            _ => return Err(ContentError::NotAFile),
        };
        let link_to = if kind == EntryKind::Link {
            let text = readlink(path, Vec::new()).map_err(open_error)?;
            Some(PathBuf::from(OsString::from_vec(text.into_bytes())))
        } else {
            None
        };
        let (owner, group) = owner_names(stat.st_uid, stat.st_gid);
        Ok(FileFacts {
            kind,
            stamp: stamp_in(&stat)?,
            created: date(stat.st_birthtime),
            modified: date(stat.st_mtime),
            mode: u32::from(stat.st_mode) & PERMISSIONS,
            owner,
            group,
            link_to,
            in_the_cloud: is_dataless(stat.st_flags),
        })
    }

    fn resolve(&self, path: &Path) -> Result<PathBuf, ContentError> {
        path.canonicalize().map_err(|error| match Errno::from_io_error(&error) {
            Some(Errno::LOOP) => ContentError::NotFound,
            Some(errno) => open_error(errno),
            None => ContentError::Failed,
        })
    }

    fn read_at(&self, path: &Path, stamp: &FileStamp, offset: u64, len: u32) -> Result<Chunk, ContentError> {
        let fd = open(without_a_last_slash(path), AS_ITSELF, Mode::empty()).map_err(open_error)?;
        let stat = fstat(&fd).map_err(|_| ContentError::Failed)?;
        let now = stamp_in(&stat)?;
        let grown = stamp.grown_in(&now, FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile)?;
        let want = now.size.saturating_sub(offset).min(u64::from(len));
        let want = usize::try_from(want).map_err(|_| ContentError::Failed)?;
        let file = File::from(fd);
        let bytes = read_part(offset, want, |buffer, at| file.read_at(buffer, at))?;
        Ok(Chunk { bytes, grown })
    }

    fn read_below(
        &self,
        root: &Path,
        inside: &Path,
        in_the_cloud: InTheCloud,
        limit: u64,
        cancel: &CancelToken,
    ) -> Result<Vec<u8>, ContentError> {
        let (file, size) = below::open_below(root, inside, |flags| is_refused(in_the_cloud, flags))?;
        whole_in_blocks(file, size, limit, cancel)
    }
}

/// Whether a file or a folder with these flags (`st_flags`) is left where it is.
fn is_refused(in_the_cloud: InTheCloud, flags: u32) -> bool {
    in_the_cloud == InTheCloud::Refused && is_dataless(flags)
}

/// `want` bytes from `offset`, asked for until they are all there or the file ends: a read may give fewer than it was
/// asked for, and that is not the end. One interrupted is asked again.
fn read_part(
    offset: u64,
    want: usize,
    mut read: impl FnMut(&mut [u8], u64) -> io::Result<usize>,
) -> Result<Vec<u8>, ContentError> {
    let mut bytes = vec![0; want];
    let (mut got, mut at) = (0, offset);
    while got < want {
        match read(&mut bytes[got..], at) {
            Ok(0) => break,
            Ok(read) => {
                got += read;
                at += u64::try_from(read).map_err(|_| ContentError::Failed)?;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Err(ContentError::Failed),
        }
    }
    bytes.truncate(got);
    Ok(bytes)
}

/// `path` without a slash (or `/.`) at its end: with one the system follows a link even when told not to.
fn without_a_last_slash(path: &Path) -> &Path {
    path.components().as_path()
}

/// The stamp in what the system said of an item.
fn stamp_in(stat: &Stat) -> Result<FileStamp, ContentError> {
    Ok(FileStamp {
        device: u64::from(stat.st_dev.cast_unsigned()),
        inode: stat.st_ino,
        size: u64::try_from(stat.st_size).map_err(|_| ContentError::Failed)?,
        modified_ns: i128::from(stat.st_mtime) * 1_000_000_000 + i128::from(stat.st_mtime_nsec),
    })
}

/// The date `secs` after the epoch; `None` before it.
fn date(secs: i64) -> Option<Timestamp> {
    u64::try_from(secs).ok().map(Timestamp::from_secs)
}

/// Whether one more byte is not there; an interrupted read is tried again.
fn at_end(file: &mut File) -> Result<bool, ContentError> {
    let mut one = [0_u8; 1];
    loop {
        match file.read(&mut one) {
            Ok(read) => return Ok(read == 0),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Err(ContentError::Failed),
        }
    }
}

fn open_error(error: Errno) -> ContentError {
    match error {
        Errno::LOOP => ContentError::NotAFile,
        Errno::NOENT | Errno::NOTDIR => ContentError::NotFound,
        Errno::ACCESS | Errno::PERM => ContentError::PermissionDenied,
        _ => ContentError::Failed,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::fs::FileTimes;
    use std::io::Write;
    use std::os::macos::fs::{FileTimesExt, MetadataExt as _};
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt, symlink};
    use std::time::{Duration, UNIX_EPOCH};

    use commander_testing::{FixtureTree, Node};

    use super::*;

    fn file_with(bytes: &[u8]) -> (FixtureTree, PathBuf) {
        let tree = FixtureTree::build(&[Node::File("list.txt", 0)]).unwrap();
        let path = tree.root().join("list.txt");
        fs::write(&path, bytes).unwrap();
        (tree, path)
    }

    fn stamp_of(path: &Path) -> FileStamp {
        LocalContent.facts(path).unwrap().stamp
    }

    /// A read of the file as it is now.
    fn read_at(path: &Path, offset: u64, len: u32) -> Chunk {
        LocalContent.read_at(path, &stamp_of(path), offset, len).unwrap()
    }

    mod negative {
        use super::*;

        /// `SF_DATALESS`: nothing but macOS sets it, so no file of a test has it.
        const DATALESS: u32 = 0x4000_0000;

        #[test]
        fn what_is_in_the_cloud_alone_is_refused_unless_it_was_opened() {
            let others = !DATALESS;
            for flags in [DATALESS, DATALESS | 1, DATALESS | others] {
                assert!(is_refused(InTheCloud::Refused, flags), "{flags:x}");
                assert!(!is_refused(InTheCloud::Fetched, flags), "{flags:x}");
            }
            for flags in [0, others] {
                assert!(!is_refused(InTheCloud::Refused, flags), "{flags:x}");
            }
        }

        #[test]
        fn a_link_is_never_followed() {
            let (tree, target) = file_with(b"secret");
            let link = tree.root().join("link");
            symlink(&target, &link).unwrap();
            assert_eq!(LocalContent.read_head(&link, 10), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_folder_is_not_a_file() {
            let tree = FixtureTree::build(&[Node::Folder("docs")]).unwrap();
            assert_eq!(LocalContent.read_head(&tree.root().join("docs"), 10), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_fifo_is_not_a_file_and_does_not_block() {
            let tree = FixtureTree::build(&[]).unwrap();
            let fifo = tree.fifo("pipe").unwrap();
            assert_eq!(LocalContent.read_head(&fifo, 10), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_missing_file_is_not_found() {
            let tree = FixtureTree::build(&[]).unwrap();
            assert_eq!(LocalContent.read_head(&tree.root().join("missing"), 10), Err(ContentError::NotFound));
        }

        #[test]
        fn a_file_without_read_permission_is_denied() {
            let (_tree, path) = file_with(b"x");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
            let readable_anyway = File::open(&path).is_ok();
            let result = LocalContent.read_head(&path, 10);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            if readable_anyway {
                return;
            }
            assert_eq!(result, Err(ContentError::PermissionDenied));
        }

        #[test]
        fn facts_of_a_missing_path_are_not_found() {
            let (tree, _) = file_with(b"x");
            assert_eq!(LocalContent.facts(&tree.root().join("missing")), Err(ContentError::NotFound));
            assert_eq!(LocalContent.facts(&tree.root().join("list.txt/inner")), Err(ContentError::NotFound));
        }

        #[test]
        fn facts_of_a_pipe_are_not_a_file_and_do_not_wait() {
            let tree = FixtureTree::build(&[]).unwrap();
            let fifo = tree.fifo("pipe").unwrap();
            assert_eq!(LocalContent.facts(&fifo), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_link_to_nothing_does_not_resolve() {
            let tree = FixtureTree::build(&[]).unwrap();
            let link = tree.root().join("link");
            symlink("missing", &link).unwrap();
            assert_eq!(LocalContent.resolve(&link), Err(ContentError::NotFound));
        }

        #[test]
        fn a_loop_of_links_does_not_resolve() {
            let tree = FixtureTree::build(&[]).unwrap();
            symlink("b", tree.root().join("a")).unwrap();
            symlink("a", tree.root().join("b")).unwrap();
            assert_eq!(LocalContent.resolve(&tree.root().join("a")), Err(ContentError::NotFound));
        }

        #[test]
        fn a_read_of_a_replaced_file_is_changed() {
            let (tree, path) = file_with(b"0123");
            let stamp = stamp_of(&path);
            fs::write(tree.root().join("other"), b"4567").unwrap();
            tree.rename("other", "list.txt").unwrap();
            assert_eq!(LocalContent.read_at(&path, &stamp, 0, 4), Err(ContentError::Changed));
        }

        #[test]
        fn a_read_of_a_shorter_file_is_changed() {
            let (_tree, path) = file_with(b"0123");
            let stamp = stamp_of(&path);
            File::options().write(true).open(&path).unwrap().set_len(3).unwrap();
            assert_eq!(LocalContent.read_at(&path, &stamp, 0, 2), Err(ContentError::Changed));
        }

        #[test]
        fn a_read_of_a_file_written_over_in_place_is_changed() {
            let (_tree, path) = file_with(b"0123");
            let stamp = stamp_of(&path);
            let file = File::options().write(true).open(&path).unwrap();
            file.write_all_at(b"4567", 0).unwrap();
            file.set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(5))).unwrap();
            assert_eq!(LocalContent.read_at(&path, &stamp, 0, 4), Err(ContentError::Changed));
        }

        #[test]
        fn a_read_of_a_pipe_under_the_name_is_changed_and_does_not_wait() {
            let (tree, path) = file_with(b"0123");
            let stamp = stamp_of(&path);
            tree.fifo("pipe").unwrap();
            tree.rename("pipe", "list.txt").unwrap();
            assert_eq!(LocalContent.read_at(&path, &stamp, 0, 4), Err(ContentError::Changed));
        }

        #[test]
        fn a_read_through_a_link_is_not_a_file() {
            let (tree, path) = file_with(b"secret");
            let link = tree.root().join("link");
            symlink(&path, &link).unwrap();
            assert_eq!(LocalContent.read_at(&link, &stamp_of(&path), 0, 4), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_slash_at_the_end_does_not_follow_a_link() {
            let tree = FixtureTree::build(&[Node::Folder("docs")]).unwrap();
            symlink("docs", tree.root().join("link")).unwrap();
            let link = tree.root().join("link/");
            assert_eq!(LocalContent.facts(&link).unwrap().kind, EntryKind::Link);
            let stamp = stamp_of(&tree.root().join("docs"));
            assert_eq!(LocalContent.read_at(&link, &stamp, 0, 4), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_read_of_a_folder_is_not_a_file() {
            let tree = FixtureTree::build(&[Node::Folder("docs")]).unwrap();
            let docs = tree.root().join("docs");
            assert_eq!(LocalContent.read_at(&docs, &stamp_of(&docs), 0, 4), Err(ContentError::NotAFile));
        }

        #[test]
        fn a_read_of_a_file_without_permission_is_denied() {
            let (_tree, path) = file_with(b"x");
            let stamp = stamp_of(&path);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
            let readable_anyway = File::open(&path).is_ok();
            let result = LocalContent.read_at(&path, &stamp, 0, 1);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            if readable_anyway {
                return;
            }
            assert_eq!(result, Err(ContentError::PermissionDenied));
        }

        #[test]
        fn a_part_whose_read_fails_is_an_error_and_no_shorter_part() {
            let mut answers = vec![Err(ErrorKind::Other.into()), Ok(2)];
            assert_eq!(read_part(0, 4, |_, _| answers.pop().unwrap()), Err(ContentError::Failed));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_short_file_is_whole() {
            let (_tree, path) = file_with(b"abc");
            assert_eq!(LocalContent.read_head(&path, 10), Ok(Head { bytes: b"abc".to_vec(), whole: true }));
        }

        #[test]
        fn reads_at_most_the_limit() {
            let (_tree, path) = file_with(b"01234567890");
            assert_eq!(LocalContent.read_head(&path, 10), Ok(Head { bytes: b"0123456789".to_vec(), whole: false }));
        }

        #[test]
        fn a_file_of_exactly_the_limit_is_whole() {
            let (_tree, path) = file_with(b"0123456789");
            assert_eq!(LocalContent.read_head(&path, 10), Ok(Head { bytes: b"0123456789".to_vec(), whole: true }));
        }

        #[test]
        fn an_empty_file_is_whole() {
            let (_tree, path) = file_with(b"");
            assert_eq!(LocalContent.read_head(&path, 10), Ok(Head { bytes: Vec::new(), whole: true }));
        }

        #[test]
        fn the_facts_of_a_file_a_folder_and_a_link_are_the_systems() {
            let (tree, path) = file_with(b"abc");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o4751)).unwrap();
            let docs = tree.root().join("docs");
            fs::create_dir(&docs).unwrap();
            let link = tree.root().join("link");
            symlink("list.txt", &link).unwrap();

            for (item, kind) in [(&path, EntryKind::File), (&docs, EntryKind::Folder), (&link, EntryKind::Link)] {
                let (facts, system) = (LocalContent.facts(item).unwrap(), fs::symlink_metadata(item).unwrap());
                let stamp = FileStamp {
                    device: system.dev(),
                    inode: system.ino(),
                    size: system.len(),
                    modified_ns: i128::from(system.mtime()) * 1_000_000_000 + i128::from(system.mtime_nsec()),
                };
                let (owner, group) = owner_names(system.uid(), system.gid());
                let expected = FileFacts {
                    kind,
                    stamp,
                    created: Some(Timestamp::from_secs(system.st_birthtime().try_into().unwrap())),
                    modified: Some(Timestamp::from_secs(system.mtime().try_into().unwrap())),
                    mode: system.mode() & 0o7777,
                    owner,
                    group,
                    link_to: (kind == EntryKind::Link).then(|| PathBuf::from("list.txt")),
                    in_the_cloud: false,
                };
                assert_eq!(facts, expected);
            }
            assert_eq!(LocalContent.facts(&path).unwrap().mode, 0o4751);
        }

        #[test]
        fn the_facts_of_a_link_are_its_own() {
            let (tree, path) = file_with(b"a long text");
            let (link, broken) = (tree.root().join("link"), tree.root().join("broken"));
            symlink(&path, &link).unwrap();
            symlink("../missing", &broken).unwrap();

            let facts = LocalContent.facts(&link).unwrap();
            assert_eq!((facts.kind, facts.link_to.as_deref()), (EntryKind::Link, Some(path.as_path())));
            assert_ne!(facts.stamp.inode, stamp_of(&path).inode);
            assert_eq!(LocalContent.facts(&broken).unwrap().link_to, Some(PathBuf::from("../missing")));
        }

        #[test]
        fn a_date_before_1970_is_not_known() {
            let (_tree, path) = file_with(b"x");
            let before = UNIX_EPOCH - Duration::from_hours(24);
            let file = File::options().write(true).open(&path).unwrap();
            file.set_times(FileTimes::new().set_modified(before).set_created(before)).unwrap();

            let facts = LocalContent.facts(&path).unwrap();
            assert_eq!((facts.created, facts.modified), (None, None));
            assert_eq!(facts.stamp.modified_ns, -86_400_000_000_000);
        }

        #[test]
        fn a_part_is_read_from_its_offset() {
            let (_tree, path) = file_with(b"0123456789");
            assert_eq!(read_at(&path, 3, 4), Chunk { bytes: b"3456".to_vec(), grown: false });
            assert_eq!(read_at(&path, 0, 0), Chunk { bytes: Vec::new(), grown: false });
        }

        #[test]
        fn a_read_past_the_end_is_empty() {
            let (_tree, path) = file_with(b"0123");
            for offset in [4, 5, u64::MAX] {
                assert_eq!(read_at(&path, offset, 4), Chunk { bytes: Vec::new(), grown: false });
            }
        }

        #[test]
        fn the_last_part_is_shorter() {
            let (_tree, path) = file_with(b"0123456789");
            assert_eq!(read_at(&path, 8, u32::MAX), Chunk { bytes: b"89".to_vec(), grown: false });
        }

        #[test]
        fn a_file_that_grew_is_read_and_says_so() {
            let (_tree, path) = file_with(b"0123");
            let stamp = stamp_of(&path);
            File::options().append(true).open(&path).unwrap().write_all(b"4567").unwrap();
            let read = LocalContent.read_at(&path, &stamp, 2, 4);
            assert_eq!(read, Ok(Chunk { bytes: b"2345".to_vec(), grown: true }));
        }

        #[test]
        fn the_end_of_a_sparse_file_of_2_gb_is_read_with_one_read() {
            const SIZE: u64 = 2 * 1024 * 1024 * 1024;
            let tree = FixtureTree::build(&[Node::File("big.txt", SIZE)]).unwrap();
            let path = tree.root().join("big.txt");
            File::options().write(true).open(&path).unwrap().write_all_at(b"the end", SIZE - 7).unwrap();
            assert_eq!(read_at(&path, SIZE - 7, 64 * 1024), Chunk { bytes: b"the end".to_vec(), grown: false });
        }

        #[test]
        fn a_path_through_links_resolves_to_the_file() {
            let tree = FixtureTree::build(&[Node::File("docs/a.txt", 1)]).unwrap();
            symlink("docs", tree.root().join("folder")).unwrap();
            symlink("folder/a.txt", tree.root().join("link")).unwrap();
            let file = tree.root().canonicalize().unwrap().join("docs/a.txt");
            assert_eq!(LocalContent.resolve(&tree.root().join("link")), Ok(file.clone()));
            assert_eq!(LocalContent.resolve(&tree.root().join("folder/a.txt")), Ok(file));
        }

        #[test]
        fn a_short_read_and_an_interrupted_one_are_not_the_end() {
            let mut answers = vec![Ok(0), Ok(1), Err(ErrorKind::Interrupted.into()), Ok(2)];
            let mut asked = Vec::new();
            let part = read_part(10, 4, |buffer, at| {
                asked.push((buffer.len(), at));
                buffer.fill(b'x');
                answers.pop().unwrap()
            });
            assert_eq!(part, Ok(b"xxx".to_vec()));
            assert_eq!(asked, [(4, 10), (2, 12), (2, 12), (1, 13)]);
        }
    }
}
