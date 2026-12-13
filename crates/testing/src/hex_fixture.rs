//! The bytes of the phones' protocol, kept as text in `fixtures/mtp/`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::fixture_tree::{FixtureError, inside};

/// The bytes of `fixtures/mtp/<name>.hex`.
pub fn hex_fixture(name: &str) -> Result<Vec<u8>, FixtureError> {
    let path = inside(&folder(), &format!("{name}.hex"))?;
    match fs::read_to_string(&path) {
        Ok(text) => parse_hex(&text).ok_or(FixtureError::Hex { path }),
        Err(source) => Err(FixtureError::Read { path, source }),
    }
}

/// Pairs of hexadecimal digits with any white space between them; `#` starts a comment up to the line's end.
pub fn parse_hex(text: &str) -> Option<Vec<u8>> {
    let words = text.lines().filter_map(|line| line.split('#').next()).flat_map(str::split_whitespace);
    let mut bytes = Vec::new();
    for word in words {
        for pair in word.as_bytes().chunks(2) {
            let &[high, low] = pair else { return None };
            let byte = digit(high)? << 4 | digit(low)?;
            bytes.push(byte);
        }
    }
    Some(bytes)
}

fn digit(character: u8) -> Option<u8> {
    char::from(character).to_digit(16).and_then(|value| u8::try_from(value).ok())
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mtp")
}

#[cfg(test)]
mod tests {
    mod negative {
        use crate::{FixtureError, hex_fixture, parse_hex};

        #[test]
        fn half_a_byte_is_refused() {
            for text in ["0", "01 2", "012", "0 1", "0G", "+1", "0x01", "é"] {
                assert_eq!(parse_hex(text), None, "{text}");
            }
        }

        #[test]
        fn a_fixture_that_is_not_there_is_an_error() {
            assert!(matches!(hex_fixture("no-such-fixture"), Err(FixtureError::Read { .. })));
        }

        #[test]
        fn a_name_outside_the_fixtures_is_refused() {
            assert!(matches!(hex_fixture("../golden/smoke"), Err(FixtureError::PathOutsideRoot { .. })));
        }
    }

    mod positive {
        use crate::hex_fixture::folder;
        use crate::{hex_fixture, parse_hex};

        #[test]
        fn comments_and_line_breaks_are_skipped() {
            assert_eq!(parse_hex("# zz, a comment\n01 fF # 02\n\n\t0304\n"), Some(vec![0x01, 0xFF, 0x03, 0x04]));
            assert_eq!(parse_hex("# only a comment"), Some(Vec::new()));
        }

        #[test]
        fn every_fixture_is_read() {
            let mut read = 0;
            for entry in std::fs::read_dir(folder()).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_stem().unwrap().to_str().unwrap();
                let first = std::fs::read_to_string(&path).unwrap().lines().next().map(str::to_owned);

                assert!(!hex_fixture(name).unwrap().is_empty(), "{name}");
                assert!(
                    matches!(first.as_deref(), Some("# written from the specification" | "# recorded, cleaned")),
                    "{name} does not say where it comes from"
                );
                read += 1;
            }

            assert!(read >= 13, "{read} fixtures");
        }
    }
}
