//! The bytes of a file: those a `Node` made are counted, not kept, so a big file costs no memory.

/// What makes the bytes of one made file its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Seed {
    mixed: u64,
    first: u8,
}

impl Seed {
    pub(super) fn of(phone: &str, handle: u32) -> Self {
        let name = phone.bytes().fold(0, |sum, byte| mixed(sum ^ u64::from(byte)));
        let [first, ..] = name.to_le_bytes();
        let [number, ..] = handle.to_le_bytes();
        Self { mixed: mixed(name ^ u64::from(handle)), first: first.wrapping_add(number) }
    }

    fn byte(self, offset: u64) -> u8 {
        if offset == 0 {
            return self.first;
        }
        self.eight(offset / 8)[size(offset % 8)]
    }

    fn eight(self, place: u64) -> [u8; 8] {
        mixed(self.mixed ^ place).to_le_bytes()
    }

    /// As `byte` for each offset, eight at a time.
    fn extend(self, bytes: &mut Vec<u8>, from: u64, to: u64) {
        let mut at = from;
        while at < to {
            if at > 0 && at.is_multiple_of(8) && at + 8 <= to {
                bytes.extend(self.eight(at / 8));
                at += 8;
            } else {
                bytes.push(self.byte(at));
                at += 1;
            }
        }
    }
}

/// Spreads a number over all 64 bits; another number gives another one.
fn mixed(number: u64) -> u64 {
    let mut sum = number.wrapping_add(0x9E37_79B9_7F4A_7C15);
    sum = (sum ^ (sum >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    sum = (sum ^ (sum >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    sum ^ (sum >> 31)
}

/// The byte at `offset` of the file a `Node`, a twin or an app made on the phone `phone`, whose first handle was
/// `handle`. Another file, another phone, a shifted or a swapped block all give other bytes; even files of one byte
/// differ, for handles less than 256 apart on one phone.
pub fn phone_byte(phone: &str, handle: u32, offset: u64) -> u8 {
    Seed::of(phone, handle).byte(offset)
}

#[derive(Clone, Debug)]
enum Piece {
    /// This many bytes, each the seed's of its place in the file.
    Made(Seed, u64),
    Zeros(u64),
    Kept(Vec<u8>),
}

impl Piece {
    fn length(&self) -> u64 {
        match self {
            Self::Made(_, length) | Self::Zeros(length) => *length,
            Self::Kept(bytes) => bytes.len() as u64,
        }
    }

    /// Its first `at` bytes stay, the rest is given. Both keep their places in the file.
    fn split(&mut self, at: u64) -> Self {
        match self {
            Self::Made(seed, length) => Self::Made(*seed, std::mem::replace(length, at) - at),
            Self::Zeros(length) => Self::Zeros(std::mem::replace(length, at) - at),
            Self::Kept(bytes) => Self::Kept(bytes.split_off(size(at))),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Content {
    pieces: Vec<Piece>,
    length: u64,
}

impl Content {
    pub(super) fn made(seed: Seed, length: u64) -> Self {
        Self { pieces: vec![Piece::Made(seed, length)], length }
    }

    pub(super) fn kept(bytes: Vec<u8>) -> Self {
        Self { length: bytes.len() as u64, pieces: vec![Piece::Kept(bytes)] }
    }

    pub(super) fn zeros(length: u64) -> Self {
        Self { pieces: vec![Piece::Zeros(length)], length }
    }

    pub(super) fn length(&self) -> u64 {
        self.length
    }

    /// Makes a piece start at `offset`, at most the end, and gives its place among the pieces.
    fn cut_at(&mut self, offset: u64) -> usize {
        let mut start = 0;
        for place in 0..self.pieces.len() {
            if start == offset {
                return place;
            }
            let length = self.pieces[place].length();
            if offset < start + length {
                let rest = self.pieces[place].split(offset - start);
                self.pieces.insert(place + 1, rest);
                return place + 1;
            }
            start += length;
        }
        self.pieces.len()
    }

    /// Cut, or filled up with zeros.
    pub(super) fn resize(&mut self, length: u64) {
        if length < self.length {
            let end = self.cut_at(length);
            self.pieces.truncate(end);
        } else if length > self.length {
            self.pieces.push(Piece::Zeros(length - self.length));
        }
        self.length = length;
    }

    /// Writes over what is at `offset`, at most at the end. Zeros are counted, not kept: a file past 4 GiB can be sent.
    pub(super) fn write(&mut self, offset: u64, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let length = bytes.len() as u64;
        let end = offset + length;
        let new = if is_zeros(bytes) { Piece::Zeros(length) } else { Piece::Kept(Vec::new()) };
        match (self.pieces.last_mut().filter(|_| offset == self.length), new) {
            (Some(Piece::Zeros(zeros)), Piece::Zeros(_)) => *zeros += length,
            (Some(Piece::Kept(last)), Piece::Kept(_)) => last.extend_from_slice(bytes),
            (_, new) => {
                let new = if matches!(new, Piece::Kept(_)) { Piece::Kept(bytes.to_vec()) } else { new };
                let first = self.cut_at(offset);
                let after = self.cut_at(end.min(self.length));
                self.pieces.splice(first..after, [new]);
            }
        }
        self.length = self.length.max(end);
    }

    /// At most `most` bytes from `offset` on.
    pub(super) fn read(&self, offset: u64, most: u64) -> Vec<u8> {
        let end = offset.saturating_add(most).min(self.length);
        let mut bytes = Vec::with_capacity(size(end.saturating_sub(offset)));
        let mut start = 0;
        for piece in &self.pieces {
            let (from, to) = (offset.max(start), end.min(start + piece.length()));
            if from < to {
                match piece {
                    Piece::Made(seed, _) => seed.extend(&mut bytes, from, to),
                    // `resize` goes byte by byte in a debug build.
                    Piece::Zeros(_) => bytes.append(&mut vec![0; size(to - from)]),
                    Piece::Kept(kept) => bytes.extend_from_slice(&kept[size(from - start)..size(to - start)]),
                }
            }
            start += piece.length();
        }
        bytes
    }
}

/// Compared by pages, which is quick in a debug build too.
fn is_zeros(bytes: &[u8]) -> bool {
    const PAGE: [u8; 4096] = [0; 4096];
    bytes.chunks(PAGE.len()).all(|chunk| *chunk == PAGE[..chunk.len()])
}

fn size(length: u64) -> usize {
    usize::try_from(length).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::{Content, Seed};

    fn seed() -> Seed {
        Seed::of("x", 1)
    }

    mod negative {
        use std::collections::BTreeSet;

        use super::{Content, seed};
        use crate::phone_byte;

        #[test]
        fn nothing_is_read_past_the_end() {
            let content = Content::made(seed(), 3);

            assert_eq!(content.read(2, 9), [phone_byte("x", 1, 2)]);
            assert_eq!((content.read(3, 9), content.read(9, 9)), (vec![], vec![]));
        }

        #[test]
        fn no_two_files_phones_or_blocks_have_the_same_bytes() {
            const BLOCK: u64 = 512 * 1024;
            let sixteen = |phone: &str, handle, start: u64| -> Vec<u8> {
                (start..start + 16).map(|offset| phone_byte(phone, handle, offset)).collect()
            };
            let mut seen = BTreeSet::new();
            for phone in ["x", "y"] {
                for handle in 1..50 {
                    for block in 0..50 {
                        assert!(seen.insert(sixteen(phone, handle, block * BLOCK)), "{phone} {handle} {block}");
                    }
                }
            }
            let first: BTreeSet<u8> = (1..=256).map(|handle| phone_byte("x", handle, 0)).collect();
            assert_eq!(first.len(), 256, "files of one byte");
        }

        #[test]
        fn an_edit_of_a_big_file_costs_its_own_bytes_alone() {
            let mut content = Content::made(seed(), 1 << 50);
            content.write(7, b"abc");
            content.write(1 << 49, b"d");

            assert_eq!((content.pieces.len(), content.length()), (5, 1 << 50));
            assert_eq!(content.read(6, 5), [phone_byte("x", 1, 6), b'a', b'b', b'c', phone_byte("x", 1, 10)]);
        }
    }

    mod positive {
        use super::{Content, seed};
        use crate::phone_byte;

        #[test]
        fn zeros_that_are_written_cost_nothing() {
            let mut content = Content::default();
            for block in 0..4 {
                content.write(block * 5000, &[0; 5000]);
            }
            content.write(20_000, b"a");

            assert_eq!((content.pieces.len(), content.length()), (2, 20_001));
            assert_eq!(content.read(19_999, 9), [0, b'a']);
        }

        /// The same acts on plain bytes give the same.
        #[test]
        fn pieces_read_as_plain_bytes_do() {
            let mut content = Content::made(seed(), 600);
            let mut plain: Vec<u8> = (0..600).map(|offset| phone_byte("x", 1, offset)).collect();
            let writes = [(0, 3), (250, 260), (1, 1), (598, 9), (607, 1), (4, 0), (608, 5), (200, 413)];
            for (value, (offset, length)) in (1..).zip(writes) {
                content.write(offset, &vec![value; length]);
                let start = usize::try_from(offset).unwrap();
                plain.splice(start..(start + length).min(plain.len()), vec![value; length]);
                assert_eq!((content.read(0, u64::MAX), content.length()), (plain.clone(), plain.len() as u64));
            }
            for length in [700, 255, 100, 0, 5] {
                content.resize(length);
                plain.resize(usize::try_from(length).unwrap(), 0);
                assert_eq!((content.read(0, u64::MAX), content.length()), (plain.clone(), length));
            }
        }
    }
}
