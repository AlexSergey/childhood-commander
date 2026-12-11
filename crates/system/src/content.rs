//! The local disk's content: the start of a file, read without following a link.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

use commander_core::{ContentError, ContentSource, Head};
use rustix::fs::{FileType, Mode, OFlags, fstat, open};
use rustix::io::Errno;

/// The local disk's content: a file opened as itself. `O_NOFOLLOW` refuses a link and `O_NONBLOCK` keeps a FIFO from
/// blocking the open; only a regular file is read.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalContent;

impl ContentSource for LocalContent {
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError> {
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
        let fd = open(path, flags, Mode::empty()).map_err(open_error)?;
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
    use std::os::unix::fs::{PermissionsExt, symlink};

    use commander_testing::{FixtureTree, Node};

    use super::*;

    fn file_with(bytes: &[u8]) -> (FixtureTree, std::path::PathBuf) {
        let tree = FixtureTree::build(&[Node::File("list.txt", 0)]).unwrap();
        let path = tree.root().join("list.txt");
        fs::write(&path, bytes).unwrap();
        (tree, path)
    }

    mod negative {
        use super::*;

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
    }
}
