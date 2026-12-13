//! The properties of an object the client asks for or sets, and their values.

use crate::codec::{Decoder, Encoder};
use crate::datasets::Handle;
use crate::error::MtpError;

/// The data types the client reads: unsigned numbers and a string.
const U8: u16 = 0x0002;
const U16: u16 = 0x0004;
const U32: u16 = 0x0006;
const U64: u16 = 0x0008;
const TEXT: u16 = 0xFFFF;
/// Added to a number's type, an array of them.
const ARRAY: u16 = 0x4000;

/// An element of a property list without its value: the handle, the property and the data type.
const ELEMENT: usize = 8;
/// The shortest value: a byte, or an empty string.
const SHORTEST_VALUE: usize = 1;

/// A property of an object; `code()` is the protocol's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub(crate) enum Property {
    Format = 0xDC02,
    Size = 0xDC04,
    Name = 0xDC07,
    Modified = 0xDC09,
}

impl Property {
    const ALL: [Self; 4] = [Self::Format, Self::Size, Self::Name, Self::Modified];

    pub(crate) fn code(self) -> u16 {
        self as u16
    }

    pub(crate) fn of(code: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|property| property.code() == code)
    }

    fn data_type(self) -> u16 {
        match self {
            Self::Format => U16,
            Self::Size => U64,
            Self::Name | Self::Modified => TEXT,
        }
    }
}

/// A property's value by its data type. Arrays, 128-bit numbers and signed ones are read past and kept as `Other`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    Number(u64),
    Text(String),
    Other,
}

/// One value of a property list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PropertyEntry {
    pub(crate) handle: Handle,
    pub(crate) property: Property,
    pub(crate) value: Value,
}

impl Decoder<'_> {
    /// The value of type `data_type`; `Malformed` for a type the specification does not know (its length is unknown).
    pub(crate) fn value(&mut self, data_type: u16) -> Result<Value, MtpError> {
        match data_type {
            U8 => self.u8().map(|number| Value::Number(number.into())),
            U16 => self.u16().map(|number| Value::Number(number.into())),
            U32 => self.u32().map(|number| Value::Number(number.into())),
            U64 => self.u64().map(Value::Number),
            TEXT => self.string().map(Value::Text),
            _ => {
                let length = if let Some(size) = number_size(data_type) {
                    size
                } else {
                    let size = data_type.checked_sub(ARRAY).and_then(number_size).ok_or(MtpError::Malformed)?;
                    self.count_of(size)? * size
                };
                self.bytes(length)?;
                Ok(Value::Other)
            }
        }
    }
}

/// The bytes of a number of `data_type`, signed or not; `None` for a type that is no number.
fn number_size(data_type: u16) -> Option<usize> {
    match data_type {
        0x0001 | 0x0002 => Some(1),
        0x0003 | 0x0004 => Some(2),
        0x0005 | 0x0006 => Some(4),
        0x0007 | 0x0008 => Some(8),
        0x0009 | 0x000A => Some(16),
        _ => None,
    }
}

/// One value of a property list as it came: any handle, any property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Element {
    pub(crate) handle: u32,
    pub(crate) property: u16,
    pub(crate) value: Value,
}

/// Every element of a property list, the one reader of its bytes. A list whose count and bytes disagree is `Malformed`,
/// as a list of handles is.
pub(crate) fn elements(bytes: &[u8]) -> Result<Vec<Element>, MtpError> {
    let mut decoder = Decoder::new(bytes);
    let count = decoder.count_of(ELEMENT + SHORTEST_VALUE)?;
    let mut elements = Vec::with_capacity(count);
    for _ in 0..count {
        let (handle, property, data_type) = (decoder.u32()?, decoder.u16()?, decoder.u16()?);
        elements.push(Element { handle, property, value: decoder.value(data_type)? });
    }
    if decoder.rest().is_empty() { Ok(elements) } else { Err(MtpError::Malformed) }
}

/// `GetObjectPropList`'s answer. An element of a property we did not ask, or whose handle can be none, is left out.
pub(crate) fn decode_property_list(bytes: &[u8]) -> Result<Vec<PropertyEntry>, MtpError> {
    let known = |Element { handle, property, value }| {
        Some(PropertyEntry { handle: Handle::new(handle)?, property: Property::of(property)?, value })
    };
    Ok(elements(bytes)?.into_iter().filter_map(known).collect())
}

/// `GetObjectPropValue`'s answer, which carries no type: the property decides it. Bytes after the value are
/// `Malformed`: the phone meant another type.
pub(crate) fn decode_property(property: Property, bytes: &[u8]) -> Result<Value, MtpError> {
    let mut decoder = Decoder::new(bytes);
    let value = decoder.value(property.data_type())?;
    if decoder.rest().is_empty() { Ok(value) } else { Err(MtpError::Malformed) }
}

/// The data of `SetObjectPropValue` on the name.
pub(crate) fn encode_name(name: &str) -> Result<Vec<u8>, MtpError> {
    let mut encoder = Encoder::new();
    encoder.string(name)?;
    Ok(encoder.finish())
}

#[cfg(test)]
mod tests {
    use super::{Property, PropertyEntry, Value};
    use crate::codec::Encoder;
    use crate::datasets::Handle;

    /// A property list of sizes, each with its handle and property.
    fn sizes(elements: &[(u32, u16)]) -> Vec<u8> {
        let mut encoder = Encoder::new();
        encoder.u32(u32::try_from(elements.len()).unwrap());
        for (handle, property) in elements {
            encoder.u32(*handle);
            encoder.u16(*property);
            encoder.u16(0x0008);
            encoder.u64(3);
        }
        encoder.finish()
    }

    fn entry(handle: u32, property: Property, value: Value) -> PropertyEntry {
        PropertyEntry { handle: Handle::new(handle).unwrap(), property, value }
    }

    mod negative {
        use commander_testing::hex_fixture;

        use super::{Property, Value, entry, sizes};
        use crate::codec::Decoder;
        use crate::error::MtpError;
        use crate::properties::{decode_property, decode_property_list, encode_name};

        #[test]
        fn a_count_larger_than_the_bytes_is_malformed() {
            let whole = hex_fixture("data-property-list").unwrap();
            for count in [0, 1, 3, 4, u32::MAX] {
                let mut bytes = whole.clone();
                bytes[..4].copy_from_slice(&count.to_le_bytes());

                assert_eq!(decode_property_list(&bytes), Err(MtpError::Malformed), "{count}");
            }
            // An array, its count past the bytes and past what a length can be.
            for (data_type, count) in [(0x4002, 3), (0x4001, u32::MAX), (0x400A, 1), (0x400A, u32::MAX)] {
                let mut bytes = count.to_le_bytes().to_vec();
                bytes.extend([1, 2]);

                assert_eq!(Decoder::new(&bytes).value(data_type), Err(MtpError::Malformed), "{data_type:#06x}");
            }
        }

        #[test]
        fn a_list_cut_anywhere_or_with_bytes_left_over_is_malformed() {
            for name in ["data-property-list", "recorded-prop-list-name", "recorded-prop-list-size"] {
                let mut bytes = hex_fixture(name).unwrap();
                for length in 0..bytes.len() {
                    assert_eq!(decode_property_list(&bytes[..length]), Err(MtpError::Malformed), "{name}, {length}");
                }

                bytes.push(0);
                assert_eq!(decode_property_list(&bytes), Err(MtpError::Malformed), "{name}");
            }
        }

        #[test]
        fn an_unknown_data_type_is_malformed() {
            let list = hex_fixture("bad-property-type").unwrap();
            assert_eq!(decode_property_list(&list), Err(MtpError::Malformed));

            for data_type in [0x0000, 0x000B, 0x3FFF, 0x4000, 0x400B, 0x8002, 0xFFFE] {
                assert_eq!(Decoder::new(&[0; 64]).value(data_type), Err(MtpError::Malformed), "{data_type:#06x}");
            }
        }

        #[test]
        fn a_cut_number_is_malformed() {
            for (data_type, size) in [(1, 1), (2, 1), (3, 2), (4, 2), (5, 4), (6, 4), (7, 8), (8, 8), (9, 16), (10, 16)]
            {
                let bytes = [7; 16];

                assert_eq!(Decoder::new(&bytes[..size - 1]).value(data_type), Err(MtpError::Malformed), "{data_type}");
                assert!(Decoder::new(&bytes[..size]).value(data_type).is_ok(), "{data_type}");
            }
            assert_eq!(decode_property(Property::Size, &[0; 4]), Err(MtpError::Malformed));
        }

        #[test]
        fn bytes_after_a_value_are_malformed() {
            assert_eq!(decode_property(Property::Format, &[1, 0x30, 0, 0]), Err(MtpError::Malformed));
            assert_eq!(decode_property(Property::Name, &[0, 0]), Err(MtpError::Malformed));
        }

        #[test]
        fn an_element_for_no_handle_is_left_out() {
            let size = Property::Size.code();

            assert_eq!(
                decode_property_list(&sizes(&[(0, size), (9, size), (u32::MAX, size)])),
                Ok(vec![entry(9, Property::Size, Value::Number(3))])
            );
        }

        #[test]
        fn an_element_of_another_property_is_left_out() {
            assert_eq!(
                decode_property_list(&sizes(&[(8, 0xDC01), (9, Property::Size.code()), (9, 0xDC41)])),
                Ok(vec![entry(9, Property::Size, Value::Number(3))])
            );
        }

        #[test]
        fn a_name_too_long_to_say_is_refused() {
            assert_eq!(encode_name(&"a".repeat(255)), Err(MtpError::Malformed));
            assert!(encode_name(&"a".repeat(254)).is_ok());
        }
    }

    mod positive {
        use commander_testing::hex_fixture;

        use super::{Property, PropertyEntry, Value, entry};
        use crate::codec::Decoder;
        use crate::properties::{decode_property, decode_property_list, encode_name};

        fn list(fixture: &str) -> Vec<PropertyEntry> {
            decode_property_list(&hex_fixture(fixture).unwrap()).unwrap()
        }

        fn text(text: &str) -> Value {
            Value::Text(text.to_owned())
        }

        #[test]
        fn each_property_has_its_code() {
            for (property, code) in [
                (Property::Format, 0xDC02),
                (Property::Size, 0xDC04),
                (Property::Name, 0xDC07),
                (Property::Modified, 0xDC09),
            ] {
                assert_eq!(property.code(), code, "{property:?}");
                assert_eq!(Property::of(code), Some(property));
            }
            assert_eq!(Property::of(0xDC01), None);
        }

        #[test]
        fn the_property_list_fixture_is_read() {
            assert_eq!(
                list("data-property-list"),
                [entry(1, Property::Name, text("DCIM")), entry(2, Property::Name, text("a.jpg"))]
            );
            assert_eq!(decode_property_list(&[0; 4]), Ok(Vec::new()));
        }

        #[test]
        fn the_recorded_property_lists_are_read() {
            let date = || text("20260102T030405");
            for (fixture, property, values) in [
                (
                    "recorded-prop-list-name",
                    Property::Name,
                    [text("one.bin"), text("two.bin"), text("three.bin"), text("recorded")],
                ),
                ("recorded-prop-list-size", Property::Size, [16, 17, 18, 0].map(Value::Number)),
                ("recorded-prop-list-format", Property::Format, [0x3000, 0x3000, 0x3000, 0x3001].map(Value::Number)),
                ("recorded-prop-list-date", Property::Modified, [date(), date(), date(), date()]),
            ] {
                // The folder's own entry is the last one.
                let expected: Vec<_> = [0x18, 0x19, 0x1A, 0x17]
                    .into_iter()
                    .zip(values)
                    .map(|(at, value)| entry(at, property, value))
                    .collect();

                assert_eq!(list(fixture), expected, "{fixture}");
            }
        }

        #[test]
        fn an_array_is_read_past() {
            for (data_type, size) in (0x4001..=0x400A).zip([1, 1, 2, 2, 4, 4, 8, 8, 16, 16]) {
                let mut bytes = vec![3, 0, 0, 0];
                bytes.extend(vec![7; 3 * size]);
                bytes.push(0xAA);
                let mut decoder = Decoder::new(&bytes);

                assert_eq!(decoder.value(data_type), Ok(Value::Other), "{data_type:#06x}");
                assert_eq!(decoder.rest(), [0xAA], "{data_type:#06x}");
            }
        }

        #[test]
        fn a_number_is_read_by_its_type() {
            let bytes = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
            for (data_type, value) in [
                (0x0001, Value::Other),
                (0x0002, Value::Number(0x01)),
                (0x0004, Value::Number(0x0201)),
                (0x0006, Value::Number(0x0403_0201)),
                (0x0007, Value::Other),
                (0x0008, Value::Number(0x0807_0605_0403_0201)),
                (0x000A, Value::Other),
            ] {
                assert_eq!(Decoder::new(&bytes).value(data_type), Ok(value), "{data_type:#06x}");
            }
        }

        #[test]
        fn a_size_over_4_gib_is_read() {
            assert_eq!(
                decode_property(Property::Size, &hex_fixture("data-size").unwrap()),
                Ok(Value::Number(5 * 1024 * 1024 * 1024))
            );
            assert_eq!(decode_property(Property::Format, &[1, 0x30]), Ok(Value::Number(0x3001)));
        }

        #[test]
        fn a_name_is_encoded_as_the_specification_says() {
            let bytes = encode_name("a.b").unwrap();

            assert_eq!(bytes, [4, b'a', 0, b'.', 0, b'b', 0, 0, 0]);
            assert_eq!(decode_property(Property::Name, &bytes), Ok(text("a.b")));
        }
    }
}
