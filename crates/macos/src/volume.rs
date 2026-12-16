//! A volume's path limits, read from one of its folders.

use std::fs::OpenOptions;
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use crate::ffi::{self, PathConf, VolumeCapabilities};

/// What a volume that refuses the question says of its capabilities.
const NOT_SAID: VolumeCapabilities = VolumeCapabilities { no_permissions: None, extended_attributes: None };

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
    /// Whether the volume keeps permissions (`VOL_CAP_FMT_NO_PERMISSIONS` not set); `None`: the volume does not say.
    pub permissions: Option<bool>,
    /// Whether the volume keeps extended attributes itself (`VOL_CAP_INT_EXTENDED_ATTR`); `None`: the volume does not
    /// say.
    pub extended_attributes: Option<bool>,
}

/// The capabilities a volume said; any error of the question is "not said", never a failed `path_limits`.
fn said_or_not(answer: io::Result<VolumeCapabilities>) -> VolumeCapabilities {
    answer.unwrap_or(NOT_SAID)
}

/// Opens the folder `path` (`O_RDONLY | O_DIRECTORY | O_NOFOLLOW`) and reads its three `pathconf` values and two of
/// its volume's capabilities. A volume that refuses the question of its capabilities says none of them.
pub fn path_limits(path: &Path) -> io::Result<PathLimits> {
    let folder = OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW).open(path)?;
    let read = |name| -> io::Result<Option<i64>> { ffi::fpathconf(folder.as_fd(), name) };
    let fitting = |value: Option<i64>| value.and_then(|value| u32::try_from(value).ok());
    let capabilities = said_or_not(ffi::volume_capabilities(folder.as_fd()));
    Ok(PathLimits {
        name_max: fitting(read(PathConf::NameMax)?),
        case_sensitive: read(PathConf::CaseSensitive)?.map(|value| value != 0),
        file_size_bits: fitting(read(PathConf::FileSizeBits)?),
        permissions: capabilities.no_permissions.map(|none| !none),
        extended_attributes: capabilities.extended_attributes,
    })
}

/// Asks the volume of the open folder `folder` the one question of its capabilities: whether it keeps extended
/// attributes itself, as `PathLimits::extended_attributes` says it.
pub fn keeps_extended_attributes(folder: BorrowedFd<'_>) -> Option<bool> {
    said_or_not(ffi::volume_capabilities(folder)).extended_attributes
}

/// As `keeps_extended_attributes`, asked by the path of a folder that can be entered but not opened for reading, its
/// last link not followed. Every error is returned: here it may mean that the path was not reached at all.
pub fn keeps_extended_attributes_at(path: &Path) -> io::Result<Option<bool>> {
    Ok(ffi::volume_capabilities_at(path)?.extended_attributes)
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::io::{self, ErrorKind};

        use crate::volume::{NOT_SAID, said_or_not};

        #[test]
        fn any_error_of_the_capabilities_question_is_not_said() {
            for errno in [libc::EINVAL, libc::ENOTSUP, libc::EPERM, libc::EIO, libc::EACCES] {
                let answer = said_or_not(Err(io::Error::from_raw_os_error(errno)));

                assert_eq!(answer, NOT_SAID, "{errno}");
            }
        }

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

        #[test]
        fn a_temporary_folder_keeps_permissions_and_attributes() {
            let tree = FixtureTree::build(&[]).unwrap();

            let limits = path_limits(tree.root()).unwrap();

            assert_eq!(limits.permissions, Some(true));
            assert_eq!(limits.extended_attributes, Some(true));
        }
    }
}
