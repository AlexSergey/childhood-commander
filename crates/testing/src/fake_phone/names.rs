//! Which names the phone's storage holds for one: the fake's own rule, never the client's.
//!
//! A guess from what Linux's case folding does; the first phone showed plain case alone. Left out: the accents that are
//! not in the table, Hangul, and the letters that fold to more than one but `ß` and `ẞ`.

/// The small letters that fold to another small one, each with it.
const ANOTHER_LETTER: [(char, char); 21] = [
    ('\u{B5}', '\u{3BC}'),
    ('\u{17F}', 's'),
    ('\u{345}', '\u{3B9}'),
    ('\u{3C2}', '\u{3C3}'),
    ('\u{3D0}', '\u{3B2}'),
    ('\u{3D1}', '\u{3B8}'),
    ('\u{3D5}', '\u{3C6}'),
    ('\u{3D6}', '\u{3C0}'),
    ('\u{3F0}', 'κ'),
    ('\u{3F1}', '\u{3C1}'),
    ('\u{3F5}', '\u{3B5}'),
    ('\u{1C80}', '\u{432}'),
    ('\u{1C81}', '\u{434}'),
    ('\u{1C82}', '\u{43E}'),
    ('\u{1C83}', '\u{441}'),
    ('\u{1C84}', '\u{442}'),
    ('\u{1C85}', '\u{442}'),
    ('\u{1C86}', '\u{44A}'),
    ('\u{1C87}', '\u{463}'),
    ('\u{1C88}', '\u{A64B}'),
    ('\u{1FBE}', '\u{3B9}'),
];

/// The letters with one accent, each with its two parts.
const COMPOSED: &str = "àa\u{300} èe\u{300} ìi\u{300} òo\u{300} ùu\u{300} áa\u{301} ée\u{301} íi\u{301} óo\u{301} \
    úu\u{301} ýy\u{301} ćc\u{301} ńn\u{301} śs\u{301} źz\u{301} âa\u{302} êe\u{302} îi\u{302} ôo\u{302} ûu\u{302} \
    ãa\u{303} ñn\u{303} õo\u{303} äa\u{308} ëe\u{308} ïi\u{308} öo\u{308} üu\u{308} ÿy\u{308} åa\u{30A} çc\u{327} \
    şs\u{327} čc\u{30C} ďd\u{30C} ěe\u{30C} ňn\u{30C} řr\u{30C} šs\u{30C} ťt\u{30C} žz\u{30C} ăa\u{306} ğg\u{306} \
    żz\u{307} ąa\u{328} ęe\u{328} őo\u{30B} űu\u{30B} ůu\u{30A} \u{439}\u{438}\u{306} \u{451}\u{435}\u{308} \
    \u{457}\u{456}\u{308} \u{45E}\u{443}\u{306} \u{3AC}\u{3B1}\u{301} \u{3AD}\u{3B5}\u{301} \u{3AE}\u{3B7}\u{301} \
    \u{3AF}\u{3B9}\u{301} \u{3CC}\u{3BF}\u{301} \u{3CD}\u{3C5}\u{301} \u{3CE}\u{3C9}\u{301}";

/// A name as the storage compares it; a unit that is no character stays as it is.
pub(crate) fn folded(name: &[u16]) -> Vec<Result<char, u16>> {
    let mut folded = Vec::new();
    for unit in char::decode_utf16(name.iter().copied()) {
        match unit {
            Ok(character) if is_ignorable(character) => {}
            Ok(character) => character.to_lowercase().for_each(|lower| fold(lower, &mut folded)),
            Err(error) => folded.push(Err(error.unpaired_surrogate())),
        }
    }
    folded
}

fn fold(lower: char, folded: &mut Vec<Result<char, u16>>) {
    let lower = ANOTHER_LETTER.into_iter().find(|(letter, _)| *letter == lower).map_or(lower, |(_, other)| other);
    let parts = COMPOSED.split(' ').find_map(|entry| entry.strip_prefix(lower));
    match (lower, parts) {
        ('ß', _) => folded.extend([Ok('s'), Ok('s')]),
        (_, Some(parts)) => folded.extend(parts.chars().map(Ok)),
        (_, None) => folded.push(Ok(lower)),
    }
}

/// The characters Unicode calls default ignorable: nobody sees them.
fn is_ignorable(character: char) -> bool {
    matches!(
        character,
        '\u{AD}'
            | '\u{34F}'
            | '\u{61C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// The name a file gets on the storage: over 255 bytes it is cut, as the media layer does by Android's source. A guess.
pub(super) fn cut(name: Vec<u16>) -> Vec<u16> {
    let mut left = 255_usize;
    let mut units = 0;
    for unit in char::decode_utf16(name.iter().copied()) {
        let (bytes, length) = unit.map_or((3, 1), |character| (character.len_utf8(), character.len_utf16()));
        let Some(rest) = left.checked_sub(bytes) else { break };
        left = rest;
        units += length;
    }
    let mut name = name;
    name.truncate(units);
    name
}

#[cfg(test)]
mod tests {
    use super::folded;

    fn one(left: &str, right: &str) -> bool {
        let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        folded(&units(left)) == folded(&units(right))
    }

    mod negative {
        use super::{folded, one};

        #[test]
        fn other_letters_are_other_names() {
            for (left, right) in [("a", "b"), ("e", "é"), ("é", "è"), ("s", "ß"), ("и", "й"), ("a", "a b")] {
                assert!(!one(left, right), "{left} {right}");
            }
            assert_ne!(folded(&[0xD800]), folded(&[0xD801]));
        }
    }

    mod positive {
        use super::super::cut;
        use super::one;

        #[test]
        fn another_case_form_or_unseen_character_is_the_same_name() {
            for (left, right) in [
                ("photo.jpg", "PHOTO.JPG"),
                ("r\u{E9}", "RE\u{301}"),
                ("\u{419}", "\u{438}\u{306}"),
                ("\u{38C}", "\u{3BF}\u{301}"),
                ("stra\u{DF}e", "STRASSE"),
                ("\u{1E9E}", "\u{DF}"),
                ("\u{3C2}", "\u{3A3}"),
                ("\u{17F}", "S"),
                ("\u{B5}", "\u{39C}"),
                ("\u{3D0}", "\u{392}"),
                ("\u{1C80}", "\u{412}"),
                ("\u{1FBE}\u{345}", "\u{399}\u{3B9}"),
                ("a\u{200D}b", "ab"),
                ("a\u{FE0F}\u{FEFF}", "\u{AD}A"),
            ] {
                assert!(one(left, right), "{left} {right}");
            }
        }

        #[test]
        fn a_name_over_255_bytes_is_cut_between_two_characters() {
            let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
            assert_eq!(cut(units(&"a".repeat(256))), units(&"a".repeat(255)));
            assert_eq!(cut(units(&"é".repeat(128))), units(&"é".repeat(127)));
            assert_eq!(cut(units("short")), units("short"));
        }
    }
}
