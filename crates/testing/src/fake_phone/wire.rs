//! The fake's own encoder and decoder of containers and datasets, written from the specification.
//!
//! Never the client's: a mistake of ours would be made twice and no test would see it.

use commander_core::{LocalTime, Timestamp};

use super::fault::PhoneOperation;

/// The length of a container's header.
pub(super) const HEADER: usize = 12;
pub(super) const COMMAND: u16 = 1;
pub(super) const DATA: u16 = 2;
pub(super) const RESPONSE: u16 = 3;
const EVENT: u16 = 4;

/// "More than a `u32` tells", and the root as a parent in a question.
pub(super) const ALL: u32 = 0xFFFF_FFFF;

pub(super) const FILE: u16 = 0x3000;
pub(super) const FOLDER: u16 = 0x3001;

pub(super) const STORAGE_ID: u32 = 0xDC01;
pub(super) const FORMAT: u32 = 0xDC02;
pub(super) const SIZE: u32 = 0xDC04;
pub(super) const NAME: u32 = 0xDC07;
pub(super) const MODIFIED: u32 = 0xDC09;
pub(super) const PARENT: u32 = 0xDC0B;
/// The properties of every object.
pub(super) const PROPERTIES: [u32; 6] = [STORAGE_ID, FORMAT, SIZE, NAME, MODIFIED, PARENT];

pub(super) struct Header {
    pub(super) length: u32,
    pub(super) kind: u16,
    pub(super) code: u16,
    pub(super) transaction: u32,
}

pub(super) fn header(kind: u16, code: u16, transaction: u32, length: u64) -> Vec<u8> {
    let mut writer = Writer::default();
    writer.u32(u32::try_from(length).unwrap_or(ALL)).u16(kind).u16(code).u32(transaction);
    writer.0
}

/// A response or an event: the header and its parameters.
fn numbers(kind: u16, code: u16, transaction: u32, parameters: &[u32]) -> Vec<u8> {
    let mut writer = Writer(header(kind, code, transaction, (HEADER + 4 * parameters.len()) as u64));
    for parameter in parameters {
        writer.u32(*parameter);
    }
    writer.0
}

pub(super) fn response(code: u16, transaction: u32, parameters: &[u32]) -> Vec<u8> {
    numbers(RESPONSE, code, transaction, parameters)
}

pub(super) fn event(code: u16, parameter: u32) -> Vec<u8> {
    numbers(EVENT, code, 0, &[parameter])
}

/// The header at the start of `bytes`.
pub(super) fn read_header(bytes: &[u8]) -> Option<Header> {
    let mut reader = Reader(bytes);
    Some(Header { length: reader.u32()?, kind: reader.u16()?, code: reader.u16()?, transaction: reader.u32()? })
}

/// A whole command: its header and its parameters. `None` when its length is not the one it says.
pub(super) fn read_command(bytes: &[u8]) -> Option<(Header, Vec<u32>)> {
    let header = read_header(bytes)?;
    let parameters = bytes.get(HEADER..)?;
    let whole = header.length as usize == bytes.len() && parameters.len() <= 20 && parameters.len().is_multiple_of(4);
    let mut reader = Reader(parameters);
    (whole && header.kind == COMMAND).then(|| (header, std::iter::from_fn(|| reader.u32()).collect()))
}

#[derive(Default)]
pub(super) struct Writer(pub(super) Vec<u8>);

impl Writer {
    pub(super) fn u8(&mut self, value: u8) -> &mut Self {
        self.0.push(value);
        self
    }

    pub(super) fn u16(&mut self, value: u16) -> &mut Self {
        self.0.extend(value.to_le_bytes());
        self
    }

    pub(super) fn u32(&mut self, value: u32) -> &mut Self {
        self.0.extend(value.to_le_bytes());
        self
    }

    pub(super) fn u64(&mut self, value: u64) -> &mut Self {
        self.0.extend(value.to_le_bytes());
        self
    }

    /// The count of the units with the closing NUL, then they; an empty text is the count 0 alone. At most 254 units.
    pub(super) fn units(&mut self, units: &[u16]) -> &mut Self {
        let units = &units[..units.len().min(254)];
        if units.is_empty() {
            return self.u8(0);
        }
        self.u8(u8::try_from(units.len() + 1).unwrap_or(u8::MAX));
        for unit in units {
            self.u16(*unit);
        }
        self.u16(0)
    }

    pub(super) fn text(&mut self, text: &str) -> &mut Self {
        self.units(&text.encode_utf16().collect::<Vec<u16>>())
    }

    /// The count, then the numbers.
    pub(super) fn u16s(&mut self, values: &[u16]) -> &mut Self {
        self.count(values.len());
        for value in values {
            self.u16(*value);
        }
        self
    }

    pub(super) fn u32s(&mut self, values: &[u32]) -> &mut Self {
        self.count(values.len());
        for value in values {
            self.u32(*value);
        }
        self
    }

    pub(super) fn count(&mut self, count: usize) -> &mut Self {
        self.u32(u32::try_from(count).unwrap_or(ALL))
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*taken)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn units(&mut self) -> Option<Vec<u16>> {
        let [count] = self.take()?;
        let mut units = (0..count).map(|_| self.u16()).collect::<Option<Vec<u16>>>()?;
        (units.pop().unwrap_or_default() == 0).then_some(units)
    }
}

/// What the device info says of a phone.
pub(super) struct DeviceFacts<'a> {
    pub(super) operations: &'a [PhoneOperation],
    pub(super) tells_changes: bool,
    pub(super) model: &'a str,
    pub(super) serial: &'a str,
}

pub(super) fn device_info(facts: &DeviceFacts<'_>) -> Vec<u8> {
    let operations: Vec<u16> = facts.operations.iter().map(|operation| operation.code()).collect();
    let events: &[u16] = &[0x4002, 0x4003, 0x4004, 0x4005, 0x4007];
    let events = if facts.tells_changes { events } else { &events[..4] };
    let mut writer = Writer::default();
    writer.u16(100).u32(6).u16(100).text("android.com: 1.0;").u16(0);
    writer.u16s(&operations).u16s(events).u16s(&[]).u16s(&[]).u16s(&[FILE, FOLDER]);
    writer.text("Fake").text(facts.model).text("1.0").text(facts.serial);
    writer.0
}

pub(super) fn storage_info(kind: u16, read_only: bool, total: u64, free: u64, name: &str) -> Vec<u8> {
    let mut writer = Writer::default();
    writer.u16(kind).u16(2).u16(u16::from(read_only)).u64(total).u64(free).u32(ALL).text(name).text("");
    writer.0
}

/// What an object's info and its properties say of it.
pub(super) struct ObjectFacts {
    pub(super) storage: u32,
    pub(super) parent: u32,
    pub(super) folder: bool,
    pub(super) size: u64,
    pub(super) name: Vec<u16>,
    pub(super) created: String,
    pub(super) modified: String,
}

impl ObjectFacts {
    fn format(&self) -> u16 {
        if self.folder { FOLDER } else { FILE }
    }
}

pub(super) fn object_info(facts: &ObjectFacts) -> Vec<u8> {
    let mut writer = Writer::default();
    writer.u32(facts.storage).u16(facts.format()).u16(0).u32(u32::try_from(facts.size).unwrap_or(ALL));
    // No thumbnail (its format, size, width, height), no image (width, height, depth).
    writer.u16(0).u32(0).u32(0).u32(0).u32(0).u32(0).u32(0);
    writer.u32(facts.parent).u16(u16::from(facts.folder)).u32(0).u32(0);
    writer.units(&facts.name).text(&facts.created).text(&facts.modified).text("");
    writer.0
}

/// The type and the bytes of `property`'s value; `None` when an object has no such property.
pub(super) fn property(facts: &ObjectFacts, property: u32) -> Option<(u16, Vec<u8>)> {
    let mut value = Writer::default();
    let kind = match property {
        STORAGE_ID | PARENT => {
            value.u32(if property == PARENT { facts.parent } else { facts.storage });
            6
        }
        FORMAT => {
            value.u16(facts.format());
            4
        }
        SIZE => {
            value.u64(facts.size);
            8
        }
        NAME | MODIFIED => {
            if property == NAME {
                value.units(&facts.name)
            } else {
                value.text(&facts.modified)
            };
            0xFFFF
        }
        _ => return None,
    };
    Some((kind, value.0))
}

/// What a client announces before it sends an object.
pub(super) struct Announced {
    pub(super) folder: bool,
    pub(super) size: u32,
    pub(super) name: Vec<u16>,
    pub(super) modified: Vec<u16>,
}

pub(super) fn read_object_info(bytes: &[u8]) -> Option<Announced> {
    let mut reader = Reader(bytes);
    reader.u32()?;
    let format = reader.u16()?;
    reader.u16()?;
    let size = reader.u32()?;
    reader.take::<40>()?;
    let name = reader.units()?;
    reader.units()?;
    Some(Announced { folder: format == FOLDER, size, name, modified: reader.units()? })
}

/// The one text in `bytes`.
pub(super) fn read_text(bytes: &[u8]) -> Option<Vec<u16>> {
    let mut reader = Reader(bytes);
    reader.units().filter(|_| reader.0.is_empty())
}

/// `at` in an offset of `minutes` from UTC, `YYYYMMDDThhmmss`.
pub(super) fn date(at: Timestamp, minutes: i32) -> String {
    let local = at.secs().saturating_add_signed(i64::from(minutes) * 60);
    LocalTime::utc_of(Timestamp::from_secs(local)).map_or_else(String::new, |time| {
        let (year, month, day) = (time.year(), time.month(), time.day());
        format!("{year:04}{month:02}{day:02}T{:02}{:02}{:02}", time.hour(), time.minute(), time.second())
    })
}

/// The moment `YYYYMMDDThhmmss[.s][Z|±hhmm]` says: with `Z` in UTC, else in the phone's offset of `minutes` from it. An
/// offset sent is ignored, as Android's source does.
pub(super) fn read_date(units: &[u16], minutes: i32) -> Option<Timestamp> {
    let text = String::from_utf16(units).ok().filter(|text| text.is_ascii())?;
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<u16>().ok();
    let small = |from: usize| u8::try_from(number(from, from + 2)?).ok();
    let time = LocalTime::new(number(0, 4)?, small(4)?, small(6)?, small(9)?, small(11)?, small(13)?)?;
    text.get(8..9).filter(|between| *between == "T")?;
    let ahead = if text.ends_with('Z') { 0 } else { i64::from(minutes) };
    time.as_utc()?.secs().checked_add_signed(-ahead * 60).map(Timestamp::from_secs)
}
