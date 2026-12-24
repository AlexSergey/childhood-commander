//! The place typed into "Go To…".

use super::ViewerPlace;

/// The whole of `ViewerPlace::Fraction`, which is of 10 000: a part is read to two decimals.
const WHOLE: u64 = 10_000;

/// `120`: a line (an offset when `offsets`); `50%`, `12.5%`: a part; `0x1F00`: an offset. Spaces about it are dropped.
/// `None` for anything else, for line 0, for more than 100 % and for a number above `u64`.
#[must_use]
pub fn read_place(text: &str, offsets: bool) -> Option<ViewerPlace> {
    let text = text.trim();
    if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return number(digits, 16).map(|offset| ViewerPlace::Offset { offset });
    }
    if let Some(part) = text.strip_suffix('%') {
        return fraction(part);
    }
    let number = number(text, 10)?;
    if offsets {
        return Some(ViewerPlace::Offset { offset: number });
    }
    (number > 0).then_some(ViewerPlace::Line { line: number })
}

/// `digits` as a number: digits of `radix` and nothing else, so no sign, which the standard reading takes.
fn number(digits: &str, radix: u32) -> Option<u64> {
    let is_plain = digits.chars().all(|each| each.is_digit(radix));
    is_plain.then(|| u64::from_str_radix(digits, radix).ok()).flatten()
}

/// `12.5` of a part such as `12.5%`, read without a float; decimals past the second are dropped, but count against the
/// whole: nothing above 100 is a part.
fn fraction(part: &str) -> Option<ViewerPlace> {
    let (whole, decimals) = match part.split_once('.') {
        Some((_, "")) => return None,
        Some(split) => split,
        None => (part, ""),
    };
    let percent = number(whole, 10)?;
    if !decimals.chars().all(|each| each.is_ascii_digit()) {
        return None;
    }
    let mut digits = decimals.bytes().map(|digit| u64::from(digit - b'0'));
    let hundredths = digits.next().unwrap_or(0) * 10 + digits.next().unwrap_or(0);
    let of = percent.checked_mul(100)?.checked_add(hundredths)?;
    if of > WHOLE || (of == WHOLE && digits.any(|digit| digit != 0)) {
        return None;
    }
    u16::try_from(of).ok().map(|of| ViewerPlace::Fraction { of })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<ViewerPlace> {
        read_place(text, false)
    }

    mod negative {
        use super::*;

        #[test]
        fn refuses_words_line_zero_and_more_than_the_whole() {
            let words = ["", "   ", "%", "abc", "line 5", "+5", "-1", "+50%", "1e3", "1 000", "１２", "０%"];
            let parts = ["100.01%", "100.0001%", "101%", "5.%", ".5%", "12,5%", "50 %", "1.2.3%", "1e1%", "0x10%"];
            let offsets = ["0x", "0X", "x10", "0x+1", "0xg", "0x 1", "0x１", "12.5"];
            for text in words.into_iter().chain(parts).chain(offsets) {
                assert_eq!((read(text), read_place(text, true)), (None, None), "{text:?}");
            }
            for text in ["0", "00", " 0 "] {
                assert_eq!(read(text), None, "there is no line {text:?}");
            }
        }

        #[test]
        fn refuses_a_number_too_large() {
            for text in ["18446744073709551616", "0x10000000000000000", "18446744073709551616%"] {
                assert_eq!((read(text), read_place(text, true)), (None, None), "{text}");
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn reads_a_line_a_part_and_an_offset() {
            let line = |line| Some(ViewerPlace::Line { line });
            let part = |of| Some(ViewerPlace::Fraction { of });
            let offset = |offset| Some(ViewerPlace::Offset { offset });
            for (text, place) in [
                ("120", line(120)),
                ("  120 ", line(120)),
                ("007", line(7)),
                ("9007199254740993", line(9_007_199_254_740_993)),
                ("18446744073709551615", line(u64::MAX)),
                ("50%", part(5_000)),
                ("12.5%", part(1_250)),
                ("0%", part(0)),
                ("0.01%", part(1)),
                ("12.349%", part(1_234)),
                ("99.999%", part(9_999)),
                ("100%", part(10_000)),
                ("100.000%", part(10_000)),
                ("0x1F00", offset(0x1F00)),
                ("0X1f", offset(31)),
                (" 0x0 ", offset(0)),
                ("0x20000000000001", offset(9_007_199_254_740_993)),
                ("0xFFFFFFFFFFFFFFFF", offset(u64::MAX)),
            ] {
                assert_eq!(read(text), place, "{text:?}");
            }
        }

        #[test]
        fn a_number_is_an_offset_in_hex() {
            for (text, offset) in [("120", 120), ("0", 0), ("0x10", 16), ("9007199254740993", 9_007_199_254_740_993)] {
                assert_eq!(read_place(text, true), Some(ViewerPlace::Offset { offset }), "{text}");
            }
            assert_eq!(read_place("50%", true), Some(ViewerPlace::Fraction { of: 5_000 }));
        }
    }
}
