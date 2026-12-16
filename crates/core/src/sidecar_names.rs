//! The files `._x` in which FAT and exFAT keep the marks of `x` (its extended attributes): the one rule that tells such
//! a name, the name of its `x` and whether it lies beside its `x`, case ignored.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;

use crate::names::NameSet;

/// The first bytes of a file that holds marks.
pub const SIDECAR_MARKS: [u8; 4] = [0x00, 0x05, 0x16, 0x07];

/// How the name of a file of marks begins.
const PREFIX: &[u8] = b"._";

/// Whether `name` is one of a file of marks, `._…`: such a file has none of its own beside it.
pub fn is_sidecar_name(name: &OsStr) -> bool {
    name.as_bytes().starts_with(PREFIX)
}

/// `x` for `._x`; `None` for any other name, for `._` and `._.`, and for `._._x`.
pub fn sidecar_owner(name: &OsStr) -> Option<&OsStr> {
    let owner = name.as_bytes().strip_prefix(PREFIX)?;
    let only_dots = owner.iter().all(|byte| *byte == b'.');
    (!only_dots && !owner.starts_with(PREFIX)).then(|| OsStr::from_bytes(owner))
}

/// The name of the file of marks of `name`.
pub fn sidecar_name_of(name: &OsStr) -> OsString {
    OsStr::from_bytes(&[PREFIX, name.as_bytes()].concat()).to_os_string()
}

/// Whether `name` is `._x` and `x` is one of `names`, the names of the same folder, case ignored (`fold_name`).
pub fn is_beside_its_file(name: &OsStr, names: &NameSet) -> bool {
    sidecar_owner(name).is_some_and(|of| names.contains(&of.to_string_lossy()))
}

/// Whether the opened `file` holds marks: it is a regular file (`fstat`), and its first four bytes are
/// `SIDECAR_MARKS`. Anything else (a pipe, a device, a folder) holds none and is never read, so no byte is taken from
/// another's pipe. The caller opens it without following a link and without blocking.
pub fn file_holds_marks(file: &File) -> bool {
    file.metadata().is_ok_and(|metadata| metadata.file_type().is_file()) && reads_as_marks(file)
}

/// Whether what `file` reads starts with `SIDECAR_MARKS`: the one read of the four bytes; a shorter one holds none.
fn reads_as_marks(mut file: impl Read) -> bool {
    let mut first = [0; SIDECAR_MARKS.len()];
    file.read_exact(&mut first).is_ok() && first == SIDECAR_MARKS
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::{is_beside_its_file, is_sidecar_name, reads_as_marks, sidecar_name_of, sidecar_owner};
    use crate::names::NameSet;

    fn names(names: &[&str]) -> NameSet {
        NameSet::new(names.iter().map(|name| (*name).to_owned()))
    }

    mod negative {
        use super::*;

        #[test]
        fn a_name_that_is_only_dots_or_another_sidecar_has_no_owner() {
            for name in ["._", "._.", "._..", "x", ".x", "_x", "._._x"] {
                assert_eq!(sidecar_owner(OsStr::new(name)), None, "{name}");
            }
        }

        #[test]
        fn a_sidecar_without_its_file_is_not_beside_it() {
            assert!(!is_beside_its_file(OsStr::new("._x"), &names(&["._x", "y"])));
        }

        #[test]
        fn a_name_that_is_no_sidecar_is_beside_nothing() {
            assert!(!is_beside_its_file(OsStr::new("x"), &names(&["x", "._x"])));
            assert!(!is_beside_its_file(OsStr::new("._._x"), &names(&["._x", "x"])));
        }

        #[test]
        fn other_bytes_or_too_few_are_no_marks() {
            assert!(!reads_as_marks(&[0x00_u8, 0x05, 0x16][..]));
            assert!(!reads_as_marks(&b"the user's"[..]));
            assert!(!reads_as_marks(std::io::empty()));
            assert!(!is_sidecar_name(OsStr::new("_.x")));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_sidecar_names_its_file_and_back() {
            assert_eq!(sidecar_owner(OsStr::new("._x.txt")), Some(OsStr::new("x.txt")));
            assert_eq!(sidecar_name_of(OsStr::new("x.txt")), "._x.txt");
            assert!(is_sidecar_name(OsStr::new("._x")));
        }

        #[test]
        fn a_sidecar_is_beside_its_file_with_the_case_ignored() {
            assert!(is_beside_its_file(OsStr::new("._X.txt"), &names(&["._X.txt", "x.TXT"])));
        }

        #[test]
        fn the_first_bytes_of_marks_are_told() {
            assert!(reads_as_marks(&[0x00_u8, 0x05, 0x16, 0x07, 0x00][..]));
        }
    }
}
