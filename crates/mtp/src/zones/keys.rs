//! What a phone and its storages are called: the keys that find them again, the names on their tabs.

use std::fmt;

use commander_core::{UsbPhone, ZoneKey};

use crate::names::is_ignorable;

/// The use of the hash, so the digits mean nothing anywhere else. Stored keys depend on it: it never changes.
const CONTEXT: &str = "childhood-commander phone zone key v1";
/// The same for a phone without a serial number of its own.
const ONE_PLUG: &str = "childhood-commander phone zone key for one plug v1";
/// The most characters of a name on a tab.
const NAME: usize = 64;

/// What of a phone its keys are made of: 16 hexadecimal digits of `blake3::derive_key` over the vendor and the serial
/// number. Never the product, which a phone changes with its USB mode. `Debug` and `Display` are the digits.
///
/// A phone without a serial number of its own cannot be told from the next one of its maker. Its digits are made of
/// `run`, a number of this run of the app alone, and of this plug: no key kept anywhere opens another phone by it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Fingerprint(String);

impl Fingerprint {
    pub(crate) fn of(phone: &UsbPhone, run: u64) -> Self {
        let said = phone.serial.as_deref().filter(|serial| clean_name(serial).is_some());
        let hash = match said {
            Some(serial) => blake3::derive_key(CONTEXT, &[&phone.vendor.to_le_bytes(), serial.as_bytes()].concat()),
            None => blake3::derive_key(ONE_PLUG, &[run.to_le_bytes(), phone.id.get().to_le_bytes()].concat()),
        };
        let first = hash.iter().take(8).fold(0, |digits: u64, byte| digits << 8 | u64::from(*byte));
        Self(format!("{first:016x}"))
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// `phone:<digits>` with `#<n>` from the second phone of one fingerprint on.
pub(crate) fn phone_key(fingerprint: &Fingerprint, copy: u32) -> String {
    if copy > 1 { format!("phone:{fingerprint}#{copy}") } else { format!("phone:{fingerprint}") }
}

/// `<phone key>:<storage, 8 hexadecimal digits>`; a phone that is not ready has its phone key alone.
pub(crate) fn storage_key(phone_key: &str, storage: u32) -> ZoneKey {
    ZoneKey::new(format!("{phone_key}:{storage:08x}"))
}

/// A name a tab can show: control characters and those nobody sees or that turn the text around dropped, trimmed, at
/// most 64 characters; `None` when nothing is left.
pub(crate) fn clean_name(raw: &str) -> Option<String> {
    let shown: String = raw.chars().filter(|character| !is_unseen(*character)).collect();
    let name: String = shown.trim().chars().take(NAME).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}

fn is_unseen(character: char) -> bool {
    // The two separators break a line and are no control characters.
    character.is_control() || is_ignorable(character) || matches!(character, '\u{2028}' | '\u{2029}')
}

/// The phone's name: the model it says itself, when it was asked, else what the system knows of it, else its numbers.
pub(crate) fn phone_name(model: Option<&str>, phone: &UsbPhone) -> String {
    let known = [model, phone.model.as_deref(), phone.maker.as_deref()];
    known.into_iter().flatten().find_map(clean_name).unwrap_or_else(|| {
        let (vendor, product) = (phone.vendor, phone.product);
        format!("{vendor:04x}:{product:04x}")
    })
}

/// `name` itself, or with the first number that makes it none of `taken`: ` (2)`, ` (3)`.
pub(crate) fn numbered(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let mut shown = name.to_owned();
    let mut number = 1_u32;
    while is_taken(&shown) {
        number += 1;
        shown = format!("{name} ({number})");
    }
    shown
}

#[cfg(test)]
mod tests {
    use commander_core::{PhoneInterface, UsbId, UsbPhone};

    /// The app's run.
    const RUN: u64 = 5;

    fn phone(serial: Option<&str>) -> UsbPhone {
        UsbPhone {
            id: UsbId::new(7),
            vendor: 0x1234,
            product: 0x5678,
            serial: serial.map(str::to_owned),
            maker: Some("Fake".to_owned()),
            model: Some("One".to_owned()),
            shows: PhoneInterface::Files { number: 0 },
        }
    }

    mod negative {
        use super::{RUN, UsbId, UsbPhone, phone};
        use crate::zones::keys::{Fingerprint, clean_name, phone_key, phone_name, storage_key};

        #[test]
        fn the_key_never_holds_the_serial_number() {
            let fingerprint = Fingerprint::of(&phone(Some("canary-7f3a")), RUN);
            let key = storage_key(&phone_key(&fingerprint, 2), 0x0001_0001);

            for said in [format!("{fingerprint:?}"), fingerprint.to_string(), key.as_str().to_owned()] {
                assert!(!said.is_empty() && !said.contains("canary") && !said.contains("7f3a"), "{said}");
            }
        }

        #[test]
        fn a_phone_without_a_serial_number_has_a_key_for_this_plug_alone() {
            let of = |id: u64, serial: Option<&str>, run| {
                Fingerprint::of(&UsbPhone { id: UsbId::new(id), ..phone(serial) }, run).to_string()
            };
            let first = of(7, None, RUN);

            assert_eq!(first.len(), 16);
            assert!(first.bytes().all(|digit| digit.is_ascii_hexdigit()), "{first}");
            assert_eq!(of(7, None, RUN), first, "the same plug, looked at again");
            assert_ne!(of(8, None, RUN), first, "another plug");
            assert_ne!(of(7, None, RUN + 1), first, "another run of the app, whose bus counts anew");
            for nothing in ["", " ", "\u{0}"] {
                assert_ne!(of(7, Some(nothing), RUN), of(8, Some(nothing), RUN), "{nothing:?} is no serial number");
            }
        }

        #[test]
        fn a_name_of_control_characters_is_none() {
            for raw in
                ["", "  ", "\u{0}\u{1b}\n", " \t\u{7f}\u{85} ", "\u{200B}\u{200D}\u{FEFF}", "\u{202E}", "\u{2028}"]
            {
                assert_eq!(clean_name(raw), None, "{raw:?}");
            }
        }

        #[test]
        fn a_phone_that_says_no_name_is_called_by_its_numbers() {
            let nameless = |maker: Option<&str>| UsbPhone {
                maker: maker.map(str::to_owned),
                model: Some("\n".to_owned()),
                ..phone(Some("canary-7f3a"))
            };

            assert_eq!(phone_name(Some(" "), &nameless(Some("Fake"))), "Fake");
            assert_eq!(phone_name(Some(" "), &nameless(None)), "1234:5678");
        }
    }

    mod positive {
        use super::{PhoneInterface, RUN, UsbId, UsbPhone, phone};
        use crate::zones::keys::{Fingerprint, clean_name, numbered, phone_key, phone_name, storage_key};

        #[test]
        fn one_phone_has_one_key_whenever_it_is_plugged_in() {
            let again = UsbPhone { id: UsbId::new(8), ..phone(Some("S4")) };

            // Stored keys depend on these digits: they never change.
            assert_eq!(Fingerprint::of(&phone(Some("S4")), RUN).to_string(), "9d6244bbc88dbefd");
            assert_eq!(Fingerprint::of(&again, RUN), Fingerprint::of(&phone(Some("S4")), RUN));
        }

        #[test]
        fn another_usb_mode_is_the_same_key() {
            let charging = UsbPhone { product: 0x5679, shows: PhoneInterface::Debugging, ..phone(Some("S1")) };

            assert_eq!(Fingerprint::of(&charging, RUN), Fingerprint::of(&phone(Some("S1")), RUN));
        }

        #[test]
        fn another_serial_number_is_another_key() {
            let other_maker = UsbPhone { vendor: 0x1235, ..phone(Some("S1")) };

            assert_ne!(Fingerprint::of(&phone(Some("S2")), RUN), Fingerprint::of(&phone(Some("S1")), RUN));
            assert_ne!(Fingerprint::of(&other_maker, RUN), Fingerprint::of(&phone(Some("S1")), RUN));
        }

        #[test]
        fn a_storage_key_names_its_storage() {
            let digits = Fingerprint::of(&phone(Some("S1")), RUN);

            assert_eq!(phone_key(&digits, 1), format!("phone:{digits}"));
            assert_eq!(phone_key(&digits, 3), format!("phone:{digits}#3"));
            assert_eq!(storage_key(&phone_key(&digits, 2), 0x0002_0001).as_str(), format!("phone:{digits}#2:00020001"));
        }

        #[test]
        fn a_name_is_cleaned_and_cut() {
            assert_eq!(clean_name(" My\n phone\u{0} ").as_deref(), Some("My phone"));
            assert_eq!(clean_name("\u{202E}My\u{200B} \u{2028}phone").as_deref(), Some("My phone"), "what nobody sees");
            assert_eq!(clean_name(&"й".repeat(70)), Some("й".repeat(64)));
            assert_eq!(clean_name(&format!("{} b", "a".repeat(63))), Some("a".repeat(63)), "cut, then trimmed");
        }

        #[test]
        fn the_phones_own_word_for_its_model_comes_first() {
            assert_eq!(phone_name(Some("Two"), &phone(None)), "Two");
            assert_eq!(phone_name(None, &phone(None)), "One");
        }

        #[test]
        fn a_number_is_the_first_that_is_free() {
            let taken = ["One", "One (2)"];

            assert_eq!(numbered("One", |name| taken.contains(&name)), "One (3)");
            assert_eq!(numbered("Two", |name| taken.contains(&name)), "Two");
        }
    }
}
