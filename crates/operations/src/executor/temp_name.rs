//! The temporary names a copy writes under before the exclusive rename into place: hidden, numbered by the executor's
//! run and an attempt, cut to the destination's name limit.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};

use commander_core::DestinationLimits;

/// `.<name>.ccpart-<run>-<n>`, the name part cut until `limits.check_name` accepts the whole (at a character boundary
/// when `name` is UTF-8, at a byte otherwise); never empty, always hidden.
pub(crate) fn temp_name(name: &OsStr, run: u64, n: u32, limits: &DestinationLimits) -> OsString {
    let suffix = format!(".ccpart-{run}-{n}");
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

    fn apfs() -> DestinationLimits {
        DestinationLimits::of("apfs", Some(255), Some(false), Some(56))
    }

    mod negative {
        use super::*;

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
    }

    mod positive {
        use super::*;

        #[test]
        fn the_temporary_name_is_hidden_and_numbered() {
            assert_eq!(temp_name(OsStr::new("a.txt"), 3, 1, &apfs()), OsString::from(".a.txt.ccpart-3-1"));
        }
    }
}
