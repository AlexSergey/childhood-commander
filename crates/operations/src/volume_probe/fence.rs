//! Which folder the writing probe takes. Pure, so that every test build holds it to its rules; the probe itself exists
//! in a release build alone.

use std::path::{Component, Path};

/// What is known of the folder before anything is written.
#[expect(clippy::struct_excessive_bools, reason = "four separate facts of one look, each with a reason of its own")]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ground {
    pub(crate) is_absolute: bool,
    pub(crate) is_folder: bool,
    pub(crate) is_link: bool,
    pub(crate) is_empty: bool,
    pub(crate) device: u64,
    /// The devices of `/`, of the temporary folder and of the repository.
    pub(crate) of_the_mac: [u64; 3],
}

/// Why the probe does not take a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unfit {
    NotAbsolute,
    NotAFolder,
    ALink,
    NotEmpty,
    OnTheMacsDisk,
}

/// Pure: the first reason against it.
pub(crate) fn fits(ground: &Ground) -> Result<(), Unfit> {
    let against = [
        (!ground.is_absolute, Unfit::NotAbsolute),
        (ground.is_link, Unfit::ALink),
        (!ground.is_folder, Unfit::NotAFolder),
        (!ground.is_empty, Unfit::NotEmpty),
        (ground.of_the_mac.contains(&ground.device), Unfit::OnTheMacsDisk),
    ];
    against.into_iter().find(|(is_against, _)| *is_against).map_or(Ok(()), |(_, unfit)| Err(unfit))
}

/// Whether `name` is one the probe may use: one plain part, not empty, not `.` or `..`.
pub(crate) fn is_plain(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    let is_one = matches!(parts.next(), Some(Component::Normal(part)) if part == name) && parts.next().is_none();
    is_one && !name.contains('\0')
}

/// Whether the probe may ask this file system for a swap: on FAT a refused one makes the next one of the same name hang in
/// the kernel for good (measured on macOS 27.2).
pub(crate) fn may_swap(file_system: &[u8]) -> bool {
    file_system != b"msdos"
}

#[cfg(test)]
mod tests {
    use super::{Ground, Unfit, fits, is_plain, may_swap};

    const FITTING: Ground =
        Ground { is_absolute: true, is_folder: true, is_link: false, is_empty: true, device: 9, of_the_mac: [1, 2, 3] };

    mod negative {
        use super::{FITTING, Ground, Unfit, fits, is_plain, may_swap};

        #[test]
        fn a_relative_folder_does_not_fit() {
            assert_eq!(fits(&Ground { is_absolute: false, ..FITTING }), Err(Unfit::NotAbsolute));
        }

        #[test]
        fn a_file_does_not_fit() {
            assert_eq!(fits(&Ground { is_folder: false, ..FITTING }), Err(Unfit::NotAFolder));
        }

        #[test]
        fn a_link_does_not_fit() {
            assert_eq!(fits(&Ground { is_link: true, is_folder: false, ..FITTING }), Err(Unfit::ALink));
        }

        #[test]
        fn a_folder_with_something_in_it_does_not_fit() {
            assert_eq!(fits(&Ground { is_empty: false, ..FITTING }), Err(Unfit::NotEmpty));
        }

        #[test]
        fn a_folder_on_the_macs_own_disk_does_not_fit() {
            for device in FITTING.of_the_mac {
                assert_eq!(fits(&Ground { device, ..FITTING }), Err(Unfit::OnTheMacsDisk));
            }
        }

        #[test]
        fn fat_is_never_asked_for_a_swap() {
            assert!(!may_swap(b"msdos"));
        }

        #[test]
        fn a_name_with_a_folder_in_it_is_not_plain() {
            for name in ["", ".", "..", "a/b", "/a", "a/", "./a", "../a", "a/.", "a\0b"] {
                assert!(!is_plain(name), "{name:?}");
            }
        }
    }

    mod positive {
        use super::{FITTING, fits, is_plain, may_swap};

        #[test]
        fn any_other_disk_is_asked_for_a_swap() {
            for file_system in [b"apfs".as_slice(), b"hfs", b"exfat", b"smbfs"] {
                assert!(may_swap(file_system));
            }
        }

        #[test]
        fn an_empty_folder_on_another_disk_fits() {
            assert_eq!(fits(&FITTING), Ok(()));
            assert!(is_plain("x") && is_plain("._x") && is_plain("commander-probe-1"));
        }
    }
}
