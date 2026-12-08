//! The system's Trash, with Put Back.

use std::path::{Path, PathBuf};

use commander_core::{Trash, TrashError};
use objc2::rc::autoreleasepool;
use objc2_foundation::NSFileManager;

use crate::ffi::{file_url, url_path};

/// `NSCocoaErrorDomain`'s name.
const COCOA_DOMAIN: &str = "NSCocoaErrorDomain";
/// `NSFeatureUnsupportedError`: the volume has no Trash.
const FEATURE_UNSUPPORTED: isize = 3328;

/// The system's Trash with Put Back. Constructed only by the app in a release build.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacTrash;

impl Trash for MacTrash {
    fn trash(&self, item: &Path) -> Result<PathBuf, TrashError> {
        let url = file_url(item).ok_or_else(|| TrashError::Failed { kind: "invalid-input".to_owned() })?;
        autoreleasepool(|_| {
            let mut resulting = None;
            #[expect(clippy::disallowed_methods, reason = "the single deletion point: the system's Trash")]
            NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, Some(&mut resulting)).map_err(
                |error| {
                    trash_error(&error.domain().to_string(), error.code(), error.localizedDescription().to_string())
                },
            )?;
            resulting
                .and_then(|resulting| url_path(&resulting))
                .ok_or_else(|| TrashError::Failed { kind: "no-resulting-url".to_owned() })
        })
    }
}

/// Pure: an `NSError`'s domain, code and localized description → the port's error. `NSCocoaErrorDomain` 3328
/// (`NSFeatureUnsupportedError`) is `Unavailable { detail }`; any other error is `Failed { kind: "<domain> <code>" }`.
pub(crate) fn trash_error(domain: &str, code: isize, detail: String) -> TrashError {
    if domain == COCOA_DOMAIN && code == FEATURE_UNSUPPORTED {
        TrashError::Unavailable { detail }
    } else {
        TrashError::Failed { kind: format!("{domain} {code}") }
    }
}

#[cfg(test)]
mod tests {
    use commander_core::TrashError;

    use super::trash_error;

    mod negative {
        use super::*;

        #[test]
        fn an_nserror_of_a_volume_without_a_trash_is_unavailable() {
            let error = trash_error("NSCocoaErrorDomain", 3328, "The volume has no Trash.".to_owned());

            assert_eq!(error, TrashError::Unavailable { detail: "The volume has no Trash.".to_owned() });
        }

        #[test]
        fn another_cocoa_error_fails_with_its_code() {
            let error = trash_error("NSCocoaErrorDomain", 4, "The file does not exist.".to_owned());

            assert_eq!(error, TrashError::Failed { kind: "NSCocoaErrorDomain 4".to_owned() });
        }

        #[test]
        fn the_same_code_of_another_domain_fails() {
            let error = trash_error("NSPOSIXErrorDomain", 3328, "x".to_owned());

            assert_eq!(error, TrashError::Failed { kind: "NSPOSIXErrorDomain 3328".to_owned() });
        }
    }

    mod positive {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        use std::path::Path;

        use crate::ffi::{file_url, url_path};

        #[test]
        fn file_url_keeps_the_exact_bytes() {
            let path = Path::new("/no-such-folder").join(OsStr::from_bytes(b"bad\xff"));

            let url = file_url(&path).unwrap();

            assert_eq!(url_path(&url), Some(path));
        }
    }
}
