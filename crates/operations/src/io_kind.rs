//! An IO error's kind as the ports' failures name it: in kebab case, never a path.

use std::io;

/// `PermissionDenied` → `permission-denied`.
pub(crate) fn io_kind(error: &io::Error) -> String {
    let name = format!("{:?}", error.kind());
    let mut kebab = String::with_capacity(name.len() + 4);
    for (index, letter) in name.chars().enumerate() {
        if letter.is_ascii_uppercase() && index > 0 {
            kebab.push('-');
        }
        kebab.push(letter.to_ascii_lowercase());
    }
    kebab
}

#[cfg(test)]
mod tests {
    use std::io::{Error, ErrorKind};

    use super::io_kind;

    mod negative {
        use super::*;

        #[test]
        fn a_raw_error_never_names_its_message() {
            assert_eq!(io_kind(&Error::other("/Users/someone/secret.txt")), "other");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn names_the_kind_in_kebab_case() {
            assert_eq!(io_kind(&Error::from(ErrorKind::PermissionDenied)), "permission-denied");
            assert_eq!(io_kind(&Error::from(ErrorKind::NotFound)), "not-found");
        }
    }
}
