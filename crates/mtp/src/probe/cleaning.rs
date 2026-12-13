//! A phone's dataset made safe to print and to commit.

use crate::codec::{Decoder, Encoder};
use crate::error::MtpError;

/// The space said in place of the phone's own.
const TOTAL: u64 = 64_000_000_000;
const FREE: u64 = 32_000_000_000;

/// The smallest code of an operation, an event, a property or a format.
const LOWEST_CODE: u16 = 0x1000;

/// Copies a dataset value by value, but for what would tell whose phone it is.
struct Cleaner<'a> {
    from: Decoder<'a>,
    to: Encoder,
}

impl<'a> Cleaner<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { from: Decoder::new(bytes), to: Encoder::new() }
    }

    fn keep_u16(&mut self) -> Result<(), MtpError> {
        let value = self.from.u16()?;
        self.to.u16(value);
        Ok(())
    }

    fn keep_u32(&mut self) -> Result<(), MtpError> {
        let value = self.from.u32()?;
        self.to.u32(value);
        Ok(())
    }

    /// A list of codes. Every one of the protocol's is `LOWEST_CODE` or more: a smaller value may be a letter of a text, on
    /// a phone whose layout is another.
    fn keep_codes(&mut self) -> Result<(), MtpError> {
        let values = self.from.u16s()?;
        if values.iter().any(|value| *value < LOWEST_CODE) {
            return Err(MtpError::Malformed);
        }
        self.to.u32(u32::try_from(values.len()).map_err(|_| MtpError::Malformed)?);
        for value in values {
            self.to.u16(value);
        }
        Ok(())
    }

    /// A text of the same number of units, every one an `x`, its closing NUL kept.
    fn blank_text(&mut self) -> Result<(), MtpError> {
        let count = self.from.u8()?;
        self.to.u8(count);
        for left in (0..count).rev() {
            let unit = self.from.u16()?;
            if left == 0 && unit != 0 {
                return Err(MtpError::Malformed);
            }
            self.to.u16(if left == 0 { 0 } else { u16::from(b'x') });
        }
        Ok(())
    }

    /// What a later version may have added is not known, so nothing of it is kept but its length.
    fn finish(mut self) -> Vec<u8> {
        for _ in self.from.rest() {
            self.to.u8(0);
        }
        self.to.finish()
    }
}

/// A dataset safe to commit: every text (the extensions, the maker, the model, the version, the serial number) written
/// as `x`s of the same length. The operations and the layout stay.
pub(crate) fn cleaned_device_info(bytes: &[u8]) -> Result<Vec<u8>, MtpError> {
    let mut cleaner = Cleaner::new(bytes);
    cleaner.keep_u16()?; // the standard
    cleaner.keep_u32()?; // the extension
    cleaner.keep_u16()?; // the extension's version
    cleaner.blank_text()?; // the extensions
    cleaner.keep_u16()?; // the mode
    for _ in 0..5 {
        cleaner.keep_codes()?; // the operations, the events, the properties, the two lists of formats
    }
    for _ in 0..4 {
        cleaner.blank_text()?; // the maker, the model, the version, the serial number
    }
    Ok(cleaner.finish())
}

/// The same for a storage: its name and its identifier as `x`s, its sizes as fixed ones.
pub(crate) fn cleaned_storage_info(bytes: &[u8]) -> Result<Vec<u8>, MtpError> {
    let mut cleaner = Cleaner::new(bytes);
    for _ in 0..3 {
        cleaner.keep_u16()?; // the storage type, the file system, the access
    }
    for fixed in [TOTAL, FREE] {
        cleaner.from.u64()?;
        cleaner.to.u64(fixed);
    }
    cleaner.from.u32()?;
    cleaner.to.u32(u32::MAX); // the free objects: not said
    for _ in 0..2 {
        cleaner.blank_text()?; // the name, the identifier
    }
    Ok(cleaner.finish())
}

#[cfg(test)]
mod tests {
    mod negative {
        use commander_testing::hex_fixture;

        use crate::codec::Encoder;
        use crate::error::MtpError;
        use crate::probe::cleaning::{cleaned_device_info, cleaned_storage_info};
        use crate::probe::scripted_phone::{device_info, storage_info};

        /// "CANARY" as the protocol writes it.
        fn canary() -> Vec<u8> {
            "CANARY".encode_utf16().flat_map(u16::to_le_bytes).collect()
        }

        fn holds(bytes: &[u8], text: &[u8]) -> bool {
            bytes.windows(text.len()).any(|window| window == text)
        }

        #[test]
        fn a_cleaned_dataset_holds_no_text_of_the_phone() {
            // Each text of both has the canary, and so has what a later version may add after them.
            let mut after = Encoder::new();
            after.string("CANARY").unwrap();
            let after = after.finish();
            let device = [device_info(), after.clone()].concat();
            let storage = [storage_info(), after].concat();

            assert!(holds(&device, &canary()) && holds(&storage, &canary()));
            assert!(!holds(&cleaned_device_info(&device).unwrap(), &canary()));
            assert!(!holds(&cleaned_storage_info(&storage).unwrap(), &canary()));
        }

        #[test]
        fn a_text_where_the_codes_should_be_is_malformed() {
            // "AB" in UTF-16 in place of the first operation, then of the last format.
            let device = hex_fixture("data-device-info").unwrap();
            let operations = device.windows(4).position(|bytes| bytes == [0x15, 0, 0, 0]).unwrap() + 4;
            let formats = device.windows(4).position(|bytes| bytes == [0x00, 0x30, 0x01, 0x30]).unwrap();

            for at in [operations, formats] {
                let mut bytes = device.clone();
                bytes[at..at + 4].copy_from_slice(&[0x41, 0, 0x42, 0]);
                assert_eq!(cleaned_device_info(&bytes), Err(MtpError::Malformed), "at {at}");
            }
        }

        #[test]
        fn the_sizes_of_a_storage_are_not_kept() {
            let cleaned = cleaned_storage_info(&hex_fixture("data-storage-info").unwrap()).unwrap();

            assert!(!holds(&cleaned, &1_000_000_u64.to_le_bytes()));
            assert!(!holds(&cleaned, &999_997_u64.to_le_bytes()));
        }

        #[test]
        fn a_dataset_cut_anywhere_is_malformed() {
            let device = hex_fixture("data-device-info").unwrap();
            let storage = hex_fixture("data-storage-info").unwrap();

            for length in 0..device.len() {
                assert_eq!(cleaned_device_info(&device[..length]), Err(MtpError::Malformed), "{length} bytes");
            }
            for length in 0..storage.len() {
                assert_eq!(cleaned_storage_info(&storage[..length]), Err(MtpError::Malformed), "{length} bytes");
            }
        }
    }

    mod positive {
        use commander_testing::hex_fixture;

        use crate::datasets::{DeviceInfo, StorageInfo};
        use crate::probe::cleaning::{cleaned_device_info, cleaned_storage_info};

        #[test]
        fn a_cleaned_dataset_is_read_as_before() {
            let bytes = hex_fixture("data-device-info").unwrap();
            let cleaned = cleaned_device_info(&bytes).unwrap();
            let (before, after) = (DeviceInfo::read(&bytes).unwrap(), DeviceInfo::read(&cleaned).unwrap());
            assert_eq!(cleaned.len(), bytes.len());
            assert_eq!(after.operations, before.operations);
            assert_eq!((after.maker.as_str(), after.model.as_str()), ("xxxx", "xxxxxxxx"));

            let bytes = hex_fixture("data-storage-info").unwrap();
            let cleaned = cleaned_storage_info(&bytes).unwrap();
            let (before, after) = (StorageInfo::read(&bytes).unwrap(), StorageInfo::read(&cleaned).unwrap());
            assert_eq!(cleaned.len(), bytes.len());
            assert_eq!((after.access, after.name.as_str()), (before.access, "xxxxxxxx"));
            assert_eq!((after.total, after.free), (64_000_000_000, 32_000_000_000));
        }
    }
}
