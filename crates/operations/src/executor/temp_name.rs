//! The hidden names of a run: the temporary one a copy writes under before it takes its name, and the one of an old file
//! while its new one takes the name. Numbered by the executor's run and an attempt, cut to the destination's name limit.
//! The end of the name tells the old file from a half-written one, also after the app's end.

use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use commander_core::DestinationLimits;

use super::walk::look;

/// How many names for an old file are tried.
const OLD_NAMES: u32 = 1000;

/// `.<name>.ccpart-<run>-<n>`, the name part cut until `limits.check_name` accepts the whole (at a character boundary
/// when `name` is UTF-8, at a byte otherwise); never empty, always hidden.
pub(crate) fn temp_name(name: &OsStr, run: u64, n: u32, limits: &DestinationLimits) -> OsString {
    hidden(name, &format!(".ccpart-{run}-{n}"), limits)
}

/// `.<name>.ccold-<run>-<n>`, as `temp_name`: where an old file is while its new one takes the name.
pub(crate) fn old_name(name: &OsStr, run: u64, n: u32, limits: &DestinationLimits) -> OsString {
    hidden(name, &format!(".ccold-{run}-{n}"), limits)
}

/// The first `old_name` beside `target` at which nothing is, of 1000; `None` when each is taken, or cannot be looked at.
pub(crate) fn free_old_name(target: &Path, run: u64, limits: &DestinationLimits) -> Option<PathBuf> {
    let name = target.file_name()?;
    let mut names = (1..=OLD_NAMES).map(|n| target.with_file_name(old_name(name, run, n, limits)));
    names.find(|path| look(path).is_err_and(|error| error.kind() == ErrorKind::NotFound))
}

/// Whether `name` is one of the hidden names of a run (`temp_name`, `old_name`): the system's `._` file of such a name is
/// ours too, and is not looked for.
pub(crate) fn is_a_name_of_ours(name: &OsStr) -> bool {
    let Some(name) = name.as_bytes().strip_prefix(b".") else { return false };
    let is_numbered = |end: &[u8]| {
        let mut parts = end.split(|byte| *byte == b'-');
        let mut number = || parts.next().is_some_and(|part| !part.is_empty() && part.iter().all(u8::is_ascii_digit));
        number() && number() && parts.next().is_none()
    };
    [b".ccpart-".as_slice(), b".ccold-".as_slice()]
        .iter()
        .any(|suffix| find_last(name, suffix).is_some_and(|at| at > 0 && is_numbered(&name[at + suffix.len()..])))
}

/// Where `needle` begins for the last time in `bytes`.
fn find_last(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes.windows(needle.len()).rposition(|window| window == needle)
}

fn hidden(name: &OsStr, suffix: &str, limits: &DestinationLimits) -> OsString {
    let mut part = name.as_bytes();
    loop {
        let whole = [b".", part, suffix.as_bytes()].concat();
        // A name that is not UTF-8 is judged by its lossy text, never shorter than its bytes.
        if part.is_empty() || limits.check_name(&String::from_utf8_lossy(&whole)).is_ok() {
            return OsString::from_vec(whole);
        }
        part = shorter(part);
    }
}

/// `part` without its last character when it is UTF-8, else without its last byte.
fn shorter(part: &[u8]) -> &[u8] {
    match std::str::from_utf8(part) {
        Ok(text) => text.char_indices().last().map_or(&part[..0], |(at, _)| &part[..at]),
        Err(_) => &part[..part.len() - 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sandbox::test_sandbox;

    fn apfs() -> DestinationLimits {
        DestinationLimits::of("apfs", Some(255), Some(false), Some(56))
    }

    mod negative {
        use super::*;

        #[test]
        fn a_name_that_only_looks_like_ours_is_the_users() {
            for name in
                ["a.ccpart-1-1", ".ccpart-1-1", ".a.ccpart-1", ".a.ccpart-1-x", ".a.ccold--1", ".a.ccpart-1-1 ", ".a"]
            {
                assert!(!is_a_name_of_ours(OsStr::new(name)), "{name}");
            }
        }

        #[test]
        fn a_255_byte_name_is_cut_to_fit() {
            let name = "a".repeat(255);

            let temporary = temp_name(OsStr::new(&name), 1, 1, &apfs());

            assert!(temporary.len() <= 255, "{}", temporary.len());
            assert!(temporary.as_bytes().starts_with(b".aaa"));
            assert!(temporary.as_bytes().ends_with(b".ccpart-1-1"));
        }

        #[test]
        fn a_utf16_limit_counts_units() {
            let fat = DestinationLimits::of("msdos", Some(255), Some(false), Some(32));
            let name = "é".repeat(200);

            let temporary = temp_name(OsStr::new(&name), 1, 1, &fat);

            // 212 units fit, though they are 412 bytes: nothing is cut.
            assert_eq!(temporary, OsString::from(format!(".{name}.ccpart-1-1")));
        }

        #[test]
        fn a_utf8_name_is_cut_at_a_character() {
            let short = DestinationLimits::of("apfs", Some(16), Some(false), Some(56));

            let temporary = temp_name(OsStr::new("ééé"), 1, 1, &short);

            assert_eq!(temporary, OsString::from(".éé.ccpart-1-1"));
        }

        #[test]
        fn a_non_utf8_name_is_cut_at_a_byte() {
            let short = DestinationLimits::of("apfs", Some(14), Some(false), Some(56));

            let temporary = temp_name(OsStr::from_bytes(b"xyz\xff"), 1, 1, &short);

            assert_eq!(temporary.as_bytes(), b".xy.ccpart-1-1");
        }

        #[test]
        fn a_limit_shorter_than_the_suffix_still_names_something_hidden() {
            let tiny = DestinationLimits::of("apfs", Some(4), Some(false), Some(56));

            let temporary = temp_name(OsStr::new("a.txt"), 1, 1, &tiny);

            assert_eq!(temporary, OsString::from("..ccpart-1-1"));
        }

        #[test]
        fn an_old_name_fits_the_limits() {
            for (name, limits, expected) in [
                ("a".repeat(255), apfs(), format!(".{}.ccold-1-1", "a".repeat(244))),
                (
                    "é".repeat(255),
                    DestinationLimits::of("msdos", Some(255), Some(false), Some(32)),
                    format!(".{}.ccold-1-1", "é".repeat(244)),
                ),
                (
                    "a".repeat(9),
                    DestinationLimits::of("apfs", Some(4), Some(false), Some(56)),
                    "..ccold-1-1".to_owned(),
                ),
            ] {
                assert_eq!(old_name(OsStr::new(&name), 1, 1, &limits), OsString::from(expected));
            }
        }

        #[test]
        fn no_free_old_name_is_no_name() {
            let sandbox = test_sandbox();
            for n in 1..=1000 {
                std::fs::write(sandbox.path(&format!("home/.x.ccold-7-{n}")), "his").unwrap();
            }

            assert_eq!(free_old_name(&sandbox.path("home/x"), 7, &apfs()), None);
            // Nothing is there as far as can be seen, which is no proof.
            assert_eq!(free_old_name(&sandbox.path("home/a.txt/x"), 7, &apfs()), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_hidden_names_of_a_run_are_ours() {
            let limits = apfs();
            for name in
                [temp_name(OsStr::new("._a"), 3, 12, &limits), old_name(OsStr::new("a.ccold-1-1"), 1, 1, &limits)]
            {
                assert!(is_a_name_of_ours(&name), "{name:?}");
            }
        }

        #[test]
        fn the_temporary_name_is_hidden_and_numbered() {
            assert_eq!(temp_name(OsStr::new("a.txt"), 3, 1, &apfs()), OsString::from(".a.txt.ccpart-3-1"));
        }

        #[test]
        fn the_first_free_old_name() {
            let sandbox = test_sandbox();
            let at = |n: u32| sandbox.path(&format!("home/.a.txt.ccold-7-{n}"));
            std::fs::write(at(1), "his").unwrap();
            std::os::unix::fs::symlink("nowhere", at(2)).unwrap();

            assert_eq!(free_old_name(&sandbox.path("home/a.txt"), 7, &apfs()), Some(at(3)));
        }
    }
}
