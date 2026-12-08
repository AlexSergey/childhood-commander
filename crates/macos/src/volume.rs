//! A volume's path limits, read from one of its folders.

use std::fs::OpenOptions;
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use crate::ffi::{self, PathConf};

/// What a volume allows in a path: its longest name, whether case matters, and how big a file may be. `None`: the
/// volume sets no limit, does not answer, or answers a value out of range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathLimits {
    /// The longest name, in bytes.
    pub name_max: Option<u32>,
    /// Whether names differing only in case are different names.
    pub case_sensitive: Option<bool>,
    /// The bits a file's size may take: the largest file is `2^bits − 1` bytes (APFS answers 56, a limit that never
    /// bites; a FAT volume 32, 4 GiB).
    pub file_size_bits: Option<u32>,
}

/// Opens the folder `path` (`O_RDONLY | O_DIRECTORY | O_NOFOLLOW`) and reads its three `pathconf` values.
pub fn path_limits(path: &Path) -> io::Result<PathLimits> {
    let folder = OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(path)?;
    let read = |name| -> io::Result<Option<i64>> { ffi::fpathconf(folder.as_fd(), name) };
    let fitting = |value: Option<i64>| value.and_then(|value| u32::try_from(value).ok());
    Ok(PathLimits {
        name_max: fitting(read(PathConf::NameMax)?),
        case_sensitive: read(PathConf::CaseSensitive)?.map(|value| value != 0),
        file_size_bits: fitting(read(PathConf::FileSizeBits)?),
    })
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::io::ErrorKind;

        use commander_testing::{FixtureTree, Node};

        use crate::path_limits;

        #[test]
        fn path_limits_of_a_file_is_refused() {
            let tree = FixtureTree::build(&[Node::File("a.txt", 1)]).unwrap();

            let error = path_limits(&tree.root().join("a.txt")).unwrap_err();

            assert_eq!(error.kind(), ErrorKind::NotADirectory);
        }
    }

    mod positive {
        use commander_testing::FixtureTree;

        use crate::path_limits;

        #[test]
        fn pathconf_reads_the_name_max_of_a_temporary_folder() {
            let tree = FixtureTree::build(&[]).unwrap();

            let limits = path_limits(tree.root()).unwrap();

            assert_eq!(limits.name_max, Some(255));
            assert!(limits.case_sensitive.is_some());
            // APFS answers 56 bits (`getconf FILESIZEBITS` agrees), not 64.
            assert_eq!(limits.file_size_bits, Some(56));
        }
    }
}
