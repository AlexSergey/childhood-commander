//! What macOS said when it did not unmount or mount, in the port's words. Pure.

use std::io;

use commander_core::DiskError;
use objc2_disk_arbitration::{kDAReturnBusy, kDAReturnNotFound, kDAReturnNotMounted};
use objc2_foundation::NSFileManagerUnmountBusyError;

use crate::ffi::acts::{MountFailure, UnmountFailure};

/// `NSCocoaErrorDomain`'s name.
const COCOA_DOMAIN: &str = "NSCocoaErrorDomain";
/// `NSPOSIXErrorDomain`'s name: its codes are the system's error numbers.
const POSIX_DOMAIN: &str = "NSPOSIXErrorDomain";
/// `EBUSY` in a dissenter's status: `unix_err` of `<mach/error.h>` writes a system's error number as `0xC000 | errno`.
const UNIX_BUSY: i32 = 0xC000 | libc::EBUSY;

/// The unmount's failure; `program` names the process that refused.
pub(super) fn unmount_error(failure: UnmountFailure, program: impl FnOnce(i32) -> Option<String>) -> DiskError {
    let busy = match failure.domain.as_str() {
        COCOA_DOMAIN => failure.code == NSFileManagerUnmountBusyError,
        POSIX_DOMAIN => failure.code == libc::EBUSY as isize,
        _ => false,
    };
    if busy {
        return DiskError::InUse { program: failure.process.and_then(program) };
    }
    let detail =
        if failure.detail.is_empty() { format!("{} {}", failure.domain, failure.code) } else { failure.detail };
    DiskError::Refused { detail }
}

/// The mount's failure.
pub(super) fn mount_error(failure: MountFailure) -> DiskError {
    let status = failure.status;
    if [kDAReturnBusy, UNIX_BUSY].contains(&status) {
        return DiskError::InUse { program: None };
    }
    if [kDAReturnNotFound, kDAReturnNotMounted].contains(&status) {
        return DiskError::Gone;
    }
    let words = failure.detail.filter(|detail| !detail.is_empty());
    DiskError::Refused { detail: words.unwrap_or_else(|| format!("{:#010X}", status.cast_unsigned())) }
}

/// A call that could not be made: its error's kind.
pub(super) fn call_error(error: &io::Error) -> DiskError {
    DiskError::Refused { detail: error.kind().to_string() }
}

#[cfg(test)]
mod tests {
    use commander_core::DiskError;
    use objc2_disk_arbitration::{
        kDAReturnBusy, kDAReturnNotFound, kDAReturnNotMounted, kDAReturnNotPermitted, kDAReturnNotPrivileged,
    };

    use super::{mount_error, unmount_error};
    use crate::ffi::acts::{MountFailure, UnmountFailure};

    fn unmount(domain: &str, code: isize, process: Option<i32>, detail: &str) -> UnmountFailure {
        UnmountFailure { domain: domain.to_owned(), code, process, detail: detail.to_owned() }
    }

    fn mount(status: i32, detail: Option<&str>) -> MountFailure {
        MountFailure { status, detail: detail.map(str::to_owned) }
    }

    fn refused(detail: &str) -> DiskError {
        DiskError::Refused { detail: detail.to_owned() }
    }

    /// Asked of no process: the failure names none.
    fn nobody(_: i32) -> Option<String> {
        unreachable!("no process is named")
    }

    mod negative {
        use super::*;

        #[test]
        fn an_error_without_words_gives_its_code() {
            let failure = unmount("NSCocoaErrorDomain", 768, None, "");

            assert_eq!(unmount_error(failure, nobody), refused("NSCocoaErrorDomain 768"));
            assert_eq!(mount_error(mount(kDAReturnNotPrivileged, None)), refused("0xF8DA0009"));
            assert_eq!(mount_error(mount(kDAReturnNotPrivileged, Some(""))), refused("0xF8DA0009"));
        }

        #[test]
        fn a_busy_code_of_another_domain_is_refused() {
            let failures = [
                unmount("NSOSStatusErrorDomain", 769, Some(7), "Busy elsewhere."),
                unmount("NSPOSIXErrorDomain", 769, Some(7), "Busy elsewhere."),
                unmount("NSCocoaErrorDomain", 16, Some(7), "Busy elsewhere."),
            ];
            for failure in failures {
                assert_eq!(unmount_error(failure, nobody), refused("Busy elsewhere."));
            }
        }

        #[test]
        fn a_process_without_a_name_is_still_in_use() {
            let failure = unmount("NSCocoaErrorDomain", 769, Some(4242), "The volume is in use.");

            assert_eq!(unmount_error(failure, |_| None), DiskError::InUse { program: None });
        }

        #[test]
        fn a_refused_permission_is_the_systems_words() {
            let failure = unmount("NSCocoaErrorDomain", 768, None, "You may not.");

            assert_eq!(unmount_error(failure, nobody), refused("You may not."));
            assert_eq!(mount_error(mount(kDAReturnNotPermitted, Some("Not permitted."))), refused("Not permitted."));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_busy_volume_names_its_program() {
            let failure = unmount("NSCocoaErrorDomain", 769, Some(42), "The volume is in use.");
            let program = |process| (process == 42).then(|| "Preview".to_owned());

            assert_eq!(unmount_error(failure, program), DiskError::InUse { program: Some("Preview".to_owned()) });
        }

        #[test]
        fn a_busy_errno_is_in_use() {
            let failure = unmount("NSPOSIXErrorDomain", 16, None, "Resource busy");

            assert_eq!(unmount_error(failure, nobody), DiskError::InUse { program: None });
            for status in [kDAReturnBusy, 0xC010] {
                assert_eq!(mount_error(mount(status, Some("busy"))), DiskError::InUse { program: None });
            }
        }

        #[test]
        fn a_disk_not_found_or_not_mounted_is_gone() {
            for status in [kDAReturnNotFound, kDAReturnNotMounted] {
                assert_eq!(mount_error(mount(status, Some("gone"))), DiskError::Gone);
            }
        }
    }
}
