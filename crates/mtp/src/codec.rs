//! The protocol's values as bytes, little endian.

use crate::error::MtpError;

/// Reads little endian values; every read checks what is left, and nothing is allocated by a count alone.
#[derive(Debug)]
pub(crate) struct Decoder<'a> {
    left: &'a [u8],
}

impl<'a> Decoder<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { left: bytes }
    }

    pub(crate) fn u8(&mut self) -> Result<u8, MtpError> {
        self.array().map(u8::from_le_bytes)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, MtpError> {
        self.array().map(u16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self) -> Result<u32, MtpError> {
        self.array().map(u32::from_le_bytes)
    }

    pub(crate) fn u64(&mut self) -> Result<u64, MtpError> {
        self.array().map(u64::from_le_bytes)
    }

    /// A count byte (the closing NUL included), then UTF-16; not valid UTF-16 gives `U+FFFD`; a count of 0 is "".
    pub(crate) fn string(&mut self) -> Result<String, MtpError> {
        let count = usize::from(self.u8()?);
        let units = self.values(count, u16::from_le_bytes)?;
        match units.split_last() {
            None => Ok(String::new()),
            Some((0, text)) => Ok(String::from_utf16_lossy(text)),
            Some(_) => Err(MtpError::Malformed),
        }
    }

    /// A `u32` count, then the values; a count larger than the bytes left is `Malformed` before anything is allocated.
    pub(crate) fn u16s(&mut self) -> Result<Vec<u16>, MtpError> {
        let count = self.count_of(size_of::<u16>())?;
        self.values(count, u16::from_le_bytes)
    }

    /// As `u16s`, for `u32` values.
    pub(crate) fn u32s(&mut self) -> Result<Vec<u32>, MtpError> {
        let count = self.count_of(size_of::<u32>())?;
        self.values(count, u32::from_le_bytes)
    }

    /// The bytes not read yet.
    pub(crate) fn rest(&self) -> &'a [u8] {
        self.left
    }

    /// The next `count` bytes.
    pub(crate) fn bytes(&mut self, count: usize) -> Result<&'a [u8], MtpError> {
        let (bytes, left) = self.left.split_at_checked(count).ok_or(MtpError::Malformed)?;
        self.left = left;
        Ok(bytes)
    }

    /// The `u32` count of a list whose elements take `smallest` bytes or more; one that the bytes left cannot hold is
    /// `Malformed`. The one place a count is read, so nothing is reserved by a count that was not compared.
    pub(crate) fn count_of(&mut self, smallest: usize) -> Result<usize, MtpError> {
        let count = usize::try_from(self.u32()?).map_err(|_| MtpError::Malformed)?;
        let fits = count.checked_mul(smallest).is_some_and(|length| length <= self.left.len());
        if fits { Ok(count) } else { Err(MtpError::Malformed) }
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], MtpError> {
        let (value, left) = self.left.split_first_chunk().ok_or(MtpError::Malformed)?;
        self.left = left;
        Ok(*value)
    }

    /// `count` values of `N` bytes; the bytes are there before the list is made.
    fn values<T, const N: usize>(&mut self, count: usize, value: fn([u8; N]) -> T) -> Result<Vec<T>, MtpError> {
        let length = count.checked_mul(N).ok_or(MtpError::Malformed)?;
        Ok(self.bytes(length)?.as_chunks().0.iter().copied().map(value).collect())
    }
}

/// Writes the same values; `finish` gives the bytes.
#[derive(Debug)]
pub(crate) struct Encoder(Vec<u8>);

impl Encoder {
    pub(crate) fn new() -> Self {
        Self(Vec::new())
    }

    pub(crate) fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    pub(crate) fn u16(&mut self, value: u16) {
        self.0.extend(value.to_le_bytes());
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.0.extend(value.to_le_bytes());
    }

    #[cfg(test)]
    pub(crate) fn u64(&mut self, value: u64) {
        self.0.extend(value.to_le_bytes());
    }

    /// `Malformed` for more than 254 UTF-16 units: the count byte, the NUL included, holds no more.
    pub(crate) fn string(&mut self, text: &str) -> Result<(), MtpError> {
        if text.is_empty() {
            self.u8(0);
            return Ok(());
        }
        let count = u8::try_from(text.encode_utf16().count() + 1).map_err(|_| MtpError::Malformed)?;
        self.u8(count);
        for unit in text.encode_utf16() {
            self.u16(unit);
        }
        self.u16(0);
        Ok(())
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{Decoder, Encoder};

    /// What an encoder wrote.
    fn written(write: impl FnOnce(&mut Encoder)) -> Vec<u8> {
        let mut encoder = Encoder::new();
        write(&mut encoder);
        encoder.finish()
    }

    mod negative {
        use commander_testing::hex_fixture;

        use super::{Decoder, Encoder, written};
        use crate::error::MtpError;

        #[test]
        fn a_value_past_the_end_is_malformed() {
            assert_eq!(Decoder::new(&[]).u8(), Err(MtpError::Malformed));
            assert_eq!(Decoder::new(&[1]).u16(), Err(MtpError::Malformed));
            assert_eq!(Decoder::new(&[1; 3]).u32(), Err(MtpError::Malformed));
            assert_eq!(Decoder::new(&[1; 7]).u64(), Err(MtpError::Malformed));
            assert_eq!(Decoder::new(&[]).string(), Err(MtpError::Malformed));
            assert_eq!(Decoder::new(&[1; 3]).u16s(), Err(MtpError::Malformed));
        }

        #[test]
        fn a_count_larger_than_the_bytes_left_is_malformed() {
            let bytes = hex_fixture("bad-count").unwrap();

            assert_eq!(Decoder::new(&bytes).u16s(), Err(MtpError::Malformed));
            assert_eq!(Decoder::new(&bytes).u32s(), Err(MtpError::Malformed));
            // One value more than there is.
            assert_eq!(Decoder::new(&[2, 0, 0, 0, 1, 0]).u16s(), Err(MtpError::Malformed));
        }

        #[test]
        fn a_count_is_refused_before_any_element_is_read() {
            for (count, smallest, left) in
                [(1, 9, 8), (3, 9, 26), (1, 1, 0), (u32::MAX, 1, 64), (u32::MAX, usize::MAX, 64)]
            {
                let mut bytes = u32::to_le_bytes(count).to_vec();
                bytes.resize(4 + left, 0);

                assert_eq!(Decoder::new(&bytes).count_of(smallest), Err(MtpError::Malformed), "{count} of {smallest}");
            }
        }

        #[test]
        fn a_string_without_its_end_is_malformed() {
            let no_end = hex_fixture("bad-string").unwrap();

            assert_eq!(Decoder::new(&no_end).string(), Err(MtpError::Malformed));
            assert_eq!(Decoder::new(&[3, b'a', 0, 0, 0]).string(), Err(MtpError::Malformed));
            assert_eq!(Decoder::new(&[2, b'a', 0, 0]).string(), Err(MtpError::Malformed));
        }

        #[test]
        fn a_string_of_255_units_is_not_written() {
            let mut encoder = Encoder::new();

            assert_eq!(encoder.string(&"a".repeat(255)), Err(MtpError::Malformed));
            // A character outside the basic plane is two units.
            assert_eq!(encoder.string(&"\u{1F600}".repeat(128)), Err(MtpError::Malformed));
            assert_eq!(encoder.finish(), Vec::<u8>::new());
        }

        #[test]
        fn a_string_that_is_not_utf_16_has_replacement_characters() {
            let bytes = written(|encoder| {
                encoder.u8(3);
                encoder.u16(0xD800);
                encoder.u16(u16::from(b'a'));
                encoder.u16(0);
            });

            assert_eq!(Decoder::new(&bytes).string(), Ok("\u{FFFD}a".to_owned()));
        }
    }

    mod positive {
        use proptest::prelude::*;

        use super::{Decoder, Encoder, written};

        #[test]
        fn values_are_read_little_endian() {
            let bytes = [0x01, 0x03, 0x02, 0x07, 0x06, 0x05, 0x04, 8, 7, 6, 5, 4, 3, 2, 1, 0xAA];
            let mut decoder = Decoder::new(&bytes);

            assert_eq!(decoder.u8(), Ok(0x01));
            assert_eq!(decoder.u16(), Ok(0x0203));
            assert_eq!(decoder.u32(), Ok(0x0405_0607));
            assert_eq!(decoder.u64(), Ok(0x0102_0304_0506_0708));
            assert_eq!(decoder.rest(), [0xAA]);
        }

        #[test]
        fn an_empty_string_is_one_zero_byte() {
            assert_eq!(written(|encoder| encoder.string("").unwrap()), [0]);

            let mut decoder = Decoder::new(&[0, 9]);
            assert_eq!(decoder.string(), Ok(String::new()));
            assert_eq!(decoder.rest(), [9]);
        }

        #[test]
        fn a_string_of_254_units_is_written() {
            let text = "a".repeat(254);
            let bytes = written(|encoder| encoder.string(&text).unwrap());

            assert_eq!(bytes[0], 255);
            assert_eq!(Decoder::new(&bytes).string(), Ok(text));
        }

        #[test]
        fn arrays_are_read_with_their_count() {
            let bytes = [2, 0, 0, 0, 1, 0, 2, 1, 1, 0, 0, 0, 4, 3, 2, 1, 0, 0, 0, 0];
            let mut decoder = Decoder::new(&bytes);

            assert_eq!(decoder.u16s(), Ok(vec![0x0001, 0x0102]));
            assert_eq!(decoder.u32s(), Ok(vec![0x0102_0304]));
            assert_eq!(decoder.u32s(), Ok(Vec::new()));
            assert_eq!(decoder.rest(), <[u8; 0]>::default());
        }

        #[test]
        fn a_count_the_bytes_can_hold_is_read() {
            for (count, left) in [(0, 0), (3, 27), (3, 40)] {
                let mut bytes = u32::to_le_bytes(count).to_vec();
                bytes.resize(4 + left, 0);

                assert_eq!(Decoder::new(&bytes).count_of(9), Ok(usize::try_from(count).unwrap()));
            }
        }

        proptest! {
            #[test]
            fn what_is_written_is_read_back(
                one in any::<u8>(),
                two in any::<u16>(),
                four in any::<u32>(),
                eight in any::<u64>(),
                characters in proptest::collection::vec(any::<char>(), 0..=127),
            ) {
                let text: String = characters.into_iter().collect();
                let mut encoder = Encoder::new();
                encoder.u8(one);
                encoder.string(&text)?;
                encoder.u16(two);
                encoder.u32(four);
                encoder.u64(eight);
                let bytes = encoder.finish();
                let mut decoder = Decoder::new(&bytes);

                prop_assert_eq!(decoder.u8(), Ok(one));
                prop_assert_eq!(decoder.string(), Ok(text));
                prop_assert_eq!(decoder.u16(), Ok(two));
                prop_assert_eq!(decoder.u32(), Ok(four));
                prop_assert_eq!(decoder.u64(), Ok(eight));
                prop_assert!(decoder.rest().is_empty());
            }

            #[test]
            fn any_bytes_are_read_or_refused(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
                let _ = Decoder::new(&bytes).string();
                let _ = Decoder::new(&bytes).u16s();
                let _ = Decoder::new(&bytes).u32s();
            }
        }
    }
}
