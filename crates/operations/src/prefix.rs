//! The resume check: whether an existing file is the start of an incoming one.

use std::io::Read;

use commander_core::{CancelToken, Prefix};

/// The size of one block read from each file.
const BLOCK: usize = 1 << 20;

/// Why the check did not finish.
#[derive(Debug, thiserror::Error)]
pub enum PrefixError {
    /// A file could not be read.
    #[error("the bytes could not be read: {0}")]
    Read(#[from] std::io::Error),
    /// The cancel token was cancelled.
    #[error("the check was cancelled")]
    Cancelled,
}

/// `Matches` when `shorter` yields exactly `len` bytes and `longer` yields at least `len` bytes that equal them;
/// `Differs` at the first difference, when `shorter` ends early or runs past `len`, or when `longer` ends first.
/// Reads both in blocks of 1 MiB, each block filled until full or the end; checks `cancel` before each. It reads and
/// never writes.
pub fn is_prefix_of(
    mut shorter: impl Read,
    mut longer: impl Read,
    len: u64,
    cancel: &CancelToken,
) -> Result<Prefix, PrefixError> {
    let size = usize::try_from(len).map_or(BLOCK, |len| len.min(BLOCK));
    let (mut left, mut right) = (vec![0_u8; size], vec![0_u8; size]);
    let mut remaining = len;
    while remaining > 0 {
        if cancel.is_cancelled() {
            return Err(PrefixError::Cancelled);
        }
        let want = usize::try_from(remaining).map_or(size, |remaining| remaining.min(size));
        let (a, b) = (&mut left[..want], &mut right[..want]);
        if fill(&mut shorter, a)? < want || fill(&mut longer, b)? < want || a != b {
            return Ok(Prefix::Differs);
        }
        remaining -= want as u64;
    }
    let mut extra = [0_u8; 1];
    Ok(if fill(&mut shorter, &mut extra)? == 0 { Prefix::Matches } else { Prefix::Differs })
}

/// Reads into `buf` until it is full or the reader ends; the count read.
fn fill(reader: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::io::{self, Read};

        use commander_core::{CancelToken, Prefix};

        use crate::{PrefixError, is_prefix_of};

        struct Failing;

        impl Read for Failing {
            fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("unreadable"))
            }
        }

        #[test]
        fn a_longer_existing_file_is_no_prefix() {
            let result = is_prefix_of(&b"abcd"[..], &b"abcdef"[..], 3, &CancelToken::new());
            assert!(matches!(result, Ok(Prefix::Differs)));
        }

        #[test]
        fn a_difference_in_the_last_byte_is_no_prefix() {
            let result = is_prefix_of(&b"abcd"[..], &b"abcx"[..], 4, &CancelToken::new());
            assert!(matches!(result, Ok(Prefix::Differs)));
        }

        #[test]
        fn an_incoming_file_shorter_than_len_is_no_prefix() {
            let result = is_prefix_of(&b"abcd"[..], &b"abc"[..], 4, &CancelToken::new());
            assert!(matches!(result, Ok(Prefix::Differs)));
        }

        #[test]
        fn an_existing_file_shorter_than_len_is_no_prefix() {
            let result = is_prefix_of(&b"abc"[..], &b"abcdef"[..], 4, &CancelToken::new());
            assert!(matches!(result, Ok(Prefix::Differs)));
        }

        #[test]
        fn a_cancelled_check_stops() {
            struct Unread;
            impl Read for Unread {
                fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
                    Err(io::Error::other("read after the cancel"))
                }
            }
            let cancel = CancelToken::new();
            cancel.cancel();
            let result = is_prefix_of(Unread, Unread, 4, &cancel);
            assert!(matches!(result, Err(PrefixError::Cancelled)));
        }

        #[test]
        fn a_read_failure_is_reported() {
            let result = is_prefix_of(Failing, &b"abcd"[..], 4, &CancelToken::new());
            assert!(matches!(result, Err(PrefixError::Read(_))));
            let result = is_prefix_of(&b"abcd"[..], Failing, 4, &CancelToken::new());
            assert!(matches!(result, Err(PrefixError::Read(_))));
        }
    }

    mod positive {
        use std::fs::{self, File};
        use std::io::{Seek, SeekFrom, Write};

        use commander_core::{CancelToken, Prefix};
        use commander_testing::{FixtureTree, Node};

        use crate::is_prefix_of;

        #[test]
        fn an_equal_start_is_a_prefix() {
            let result = is_prefix_of(&b"abc"[..], &b"abcdef"[..], 3, &CancelToken::new());
            assert!(matches!(result, Ok(Prefix::Matches)));
        }

        #[test]
        fn an_empty_existing_file_is_a_prefix() {
            let result = is_prefix_of(&b""[..], &b"abc"[..], 0, &CancelToken::new());
            assert!(matches!(result, Ok(Prefix::Matches)));
        }

        #[test]
        fn files_of_a_fixture_tree_are_compared_in_blocks() {
            let mib = 1_u64 << 20;
            let tree = FixtureTree::build(&[Node::File("old.bin", mib + 1), Node::File("new.bin", 2 * mib)]).unwrap();
            let (old, new) = (tree.root().join("old.bin"), tree.root().join("new.bin"));
            let check =
                || is_prefix_of(File::open(&old).unwrap(), File::open(&new).unwrap(), mib + 1, &CancelToken::new());
            assert!(matches!(check(), Ok(Prefix::Matches)));
            let mut file = fs::OpenOptions::new().write(true).open(&old).unwrap();
            file.seek(SeekFrom::Start(mib)).unwrap();
            file.write_all(&[1]).unwrap();
            assert!(matches!(check(), Ok(Prefix::Differs)));
        }
    }
}
