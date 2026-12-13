//! The datasets every session starts with: what the client uses of each; the rest is read past.
//!
//! A dataset longer than its fields is accepted, as a later version may add some; a shorter one is `Malformed`.

use crate::codec::{Decoder, Encoder};
use crate::codes::{FORMAT_FOLDER, FORMAT_UNDEFINED, MORE};
use crate::error::MtpError;

/// The association of a plain folder.
const PLAIN_FOLDER: u16 = 1;

/// A handle of an object; `0` and `0xFFFF_FFFF`, which mean "everything" or "the root", can never be one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Handle(u32);

impl Handle {
    pub(crate) fn new(raw: u32) -> Option<Self> {
        (raw != 0 && raw != u32::MAX).then_some(Self(raw))
    }

    pub(crate) fn get(self) -> u32 {
        self.0
    }
}

/// The list of `GetObjectHandles`, every number of it, also one that can be no handle. A list whose count and bytes
/// disagree is `Malformed`: read as empty, it would let a folder that holds something be deleted.
pub(crate) fn object_handles(bytes: &[u8]) -> Result<Vec<u32>, MtpError> {
    let mut decoder = Decoder::new(bytes);
    let handles = decoder.u32s()?;
    if decoder.rest().is_empty() { Ok(handles) } else { Err(MtpError::Malformed) }
}

/// What a phone is and can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DeviceInfo {
    pub(crate) operations: Vec<u16>,
    /// The events it says it sends.
    pub(crate) events: Vec<u16>,
    pub(crate) maker: String,
    pub(crate) model: String,
}

impl DeviceInfo {
    /// The serial number is read past and never kept.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, MtpError> {
        let mut decoder = Decoder::new(bytes);
        let _standard = decoder.u16()?;
        let _extension = decoder.u32()?;
        let _extension_version = decoder.u16()?;
        let _extensions = decoder.string()?;
        let _mode = decoder.u16()?;
        let operations = decoder.u16s()?;
        let events = decoder.u16s()?;
        let _device_properties = decoder.u16s()?;
        let _capture_formats = decoder.u16s()?;
        let _formats = decoder.u16s()?;
        let maker = decoder.string()?;
        let model = decoder.string()?;
        let _version = decoder.string()?;
        let _serial_number = decoder.string()?;
        Ok(Self { operations, events, maker, model })
    }
}

/// What a storage lets a client do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(clippy::enum_variant_names, reason = "the protocol's own words: every storage can be read")]
pub(crate) enum Access {
    ReadWrite,
    ReadOnly,
    ReadOnlyWithDelete,
}

impl Access {
    /// What is not known is not written to.
    fn read(raw: u16) -> Self {
        match raw {
            0 => Self::ReadWrite,
            2 => Self::ReadOnlyWithDelete,
            _ => Self::ReadOnly,
        }
    }
}

/// One storage of a phone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StorageInfo {
    pub(crate) access: Access,
    pub(crate) total: u64,
    pub(crate) free: u64,
    pub(crate) name: String,
}

impl StorageInfo {
    /// The volume's identifier is read past and never kept.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, MtpError> {
        let mut decoder = Decoder::new(bytes);
        let _storage_type = decoder.u16()?;
        let _file_system = decoder.u16()?;
        let access = Access::read(decoder.u16()?);
        let total = decoder.u64()?;
        let free = decoder.u64()?;
        let _free_objects = decoder.u32()?;
        let name = decoder.string()?;
        let _volume_identifier = decoder.string()?;
        Ok(Self { access, total, free, name })
    }
}

/// One file or folder of a storage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ObjectInfo {
    pub(crate) storage: u32,
    pub(crate) format: u16,
    /// `MORE` when the size does not fit.
    pub(crate) size: u32,
    /// `0` in the storage's root.
    pub(crate) parent: u32,
    pub(crate) name: String,
    /// As sent: `YYYYMMDDThhmmss`, a fraction and a zone perhaps.
    pub(crate) modified: String,
}

impl ObjectInfo {
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, MtpError> {
        let mut decoder = Decoder::new(bytes);
        let storage = decoder.u32()?;
        let format = decoder.u16()?;
        let _protection = decoder.u16()?;
        let size = decoder.u32()?;
        let _thumbnail_format = decoder.u16()?;
        let _thumbnail_size = decoder.u32()?;
        let _thumbnail_width = decoder.u32()?;
        let _thumbnail_height = decoder.u32()?;
        let _image_width = decoder.u32()?;
        let _image_height = decoder.u32()?;
        let _image_depth = decoder.u32()?;
        let parent = decoder.u32()?;
        let _association = decoder.u16()?;
        let _association_description = decoder.u32()?;
        let _sequence_number = decoder.u32()?;
        let name = decoder.string()?;
        let _made = decoder.string()?;
        let modified = decoder.string()?;
        let _keywords = decoder.string()?;
        Ok(Self { storage, format, size, parent, name, modified })
    }
}

/// What we say of a new object. `size: None` is a folder. The date is the protocol's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NewObject<'a> {
    pub(crate) name: &'a str,
    pub(crate) size: Option<u64>,
    pub(crate) modified: Option<&'a str>,
}

impl NewObject<'_> {
    /// The `ObjectInfo` of `SendObjectInfo`, the size `MORE` when it does not fit a `u32`.
    pub(crate) fn encode(&self) -> Result<Vec<u8>, MtpError> {
        let mut encoder = Encoder::new();
        // The command names the storage and the parent.
        encoder.u32(0);
        encoder.u16(if self.size.is_some() { FORMAT_UNDEFINED } else { FORMAT_FOLDER });
        encoder.u16(0);
        encoder.u32(u32::try_from(self.size.unwrap_or(0)).unwrap_or(MORE));
        encoder.u16(0);
        for _ in 0..7 {
            encoder.u32(0); // the thumbnail's size, the widths, the heights and the depth, the parent
        }
        encoder.u16(if self.size.is_some() { 0 } else { PLAIN_FOLDER });
        encoder.u32(0);
        encoder.u32(0);
        encoder.string(self.name)?;
        encoder.string("")?; // the date it was made
        encoder.string(self.modified.unwrap_or(""))?;
        encoder.string("")?; // the keywords
        Ok(encoder.finish())
    }
}

#[cfg(test)]
mod tests {
    use commander_testing::hex_fixture;

    use super::{DeviceInfo, ObjectInfo, StorageInfo};
    use crate::error::MtpError;

    type Read = fn(&[u8]) -> Result<(), MtpError>;

    /// Every dataset's fixture with the function that reads it.
    const DATASETS: [(&str, Read); 9] = [
        ("data-device-info", |bytes| DeviceInfo::read(bytes).map(drop)),
        ("data-storage-info", |bytes| StorageInfo::read(bytes).map(drop)),
        ("recorded-device-info", |bytes| DeviceInfo::read(bytes).map(drop)),
        ("recorded-storage-info", |bytes| StorageInfo::read(bytes).map(drop)),
        ("data-object-info", |bytes| ObjectInfo::read(bytes).map(drop)),
        ("data-object-info-folder", |bytes| ObjectInfo::read(bytes).map(drop)),
        ("recorded-object-info", |bytes| ObjectInfo::read(bytes).map(drop)),
        ("recorded-object-info-folder", |bytes| ObjectInfo::read(bytes).map(drop)),
        ("data-object-info-over-4-gib", |bytes| ObjectInfo::read(bytes).map(drop)),
    ];

    fn object(name: &str) -> ObjectInfo {
        ObjectInfo::read(&hex_fixture(name).unwrap()).unwrap()
    }

    mod negative {
        use commander_testing::hex_fixture;

        use super::DATASETS;
        use crate::datasets::{Access, DeviceInfo, Handle, StorageInfo, object_handles};
        use crate::error::MtpError;

        #[test]
        fn a_list_of_handles_whose_count_and_bytes_disagree_is_malformed() {
            for bytes in [
                &[][..],
                &[0, 0],
                &[0, 0, 0, 0, 1],
                &[0, 0, 0, 0, 7, 0, 0, 0],
                &[1, 0, 0, 0],
                &[1, 0, 0, 0, 7, 0, 0],
                &[1, 0, 0, 0, 7, 0, 0, 0, 8, 0, 0, 0],
                &[2, 0, 0, 0, 7, 0, 0, 0],
                &[0xFF, 0xFF, 0xFF, 0xFF, 7, 0, 0, 0],
            ] {
                assert_eq!(object_handles(bytes), Err(MtpError::Malformed), "{bytes:?}");
            }
        }

        #[test]
        fn zero_and_all_ones_are_no_handles() {
            assert_eq!(Handle::new(0), None);
            assert_eq!(Handle::new(u32::MAX), None);
            assert_eq!(Handle::new(1).map(Handle::get), Some(1));
            assert_eq!(Handle::new(u32::MAX - 1).map(Handle::get), Some(u32::MAX - 1));
        }

        #[test]
        fn a_dataset_cut_anywhere_is_malformed() {
            for (name, read) in DATASETS {
                let whole = hex_fixture(name).unwrap();

                for length in 0..whole.len() {
                    assert_eq!(read(&whole[..length]), Err(MtpError::Malformed), "{name}, {length} bytes");
                }
            }
        }

        #[test]
        fn an_unknown_access_is_read_only() {
            let mut bytes = hex_fixture("data-storage-info").unwrap();
            // The third `u16`.
            bytes[4] = 7;

            assert_eq!(StorageInfo::read(&bytes).unwrap().access, Access::ReadOnly);
        }

        #[test]
        fn no_dataset_keeps_the_serial_number() {
            let device = DeviceInfo::read(&hex_fixture("data-device-info").unwrap()).unwrap();
            let storage = StorageInfo::read(&hex_fixture("data-storage-info").unwrap()).unwrap();

            assert!(!format!("{device:?}").contains("FAKE-"), "{device:?}");
            assert!(!format!("{storage:?}").contains("FAKE-"), "{storage:?}");
        }
    }

    mod positive {
        use commander_testing::hex_fixture;

        use super::{DATASETS, object};
        use crate::codes::{FORMAT_FOLDER, FORMAT_UNDEFINED, MORE, Op};
        use crate::datasets::{Access, DeviceInfo, NewObject, ObjectInfo, StorageInfo, object_handles};

        #[test]
        fn a_list_of_handles_gives_every_number() {
            assert_eq!(object_handles(&[0, 0, 0, 0]), Ok(Vec::new()));
            let bytes = [3, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
            assert_eq!(object_handles(&bytes), Ok(vec![7, 0, u32::MAX]));
        }

        #[test]
        fn the_lists_of_the_fixtures_are_read() {
            for (name, numbers) in [("data-storage-ids", vec![0x0001_0001]), ("data-object-handles", vec![1, 2])] {
                assert_eq!(object_handles(&hex_fixture(name).unwrap()), Ok(numbers), "{name}");
            }
        }

        #[test]
        fn the_device_info_lists_its_operations_and_events() {
            let device = DeviceInfo::read(&hex_fixture("data-device-info").unwrap()).unwrap();

            assert_eq!(device.operations, Op::ALL.map(Op::code));
            assert_eq!(device.events, [0x4002, 0x4003, 0x4004, 0x4005, 0x4007]);
            assert_eq!((device.maker.as_str(), device.model.as_str()), ("Fake", "My phone"));
        }

        #[test]
        fn the_storage_info_has_its_space_and_name() {
            let storage = StorageInfo::read(&hex_fixture("data-storage-info").unwrap()).unwrap();

            assert_eq!((storage.total, storage.free), (1_000_000, 999_997));
            assert_eq!(storage.name, "Internal");
            assert_eq!(storage.access, Access::ReadWrite);
        }

        #[test]
        fn a_storage_that_allows_only_deleting_is_told_apart() {
            let mut bytes = hex_fixture("data-storage-info").unwrap();
            bytes[4] = 2;

            assert_eq!(StorageInfo::read(&bytes).unwrap().access, Access::ReadOnlyWithDelete);
        }

        #[test]
        fn an_object_info_has_its_name_size_parent_and_date() {
            let file = object("data-object-info");
            assert_eq!((file.storage, file.format, file.parent), (0x0001_0001, FORMAT_UNDEFINED, 1));
            assert_eq!((file.name.as_str(), file.size, file.modified.as_str()), ("a.jpg", 3, "20260102T030405"));

            let folder = object("data-object-info-folder");
            assert_eq!((folder.name.as_str(), folder.format, folder.parent), ("DCIM", FORMAT_FOLDER, 0));

            assert_eq!(object("data-object-info-over-4-gib").size, MORE);
        }

        #[test]
        fn the_recorded_datasets_are_read() {
            let device = DeviceInfo::read(&hex_fixture("recorded-device-info").unwrap()).unwrap();
            assert_eq!(device.operations.len(), 35);
            assert!(Op::ALL.iter().all(|op| device.operations.contains(&op.code())), "{:?}", device.operations);

            let storage = StorageInfo::read(&hex_fixture("recorded-storage-info").unwrap()).unwrap();
            assert_eq!((storage.access, storage.total), (Access::ReadWrite, 64_000_000_000));

            // Cleaned before they were committed: no text of the phone's is left.
            let texts = [device.maker, device.model, storage.name].concat();
            assert_eq!(texts.trim_matches('x'), "");
        }

        #[test]
        fn the_recorded_objects_are_read() {
            let (file, folder) = (object("recorded-object-info"), object("recorded-object-info-folder"));
            assert_eq!((file.name.as_str(), file.size, file.format), ("one.bin", 16, FORMAT_UNDEFINED));
            assert_eq!((folder.name.as_str(), folder.size, folder.format), ("recorded", 0, FORMAT_FOLDER));
            assert_eq!([&file.modified, &folder.modified], ["20260102T030405"; 2]);

            let handles = object_handles(&hex_fixture("recorded-handles").unwrap()).unwrap();
            assert_eq!((handles, file.parent), (vec![0x18, 0x19, 0x1A], 0x17));
        }

        #[test]
        fn a_new_object_is_the_fixtures_bytes() {
            let date = Some("20260102T030405");
            for (fixture, object) in [
                ("data-object-info", NewObject { name: "a.jpg", size: Some(3), modified: date }),
                ("data-object-info-folder", NewObject { name: "DCIM", size: None, modified: date }),
            ] {
                let mut expected = hex_fixture(fixture).unwrap();
                // The command names the storage and the parent.
                expected[..4].fill(0);
                expected[38..42].fill(0);

                assert_eq!(object.encode().unwrap(), expected, "{fixture}");
            }
        }

        #[test]
        fn a_new_object_past_a_u32_has_the_size_more() {
            let most = u64::from(u32::MAX);
            for (size, said) in [(most - 1, u32::MAX - 1), (most, MORE), (5 << 30, MORE)] {
                let bytes = NewObject { name: "a", size: Some(size), modified: None }.encode().unwrap();
                let read = ObjectInfo::read(&bytes).unwrap();

                assert_eq!((read.size, read.modified.as_str()), (said, ""), "{size}");
            }
        }

        #[test]
        fn a_longer_dataset_is_accepted() {
            for (name, read) in DATASETS {
                let mut bytes = hex_fixture(name).unwrap();
                bytes.extend([1, 2, 3]);

                assert_eq!(read(&bytes), Ok(()), "{name}");
            }
        }
    }
}
