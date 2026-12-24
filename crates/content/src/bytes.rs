use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;

use commander_core::ContentError;

/// How much [`Blocks`] reads at once.
pub const READ_BLOCK: u32 = 64 * 1024;

/// How many blocks [`Blocks`] keeps: 1 MiB in all.
const BLOCKS_KEPT: usize = 16;

const BLOCK_LEN: usize = READ_BLOCK as usize;

/// A file's bytes by place: the engine reads through the port, a test and a phone's file from memory.
pub trait Bytes {
    /// The size of the file in bytes.
    fn size(&self) -> u64;
    /// At most `len` bytes from `offset`; fewer only at the end.
    fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError>;
}

/// Bytes in memory never fail.
impl Bytes for &[u8] {
    fn size(&self) -> u64 {
        u64::try_from(self.len()).unwrap_or(u64::MAX)
    }

    fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let rest = self.get(start..).unwrap_or_default();
        let len = usize::try_from(len).unwrap_or(usize::MAX);

        Ok(rest.get(..len).unwrap_or(rest).to_vec())
    }
}

impl Bytes for Vec<u8> {
    fn size(&self) -> u64 {
        self.as_slice().size()
    }

    fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
        self.as_slice().read_at(offset, len)
    }
}

/// Reads whole blocks at multiples of [`READ_BLOCK`] and keeps the last ones used, so many small reads are few large ones.
/// Made for one request, on one thread: it never looks whether the file changed.
pub struct Blocks<'a> {
    bytes: &'a dyn Bytes,
    /// The blocks kept, each with its number, the last one used at the end.
    kept: RefCell<VecDeque<(u64, Vec<u8>)>>,
}

impl<'a> Blocks<'a> {
    /// Nothing is read yet.
    pub fn new(bytes: &'a dyn Bytes) -> Self {
        Self { bytes, kept: RefCell::default() }
    }

    /// Adds to `read` the part of the block `number` from `skip`, at most `len` bytes; says whether the block is whole.
    fn add_part(&self, number: u64, skip: usize, len: usize, read: &mut Vec<u8>) -> Result<bool, ContentError> {
        let mut kept = self.kept.borrow_mut();
        let found = kept.iter().position(|(kept, _)| *kept == number).and_then(|at| kept.remove(at));
        let (_, block) = match found {
            Some(block) => block,
            None => (number, self.bytes.read_at(number * u64::from(READ_BLOCK), READ_BLOCK)?),
        };
        let rest = block.get(skip..).unwrap_or_default();
        read.extend_from_slice(rest.get(..len).unwrap_or(rest));
        let is_whole = block.len() >= BLOCK_LEN;
        if kept.len() >= BLOCKS_KEPT {
            kept.pop_front();
        }
        kept.push_back((number, block));
        Ok(is_whole)
    }
}

/// Prints how many blocks are kept, never a byte of them.
impl fmt::Debug for Blocks<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Blocks").field("kept", &self.kept.borrow().len()).finish_non_exhaustive()
    }
}

impl Bytes for Blocks<'_> {
    fn size(&self) -> u64 {
        self.bytes.size()
    }

    fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
        let end = offset.saturating_add(u64::from(len)).min(self.size());
        let mut read = Vec::new();
        let mut at = offset;
        while at < end {
            let number = at / u64::from(READ_BLOCK);
            let next = end.min((number + 1).saturating_mul(u64::from(READ_BLOCK)));
            let skip = usize::try_from(at % u64::from(READ_BLOCK)).unwrap_or(usize::MAX);
            let wanted = usize::try_from(next - at).unwrap_or(usize::MAX);
            if !self.add_part(number, skip, wanted, &mut read)? {
                break;
            }
            at = next;
        }
        Ok(read)
    }
}

#[cfg(test)]
pub(crate) mod recorded {
    use std::cell::Cell;

    use super::*;

    /// A file whose bytes are computed by their place, so it may be of any size. It counts what is read.
    pub(crate) struct Computed<F> {
        pub(crate) size: u64,
        /// The byte at a place.
        pub(crate) byte: F,
        pub(crate) reads: Cell<u32>,
        pub(crate) bytes_read: Cell<u64>,
    }

    impl<F: Fn(u64) -> u8> Computed<F> {
        pub(crate) fn new(size: u64, byte: F) -> Self {
            Self { size, byte, reads: Cell::new(0), bytes_read: Cell::new(0) }
        }
    }

    impl<F: Fn(u64) -> u8> Bytes for Computed<F> {
        fn size(&self) -> u64 {
            self.size
        }

        fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
            let end = self.size.min(offset.saturating_add(u64::from(len)));
            let read: Vec<u8> = (offset..end).map(&self.byte).collect();
            self.reads.set(self.reads.get() + 1);
            self.bytes_read.set(self.bytes_read.get() + read.size());
            Ok(read)
        }
    }

    /// A file that says it has `size` bytes and fails, or ends, at `until`.
    pub(crate) struct Broken {
        pub(crate) file: Vec<u8>,
        pub(crate) size: u64,
        pub(crate) until: Cell<u64>,
        /// Whether a read past `until` fails, or is short.
        pub(crate) fails: bool,
    }

    impl Bytes for Broken {
        fn size(&self) -> u64 {
            self.size
        }

        fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
            let mut read = self.file.read_at(offset, len)?;
            if offset.saturating_add(u64::from(len)) > self.until.get() {
                if self.fails {
                    return Err(ContentError::Changed);
                }
                read.truncate(usize::try_from(self.until.get().saturating_sub(offset)).unwrap());
            }
            Ok(read)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::recorded::{Broken, Computed};
    use super::*;

    const BLOCK: u64 = READ_BLOCK as u64;

    fn numbered(size: u64) -> Computed<impl Fn(u64) -> u8> {
        Computed::new(size, |at| u8::try_from((at / 7 + at / BLOCK) % 251).unwrap())
    }

    mod negative {
        use super::*;

        #[test]
        fn a_place_past_the_end_gives_nothing() {
            let file = b"abc".to_vec();

            assert_eq!(file.read_at(3, 10), Ok(Vec::new()));
            assert_eq!(file.read_at(4, 10), Ok(Vec::new()));
            assert_eq!(file.read_at(u64::MAX, u32::MAX), Ok(Vec::new()));
            let blocks = Blocks::new(&file);
            for offset in [3, 4, u64::MAX] {
                assert_eq!(blocks.read_at(offset, u32::MAX), Ok(Vec::new()));
            }
        }

        #[test]
        fn a_failed_read_is_not_kept() {
            let file = Broken { file: b"abcdef".to_vec(), size: 6, until: Cell::new(0), fails: true };
            let blocks = Blocks::new(&file);

            assert_eq!(blocks.read_at(1, 2), Err(ContentError::Changed));
            assert!(blocks.kept.borrow().is_empty());
            file.until.set(u64::MAX);
            assert_eq!(blocks.read_at(1, 2), Ok(b"bc".to_vec()));
        }

        #[test]
        fn a_block_shorter_than_told_ends_the_read() {
            let file = Broken { file: vec![1; 200_000], size: 200_000, until: Cell::new(70_000), fails: false };

            assert_eq!(Blocks::new(&file).read_at(60_000, 100_000).unwrap().len(), 10_000);
        }

        /// A file whose first block comes back short, and the next one whole.
        struct Holed(Vec<u8>);

        impl Bytes for Holed {
            fn size(&self) -> u64 {
                self.0.size()
            }

            fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
                self.0.read_at(offset, if offset == 0 { len.min(100) } else { len })
            }
        }

        #[test]
        fn nothing_after_a_short_block_is_joined_to_it() {
            let file = Holed(vec![1; 2 * BLOCK_LEN]);

            assert_eq!(Blocks::new(&file).read_at(90, READ_BLOCK), Ok(vec![1; 10]));
        }

        #[test]
        fn never_prints_a_byte() {
            let file = b"secret".to_vec();
            let blocks = Blocks::new(&file);
            blocks.read_at(0, 6).unwrap();

            assert_eq!(format!("{blocks:?}"), "Blocks { kept: 1, .. }");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_part_in_memory_is_given() {
            let file = b"abcdef".to_vec();

            assert_eq!(file.size(), 6);
            assert_eq!(file.read_at(1, 3), Ok(b"bcd".to_vec()));
            assert_eq!(file.read_at(4, 100), Ok(b"ef".to_vec()));
            assert_eq!(file.read_at(0, 0), Ok(Vec::new()));
        }

        #[test]
        fn small_reads_are_one() {
            let file = numbered(3 * BLOCK + 5);
            let blocks = Blocks::new(&file);
            for offset in 0..1_000 {
                blocks.read_at(offset * 60, 64).unwrap();
            }

            assert_eq!(file.reads.get(), 1);
            assert_eq!(blocks.size(), file.size);
        }

        #[test]
        fn a_read_over_borders_is_the_files() {
            let file = numbered(3 * BLOCK + 5);
            let blocks = Blocks::new(&file);

            for (offset, len) in
                [(0, 1), (BLOCK - 1, 2), (BLOCK - 1, READ_BLOCK + 2), (3 * BLOCK - 1, 100), (7, u32::MAX)]
            {
                assert_eq!(blocks.read_at(offset, len), file.read_at(offset, len), "{offset} {len}");
            }
        }

        #[test]
        fn keeps_sixteen_blocks() {
            let file = numbered(20 * BLOCK);
            let blocks = Blocks::new(&file);
            for block in 0..16 {
                blocks.read_at(block * BLOCK, 1).unwrap();
            }
            // The first is used again, so the second is the one that goes.
            blocks.read_at(0, 1).unwrap();
            blocks.read_at(16 * BLOCK, 1).unwrap();
            assert_eq!((file.reads.get(), blocks.kept.borrow().len()), (17, 16));

            blocks.read_at(0, 1).unwrap();
            assert_eq!(file.reads.get(), 17);
            blocks.read_at(BLOCK, 1).unwrap();
            assert_eq!(file.reads.get(), 18);
        }
    }
}
