use commander_core::ContentError;

use super::{CUT_EVERY, SYNC_BYTES, Source};
use crate::encodings::TextEncoding;

/// From here down no byte is a part of a character of more bytes, in any encoding here but UTF-16.
const LAST_ALONE: u8 = 0x2f;

/// No character has more bytes.
const LONGEST: usize = 4;

/// Where a line is cut near `near`, a multiple of `CUT_EVERY` below the size: there, or at the start of the character
/// that `near` is inside. Told by the bytes about `near` alone, at most `SYNC_BYTES` of them before it.
pub(super) fn cut_at(source: &Source<'_>, near: u64) -> Result<u64, ContentError> {
    let encoding = source.encoding;
    if encoding.is_single_byte() {
        return Ok(near);
    }
    if encoding == TextEncoding::UTF_8 {
        return Ok(near - utf_8_before(&source.read(near - 3, near + 1)?));
    }
    if encoding.unit() == 2 {
        return Ok(near - utf_16_before(encoding, &source.read(near - 2, near + 2)?));
    }
    multi_byte(source, near)
}

/// How many bytes of the character that the last of `bytes` is inside are before that last one.
fn utf_8_before(bytes: &[u8]) -> u64 {
    let [before @ .., last] = bytes else {
        return 0;
    };
    if before.len() != 3 || !is_continuation(*last) {
        return 0;
    }
    for (back, &byte) in (1..).zip(before.iter().rev()) {
        if !is_continuation(byte) {
            let length = match byte {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => 1,
            };
            return if length > back { back } else { 0 };
        }
    }
    0
}

fn is_continuation(byte: u8) -> bool {
    byte & 0xc0 == 0x80
}

/// 2 when `bytes` are the two halves of a pair.
fn utf_16_before(encoding: TextEncoding, bytes: &[u8]) -> u64 {
    let high = usize::from(encoding == TextEncoding::UTF_16_LE);
    let half = |at: usize| bytes.get(at + high).map(|byte| byte & 0xfc);

    if half(0) == Some(0xd8) && half(2) == Some(0xdc) { 2 } else { 0 }
}

/// The encodings where a byte alone does not say whether it starts a character: the characters are stepped over from a
/// byte that does, or, with none near enough, from the start of what was read.
fn multi_byte(source: &Source<'_>, near: u64) -> Result<u64, ContentError> {
    let encoding = source.encoding;
    // Most texts have such a byte close by.
    for look_back in [CUT_EVERY, SYNC_BYTES] {
        let from = near.saturating_sub(look_back);
        let bytes = source.read(from, near + 3)?;
        let reach = usize::try_from(near - from).unwrap_or(usize::MAX);
        let Some(before) = bytes.get(..reach) else {
            return Ok(near);
        };
        let start = before.iter().rposition(|&byte| byte <= LAST_ALONE).or((from == 0).then_some(0));
        if let Some(start) = start {
            return Ok(near - back_from(reach, last_start(encoding, &bytes, start, reach)));
        }
        if look_back == SYNC_BYTES {
            let ways = [0, 1].map(|start| {
                let cut = last_start(encoding, &bytes, start, reach);
                let wrong = encoding.decode(bytes.get(start..cut).unwrap_or_default()).matches('\u{fffd}').count();
                (cut, wrong)
            });
            let [(first, first_wrong), (second, second_wrong)] = ways;
            return Ok(near - back_from(reach, if second_wrong < first_wrong { second } else { first }));
        }
    }
    Ok(near)
}

fn back_from(reach: usize, cut: usize) -> u64 {
    u64::try_from(reach.saturating_sub(cut)).unwrap_or_default()
}

/// The start of the last character that starts at `reach` or before it, stepping from `start`, where one starts.
fn last_start(encoding: TextEncoding, bytes: &[u8], start: usize, reach: usize) -> usize {
    let mut at = start;
    while at < reach {
        let next = at + character_length(encoding, bytes.get(at..).unwrap_or_default());
        if next > reach {
            break;
        }
        at = next;
    }
    at
}

/// How many bytes the character at the start of `bytes` takes, as the decoder has it: at least one. A wrong one takes the
/// bytes that the decoder gives one U+FFFD for. An ASCII byte that cannot follow the first byte is a character of its own.
fn character_length(encoding: TextEncoding, bytes: &[u8]) -> usize {
    let [first, rest @ ..] = bytes else {
        return 1;
    };
    if !is_first_of_more(encoding, *first) {
        return 1;
    }
    match (encoding.name(), rest) {
        // The file ends inside the character.
        (_, []) => 1,
        ("GBK" | "gb18030", [b'0'..=b'9', after @ ..]) => match after {
            [] | [0x81..=0xfe] => bytes.len(),
            [0x81..=0xfe, b'0'..=b'9', ..] => LONGEST,
            _ => 1,
        },
        ("EUC-JP", [0xa1..=0xfe, 0x80..=0xff, ..]) if *first == 0x8f => 3,
        (_, [second, ..]) if !second.is_ascii() => 2,
        (_, [second, ..]) => 1 + usize::from(encoding.is_valid(&[*first, *second])),
    }
}

/// Whether the byte starts a character of more than one byte.
fn is_first_of_more(encoding: TextEncoding, byte: u8) -> bool {
    match encoding.name() {
        "Shift_JIS" => matches!(byte, 0x81..=0x9f | 0xe0..=0xfc),
        "EUC-JP" => matches!(byte, 0x8e | 0x8f | 0xa1..=0xfe),
        _ => matches!(byte, 0x81..=0xfe),
    }
}
