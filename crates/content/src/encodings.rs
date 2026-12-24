use std::borrow::Cow;

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::Encoding;

/// One of the encodings a text may have here: those of [`ENCODINGS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextEncoding(&'static Encoding);

/// The names of the standard, in the order they are offered.
pub const ENCODINGS: &[&str] = &[
    "UTF-8",
    "UTF-16LE",
    "UTF-16BE",
    "macintosh",
    "windows-1250",
    "windows-1251",
    "windows-1252",
    "windows-1253",
    "windows-1254",
    "windows-1255",
    "windows-1256",
    "windows-1257",
    "windows-1258",
    "windows-874",
    "ISO-8859-2",
    "ISO-8859-3",
    "ISO-8859-4",
    "ISO-8859-5",
    "ISO-8859-6",
    "ISO-8859-7",
    "ISO-8859-8",
    "ISO-8859-10",
    "ISO-8859-13",
    "ISO-8859-14",
    "ISO-8859-15",
    "ISO-8859-16",
    "KOI8-R",
    "KOI8-U",
    "IBM866",
    "Shift_JIS",
    "EUC-JP",
    "GBK",
    "gb18030",
    "Big5",
    "EUC-KR",
];

/// Each byte order mark and the encoding it tells.
const BYTE_ORDER_MARKS: [(&[u8], TextEncoding); 3] = [
    (b"\xef\xbb\xbf", TextEncoding::UTF_8),
    (b"\xff\xfe", TextEncoding::UTF_16_LE),
    (b"\xfe\xff", TextEncoding::UTF_16_BE),
];

impl TextEncoding {
    /// UTF-8.
    pub const UTF_8: Self = Self(&encoding_rs::UTF_8_INIT);
    pub(crate) const UTF_16_LE: Self = Self(&encoding_rs::UTF_16LE_INIT);
    pub(crate) const UTF_16_BE: Self = Self(&encoding_rs::UTF_16BE_INIT);

    /// The encoding of a name; `None` for a name that is not in [`ENCODINGS`]; the case counts.
    pub fn named(name: &str) -> Option<Self> {
        ENCODINGS.contains(&name).then(|| Encoding::for_label(name.as_bytes()).map(Self)).flatten()
    }

    /// Its name in [`ENCODINGS`].
    pub fn name(self) -> &'static str {
        self.0.name()
    }

    /// The text of `bytes`. Every wrong byte is U+FFFD; a byte order mark is a character like any other.
    pub fn decode(self, bytes: &[u8]) -> String {
        self.0.decode_without_bom_handling(bytes).0.into_owned()
    }

    /// Whether `bytes` are characters alone, none of them wrong or cut.
    pub(crate) fn is_valid(self, bytes: &[u8]) -> bool {
        self.0.decode_without_bom_handling_and_without_replacement(bytes).is_some()
    }

    /// Whether a text in this encoding may hold `text`, or, unless `match_case`, one that differs from it by the case.
    pub(crate) fn may_hold(self, text: &str, match_case: bool) -> bool {
        text.chars().all(|character| {
            let has = |mut cases: Box<dyn Iterator<Item = char>>| cases.any(|case| self.may_give(case));
            self.may_give(character)
                || !match_case && (has(Box::new(character.to_lowercase())) || has(Box::new(character.to_uppercase())))
        })
    }

    /// Whether the encoding reads some bytes as `character`. A few characters it reads and never writes.
    fn may_give(self, character: char) -> bool {
        // GBK is read as gb18030.
        let writer = if self.0 == encoding_rs::GBK { encoding_rs::GB18030 } else { self.0 };
        // A wrong byte is read as the replacement character. UTF-16 is written as UTF-8.
        if character == char::REPLACEMENT_CHARACTER || !writer.encode(character.encode_utf8(&mut [0; 4])).2 {
            return true;
        }
        let ends = if self.is_single_byte() { 0..=0 } else { 0x40..=0xfe };
        let leads: &[&[u8]] = if self.name() == "EUC-JP" { &[&[], &[0x8f]] } else { &[&[]] };
        leads.iter().any(|lead| {
            (0x80..=0xff_u8).any(|first| {
                // The line feeds keep each character apart from a wrong one before it.
                let each: Vec<u8> =
                    ends.clone().flat_map(|second| [lead, [first, second].as_slice(), b"\n"].concat()).collect();
                self.decode(&each).contains(character)
            })
        })
    }

    /// The bytes of a character; `None` when the encoding writes it by none.
    pub(crate) fn write(self, character: char) -> Option<Vec<u8>> {
        if self.unit() == 2 {
            let order = if self == Self::UTF_16_LE { u16::to_le_bytes } else { u16::to_be_bytes };
            return Some(character.encode_utf16(&mut [0; 2]).iter().copied().flat_map(order).collect());
        }
        let mut utf_8 = [0; 4];
        let (bytes, _, unmappable) = self.0.encode(character.encode_utf8(&mut utf_8));
        if !unmappable {
            return Some(bytes.into_owned());
        }
        // GBK is read as gb18030.
        if self.0 == encoding_rs::GBK { Self(encoding_rs::GB18030).write(character) } else { None }
    }

    /// Whether every character is one byte.
    pub(crate) fn is_single_byte(self) -> bool {
        self.0.is_single_byte()
    }

    /// The bytes of the smallest part of a text: a line end is one such unit, or two for `\r\n`.
    pub(crate) fn unit(self) -> usize {
        if self == Self::UTF_16_LE || self == Self::UTF_16_BE { 2 } else { 1 }
    }

    /// Its byte order mark; empty when it has none.
    pub fn byte_order_mark(self) -> &'static [u8] {
        BYTE_ORDER_MARKS.iter().find(|(_, encoding)| *encoding == self).map_or(&[], |(mark, _)| mark)
    }

    /// What a detector said, as one of [`ENCODINGS`]: ISO-8859-8-I has the bytes of ISO-8859-8, and any other name that
    /// is not offered is given as windows-1252.
    fn offered(encoding: &'static Encoding) -> Self {
        if encoding == encoding_rs::ISO_8859_8_I {
            return Self(encoding_rs::ISO_8859_8);
        }
        Self::named(encoding.name()).unwrap_or(Self(encoding_rs::WINDOWS_1252))
    }
}

/// What the start of a text says of its encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guess {
    /// The encoding.
    pub encoding: TextEncoding,
    /// The length of the byte order mark, 0 without one.
    pub bom: u8,
    /// Whether the bytes prove it.
    pub sure: bool,
}

/// The text of an XML file as a browser reads it: by its byte order mark, else by the encoding its declaration names,
/// else as UTF-8. `None` when that is not sure: the declaration names an encoding that is not in [`ENCODINGS`] or says
/// it twice, or the text holds a NUL, which is no XML.
pub fn text_of_xml(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let encoding = match marked_encoding(bytes) {
        Some(encoding) => encoding,
        None => declared_encoding(bytes)?,
    };
    let marked = bytes.strip_prefix(encoding.byte_order_mark()).unwrap_or(bytes);
    let text = encoding.0.decode_without_bom_handling(marked).0;
    (!text.contains('\0')).then_some(text)
}

/// The encoding that the XML declaration at the start of `bytes` names, UTF-8 without one; `None` as `text_of_xml`
/// says.
fn declared_encoding(bytes: &[u8]) -> Option<TextEncoding> {
    let Some(declaration) = bytes.strip_prefix(b"<?xml") else { return Some(TextEncoding::UTF_8) };
    let end = memchr::memmem::find(declaration, b"?>")?;
    let declaration = str::from_utf8(declaration.get(..end)?).ok()?;
    let mut parts = declaration.split("encoding");
    let _version = parts.next();
    let Some(value) = parts.next() else { return Some(TextEncoding::UTF_8) };
    let value = value.trim_start().strip_prefix('=')?.trim_start();
    let quote = value.chars().next().filter(|quote| matches!(quote, '"' | '\''))?;
    let label = value.split(quote).nth(1)?;
    // Some take an `<?xml-stylesheet` for the declaration.
    if parts.next().is_some() || !declaration.starts_with(|character: char| character.is_ascii_whitespace()) {
        return None;
    }
    let encoding = Encoding::for_label(label.as_bytes())?;
    // The declaration was read byte for byte, so it is no UTF-16: a browser takes UTF-8 then.
    let is_wide = encoding == encoding_rs::UTF_16LE || encoding == encoding_rs::UTF_16BE;
    if is_wide { Some(TextEncoding::UTF_8) } else { TextEncoding::named(encoding.name()) }
}

/// The encoding the byte order mark at the start of `head` tells.
pub(crate) fn marked_encoding(head: &[u8]) -> Option<TextEncoding> {
    BYTE_ORDER_MARKS.iter().find(|(mark, _)| head.starts_with(mark)).map(|(_, encoding)| *encoding)
}

/// The encoding of a text by its first bytes, `head`; `whole` when they are all of it. The byte order mark decides, then
/// whether the bytes are UTF-8; what is left is told by its letters and never sure.
pub fn guess_encoding(head: &[u8], whole: bool) -> Guess {
    if let Some(encoding) = marked_encoding(head) {
        let bom = u8::try_from(encoding.byte_order_mark().len()).unwrap_or_default();
        return Guess { encoding, bom, sure: true };
    }
    let is_utf_8 = match std::str::from_utf8(head) {
        Ok(_) => true,
        // The head ends inside a character.
        Err(error) => error.error_len().is_none() && !whole,
    };
    if is_utf_8 {
        return Guess { encoding: TextEncoding::UTF_8, bom: 0, sure: whole || !head.is_ascii() };
    }
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(head, whole);
    Guess { encoding: TextEncoding::offered(detector.guess(None, Utf8Detection::Deny)), bom: 0, sure: false }
}

#[cfg(test)]
pub(crate) mod samples {
    use super::*;

    impl TextEncoding {
        /// The bytes of `text`, each character of which the encoding has; for the tests alone.
        pub(crate) fn encode(self, text: &str) -> Vec<u8> {
            let bytes = |character| {
                let bytes = self.write(character);
                assert!(bytes.is_some(), "{} has not {character:?}", self.name());
                bytes.unwrap_or_default()
            };
            text.chars().flat_map(bytes).collect()
        }
    }

    /// A few lines in the letters of each of `ENCODINGS`, in its order.
    pub(crate) fn sample(encoding: TextEncoding) -> String {
        let letters = match encoding.name() {
            "UTF-8" | "UTF-16LE" | "UTF-16BE" | "gb18030" => "Žluťoučký кіт, γάτα, 猫と犬, 고양이, 😀",
            "macintosh" => "Où est le garçon? Größe, señor, ∞ ≠ π",
            "windows-1250" | "ISO-8859-2" => "Žluťoučký kůň úpěl ďábelské ódy, zażółć gęślą jaźń",
            "windows-1251" => "Щастя, їжак і ґанок. Съешь ещё этих мягких булок, да выпей чаю",
            "windows-1253" | "ISO-8859-7" => "Ξεσκεπάζω την ψυχοφθόρα βδελυγμία",
            "windows-1254" => "Pijamalı hasta yağız şoföre çabucak güvendi",
            "windows-1255" | "ISO-8859-8" => "דג סקרן שט בים מאוכזב ולפתע מצא חברה",
            "windows-1256" | "ISO-8859-6" => "نص حكيم له سر قاطع وذو شأن عظيم",
            "windows-1257" | "ISO-8859-13" => "Įlinkdama fechtuotojo špaga sublykčiojusi pragręžė apvalų arbūzą",
            "windows-1258" => "Đư, phô, cơm, ăn, đêm, 5 ₫",
            "windows-874" => "เป็นมนุษย์สุดประเสริฐเลิศคุณค่า",
            "ISO-8859-3" => "Eĥoŝanĝo ĉiuĵaŭde, għaġeb",
            "ISO-8859-4" => "Šķērsām ģimene, đ, ŋ, ū",
            "ISO-8859-5" => "Съешь ещё этих мягких булок, да выпей чаю, Љубав",
            "ISO-8859-10" => "Árvvas, đ, ŋ, þ, ð, æ, ö",
            "ISO-8859-14" => "Ŵyth ŷd, ḃ ċ ḋ ḟ ġ ṁ",
            "ISO-8859-15" => "Cœur, Ÿ, žena, 5 €",
            "ISO-8859-16" => "Știință și țară, în română, 5 €",
            "KOI8-R" | "IBM866" => "Съешь ещё этих мягких французских булок, да выпей чаю",
            "KOI8-U" => "Щастя, їжак і ґанок, єдність",
            "Shift_JIS" => "ソフトウェアの表示、能力と十分な予定。ｱｲｳ",
            "EUC-JP" => "いろはにほへと、日本語の文字コードです。ｱｲｳ",
            "GBK" => "我能吞下玻璃而不伤身体。镕囧",
            "Big5" => "我能吞下玻璃而不傷身體。功蓋許",
            "EUC-KR" => "나는 유리를 먹을 수 있어요. 각갂똠",
            // windows-1252; `encode` refuses it for an encoding that is missing here.
            _ => "Où est le garçon? Größe, señor, 5 €",
        };
        format!("{letters}\nabc 123\r\n{letters}\n")
    }

    /// Every encoding offered.
    pub(crate) fn all_encodings() -> Vec<TextEncoding> {
        ENCODINGS.iter().map(|name| TextEncoding::named(name).unwrap()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::samples::{all_encodings, sample};
    use super::*;

    fn named(name: &str) -> TextEncoding {
        TextEncoding::named(name).unwrap()
    }

    const fn guess(encoding: TextEncoding, bom: u8, sure: bool) -> Guess {
        Guess { encoding, bom, sure }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_xml_file_whose_encoding_is_not_sure_has_no_text() {
            for text in [
                "<?xml version='1.0' encoding='utf-7'?><a/>",
                "<?xml version='1.0' encoding='iso-2022-jp'?><a/>",
                "<?xml version='encoding=\"koi8-r\"' encoding='utf-8'?><a/>",
                "<?xml version='1.0' encoding=utf-8?><a/>",
                "<?xml version='1.0' encoding?><a/>",
                "<?xml-stylesheet encoding='koi8-r'?><a/>",
                "<?xml version='1.0'",
                "<a>\0</a>",
                "<\0a\0/\0>\0",
            ] {
                assert_eq!(text_of_xml(text.as_bytes()), None, "{text}");
            }
        }

        #[test]
        fn an_unknown_name_is_no_encoding() {
            for name in ["", "utf-8", "UTF8", "latin1", "ISO-8859-1", "ISO-8859-8-I", "ISO-2022-JP", "replacement", "x"]
            {
                assert_eq!(TextEncoding::named(name), None, "{name}");
            }
        }

        #[test]
        fn a_character_cut_by_the_heads_end_is_no_error() {
            for cut in ["é", "あ", "😀"] {
                for length in 1..cut.len() {
                    let head = [b"plain ", &cut.as_bytes()[..length]].concat();

                    assert_eq!(guess_encoding(&head, false), guess(TextEncoding::UTF_8, 0, true), "{cut} {length}");
                }
            }
        }

        #[test]
        fn a_character_cut_by_the_files_end_is_one() {
            let head = [b"plain ", &"あ".as_bytes()[..2]].concat();
            let guessed = guess_encoding(&head, true);

            assert_ne!(guessed.encoding, TextEncoding::UTF_8);
            assert_eq!((guessed.bom, guessed.sure), (0, false));
        }

        #[test]
        fn bytes_that_are_not_utf_8_are_not_called_so() {
            for head in [b"a\xffb and more".as_slice(), b"\xc0\x80 text", b"\xed\xa0\x80 text", b"d\xe9j\xe0 vu"] {
                for whole in [false, true] {
                    let guessed = guess_encoding(head, whole);

                    assert_ne!(guessed.encoding, TextEncoding::UTF_8);
                    assert!(!guessed.sure);
                }
            }
        }

        #[test]
        fn a_guess_outside_the_list_is_windows_1252() {
            for encoding in [
                encoding_rs::REPLACEMENT,
                encoding_rs::X_USER_DEFINED,
                encoding_rs::ISO_2022_JP,
                encoding_rs::X_MAC_CYRILLIC,
            ] {
                assert_eq!(TextEncoding::offered(encoding), named("windows-1252"), "{}", encoding.name());
            }
            assert_eq!(TextEncoding::offered(encoding_rs::ISO_8859_8_I), named("ISO-8859-8"));
            for encoding in all_encodings() {
                assert_eq!(TextEncoding::offered(encoding.0), encoding);
            }
        }

        #[test]
        fn a_wrong_byte_is_the_replacement_character() {
            assert_eq!(TextEncoding::UTF_8.decode(b"a\xffb\xc3"), "a\u{fffd}b\u{fffd}");
            assert_eq!(named("windows-1253").decode(b"a\xaa"), "a\u{fffd}");
            assert_eq!(named("Shift_JIS").decode(b"\x81"), "\u{fffd}");
            assert_eq!(TextEncoding::UTF_16_LE.decode(b"a\0\x3d\xd8b\0c"), "a\u{fffd}b\u{fffd}");
        }

        #[test]
        fn a_byte_order_mark_is_a_character_like_any_other() {
            for (mark, encoding) in BYTE_ORDER_MARKS {
                assert_eq!(encoding.decode(mark), "\u{feff}");
            }
            assert_eq!(named("windows-1252").decode(b"\xef\xbb\xbf"), "ï»¿");
        }

        #[test]
        fn an_empty_head_is_utf_8() {
            assert_eq!(guess_encoding(b"", true), guess(TextEncoding::UTF_8, 0, true));
            assert_eq!(guess_encoding(b"", false), guess(TextEncoding::UTF_8, 0, false));
        }

        /// An escape sequence of ISO-2022-JP, which hides ASCII, never makes a text another one.
        #[test]
        fn an_escape_sequence_is_ascii() {
            assert_eq!(guess_encoding(b"\x1b$B$3$s\x1b(B", true), guess(TextEncoding::UTF_8, 0, true));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_text_of_an_xml_file_is_read_as_its_start_says() {
            let read = |bytes: &[u8]| text_of_xml(bytes).map(Cow::into_owned);
            assert_eq!(read(b"<a/>"), Some("<a/>".to_owned()));
            for mark in ["\u{feff}", ""] {
                let text = format!("{mark}<?xml version='1.0'?><a>\u{416}</a>");
                assert_eq!(read(text.as_bytes()).as_deref(), Some(text.trim_start_matches('\u{feff}')));
            }
            for (label, encoding) in
                [("windows-1251", "windows-1251"), ("Shift_JIS", "Shift_JIS"), ("sjis", "Shift_JIS")]
            {
                let text = format!("<?xml version=\"1.0\" encoding = '{label}'?><a>\u{416}</a>");
                assert_eq!(read(&named(encoding).encode(&text)), Some(text), "{label}");
            }
            for encoding in [TextEncoding::UTF_16_LE, TextEncoding::UTF_16_BE] {
                let text = "<?xml version='1.0' encoding='utf-8'?><a/>";
                let bytes = [encoding.byte_order_mark(), &encoding.encode(text)].concat();
                assert_eq!(read(&bytes).as_deref(), Some(text));
            }
            let text = "<?xml version='1.0' encoding='UTF-16'?><a>\u{416}</a>";
            assert_eq!(read(text.as_bytes()).as_deref(), Some(text), "it was read byte for byte");
            let borrowed = text_of_xml(b"<a/>");
            assert!(matches!(borrowed, Some(Cow::Borrowed(_))));
        }

        #[test]
        fn each_byte_order_mark_is_sure() {
            for (mark, encoding) in BYTE_ORDER_MARKS {
                for whole in [false, true] {
                    // What follows the mark is no valid text: the mark alone decides.
                    let head = [mark, b"\xff\xff\xff"].concat();
                    let bom = u8::try_from(mark.len()).unwrap();

                    assert_eq!(guess_encoding(&head, whole), guess(encoding, bom, true));
                    assert_eq!(guess_encoding(mark, whole), guess(encoding, bom, true));
                }
            }
        }

        /// `UPDATE_GOLDEN=1` writes the files.
        #[test]
        fn each_fixture_is_read_in_its_encoding() {
            let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewer/encodings");
            for name in ENCODINGS {
                let encoding = named(name);
                assert_eq!(encoding.name(), *name);
                let text = sample(encoding);
                let mark = if encoding.unit() == 2 { encoding.byte_order_mark() } else { &[] };
                let expected = [mark, &encoding.encode(&text)].concat();
                let path = folder.join(format!("{}.txt", name.to_lowercase()));
                if std::env::var_os("UPDATE_GOLDEN").is_some() {
                    std::fs::create_dir_all(&folder).unwrap();
                    std::fs::write(&path, &expected).unwrap();
                }
                let file = std::fs::read(&path).unwrap();

                assert!(file == expected, "{name}: the file is not what the encoding writes");
                assert_eq!(encoding.decode(&file[mark.len()..]), text, "{name}");
            }
        }

        #[test]
        fn cyrillic_and_japanese_are_guessed() {
            for name in ["windows-1251", "Shift_JIS", "EUC-JP", "windows-874"] {
                let head = named(name).encode(&sample(named(name)).repeat(4));

                for whole in [false, true] {
                    assert_eq!(guess_encoding(&head, whole), guess(named(name), 0, false), "{name}");
                }
            }
        }

        #[test]
        fn ascii_alone_is_sure_only_when_whole() {
            assert_eq!(guess_encoding(b"plain", true), guess(TextEncoding::UTF_8, 0, true));
            assert_eq!(guess_encoding(b"plain", false), guess(TextEncoding::UTF_8, 0, false));
            assert_eq!(guess_encoding("é".as_bytes(), false), guess(TextEncoding::UTF_8, 0, true));
        }
    }

    proptest::proptest! {
        #[test]
        fn any_bytes_have_an_offered_encoding(
            head in proptest::collection::vec(proptest::arbitrary::any::<u8>(), 0..512),
            whole in proptest::arbitrary::any::<bool>(),
        ) {
            let guessed = guess_encoding(&head, whole);

            assert!(ENCODINGS.contains(&guessed.encoding.name()));
            guessed.encoding.decode(&head);
        }
    }
}
