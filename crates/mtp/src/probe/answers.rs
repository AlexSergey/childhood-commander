//! What a phone answers about the probe's own objects, read for what may be said of it.

use crate::codec::Decoder;
use crate::datasets::object_handles;
use crate::error::MtpError;
use crate::properties::{Value, elements};

/// The bytes of an object info before its first text.
const BEFORE_TEXTS: usize = 52;
/// The longest date: `YYYYMMDDThhmmss.s+hhmm`.
const DATE: usize = 22;

/// A dataset about the probe's own objects, shown as hex when every text in it is the probe's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dataset {
    ObjectInfo,
    Handles,
    PropertyList,
}

/// `bytes` when they are the dataset they are called, and every text in them is one of `ours`, a date or empty; else
/// `Malformed`: nothing of the user's may be shown.
pub(crate) fn only_ours(dataset: Dataset, bytes: &[u8], ours: &[&str]) -> Result<Vec<u8>, MtpError> {
    let texts = match dataset {
        Dataset::Handles => {
            object_handles(bytes)?;
            Vec::new()
        }
        Dataset::PropertyList => elements(bytes)?
            .into_iter()
            .map(|element| text_of(element.value))
            .filter_map(Result::transpose)
            .collect::<Result<_, _>>()?,
        Dataset::ObjectInfo => {
            let mut decoder = Decoder::new(bytes.get(BEFORE_TEXTS..).ok_or(MtpError::Malformed)?);
            let texts = [decoder.string()?, decoder.string()?, decoder.string()?, decoder.string()?];
            if !decoder.rest().is_empty() {
                return Err(MtpError::Malformed);
            }
            texts.to_vec()
        }
    };
    let is_ours = |text: &String| text.is_empty() || ours.contains(&text.as_str()) || is_date(text);
    if texts.iter().all(is_ours) { Ok(bytes.to_vec()) } else { Err(MtpError::Malformed) }
}

/// The text of a value, `None` for a number; what may hold a text of another form is `Malformed`.
fn text_of(value: Value) -> Result<Option<String>, MtpError> {
    match value {
        Value::Number(_) => Ok(None),
        Value::Text(text) => Ok(Some(text)),
        Value::Other => Err(MtpError::Malformed),
    }
}

fn is_date(text: &str) -> bool {
    let shaped = text.bytes().all(|byte| byte.is_ascii_digit() || b"TZ.+-".contains(&byte));
    shaped && text.len() <= DATE && minutes(text).is_some()
}

/// How a date says its zone.
pub(crate) fn zone(date: &str) -> &'static str {
    match date.as_bytes().get(15..) {
        Some(after) if after.contains(&b'Z') => "said as UTC",
        Some(after) if after.contains(&b'+') || after.contains(&b'-') => "with an offset",
        _ => "without a zone",
    }
}

/// How many minutes `came` is after `sent`, both as they are written, their zones left out; `None` when one is no date.
pub(crate) fn minutes_off(sent: &str, came: &str) -> Option<i64> {
    Some(minutes(came)? - minutes(sent)?)
}

/// The minutes of `YYYYMMDDThhmm...` since the day 0 of a calendar without a gap.
fn minutes(date: &str) -> Option<i64> {
    let bytes = date.as_bytes();
    let number = |from: usize, to: usize| {
        bytes
            .get(from..to)?
            .iter()
            .try_fold(0_i64, |number, byte| byte.is_ascii_digit().then(|| number * 10 + i64::from(byte - b'0')))
    };
    let (year, month, day) = (number(0, 4)?, number(4, 6)?, number(6, 8)?);
    let (hour, minute, _second) = (number(9, 11)?, number(11, 13)?, number(13, 15)?);
    if bytes.get(8) != Some(&b'T') || !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59
    {
        return None;
    }
    // The year from March, so that the odd day comes last.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let leaps = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    let days = year * 365 + leaps + (month * 153 + 2) / 5 + day;
    Some((days * 24 + hour) * 60 + minute)
}

#[cfg(test)]
mod tests {
    use crate::codec::Encoder;

    /// A property list: a name, a size and a date.
    fn list(name: &str, date: &str) -> Vec<u8> {
        let mut encoder = Encoder::new();
        encoder.u32(3);
        for (property, kind) in [(0xDC07, 0xFFFF), (0xDC04, 0x0008), (0xDC09, 0xFFFF)] {
            encoder.u32(7);
            encoder.u16(property);
            encoder.u16(kind);
            match property {
                0xDC07 => encoder.string(name).unwrap(),
                0xDC04 => encoder.u64(1),
                _ => encoder.string(date).unwrap(),
            }
        }
        encoder.finish()
    }

    mod negative {
        use commander_testing::hex_fixture;

        use super::list;
        use crate::error::MtpError;
        use crate::probe::answers::{Dataset, minutes_off, only_ours};

        #[test]
        fn a_text_that_is_not_ours_is_never_shown() {
            for (name, date) in
                [("CANARY", "20200102T030405"), ("a.bin", "CANARY"), ("a.bin", "20200102T030405 CANARY")]
            {
                let shown = only_ours(Dataset::PropertyList, &list(name, date), &["a.bin"]);
                assert_eq!(shown, Err(MtpError::Malformed), "{name}, {date}");
            }
            let info = hex_fixture("data-object-info").unwrap();
            assert_eq!(only_ours(Dataset::ObjectInfo, &info, &["b.jpg"]), Err(MtpError::Malformed));
        }

        #[test]
        fn a_dataset_cut_anywhere_or_longer_is_never_shown() {
            let info = hex_fixture("data-object-info").unwrap();
            let handles = vec![2, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0];
            for (dataset, whole) in [
                (Dataset::ObjectInfo, info),
                (Dataset::Handles, handles),
                (Dataset::PropertyList, list("a.jpg", "20200102T030405")),
            ] {
                for length in 0..whole.len() {
                    let cut = only_ours(dataset, &whole[..length], &["a.jpg"]);
                    assert_eq!(cut, Err(MtpError::Malformed), "{dataset:?}, {length} bytes");
                }
                let longer = [whole, vec![0x43]].concat();
                assert_eq!(only_ours(dataset, &longer, &["a.jpg"]), Err(MtpError::Malformed), "{dataset:?}");
            }
        }

        #[test]
        fn an_element_of_another_type_is_malformed() {
            let mut bytes = list("a", "");
            bytes[10..12].copy_from_slice(&[0x02, 0x40]);

            assert_eq!(only_ours(Dataset::PropertyList, &bytes, &["a"]), Err(MtpError::Malformed));
        }

        #[test]
        fn what_is_no_date_has_no_minutes() {
            let sent = "20200102T030405";
            for came in
                ["", "2020", "20200102 030405", "20201302T030405", "20200100T030405", "20200102T250405", "CANARY"]
            {
                assert_eq!(minutes_off(sent, came), None, "{came}");
            }
        }
    }

    mod positive {
        use commander_testing::hex_fixture;

        use super::list;
        use crate::probe::answers::{Dataset, minutes_off, only_ours, zone};
        use crate::properties::{Element, Value, elements};

        #[test]
        fn a_dataset_whose_texts_are_ours_is_shown_whole() {
            let info = hex_fixture("data-object-info").unwrap();
            assert_eq!(only_ours(Dataset::ObjectInfo, &info, &["a.jpg"]), Ok(info));

            let properties = list("a.bin", "20200102T030405.0Z");
            assert_eq!(only_ours(Dataset::PropertyList, &properties, &["a.bin"]), Ok(properties));
        }

        #[test]
        fn the_recorded_property_lists_hold_the_folders_own_entry_last() {
            for (name, property) in [("name", 0xDC07), ("size", 0xDC04), ("format", 0xDC02), ("date", 0xDC09)] {
                let bytes = hex_fixture(&format!("recorded-prop-list-{name}")).unwrap();
                let elements = elements(&bytes).unwrap();

                assert_eq!(elements.iter().map(|element| element.handle).collect::<Vec<_>>(), [0x18, 0x19, 0x1A, 0x17]);
                assert!(elements.iter().all(|element| element.property == property), "{name}");
            }
        }

        #[test]
        fn a_property_list_is_read_by_its_elements() {
            let text = |text: &str| Value::Text(text.to_owned());
            assert_eq!(
                elements(&list("a", "b")).unwrap(),
                [(0xDC07, text("a")), (0xDC04, Value::Number(1)), (0xDC09, text("b"))]
                    .map(|(property, value)| Element { handle: 7, property, value })
            );
        }

        #[test]
        fn a_date_is_so_many_minutes_off() {
            let sent = "20200102T030405Z";
            for (came, off) in [
                ("20200102T030405", 0),
                ("20200102T030459.9", 0),
                ("20200102T040405+0100", 60),
                ("20200101T230405", -240),
                ("20200201T030405", 30 * 24 * 60),
                ("20210102T030405", 366 * 24 * 60),
                ("20200302T030405", 60 * 24 * 60),
            ] {
                assert_eq!(minutes_off(sent, came), Some(off), "{came}");
            }
        }

        #[test]
        fn a_date_says_its_zone_or_none() {
            let zones = ["20200102T030405", "20200102T030405.0Z", "20200102T030405-0100", ""].map(zone);
            assert_eq!(zones, ["without a zone", "said as UTC", "with an offset", "without a zone"]);
        }
    }
}
