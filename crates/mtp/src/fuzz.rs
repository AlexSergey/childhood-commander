//! Every decoder against bytes no phone should send.

use std::path::Path;
use std::sync::LazyLock;

use commander_testing::hex_fixture;
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::{Index, select};

use crate::codec::Decoder;
use crate::codes::FORMAT_FOLDER;
use crate::container::Container;
use crate::datasets::{DeviceInfo, ObjectInfo, StorageInfo, object_handles};
use crate::error::MtpError;
use crate::properties::{Property, Value, decode_property, decode_property_list, encode_name};

/// The most a decoder may keep for a byte it was given: an entry of a property list takes 32 bytes here and at least 9
/// on the wire, a text up to three bytes a unit and the room its buffer grew by.
const KEPT_PER_BYTE: usize = 4;

/// Reads the bytes whole; says how many bytes of memory the answer keeps besides itself, `None` when it was refused.
type Decode = fn(&[u8]) -> Option<usize>;

const DECODERS: [(&str, Decode); 14] = [
    ("container", |bytes| kept(&Container::read(bytes), |_| 0)),
    ("device info", |bytes| {
        kept(&DeviceInfo::read(bytes), |info| list(&info.operations) + text(&info.maker) + text(&info.model))
    }),
    ("storage info", |bytes| kept(&StorageInfo::read(bytes), |info| text(&info.name))),
    ("object info", |bytes| kept(&ObjectInfo::read(bytes), |info| text(&info.name) + text(&info.modified))),
    ("handles", |bytes| kept(&object_handles(bytes), list)),
    ("property list", |bytes| {
        kept(&decode_property_list(bytes), |entries| {
            list(entries) + entries.iter().map(|entry| value(&entry.value)).sum::<usize>()
        })
    }),
    ("format", |bytes| kept(&decode_property(Property::Format, bytes), value)),
    ("size", |bytes| kept(&decode_property(Property::Size, bytes), value)),
    ("name", |bytes| kept(&decode_property(Property::Name, bytes), value)),
    ("date", |bytes| kept(&decode_property(Property::Modified, bytes), value)),
    ("string", |bytes| kept(&Decoder::new(bytes).string(), text)),
    ("numbers of 2 bytes", |bytes| kept(&Decoder::new(bytes).u16s(), list)),
    ("numbers of 4 bytes", |bytes| kept(&Decoder::new(bytes).u32s(), list)),
    ("value of any type", |bytes| {
        let types = (0x0000..=0x000B).chain(0x4000..=0x400B).chain([0xFFFF]);
        types.map(|data_type| kept(&Decoder::new(bytes).value(data_type), value)).max().flatten()
    }),
];

fn kept<T>(read: &Result<T, MtpError>, memory: fn(&T) -> usize) -> Option<usize> {
    read.as_ref().ok().map(memory)
}

fn text(text: &String) -> usize {
    text.capacity()
}

fn list<T>(list: &Vec<T>) -> usize {
    list.capacity() * size_of::<T>()
}

fn value(value: &Value) -> usize {
    match value {
        Value::Text(value) => text(value),
        Value::Number(_) | Value::Other => 0,
    }
}

/// Every file of `fixtures/mtp/`, in the order of their names, then a name and a format as `GetObjectPropValue` answers
/// them, which no fixture holds.
static INPUTS: LazyLock<Vec<Vec<u8>>> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mtp");
    let mut names: Vec<_> = folder.read_dir().unwrap().map(|entry| entry.unwrap().path()).collect();
    names.sort();
    let fixtures = names.iter().map(|path| hex_fixture(path.file_stem().unwrap().to_str().unwrap()).unwrap());
    fixtures.chain([encode_name("a.jpg").unwrap(), FORMAT_FOLDER.to_le_bytes().to_vec()]).collect()
});

/// One thing done to the bytes of a fixture.
#[derive(Clone, Debug)]
enum Change {
    Flip { at: Index, bit: u8 },
    Cut { at: Index },
    Repeat { from: Index, length: Index },
    Raise { at: Index },
}

impl Change {
    fn apply(&self, bytes: &mut Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        let length = bytes.len();
        match self {
            Self::Flip { at, bit } => bytes[at.index(length)] ^= 1 << bit,
            Self::Cut { at } => bytes.truncate(at.index(length)),
            Self::Repeat { from, length: part } => {
                let from = from.index(length);
                let part = bytes[from..=from + part.index(length - from)].to_vec();
                bytes.splice(from..from, part);
            }
            Self::Raise { at } => bytes[at.index(length)] = 0xFF,
        }
    }
}

/// Bytes without any sense.
pub(crate) fn any_bytes() -> impl Strategy<Value = Vec<u8>> {
    vec(any::<u8>(), 0..128)
}

/// A fixture, or a bare value, with one to four bits flipped, ends cut, parts repeated or bytes raised to the most.
pub(crate) fn changed_fixture() -> impl Strategy<Value = Vec<u8>> {
    let change = prop_oneof![
        (any::<Index>(), 0..8_u8).prop_map(|(at, bit)| Change::Flip { at, bit }),
        any::<Index>().prop_map(|at| Change::Cut { at }),
        (any::<Index>(), any::<Index>()).prop_map(|(from, length)| Change::Repeat { from, length }),
        any::<Index>().prop_map(|at| Change::Raise { at }),
    ];
    (select(INPUTS.as_slice()), vec(change, 1..=4)).prop_map(|(mut bytes, changes)| {
        for change in changes {
            change.apply(&mut bytes);
        }
        bytes
    })
}

mod negative {
    use proptest::prelude::*;

    use super::{DECODERS, KEPT_PER_BYTE, any_bytes, changed_fixture};

    proptest! {
        #[test]
        fn any_bytes_end_without_a_panic(bytes in any_bytes()) {
            for (_, decode) in DECODERS {
                decode(&bytes);
            }
        }

        #[test]
        fn a_fixture_with_flipped_cut_repeated_or_raised_bytes_ends_without_a_panic(bytes in changed_fixture()) {
            for (_, decode) in DECODERS {
                decode(&bytes);
            }
        }

        #[test]
        fn no_decoder_keeps_more_than_the_bytes_given(bytes in prop_oneof![any_bytes(), changed_fixture()]) {
            for (name, decode) in DECODERS {
                let kept = decode(&bytes).unwrap_or(0);
                prop_assert!(kept <= bytes.len() * KEPT_PER_BYTE, "{name}: {kept} for {} bytes", bytes.len());
            }
        }
    }
}

mod positive {
    use proptest::collection::vec;
    use proptest::prelude::*;

    use super::{DECODERS, INPUTS, KEPT_PER_BYTE, any_bytes, changed_fixture};
    use crate::codec::Encoder;
    use crate::codes::{FORMAT_FOLDER, FORMAT_UNDEFINED, MORE};
    use crate::datasets::{Handle, NewObject, ObjectInfo, object_handles};
    use crate::properties::{Property, PropertyEntry, Value, decode_property, decode_property_list, encode_name};

    fn any_text() -> impl Strategy<Value = String> {
        vec(any::<char>(), 0..=127).prop_map(|characters| characters.into_iter().collect())
    }

    fn any_entry() -> impl Strategy<Value = PropertyEntry> {
        let value = prop_oneof![
            any::<u16>().prop_map(|format| (Property::Format, Value::Number(format.into()))),
            any::<u64>().prop_map(|size| (Property::Size, Value::Number(size))),
            any_text().prop_map(|name| (Property::Name, Value::Text(name))),
            any_text().prop_map(|date| (Property::Modified, Value::Text(date))),
        ];
        (1..u32::MAX, value).prop_map(|(handle, (property, value))| PropertyEntry {
            handle: Handle::new(handle).unwrap(),
            property,
            value,
        })
    }

    fn encoded(entries: &[PropertyEntry]) -> Vec<u8> {
        let mut encoder = Encoder::new();
        encoder.u32(u32::try_from(entries.len()).unwrap());
        for PropertyEntry { handle, property, value } in entries {
            encoder.u32(handle.get());
            encoder.u16(property.code());
            match value {
                Value::Number(number) if *property == Property::Format => {
                    encoder.u16(0x0004);
                    encoder.u16(u16::try_from(*number).unwrap());
                }
                Value::Number(number) => {
                    encoder.u16(0x0008);
                    encoder.u64(*number);
                }
                Value::Text(text) => {
                    encoder.u16(0xFFFF);
                    encoder.string(text).unwrap();
                }
                Value::Other => unreachable!("never made by the strategy"),
            }
        }
        encoder.finish()
    }

    /// Else a decoder that refuses everything would pass every test above.
    #[test]
    fn every_decoder_reads_an_input_the_changes_start_from() {
        for (name, decode) in DECODERS {
            assert!(INPUTS.iter().any(|bytes| decode(bytes).is_some()), "{name} refuses every input");
        }
        for (name, decode) in DECODERS.iter().filter(|(name, _)| !matches!(*name, "container" | "format" | "size")) {
            assert!(INPUTS.iter().any(|bytes| decode(bytes) > Some(0)), "{name} reads only empty inputs");
        }
    }

    proptest! {
        #[test]
        fn what_is_encoded_is_decoded_the_same(
            name in any_text(),
            date in proptest::option::of(any_text()),
            size in proptest::option::of(any::<u64>()),
            handles in vec(any::<u32>(), 0..40),
            entries in vec(any_entry(), 0..8),
        ) {
            let object = NewObject { name: &name, size, modified: date.as_deref() };
            let read = ObjectInfo::read(&object.encode()?)?;
            prop_assert_eq!((&read.name, read.modified), (&name, date.unwrap_or_default()));
            prop_assert_eq!(read.format, if size.is_some() { FORMAT_UNDEFINED } else { FORMAT_FOLDER });
            prop_assert_eq!(read.size, u32::try_from(size.unwrap_or(0)).unwrap_or(MORE));

            let mut encoder = Encoder::new();
            encoder.u32(u32::try_from(handles.len()).unwrap());
            for handle in &handles {
                encoder.u32(*handle);
            }
            prop_assert_eq!(object_handles(&encoder.finish()), Ok(handles));

            prop_assert_eq!(decode_property(Property::Name, &encode_name(&name)?), Ok(Value::Text(name)));
            prop_assert_eq!(decode_property_list(&encoded(&entries)), Ok(entries));
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(10_000_000))]

        #[test]
        #[ignore = "by hand, before plan 023 is done"]
        fn ten_million_cases_end_without_a_panic(bytes in prop_oneof![any_bytes(), changed_fixture()]) {
            for (name, decode) in DECODERS {
                prop_assert!(decode(&bytes).unwrap_or(0) <= bytes.len() * KEPT_PER_BYTE, "{name}");
            }
        }
    }
}
